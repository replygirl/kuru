use std::{
    collections::{BTreeMap, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex as StdMutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use kuru_platform::fs::{Directory, NameRetention, Privacy};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, BufReader},
    sync::{mpsc, oneshot, watch},
};

use crate::{
    MAX_BYTES,
    http::write_frame,
    lsp,
    mcp::{
        Admission,
        notifications::{Changes, Request, client_reply, keeps_session},
        stateless::{
            Era, Refusal,
            subscription::{Filter, Subscription},
        },
    },
    native_cleanup::{self, IdleWindow, Owner, POLL},
    redaction::Scanner,
};

#[cfg(unix)]
use kuru_platform::unix::{RootState, StdioPlan, StdioSlot};
#[cfg(unix)]
type Input = tokio::process::ChildStdin;
#[cfg(unix)]
type Output = tokio::process::ChildStdout;
#[cfg(unix)]
type ErrorPipe = tokio::process::ChildStderr;
#[cfg(windows)]
use kuru_platform::windows::{pipe::Pipe, process::Stdio as NativeStdio};
#[cfg(windows)]
type Input = Pipe;
#[cfg(windows)]
type Output = Pipe;
#[cfg(windows)]
type ErrorPipe = Pipe;

const STDERR_LIMIT: usize = 8 * 1024;
// Pings and denied server requests can otherwise renew a read indefinitely.
const MAX_SIDE_MESSAGES: usize = 1024;
#[cfg(test)]
use native_cleanup::CLEANUP_IDLE as CLEANUP;
// After stdin closes, detect a server that has stopped advancing toward exit.
const EXIT_IDLE: Duration = Duration::from_millis(300);
// A detached writer can keep stderr open after the owned tree is gone.
const STDERR_IDLE: Duration = Duration::from_secs(1);

/// Transfer confirmed operation ownership with its reply. The receiver releases
/// it before exposing completion; failed delivery keeps it through owner cleanup.
struct HeldReply<T> {
    result: Result<T>,
    hold: Option<crate::InvocationHold>,
}

impl<T> HeldReply<T> {
    fn new(result: Result<T>, hold: Option<crate::InvocationHold>) -> Self {
        Self { result, hold }
    }

    fn finish(self) -> Result<T> {
        let Self { result, hold } = self;
        drop(hold);
        result
    }
}

enum Command {
    Language(
        Box<lsp::Query>,
        oneshot::Sender<HeldReply<lsp::Answer>>,
        Option<crate::InvocationHold>,
    ),
    Listen(
        Filter,
        Changes,
        oneshot::Sender<HeldReply<()>>,
        Option<crate::InvocationHold>,
    ),
    Send(
        Value,
        oneshot::Sender<HeldReply<()>>,
        Option<crate::InvocationHold>,
    ),
    #[cfg(test)]
    Read(oneshot::Sender<HeldReply<Value>>),
    Request(
        Request,
        Duration,
        oneshot::Sender<HeldReply<Value>>,
        Option<crate::InvocationHold>,
    ),
    // A queued close may be dropped when an earlier cancelled operation
    // finishes cleanup. Release its hold before waking the reply receiver.
    Close(
        Option<crate::InvocationHold>,
        oneshot::Sender<HeldReply<()>>,
    ),
}

/// Handle for one serial session whose worker owns the process and pipes.
pub(crate) struct Rpc {
    commands: mpsc::UnboundedSender<Command>,
    stderr: Arc<StdMutex<StderrTail>>,
    completion: Arc<Completion>,
    started: Option<oneshot::Receiver<HeldReply<()>>>,
}

impl Rpc {
    pub(crate) fn is_open(&self) -> bool {
        !self.commands.is_closed()
    }

    #[cfg(test)]
    pub(crate) fn unconfirmed_for_test() -> Self {
        let (commands, receiver) = mpsc::unbounded_channel();
        drop(receiver);
        Self {
            commands,
            stderr: Arc::new(StdMutex::new(StderrTail::default())),
            completion: Arc::new(Completion::default()),
            started: None,
        }
    }

    #[cfg(test)]
    pub fn spawn(
        program: &str,
        args: &[String],
        env: &BTreeMap<String, String>,
        cwd: &Path,
        root_guard: Arc<Directory>,
        admission: Arc<Admission>,
    ) -> Result<Self> {
        Self::spawn_held(program, args, env, cwd, root_guard, admission, None)
    }

    pub(crate) fn spawn_held(
        program: &str,
        args: &[String],
        env: &BTreeMap<String, String>,
        cwd: &Path,
        root_guard: Arc<Directory>,
        admission: Arc<Admission>,
        hold: Option<crate::InvocationHold>,
    ) -> Result<Self> {
        let (commands, receiver) = mpsc::unbounded_channel();
        let (ready, started) = oneshot::channel();
        let stderr = Arc::new(StdMutex::new(StderrTail::default()));
        let completion = Arc::new(Completion::default());
        let worker_stderr = stderr.clone();
        let worker_completion = completion.clone();
        let (program, args, env, cwd) = (
            program.to_owned(),
            args.to_vec(),
            env.clone(),
            cwd.to_path_buf(),
        );
        std::thread::Builder::new()
            .name("kuru-mcp-stdio".into())
            .spawn(move || {
                let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    drop(hold);
                    worker_completion.phase.send_replace(Phase::Confirmed);
                    worker_completion.finished.store(true, Ordering::Release);
                    let _ = ready.send(HeldReply::new(
                        Err(anyhow::anyhow!("MCP worker runtime failed")),
                        None,
                    ));
                    futures::executor::block_on(retire(receiver));
                    return;
                };
                runtime.block_on(async move {
                    let mut receiver = receiver;
                    worker(
                        &mut receiver,
                        ready,
                        program,
                        args,
                        env,
                        cwd,
                        root_guard,
                        admission,
                        worker_stderr,
                        worker_completion,
                        hold,
                    )
                    .await;
                    retire(receiver).await;
                });
            })
            .context("MCP worker thread failed")?;
        Ok(Self {
            commands,
            stderr,
            completion,
            started: Some(started),
        })
    }

    pub async fn ready(&mut self) -> Result<()> {
        let Some(started) = self.started.take() else {
            return Ok(());
        };
        started
            .await
            .context("MCP worker stopped during startup")?
            .finish()
    }

    pub async fn send(&mut self, message: Value) -> Result<()> {
        self.send_held(message, None).await
    }

    pub(crate) async fn send_held(
        &mut self,
        message: Value,
        hold: Option<crate::InvocationHold>,
    ) -> Result<()> {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(Command::Send(message, tx, hold))
            .map_err(|_| anyhow::anyhow!("JSON-RPC session is closed"))?;
        rx.await.context("JSON-RPC send was cancelled")?.finish()
    }

    #[cfg(test)]
    pub async fn read(&mut self) -> Result<Value> {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(Command::Read(tx))
            .map_err(|_| anyhow::anyhow!("JSON-RPC session is closed"))?;
        rx.await.context("JSON-RPC read was cancelled")?.finish()
    }

    #[cfg(test)]
    pub async fn request(
        &mut self,
        method: &'static str,
        params: Value,
        duration: Duration,
    ) -> Result<Value> {
        self.request_held(Request::new(method, params), duration, None)
            .await
    }

    pub(crate) async fn request_held(
        &mut self,
        request: Request,
        duration: Duration,
        hold: Option<crate::InvocationHold>,
    ) -> Result<Value> {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(Command::Request(request, duration, tx, hold))
            .map_err(|_| anyhow::anyhow!("JSON-RPC session is closed"))?;
        rx.await.context("JSON-RPC request was cancelled")?.finish()
    }

    pub(crate) async fn language(
        &mut self,
        query: lsp::Query,
        hold: Option<crate::InvocationHold>,
    ) -> Result<lsp::Answer> {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(Command::Language(Box::new(query), tx, hold))
            .map_err(|_| anyhow::anyhow!("language server is closed"))?;
        rx.await.context("language request was cancelled")?.finish()
    }

    pub(crate) async fn listen(
        &mut self,
        filter: Filter,
        changes: Changes,
        hold: Option<crate::InvocationHold>,
    ) -> Result<()> {
        let (tx, rx) = oneshot::channel();
        self.commands
            .send(Command::Listen(filter, changes, tx, hold))
            .map_err(|_| anyhow::anyhow!("JSON-RPC session is closed"))?;
        rx.await.context("MCP subscription was cancelled")?.finish()
    }

    pub(crate) fn stderr_diagnostic(&self) -> Option<String> {
        lock(&self.stderr).diagnostic()
    }

    pub async fn close(&mut self) -> Result<()> {
        self.close_held(None).await
    }

    pub(crate) async fn close_held(&mut self, hold: Option<crate::InvocationHold>) -> Result<()> {
        let (tx, rx) = oneshot::channel();
        if self.commands.send(Command::Close(hold, tx)).is_err() {
            return self.completion.result();
        }
        tokio::select! {
            biased;
            result = rx => match result {
                Ok(reply) => reply.finish(),
                Err(_) => self.completion.result(),
            },
            _ = self.completion.stalled_or_retained() => Err(anyhow::anyhow!("MCP cleanup remains unconfirmed")),
        }
    }
}

impl Drop for Rpc {
    fn drop(&mut self) {
        let (tx, _) = oneshot::channel();
        let _ = self.commands.send(Command::Close(None, tx));
    }
}

struct Session {
    owner: Owner,
    input: Option<Input>,
    output: Option<BufReader<Output>>,
    stderr: Arc<StdMutex<StderrTail>>,
    stderr_task: Option<tokio::task::JoinHandle<()>>,
    completion: Arc<Completion>,
    _root_guard: Arc<Directory>,
    next_id: u64,
    listening: Option<Era>,
    subscription: Option<Box<Subscription>>,
    changes: Option<Changes>,
    partial: Vec<u8>,
    language: Option<Box<lsp::Connection>>,
    abandoned_probe: bool,
}

/// Release every accepted command before the worker exits.
///
/// A reply can wake a caller that queues its close while this worker returns.
/// Dropping the receiver drains only messages already pushed, so a send caught
/// between acceptance and push would stay queued, with its reply sender, until
/// the waiting [`Rpc`] itself is dropped. A closed channel's `recv` ends only
/// once no accepted send is still in flight.
async fn retire(mut commands: mpsc::UnboundedReceiver<Command>) {
    commands.close();
    while commands.recv().await.is_some() {}
}

#[allow(clippy::too_many_arguments)]
async fn worker(
    commands: &mut mpsc::UnboundedReceiver<Command>,
    ready: oneshot::Sender<HeldReply<()>>,
    program: String,
    args: Vec<String>,
    env: BTreeMap<String, String>,
    cwd: PathBuf,
    root_guard: Arc<Directory>,
    admission: Arc<Admission>,
    stderr: Arc<StdMutex<StderrTail>>,
    completion: Arc<Completion>,
    hold: Option<crate::InvocationHold>,
) {
    let _finished = FinishOnDrop(completion.clone());
    let mut session = match Session::spawn(
        &program,
        &args,
        &env,
        &cwd,
        root_guard,
        admission,
        stderr,
        completion.clone(),
    )
    .await
    {
        Startup::Ready(session) => session,
        Startup::Rejected => {
            drop(hold);
            completion.phase.send_replace(Phase::Confirmed);
            let _ = ready.send(HeldReply::new(
                Err(anyhow::anyhow!("configured MCP process failed to start")),
                None,
            ));
            return;
        }
        Startup::Retaining(mut owner) => {
            // Setup failed after spawn. Give the owner its first checked
            // cleanup attempt before reporting any retained uncertainty.
            completion.phase.send_replace(Phase::Closing);
            let _ = ready.send(HeldReply::new(
                Err(anyhow::anyhow!("configured MCP process failed to start")),
                None,
            ));
            owner.retain().await;
            drop(hold);
            return;
        }
    };
    if let Err(undelivered) = ready.send(HeldReply::new(Ok(()), hold)) {
        session.finish(false).await;
        drop(undelivered);
        return;
    }
    // Native startup is complete. Idle reusable transport ownership does not
    // retain a prior session's drain barrier; each outstanding call owns its own.
    while let Some(command) = session.next_command(commands).await {
        let next = match command {
            Command::Language(query, mut reply, hold) => {
                let result = tokio::select! {
                    biased;
                    _ = reply.closed() => Operation::CallerLost,
                    result = session.language(*query) => match result {
                        Ok(value) => Operation::Complete(Ok(value)),
                        Err(error) if error.is::<lsp::Rejected>() => {
                            Operation::Complete(Err(error))
                        }
                        Err(error) => Operation::Stop(Err(error)),
                    },
                };
                settle(session, reply, result, hold).await
            }
            Command::Listen(filter, changes, mut reply, hold) => {
                let id = Era::Stateless.id(&mut session.next_id);
                session.changes = Some(changes.clone());
                let (frame, subscription) = filter.open(id, changes);
                session.listening = Some(Era::Stateless);
                session.subscription = Some(Box::new(subscription));
                let result = session.dispatch(frame, &mut reply).await;
                settle(session, reply, result, hold).await
            }
            Command::Send(value, mut reply, hold) => {
                let result = session.dispatch(value, &mut reply).await;
                settle(session, reply, result, hold).await
            }
            #[cfg(test)]
            Command::Read(mut reply) => {
                let result = session.receive(&mut reply).await;
                settle(session, reply, result, None).await
            }
            Command::Request(request, duration, mut reply, hold) => {
                let result = session.request(request, duration, &mut reply).await;
                settle(session, reply, result, hold).await
            }
            Command::Close(hold, reply) => {
                commands.close();
                let confirmed = session.cleanup(true).await;
                let result = confirmed
                    .then_some(())
                    .ok_or_else(|| anyhow::anyhow!("MCP cleanup remains unconfirmed"));
                if confirmed {
                    drop(session);
                    drop(_finished);
                    let _ = reply.send(HeldReply::new(result, hold));
                } else {
                    let _ = reply.send(HeldReply::new(result, None));
                    session.retain().await;
                    drop(session);
                    drop(hold);
                }
                return;
            }
        };
        let Some(next) = next else {
            return;
        };
        session = next;
    }
    session.finish(false).await;
}

enum Operation<T> {
    Complete(Result<T>),
    Stop(Result<T>),
    CallerLost,
}

#[cfg_attr(
    windows,
    expect(
        clippy::large_enum_variant,
        reason = "one startup result per MCP session, moved once into its owner; Windows' larger process handles cross the size threshold"
    )
)]
enum Startup {
    Ready(Session),
    Rejected,
    Retaining(StartupOwner),
}

struct StartupOwner {
    owner: Owner,
    completion: Arc<Completion>,
    _root_guard: Arc<Directory>,
}

impl StartupOwner {
    async fn retain(&mut self) {
        while native_cleanup::terminate(&mut self.owner).await.is_err() {
            self.completion.phase.send_replace(Phase::Retained);
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        self.completion.phase.send_replace(Phase::Confirmed);
    }
}

async fn settle<T>(
    mut session: Session,
    reply: oneshot::Sender<HeldReply<T>>,
    operation: Operation<T>,
    hold: Option<crate::InvocationHold>,
) -> Option<Session> {
    match operation {
        Operation::Complete(result) => match reply.send(HeldReply::new(result, hold)) {
            Ok(()) => Some(session),
            Err(undelivered) => {
                session.finish(false).await;
                drop(session);
                drop(undelivered);
                None
            }
        },
        Operation::CallerLost => {
            session
                .finish(session.listening == Some(Era::Stateless))
                .await;
            drop(session);
            drop(hold);
            None
        }
        Operation::Stop(result) => {
            let confirmed = session
                .cleanup(session.listening == Some(Era::Stateless))
                .await;
            if confirmed {
                drop(session);
                let _ = reply.send(HeldReply::new(result, hold));
            } else {
                let _ = reply.send(HeldReply::new(result, None));
                session.retain().await;
                drop(session);
                drop(hold);
            }
            None
        }
    }
}

impl Session {
    #[allow(clippy::too_many_arguments)]
    async fn spawn(
        program: &str,
        args: &[String],
        env: &BTreeMap<String, String>,
        cwd: &Path,
        root_guard: Arc<Directory>,
        admission: Arc<Admission>,
        stderr: Arc<StdMutex<StderrTail>>,
        completion: Arc<Completion>,
    ) -> Startup {
        let cwd = if cwd.is_absolute() {
            cwd.to_path_buf()
        } else {
            let Ok(current) = std::env::current_dir() else {
                return Startup::Rejected;
            };
            current.join(cwd)
        };
        // A lexical `.` is not a filesystem authority change. Remove it before
        // Windows' verbatim-path open, which does not normalize dot components.
        // Parent components remain for Directory::open to reject.
        let cwd = cwd.components().collect::<PathBuf>();
        // blocking-review: Keep the configured working directory pinned through process creation.
        let cwd_pin = match Directory::open(&cwd, Privacy::Inherited, NameRetention::Pinned) {
            Ok(cwd_pin) => cwd_pin,
            Err(_) => return Startup::Rejected,
        };
        // blocking-review: Check containment on the retained handle before admitting this launch.
        match cwd_pin.is_within(&root_guard) {
            Ok(true) => {}
            Ok(false) => return Startup::Rejected,
            Err(_) => return Startup::Rejected,
        }
        let cwd = cwd_pin.path().to_path_buf();
        #[cfg(unix)]
        let (owner, input, output, error) = {
            let mut command = std::process::Command::new(program);
            command.args(args).envs(env).current_dir(&cwd);
            // blocking-review: Check the retained root immediately before Unix process admission.
            if root_guard.revalidate().is_err() {
                return Startup::Rejected;
            }
            if admission.enter().is_err() {
                return Startup::Rejected;
            }
            let piped = StdioPlan::new(StdioSlot::Pipe, StdioSlot::Pipe, StdioSlot::Pipe);
            let mut owner = match Owner::spawn(command, piped) {
                Ok(owner) => owner,
                Err(_) => return Startup::Rejected,
            };
            drop(cwd_pin);
            #[cfg(test)]
            admission.after_launch().await;
            #[cfg(test)]
            if admission.fail_setup() {
                return Startup::Retaining(StartupOwner {
                    owner,
                    completion,
                    _root_guard: root_guard,
                });
            }
            let pipes: Result<_> = (|| {
                let input = Input::from_std(owner.take_stdin()?)?;
                let output = Output::from_std(owner.take_stdout()?)?;
                let error = ErrorPipe::from_std(owner.take_stderr()?)?;
                Ok((input, output, error))
            })();
            let (input, output, error) = match pipes {
                Ok(pipes) => pipes,
                Err(_) => {
                    return Startup::Retaining(StartupOwner {
                        owner,
                        completion,
                        _root_guard: root_guard,
                    });
                }
            };
            (owner, input, output, error)
        };
        #[cfg(windows)]
        let (owner, input, output, error) = {
            let mut spec = match crate::process::configured(program, args, env, &cwd) {
                Ok(spec) => spec,
                Err(_) => return Startup::Rejected,
            };
            spec.stdin = NativeStdio::Pipe;
            spec.stdout = NativeStdio::Pipe;
            spec.stderr = NativeStdio::Pipe;
            // blocking-review: Check the retained root immediately before Windows process admission.
            if root_guard.revalidate().is_err() {
                return Startup::Rejected;
            }
            if admission.enter().is_err() {
                return Startup::Rejected;
            }
            let mut owner = match spec.spawn().await {
                Ok(owner) => owner,
                Err(_) => return Startup::Rejected,
            };
            drop(cwd_pin);
            #[cfg(test)]
            admission.after_launch().await;
            #[cfg(test)]
            if admission.fail_setup() {
                return Startup::Retaining(StartupOwner {
                    owner,
                    completion,
                    _root_guard: root_guard,
                });
            }
            let pipes: Result<_> = (|| {
                let input = owner.take_stdin().context("missing MCP stdin")?;
                let output = owner.take_stdout().context("missing MCP stdout")?;
                let error = owner.take_stderr().context("missing MCP stderr")?;
                Ok((input, output, error))
            })();
            let (input, output, error) = match pipes {
                Ok(pipes) => pipes,
                Err(_) => {
                    return Startup::Retaining(StartupOwner {
                        owner,
                        completion,
                        _root_guard: root_guard,
                    });
                }
            };
            (owner, input, output, error)
        };
        Startup::Ready(Self {
            owner,
            input: Some(input),
            output: Some(BufReader::new(output)),
            stderr: Arc::clone(&stderr),
            stderr_task: Some(tokio::spawn(drain(error, stderr))),
            completion,
            _root_guard: root_guard,
            next_id: 0,
            listening: None,
            subscription: None,
            changes: None,
            partial: Vec::new(),
            abandoned_probe: false,
            language: None,
        })
    }

    fn peer(&mut self, idle: Duration) -> Option<lsp::Peer<'_>> {
        Some(lsp::Peer {
            state: self.language.as_mut()?,
            input: self.input.as_mut()?,
            output: self.output.as_mut()?,
            idle,
        })
    }

    async fn language(&mut self, query: lsp::Query) -> Result<lsp::Answer> {
        self.language.get_or_insert_default();
        self.peer(crate::IO_TIMEOUT)
            .context("closed language server")?
            .query(query)
            .await
    }

    async fn next_command(
        &mut self,
        commands: &mut mpsc::UnboundedReceiver<Command>,
    ) -> Option<Command> {
        if let Some(mut peer) = self.peer(crate::IO_TIMEOUT) {
            loop {
                let frame = tokio::select! {
                    biased;
                    command = commands.recv() => return command,
                    frame = peer.read_idle() => frame.ok()?,
                };
                peer.observe(frame).await.ok()?;
            }
        }
        if self.listening.is_none() {
            return commands.recv().await;
        }
        // Between calls a healthy peer may remain silent indefinitely. Selecting
        // a command retains any partial notification in this same reader.
        loop {
            let message = tokio::select! {
                biased;
                command = commands.recv() => return command,
                message = self.read_wire(None) => match message {
                    Ok(message)=>message,
                    Err(_)=>{
                        // A broken shared pipe loses both the subscribed
                        // stream and every route attached to that process.
                        if self.listening == Some(Era::Stateless) && let Some(changes)=&self.changes {
                            changes.retire(false);
                        }
                        return None;
                    }
                },
            };
            if self.listening == Some(Era::Stateless) {
                self.receive_subscription(&message);
                continue;
            }
            if self.late_probe_reply(&message) {
                continue;
            }
            if let Some(reply) = client_reply(&message, None).await {
                self.send_wire(reply, crate::IO_TIMEOUT).await.ok()?;
            } else if message.get("id").is_some() {
                return None;
            } else if let Some(changes) = &self.changes {
                changes.observe(&message);
            }
        }
    }

    /// A server can still answer the probe after its silence selected the
    /// handshake. Accept that one reply. No handshake request has its ID.
    fn late_probe_reply(&mut self, message: &Value) -> bool {
        let late = self.abandoned_probe
            && message.get("method").is_none()
            && message.get("id") == Some(&json!(0));
        self.abandoned_probe &= !late;
        late
    }

    fn receive_subscription(&mut self, message: &Value) -> bool {
        if self
            .subscription
            .as_mut()
            .is_some_and(|s| s.receive(message))
        {
            self.subscription = None;
            true
        } else {
            false
        }
    }

    async fn dispatch(
        &mut self,
        message: Value,
        reply: &mut oneshot::Sender<HeldReply<()>>,
    ) -> Operation<()> {
        if message["method"] == "notifications/initialized" {
            self.listening = Some(Era::Handshake);
        }
        let operation = self.send_wire(message, crate::IO_TIMEOUT);
        tokio::pin!(operation);
        tokio::select! {
            biased;
            _ = reply.closed() => Operation::CallerLost,
            result = &mut operation => match result {
                Ok(()) => Operation::Complete(Ok(())),
                Err(_) => Operation::Stop(Err(anyhow::anyhow!("JSON-RPC dispatch failed"))),
            },
        }
    }

    #[cfg(test)]
    async fn receive(&mut self, reply: &mut oneshot::Sender<HeldReply<Value>>) -> Operation<Value> {
        let operation = self.read_wire(Some(crate::IO_TIMEOUT));
        tokio::pin!(operation);
        tokio::select! {
            biased;
            _ = reply.closed() => Operation::CallerLost,
            result = &mut operation => match result {
                Ok(value) => Operation::Complete(Ok(value)),
                Err(_) => Operation::Stop(Err(anyhow::anyhow!("JSON-RPC protocol failure"))),
            },
        }
    }

    async fn request(
        &mut self,
        request: Request,
        duration: Duration,
        reply: &mut oneshot::Sender<HeldReply<Value>>,
    ) -> Operation<Value> {
        let era = request.era;
        let id = era.id(&mut self.next_id);
        if era.stateless() {
            self.listening = Some(Era::Stateless);
        }
        let refusable = request.refusable();
        self.changes.clone_from(&request.changes);
        let mut sent = false;
        let result = {
            let operation = self.request_wire(&id, request, duration, &mut sent);
            tokio::pin!(operation);
            tokio::select! {
                biased;
                _ = reply.closed() => Operation::CallerLost,
                result = &mut operation => match result {
                    Ok(value) => Operation::Complete(Ok(value)),
                    Err(error) if keeps_session(refusable, &error) => {
                        Operation::Complete(Err(error))
                    }
                    Err(error) if error.is::<Refusal>() || error.is::<ExitedOnProbe>() => {
                        Operation::Stop(Err(error))
                    }
                    Err(error) if error.is::<tokio::time::error::Elapsed>() => {
                        Operation::Stop(Err(anyhow::anyhow!("JSON-RPC request timed out")))
                    }
                    Err(_) => Operation::Stop(Err(anyhow::anyhow!("JSON-RPC protocol failure"))),
                },
            }
        };
        if sent && era.stateless() && !matches!(result, Operation::Complete(_)) {
            let cancel = json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":id}});
            let _ = self.send_wire(cancel, duration).await;
        }
        result
    }

    async fn request_wire(
        &mut self,
        id: &Value,
        request: Request,
        idle: Duration,
        sent: &mut bool,
    ) -> Result<Value> {
        let (frame, mut notifications) = request.frame(id);
        self.send_wire(frame, idle).await?;
        *sent = true;
        let mut side_messages = 0;
        loop {
            let message = match self.read_wire(Some(idle)).await {
                Err(error)
                    if notifications.era == Era::Probe
                        && self.partial.is_empty()
                        && error.is::<tokio::time::error::Elapsed>() =>
                {
                    self.abandoned_probe = true;
                    return Ok(Value::Null);
                }
                Err(error)
                    if notifications.era == Era::Probe
                        && self.partial.is_empty()
                        && error.is::<ClosedOutput>() =>
                {
                    return Err(ExitedOnProbe.into());
                }
                result => result?,
            };
            if self.late_probe_reply(&message) {
                continue;
            }
            if message.get("id") == Some(id) && message.get("method").is_none() {
                *sent = false;
                return notifications.settle(message, id);
            }
            if notifications.receive(&message)? {
                side_messages = 0;
                continue;
            }
            ensure!(side_messages < MAX_SIDE_MESSAGES, "too many side messages");
            side_messages += 1;
            if notifications.era != Era::Handshake {
                ensure!(
                    self.receive_subscription(&message) || message.get("id").is_none(),
                    "unexpected MCP server request"
                );
            } else if let Some(reply) = client_reply(&message, Some(&mut notifications)).await {
                self.send_wire(reply, idle).await?;
            } else {
                ensure!(message.get("id").is_none(), "unexpected response ID");
            }
        }
    }

    async fn send_wire(&mut self, message: Value, idle: Duration) -> Result<()> {
        let mut bytes = serde_json::to_vec(&message)?;
        ensure!(bytes.len() <= MAX_BYTES, "request size limit");
        bytes.push(b'\n');
        let input = self.input.as_mut().context("connection closed")?;
        write_frame(input, &bytes, idle).await
    }

    async fn read_wire(&mut self, idle: Option<Duration>) -> Result<Value> {
        let output = self.output.as_mut().context("connection closed")?;
        read_frame(output, &mut self.partial, idle).await
    }

    async fn finish(&mut self, graceful: bool) {
        if !self.cleanup(graceful).await {
            self.retain().await;
        }
    }

    async fn retain(&mut self) {
        while !self.cleanup(false).await {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    async fn cleanup(&mut self, graceful: bool) -> bool {
        if graceful && let Some(mut peer) = self.peer(EXIT_IDLE) {
            let _ = peer.shutdown().await;
        }
        if graceful && let Some(subscription) = self.subscription.take() {
            let _ = self
                .send_wire(subscription.cancel(), crate::IO_TIMEOUT)
                .await;
        }
        if self.input.take().is_some() {
            self.completion.phase.send_replace(Phase::Closing);
        }
        self.output.take();
        // Only one tail's worth of new diagnostic bytes can renew a close.
        let limit = lock(&self.stderr).raw.saturating_add(STDERR_LIMIT as u64);
        if graceful {
            self.wait_for_exit(limit).await;
        }
        let confirmed = native_cleanup::terminate(&mut self.owner).await.is_ok();
        if confirmed {
            if let Some(task) = self.stderr_task.take() {
                finish_stderr(task, &self.stderr, limit).await;
            }
            self.completion.phase.send_replace(Phase::Confirmed);
        } else {
            self.completion.phase.send_replace(Phase::Retained);
        }
        confirmed
    }

    async fn wait_for_exit(&mut self, limit: u64) {
        let evidence =
            |owner: &Owner| (owner.cleanup_progress(), lock(&self.stderr).raw.min(limit));
        let mut window = IdleWindow::new(evidence(&self.owner), EXIT_IDLE);
        loop {
            #[cfg(unix)]
            if !matches!(
                self.owner.root_state(),
                RootState::Running | RootState::Interrupted
            ) {
                return;
            }
            #[cfg(windows)]
            if !matches!(self.owner.try_wait(), Ok(None)) {
                return;
            }
            if !window.active(evidence(&self.owner)) {
                return;
            }
            tokio::time::sleep(POLL).await;
        }
    }
}

async fn finish_stderr(
    mut task: tokio::task::JoinHandle<()>,
    tail: &StdMutex<StderrTail>,
    limit: u64,
) {
    let observed = || lock(tail).raw.min(limit);
    let mut window = IdleWindow::new(observed(), STDERR_IDLE);
    loop {
        tokio::select! {
            _ = &mut task => return,
            _ = tokio::time::sleep(POLL) => {
                if !window.active(observed()) {
                    task.abort();
                    let _ = task.await;
                    return;
                }
            }
        }
    }
}

#[derive(Debug)]
struct ClosedOutput;

impl std::fmt::Display for ClosedOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("closed output")
    }
}

impl std::error::Error for ClosedOutput {}

/// The server ended without answering the version probe. Some older servers
/// exit when their first message is not `initialize`.
#[derive(Debug)]
pub(crate) struct ExitedOnProbe;

impl std::fmt::Display for ExitedOnProbe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the server exited before answering the version probe")
    }
}

impl std::error::Error for ExitedOnProbe {}

async fn read_frame(
    output: &mut (impl AsyncBufRead + Unpin),
    bytes: &mut Vec<u8>,
    idle: Option<Duration>,
) -> Result<Value> {
    loop {
        let available = match idle {
            Some(idle) => tokio::time::timeout(idle, output.fill_buf()).await??,
            None => output.fill_buf().await?,
        };
        if available.is_empty() {
            if bytes.is_empty() {
                return Err(ClosedOutput.into());
            }
            break;
        }
        let newline = available.iter().position(|byte| *byte == b'\n');
        let count = newline.map_or(available.len(), |index| index + 1);
        ensure!(count <= MAX_BYTES - bytes.len(), "response size limit");
        bytes.extend_from_slice(&available[..count]);
        output.consume(count);
        if newline.is_some() {
            break;
        }
    }
    Ok(serde_json::from_slice(&std::mem::take(bytes))?)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Active,
    Closing,
    Retained,
    Confirmed,
}

struct Completion {
    phase: watch::Sender<Phase>,
    finished: AtomicBool,
}

impl Default for Completion {
    fn default() -> Self {
        Self {
            phase: watch::channel(Phase::Active).0,
            finished: AtomicBool::new(false),
        }
    }
}

impl Completion {
    async fn stalled_or_retained(&self) {
        let mut phase = self.phase.subscribe();
        // A blocked process launch may never accept the close. Once the
        // worker starts cleanup, rely on its own native and pipe evidence.
        if tokio::time::timeout(crate::IO_TIMEOUT, phase.wait_for(|p| *p != Phase::Active))
            .await
            .is_ok()
        {
            // Confirmation must still travel with the reply and its hold.
            let _ = phase.wait_for(|p| *p == Phase::Retained).await;
        }
    }

    fn result(&self) -> Result<()> {
        if *self.phase.borrow() == Phase::Confirmed {
            Ok(())
        } else {
            Err(anyhow::anyhow!("MCP cleanup remains unconfirmed"))
        }
    }
}

struct FinishOnDrop(Arc<Completion>);

impl Drop for FinishOnDrop {
    fn drop(&mut self) {
        self.0.finished.store(true, Ordering::Release);
    }
}

async fn drain(mut stderr: ErrorPipe, tail: Arc<StdMutex<StderrTail>>) {
    let mut scanner = Scanner::new();
    let mut input = [0_u8; 512];
    let mut projected = Vec::new();
    loop {
        match stderr.read(&mut input).await {
            Ok(0) => {
                if scanner.finish(&mut projected).is_err() {
                    lock(&tail).withhold();
                } else {
                    lock(&tail).push(&projected);
                }
                return;
            }
            Ok(count) => {
                lock(&tail).observe(count);
                if scanner.push(&input[..count], &mut projected).is_err() {
                    lock(&tail).withhold();
                    while let Ok(count) = stderr.read(&mut input).await {
                        if count == 0 {
                            return;
                        }
                        lock(&tail).observe(count);
                    }
                    return;
                }
                lock(&tail).push(&projected);
                projected.clear();
            }
            Err(_) => {
                lock(&tail).withhold();
                return;
            }
        }
    }
}

fn lock(mutex: &StdMutex<StderrTail>) -> std::sync::MutexGuard<'_, StderrTail> {
    mutex.lock().unwrap_or_else(|error| {
        // Raw activity is one saturating counter. Retained chunks and
        // their projection could disagree after an interrupted append.
        let mut tail = error.into_inner();
        tail.withhold();
        mutex.clear_poison();
        tail
    })
}

#[test]
fn interrupted_diagnostic_withholds_the_partial_tail() {
    let tail = StdMutex::new(StderrTail::default());
    let _ = std::panic::catch_unwind(|| {
        let mut pending = lock(&tail);
        pending.observe(10);
        pending.push(b"partial");
        panic!("interrupted diagnostic append");
    });
    let mut recovered = lock(&tail);
    recovered.push(b"later");
    assert_eq!(
        recovered.diagnostic().as_deref(),
        Some("MCP stderr: 10 bytes observed; diagnostic withheld")
    );
}

#[derive(Default)]
struct StderrTail {
    raw: u64,
    retained: usize,
    truncated: bool,
    withheld: bool,
    chunks: VecDeque<Vec<u8>>,
}

impl StderrTail {
    fn observe(&mut self, count: usize) {
        self.raw = self.raw.saturating_add(count as u64);
    }

    fn push(&mut self, bytes: &[u8]) {
        if bytes.is_empty() || self.withheld {
            return;
        }
        if bytes.len() > STDERR_LIMIT {
            self.withhold();
            return;
        }
        while self.retained.saturating_add(bytes.len()) > STDERR_LIMIT {
            let Some(removed) = self.chunks.pop_front() else {
                break;
            };
            self.retained = self.retained.saturating_sub(removed.len());
            self.truncated = true;
        }
        self.retained += bytes.len();
        self.chunks.push_back(bytes.to_vec());
    }

    fn withhold(&mut self) {
        self.withheld = true;
        self.truncated = true;
        self.retained = 0;
        self.chunks.clear();
    }

    fn diagnostic(&self) -> Option<String> {
        if self.raw == 0 {
            return None;
        }
        if self.withheld {
            return Some(format!(
                "MCP stderr: {} bytes observed; diagnostic withheld",
                self.raw
            ));
        }
        let mut bytes = Vec::with_capacity(self.retained);
        self.chunks
            .iter()
            .for_each(|chunk| bytes.extend_from_slice(chunk));
        let label = if self.truncated {
            " bytes observed; showing filtered tail: "
        } else {
            " bytes observed; filtered: "
        };
        Some(format!(
            "MCP stderr: {}{}{}",
            self.raw,
            label,
            escape_terminal(&bytes)
        ))
    }
}

fn escape_terminal(bytes: &[u8]) -> String {
    let mut escaped = String::new();
    for &byte in bytes {
        match byte {
            b'\n' => escaped.push('\n'),
            b' '..=b'~' => escaped.push(char::from(byte)),
            _ => {
                use std::fmt::Write as _;
                let _ = write!(escaped, "\\x{byte:02x}");
            }
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use std::{
        future::Future,
        task::{Context, Poll, Wake, Waker},
    };

    use super::*;
    use crate::{
        IO_TIMEOUT,
        test_support::{StdioFixture, Step},
    };
    use kuru_platform::fs::{NameRetention, Privacy};

    fn root_guard() -> Arc<Directory> {
        let root = Path::new(".").canonicalize().unwrap();
        Arc::new(Directory::open(&root, Privacy::Inherited, NameRetention::Pinned).unwrap())
    }

    #[tokio::test]
    async fn taplo_language_server_publishes_diagnostics_and_symbols_and_is_reaped() {
        use crate::lsp::Lookup;
        use url::Url;

        let project = tempfile::tempdir().unwrap();
        let path = project.path().canonicalize().unwrap();
        let dir =
            Arc::new(Directory::open(&path, Privacy::Inherited, NameRetention::Pinned).unwrap());
        let source = path.join("probe.toml");
        let body = "[server]\nport = 8080\n";
        std::fs::write(&source, body).unwrap();
        let query = |lookup, text: &str| lsp::Query {
            root: Url::from_directory_path(&path).unwrap().to_string(),
            language: "toml".into(),
            uri: Url::from_file_path(&source).unwrap().to_string(),
            text: text.into(),
            lookup,
            position: None,
        };
        let mut env: BTreeMap<String, String> =
            ["HOME", "APPDATA", "XDG_CONFIG_HOME", "XDG_CACHE_HOME"]
                .map(|name| (name.into(), path.to_string_lossy().into_owned()))
                .into();
        // Taplo consults its schema catalog during initialize. Refuse that
        // lookup in this fixture's private loopback proxy on every platform.
        let proxy = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", proxy.local_addr().unwrap());
        for (name, value) in [
            ("HTTPS_PROXY", address.as_str()),
            ("HTTP_PROXY", &address),
            ("ALL_PROXY", &address),
            ("NO_PROXY", ""),
        ] {
            env.insert(name.into(), value.into());
            #[cfg(unix)]
            env.insert(name.to_ascii_lowercase(), value.into());
        }
        let refusals = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = refusals.clone();
        let refuse = tokio::spawn(async move {
            while let Ok((stream, _)) = proxy.accept().await {
                seen.fetch_add(1, Ordering::SeqCst);
                drop(stream);
            }
        });
        tokio::time::timeout(Duration::from_secs(45), async {
            for cancel in [false, true] {
                let mut client = Rpc::spawn(
                    "taplo",
                    &["lsp".into(), "--no-auto-config".into(), "stdio".into()],
                    &env,
                    &path,
                    dir.clone(),
                    Arc::new(Admission::new()),
                )
                .unwrap();
                client
                    .ready()
                    .await
                    .expect("run the package-owned test task to provision Taplo");
                let diagnostics = client
                    .language(query(Lookup::Diagnostics, "server = [\n"), None)
                    .await
                    .unwrap_or_else(|e| {
                        panic!("Taplo diagnostics: {e}, {:?}", client.stderr_diagnostic())
                    })
                    .value;
                assert!(
                    diagnostics
                        .as_array()
                        .is_some_and(|items| items.iter().any(|item| item["severity"] == 1)),
                    "expected a syntax error: {diagnostics}"
                );
                let diagnostics = client
                    .language(query(Lookup::Diagnostics, body), None)
                    .await
                    .unwrap()
                    .value;
                assert_eq!(diagnostics, json!([]), "{}", diagnostics);
                let symbols = client
                    .language(query(Lookup::Symbols, body), None)
                    .await
                    .unwrap()
                    .value;
                assert_eq!(symbols[0]["name"], "server", "{}", symbols);
                if cancel {
                    let (tx, rx) = oneshot::channel();
                    drop(rx);
                    client
                        .commands
                        .send(Command::Language(
                            Box::new(query(Lookup::Symbols, body)),
                            tx,
                            None,
                        ))
                        .unwrap();
                }
                client.close().await.unwrap();
                client
                    .completion
                    .result()
                    .expect("Taplo cleanup must be confirmed");
                assert!(!client.is_open());
            }
        })
        .await
        .expect("Taplo failed to respond or exit");
        assert!(refusals.load(Ordering::SeqCst) >= 2);
        refuse.abort();
        let _ = refuse.await;
    }

    #[tokio::test]
    async fn silent_pre_handshake_probe_uses_the_reader_idle_clock_on_the_same_stdio_peer() {
        let late = || {
            Step::Write(json!({"jsonrpc":"2.0","id":0,"error":{"code":-32601,"message":"late"}}))
        };
        let initialized = json!({"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-03-26"}});
        let script = StdioFixture::new([
            Step::Read,
            Step::Read,
            // One late reply can still arrive. A second is a protocol error.
            late(),
            Step::Write(initialized),
            Step::Read,
            late(),
            Step::Eof,
        ]);
        let Startup::Ready(mut session) = Session::spawn(
            script.command(),
            &[],
            &BTreeMap::new(),
            Path::new("."),
            root_guard(),
            Arc::new(Admission::new()),
            Arc::default(),
            Arc::default(),
        )
        .await
        else {
            panic!("native peer did not start");
        };
        let (mut reply, _receive) = oneshot::channel();
        {
            let probe = session.request(Request::probe(), IO_TIMEOUT, &mut reply);
            tokio::pin!(probe);
            tokio::select! {
                _ = script.wait_for_requests(1) => (),
                _ = &mut probe => panic!("probe did not wait for peer"),
            }
            tokio::time::pause();
            tokio::time::advance(IO_TIMEOUT).await;
            assert!(matches!(probe.await, Operation::Complete(Ok(Value::Null))));
            tokio::time::resume();
        }
        let init = Request::new("initialize", json!({"protocolVersion":"2025-11-25"}));
        let Operation::Complete(Ok(value)) = session.request(init, IO_TIMEOUT, &mut reply).await
        else {
            panic!("silent server did not accept a legacy handshake");
        };
        assert_eq!(value["protocolVersion"], "2025-03-26");
        let list = Request::new("tools/list", json!({}));
        assert!(matches!(
            session.request(list, IO_TIMEOUT, &mut reply).await,
            Operation::Stop(Err(_))
        ));
        session.finish(true).await;
        script.assert_completed(1);
        let transcript = script.conversations().remove(0);
        assert_eq!(transcript[0]["method"], "server/discover");
        assert_eq!(transcript[1]["method"], "initialize");
    }

    #[tokio::test]
    async fn a_late_probe_reply_between_calls_keeps_the_session() {
        let script = StdioFixture::new([
            Step::Write(json!({"jsonrpc":"2.0","id":0,"result":{"supportedVersions":[]}})),
            Step::Write(json!({"jsonrpc":"2.0","id":"after","method":"ping"})),
            Step::Read,
            Step::Eof,
        ]);
        let Startup::Ready(mut session) = Session::spawn(
            script.command(),
            &[],
            &BTreeMap::new(),
            Path::new("."),
            root_guard(),
            Arc::new(Admission::new()),
            Arc::default(),
            Arc::default(),
        )
        .await
        else {
            panic!("native peer did not start");
        };
        session.listening = Some(Era::Handshake);
        session.abandoned_probe = true;
        let (_commands, mut receiver) = mpsc::unbounded_channel();
        tokio::select! {
            _ = session.next_command(&mut receiver) => panic!("the late reply ended the session"),
            () = script.wait_for_requests(1) => (),
        }
        assert!(!session.abandoned_probe);
        session.finish(true).await;
        script.assert_completed(1);
        assert_eq!(script.conversations()[0][0]["id"], "after");
    }

    #[tokio::test]
    async fn confirmed_rpc_operations_release_their_hold_before_returning() {
        struct Hold(Arc<AtomicBool>);
        impl Drop for Hold {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
            }
        }
        let mut failures = Vec::new();
        for phase in 0..4 {
            let released = Arc::new(AtomicBool::new(false));
            let hold: crate::InvocationHold = Arc::new(Hold(released.clone()));
            let script = StdioFixture::new([
                Step::Read,
                Step::Read,
                Step::Write(json!({"id":1,"result":{"answer":42}})),
                Step::Eof,
            ]);
            let mut hold = Some(hold);
            let mut held = move |at| if at == phase { hold.take() } else { None };
            let mut rpc = Rpc::spawn_held(
                script.command(),
                &[],
                &BTreeMap::new(),
                Path::new("."),
                root_guard(),
                Arc::new(Admission::new()),
                held(0),
            )
            .unwrap();
            let outcome = crate::test_support::completion_on_wake(
                async move {
                    rpc.ready().await?;
                    ensure!(
                        phase != 0 || released.load(Ordering::Acquire),
                        "startup returned before hold release"
                    );
                    rpc.send_held(json!({"method":"notice"}), held(1)).await?;
                    ensure!(
                        phase != 1 || released.load(Ordering::Acquire),
                        "send returned before hold release"
                    );
                    let response = rpc
                        .request_held(Request::new("test", json!({})), IO_TIMEOUT, held(2))
                        .await?;
                    ensure!(
                        response == json!({"answer":42}),
                        "unexpected native response"
                    );
                    ensure!(
                        phase != 2 || released.load(Ordering::Acquire),
                        "request returned before hold release"
                    );
                    rpc.close_held(held(3)).await?;
                    ensure!(
                        released.load(Ordering::Acquire),
                        "close returned before hold release"
                    );
                    Ok(())
                },
                IO_TIMEOUT * 4,
            )
            .await;
            match outcome {
                Ok(()) => script.assert_completed(1),
                Err(error) => failures.push(format!("phase {phase}: {error:#}")),
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("; "));
    }

    #[tokio::test]
    async fn confirmed_rpc_failures_release_their_hold_before_returning() {
        struct Hold(Arc<AtomicBool>);
        impl Drop for Hold {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
            }
        }
        for response in [
            Step::Write(json!({"id":1,"error":{"code":-32000,"message":"fixture refusal"}})),
            Step::Raw("invalid"),
        ] {
            let script = StdioFixture::new([Step::Read, response, Step::Eof]);
            let mut rpc = Rpc::spawn(
                script.command(),
                &[],
                &BTreeMap::new(),
                Path::new("."),
                root_guard(),
                Arc::new(Admission::new()),
            )
            .unwrap();
            rpc.ready().await.unwrap();
            let released = Arc::new(AtomicBool::new(false));
            let hold: crate::InvocationHold = Arc::new(Hold(released.clone()));
            crate::test_support::completion_on_wake(
                async move {
                    let result = rpc
                        .request_held(Request::new("test", json!({})), IO_TIMEOUT, Some(hold))
                        .await;
                    ensure!(result.is_err(), "invalid response returned success");
                    ensure!(
                        released.load(Ordering::Acquire),
                        "confirmed failure returned before hold release"
                    );
                    rpc.close().await?;
                    Ok(())
                },
                IO_TIMEOUT + CLEANUP + EXIT_IDLE + STDERR_IDLE,
            )
            .await
            .unwrap();
            assert_eq!(
                script.conversations(),
                vec![vec![
                    json!({"jsonrpc":"2.0","id":1,"method":"test","params":{}})
                ]]
            );
        }
    }

    struct CloseReplyWake {
        commands: mpsc::UnboundedSender<Command>,
        completion: Arc<Completion>,
        observation: StdMutex<Option<(bool, bool)>>,
        notified: tokio::sync::Notify,
    }

    impl Wake for CloseReplyWake {
        fn wake(self: Arc<Self>) {
            let observation = (self.commands.is_closed(), self.completion.result().is_ok());
            assert!(
                self.observation
                    .lock()
                    .unwrap()
                    .replace(observation)
                    .is_none(),
                "close reply receiver woke more than once"
            );
            self.notified.notify_one();
        }
    }

    #[tokio::test]
    async fn close_closes_admission_before_publishing_confirmed_completion() {
        let ready = json!({"ready":true});
        let script = StdioFixture::new([
            Step::Write(ready.clone()),
            Step::Eof,
            Step::Stderr("after-input-closed"),
        ]);
        let mut rpc = Rpc::spawn(
            script.command(),
            &[],
            &BTreeMap::new(),
            Path::new("."),
            root_guard(),
            Arc::new(Admission::new()),
        )
        .unwrap();
        rpc.ready().await.unwrap();
        assert_eq!(rpc.read().await.unwrap(), ready);

        let (reply, result) = oneshot::channel();
        let mut result = Box::pin(result);
        let wake = Arc::new(CloseReplyWake {
            commands: rpc.commands.clone(),
            completion: rpc.completion.clone(),
            observation: StdMutex::new(None),
            notified: tokio::sync::Notify::new(),
        });
        let waker = Waker::from(wake.clone());
        let mut context = Context::from_waker(&waker);
        assert!(matches!(result.as_mut().poll(&mut context), Poll::Pending));

        rpc.commands.send(Command::Close(None, reply)).unwrap();
        tokio::time::timeout(
            CLEANUP + EXIT_IDLE + STDERR_IDLE + Duration::from_secs(1),
            wake.notified.notified(),
        )
        .await
        .unwrap();
        assert_eq!(*wake.observation.lock().unwrap(), Some((true, true)));
        result.await.unwrap().finish().unwrap();
        rpc.close().await.unwrap();
        assert!(
            rpc.stderr_diagnostic()
                .unwrap()
                .contains("after-input-closed")
        );
        script.assert_completed(1);
    }

    #[tokio::test(start_paused = true)]
    async fn close_distinguishes_stalled_handoff_from_accepted_cleanup_and_retention() {
        let mut rpc = Rpc::unconfirmed_for_test();
        let (commands, mut owner) = mpsc::unbounded_channel();
        rpc.commands = commands;
        let completion = rpc.completion.clone();
        let start = tokio::time::Instant::now();
        assert!(
            rpc.close()
                .await
                .unwrap_err()
                .to_string()
                .contains("unconfirmed")
        );
        assert!(start.elapsed() >= IO_TIMEOUT);
        drop(owner.recv().await.unwrap());

        let close = rpc.close();
        tokio::pin!(close);
        assert!(futures::poll!(&mut close).is_pending());
        let command = owner.recv().await.unwrap();
        completion.phase.send_replace(Phase::Closing);
        assert!(futures::poll!(&mut close).is_pending());
        tokio::time::advance(IO_TIMEOUT * 2).await;
        assert!(futures::poll!(&mut close).is_pending());
        completion.phase.send_replace(Phase::Retained);
        assert!(close.await.unwrap_err().to_string().contains("unconfirmed"));
        drop(command);
    }

    #[tokio::test(start_paused = true)]
    async fn only_bounded_post_exit_bytes_can_renew_the_stderr_wait() {
        let tail = StdMutex::new(StderrTail::default());
        let task = tokio::spawn(std::future::pending());
        let writer = task.abort_handle();
        let finish = finish_stderr(task, &tail, STDERR_LIMIT as u64);
        tokio::pin!(finish);
        let start = tokio::time::Instant::now();
        assert!(futures::poll!(&mut finish).is_pending());
        for _ in 0..3 {
            lock(&tail).observe(STDERR_LIMIT / 2);
            tokio::time::advance(STDERR_IDLE * 3 / 4).await;
            assert!(futures::poll!(&mut finish).is_pending());
        }
        lock(&tail).observe(1);
        finish.await;
        assert!(writer.is_finished());
        assert!(start.elapsed() < STDERR_IDLE * 3);
    }

    #[tokio::test]
    async fn rpc_handles_pings_actions_and_notifications() {
        let script = StdioFixture::new([
            Step::StderrRepeat(20_000),
            Step::StderrRepeat(473),
            Step::Stderr("api_key=synthetic-secret \u{1b}[31m"),
            Step::StderrInvalid,
            Step::Read,
            Step::Write(json!({"id":900,"method":"ping"})),
            Step::Read,
            Step::Write(json!({"id":900,"method":"dangerous"})),
            Step::Read,
            Step::Write(json!({"method":"notice"})),
            Step::Write(json!({"id":1,"result":{"answer":42}})),
            Step::Eof,
        ]);
        let mut rpc = Rpc::spawn(
            script.command(),
            &[],
            &BTreeMap::new(),
            Path::new("."),
            root_guard(),
            Arc::new(Admission::new()),
        )
        .unwrap();
        rpc.ready().await.unwrap();
        assert_eq!(
            rpc.request("test", json!({}), IO_TIMEOUT).await.unwrap()["answer"],
            42
        );
        rpc.close().await.unwrap();
        rpc.close().await.unwrap();
        let diagnostic = rpc.stderr_diagnostic().unwrap();
        assert!(diagnostic.contains("[REDACTED:recognized-secret]"));
        assert!(diagnostic.contains("\\x1b"));
        assert!(diagnostic.contains("\\xff"));
        assert!(!diagnostic.contains("synthetic-secret"));
        assert!(diagnostic.contains("showing filtered tail"));
        script.assert_completed(1);
        let requests = script.conversations().remove(0);
        assert_eq!(requests[0]["method"], "test");
        assert_eq!(requests[1], json!({"jsonrpc":"2.0","id":900,"result":{}}));
        assert_eq!(requests[2]["id"], 900);
        assert_eq!(requests[2]["error"]["code"], -32601);
    }

    #[tokio::test]
    async fn idle_and_running_stdio_consume_notifications_without_a_backlog() {
        let sample = |token: usize, number: usize| {
            Step::Write(json!({
                "jsonrpc":"2.0", "method":"notifications/progress",
                "params":{"progressToken":token, "progress":number, "message":"PRIVATE_STATUS"}
            }))
        };
        let steps = [Step::Read]
            .into_iter()
            .chain(
                (0..=MAX_SIDE_MESSAGES)
                    .map(|_| Step::Write(json!({"method":"notifications/message"}))),
            )
            .chain([
                Step::Write(json!({"id":"ping","method":"ping"})),
                Step::Read,
                Step::Write(json!({"id":"unsafe","method":"sampling/createMessage"})),
                Step::Read,
                Step::Read,
            ])
            .chain((0..=MAX_SIDE_MESSAGES).map(|n| sample(1, n)))
            .chain([
                sample(1, 2),
                sample(1, MAX_SIDE_MESSAGES),
                sample(2, 9999),
                Step::Write(json!({"id":1,"result":{"content":[]}})),
                Step::Read,
                sample(1, 4000),
                Step::Write(json!({"id":2,"result":{"content":[]}})),
                Step::Eof,
            ]);
        let script = StdioFixture::new(steps);
        let mut rpc = Rpc::spawn(
            script.command(),
            &[],
            &BTreeMap::new(),
            Path::new("."),
            root_guard(),
            Arc::new(Admission::new()),
        )
        .unwrap();
        rpc.ready().await.unwrap();
        rpc.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
            .await
            .unwrap();
        // Both replies must arrive while no client call is pending.
        script.wait_for_requests(3).await;
        let preview = crate::ToolProgress::new();
        let next = crate::ToolProgress::new();
        for handle in [&preview, &next] {
            let request = Request::tool("inspect", json!({}), Some(handle));
            assert_eq!(
                rpc.request_held(request, IO_TIMEOUT, None).await.unwrap(),
                json!({"content":[]})
            );
        }
        rpc.close().await.unwrap();
        script.assert_completed(1);
        let requests = script.conversations().remove(0);
        assert_eq!(requests[1]["result"], json!({}));
        assert_eq!(requests[2]["error"]["code"], -32601);
        assert_eq!(requests[3]["params"]["_meta"]["progressToken"], 1);
        assert_eq!(requests[4]["params"]["_meta"]["progressToken"], 2);
        let last = preview.snapshot();
        assert_eq!(last.sequence, MAX_SIDE_MESSAGES as u64 + 1);
        assert_eq!(last.mcp.unwrap().progress, MAX_SIDE_MESSAGES as f64);
        assert!(next.snapshot().mcp.is_none());
    }

    #[tokio::test]
    async fn fragmented_frames_progress_and_idle_read_and_write_expire() {
        use tokio::{io::AsyncWriteExt, time::advance};
        tokio::time::pause();
        let idle = Duration::from_secs(4);
        let gap = Duration::from_secs(3);
        let (mut peer, stream) = tokio::io::duplex(32);
        let mut output = BufReader::new(stream);
        let mut pending = Vec::new();
        {
            // A dispatch can win the idle select after bytes were consumed.
            peer.write_all(b"{\"i").await.unwrap();
            let read = read_frame(&mut output, &mut pending, None);
            tokio::pin!(read);
            assert!(futures::poll!(&mut read).is_pending());
            advance(idle * 2).await;
            assert!(futures::poll!(&mut read).is_pending());
        }
        {
            let read = read_frame(&mut output, &mut pending, Some(idle));
            tokio::pin!(read);
            assert!(futures::poll!(&mut read).is_pending());
            advance(gap).await;
            peer.write_all(b"d\":").await.unwrap();
            assert!(futures::poll!(&mut read).is_pending());
            advance(gap).await;
            peer.write_all(b"1}\n2\n").await.unwrap();
            assert_eq!(read.await.unwrap()["id"], 1);
        }
        assert_eq!(
            read_frame(&mut output, &mut Vec::new(), Some(idle))
                .await
                .unwrap(),
            2
        );
        let error = read_frame(&mut output, &mut Vec::new(), Some(idle))
            .await
            .unwrap_err();
        assert!(error.is::<tokio::time::error::Elapsed>());

        let (mut peer, mut input) = tokio::io::duplex(1);
        {
            let write = write_frame(&mut input, b"123", idle);
            tokio::pin!(write);
            for byte in b"12" {
                assert!(futures::poll!(&mut write).is_pending());
                advance(gap).await;
                assert_eq!(peer.read_u8().await.unwrap(), *byte);
            }
            write.await.unwrap();
        }
        let error = write_frame(&mut input, b"4", idle).await.unwrap_err();
        assert!(error.is::<tokio::time::error::Elapsed>());
        assert_eq!(peer.read_u8().await.unwrap(), b'3');
    }

    #[tokio::test]
    async fn ping_and_notify_share_one_request_limit() {
        let steps = [
            Step::Read,
            Step::Write(json!({"id":1,"method":"ping"})),
            Step::Read,
        ]
        .into_iter()
        .chain((0..MAX_SIDE_MESSAGES).map(|_| Step::Write(json!({"method":"notice"}))))
        .chain([Step::Write(json!({"id":1,"result":true})), Step::Eof]);
        let script = StdioFixture::new(steps);
        let mut rpc = Rpc::spawn(
            script.command(),
            &[],
            &BTreeMap::new(),
            Path::new("."),
            root_guard(),
            Arc::new(Admission::new()),
        )
        .unwrap();
        rpc.ready().await.unwrap();
        let error = rpc
            .request("test", json!({}), IO_TIMEOUT)
            .await
            .unwrap_err();
        assert!(error.to_string().contains("protocol failure"), "{error}");
        rpc.close().await.unwrap();
        let requests = script.conversations().remove(0);
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[1], json!({"jsonrpc":"2.0","id":1,"result":{}}));
    }

    #[tokio::test]
    async fn rpc_bounds_protocol_failures_timeout_and_oversized_dispatch() {
        let cases = [
            (vec![Step::Read], IO_TIMEOUT, "protocol failure"),
            (
                vec![Step::Read, Step::Raw("not JSON")],
                IO_TIMEOUT,
                "protocol failure",
            ),
            (
                vec![Step::Read, Step::Repeat(MAX_BYTES + 1)],
                IO_TIMEOUT,
                "protocol failure",
            ),
            (
                vec![Step::Read, Step::Sleep(5_000)],
                Duration::from_millis(100),
                "timed out",
            ),
        ];
        for (steps, deadline, expected) in cases {
            let script = StdioFixture::new(steps);
            let mut rpc = Rpc::spawn(
                script.command(),
                &[],
                &BTreeMap::new(),
                Path::new("."),
                root_guard(),
                Arc::new(Admission::new()),
            )
            .unwrap();
            rpc.ready().await.unwrap();
            let error = rpc.request("test", json!({}), deadline).await.unwrap_err();
            assert!(error.to_string().contains(expected), "{error}");
            rpc.close().await.unwrap();
        }

        let ready = json!({"jsonrpc":"2.0","method":"fixture/ready","params":{}});
        let script = StdioFixture::new([Step::Write(ready.clone()), Step::Read]);
        let mut rpc = Rpc::spawn(
            script.command(),
            &[],
            &BTreeMap::new(),
            Path::new("."),
            root_guard(),
            Arc::new(Admission::new()),
        )
        .unwrap();
        rpc.ready().await.unwrap();
        assert_eq!(rpc.read().await.unwrap(), ready);
        let error = rpc.send(json!({"text":"x".repeat(MAX_BYTES)})).await;
        assert!(error.unwrap_err().to_string().contains("dispatch failed"));
        rpc.close().await.unwrap();
        assert_eq!(script.conversations(), vec![Vec::<Value>::new()]);
    }

    #[tokio::test]
    async fn worker_retains_cleanup_after_parent_runtime_loss() {
        struct Hold(Arc<AtomicBool>);
        impl Drop for Hold {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
            }
        }
        let released = Arc::new(AtomicBool::new(false));
        let hold: crate::InvocationHold = Arc::new(Hold(released.clone()));
        let script = StdioFixture::new([Step::Read, Step::HoldStderr(5_000), Step::Sleep(5_000)]);
        let command = script.command().to_owned();
        let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();
        let (stop_tx, stop_rx) = tokio::sync::oneshot::channel();
        let runtime = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async move {
                let mut session = Rpc::spawn(
                    &command,
                    &[],
                    &BTreeMap::new(),
                    Path::new("."),
                    root_guard(),
                    Arc::new(Admission::new()),
                )
                .unwrap();
                session.ready().await.unwrap();
                let rpc = Arc::new(tokio::sync::Mutex::new(session));
                let completion = rpc.lock().await.completion.clone();
                let call = rpc.clone();
                tokio::spawn(async move {
                    let _ = call
                        .lock()
                        .await
                        .request_held(Request::new("mutate", json!({})), IO_TIMEOUT, Some(hold))
                        .await;
                });
                assert!(ready_tx.send(completion).is_ok());
                let _ = stop_rx.await;
            });
        });
        let completion = ready_rx.await.unwrap();
        script.wait_for_requests(1).await;
        assert!(
            !released.load(Ordering::Acquire),
            "outstanding native call released its session barrier"
        );
        stop_tx.send(()).unwrap();
        runtime.join().unwrap();
        tokio::time::timeout(CLEANUP + Duration::from_secs(2), async {
            while !completion.finished.load(Ordering::Acquire) || !released.load(Ordering::Acquire)
            {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        assert!(completion.result().is_ok());
        assert_eq!(script.conversations()[0].len(), 1);
    }

    #[tokio::test]
    async fn worker_exit_releases_every_accepted_command() {
        // On startup failure the real worker drops its invocation hold before
        // replying. Delay that drop until both senders have queued one close.
        struct Gate {
            ready: StdMutex<std::sync::mpsc::Receiver<()>>,
            exiting: Arc<AtomicBool>,
        }
        impl Drop for Gate {
            fn drop(&mut self) {
                let ready = self.ready.get_mut().unwrap();
                for _ in 0..2 {
                    ready.recv_timeout(Duration::from_secs(10)).unwrap();
                }
                self.exiting.store(true, Ordering::Release);
            }
        }
        let root = tempfile::tempdir().unwrap();
        let guard = root_guard();
        for round in 0..100 {
            let (ready, waiting) = std::sync::mpsc::channel();
            let exiting = Arc::new(AtomicBool::new(false));
            let mut rpc = Rpc::spawn_held(
                "unreachable",
                &[],
                &BTreeMap::new(),
                &root.path().join("absent"),
                guard.clone(),
                Arc::new(Admission::new()),
                Some(Arc::new(Gate {
                    ready: StdMutex::new(waiting),
                    exiting: exiting.clone(),
                })),
            )
            .unwrap();
            let (held, mut released) = mpsc::unbounded_channel::<()>();
            let hold: crate::InvocationHold = Arc::new(held);
            std::thread::scope(|scope| {
                for _ in 0..2 {
                    let commands = rpc.commands.clone();
                    let ready = ready.clone();
                    let hold = hold.clone();
                    let exiting = &exiting;
                    scope.spawn(move || {
                        let close = || Command::Close(Some(hold.clone()), oneshot::channel().0);
                        assert!(commands.send(close()).is_ok());
                        ready.send(()).unwrap();
                        // Race the close itself. A large backlog beforehand
                        // would let the receiver drain long after both sends.
                        let start = std::time::Instant::now();
                        while !exiting.load(Ordering::Acquire) {
                            assert!(start.elapsed() < Duration::from_secs(10));
                            std::hint::spin_loop();
                        }
                        for _ in 0..4096 {
                            if commands.send(close()).is_err() {
                                break;
                            }
                        }
                    });
                }
            });
            drop(hold);
            // Keep the caller alive. Dropping it would release a stranded
            // command and conceal the race with the receiver's last poll.
            tokio::time::timeout(Duration::from_secs(10), async {
                assert!(rpc.ready().await.is_err());
                rpc.close().await.unwrap();
                assert!(released.recv().await.is_none());
            })
            .await
            .unwrap_or_else(|_| panic!("round {round}: the exit stranded an accepted command"));
        }
    }

    #[test]
    fn stderr_tail_is_bounded_and_terminal_safe() {
        let mut tail = StderrTail::default();
        tail.observe(9_000);
        for _ in 0..1_000 {
            tail.push(b"safe\x1b[31m\n");
        }
        let diagnostic = tail.diagnostic().unwrap();
        assert!(diagnostic.contains("9000 bytes observed"));
        assert!(diagnostic.contains("\\x1b"));
        assert!(!diagnostic.contains('\x1b'));
        assert!(tail.retained <= STDERR_LIMIT);
    }
}
