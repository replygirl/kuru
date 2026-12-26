//! One explicitly started receiver. The cursor belongs to this connection
//! and is never used as proof of a completed Kuru turn.
use super::*;
use super::{launch::Admission, store::State};
use crate::cli::{
    profiles::User,
    session::{DeliveryInput, Sources},
};
use crate::headless::RunSignal;
use kuru_connectors::images::{Attachments, MAX_SOURCE_BYTES, PreparedImage};
use kuru_gateway::{
    Approver, Body, ConnectionIssue as Issue, Decision, Gateway, Incoming, MediaKind, Poll,
    SendOutcome,
};
use kuru_runtime::control::channel::Reply;
use std::time::Duration;
use zeroize::Zeroizing;

mod trigger;

pub(in crate::cli) async fn run(
    cli: Cli,
    root: Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
    user: User,
    pipe: Option<Platform>,
    mut interrupt: RunSignal,
) -> Result<()> {
    if let Some(crate::cli::Command::Gateway {
        command: GatewayCommand::Run {
            scheduled: Some(key),
            ..
        },
    }) = &cli.command
    {
        return Box::pin(trigger::once(*key, cli, root, exclusion, user, interrupt)).await;
    }
    let state = exclusion.clone();
    let receiver = Arc::new(
        tokio::task::spawn_blocking(move || Receiver::open(Store::open(&root, &state)?)).await??,
    );
    let piped = if let Some(platform) = pipe {
        let channel = platform.channel();
        tokio::select! {
            signal = &mut interrupt => return signal,
            bytes = credentials::piped(channel) => Some((channel, bytes?)),
        }
    } else {
        None
    };
    let accounts = accounts(piped)?;
    let stop = CancellationToken::new();
    let sources = Sources::new(user);
    let cli = Arc::new(cli);
    let mut tasks = Vec::new();
    for &channel in Gateway::ENABLED {
        if !accounts.iter().any(|a| a.channel == channel) {
            let r = receiver.clone();
            tokio::task::spawn_blocking(move || r.report(channel, State::Excluded)).await??;
        }
    }
    for account in accounts {
        let service = Service {
            channel: account.channel,
            cli: cli.clone(),
            sources: sources.clone(),
            exclusion: exclusion.clone(),
            receiver: receiver.clone(),
            stop: stop.clone(),
        };
        if tasks.is_empty()
            && let Some(mode) = service.voice()
        {
            eprintln!("{}", mode.notice());
        }
        tasks.push(async move {
            let result = service.serve(account).await;
            // A failure in the shared local lock or store must unwind all
            // active turns. Network and credential errors stay local.
            if result.is_err() {
                service.stop.cancel();
            }
            result
        });
    }
    let task = futures::future::join_all(tasks);
    tokio::pin!(task);
    let results = tokio::select! {
        signal = &mut interrupt => {
            stop.cancel();
            let stopped = task.await;
            signal?;
            stopped
        }
        result = &mut task => result,
    };
    let mut any = false;
    for result in results {
        any |= result?;
    }
    ensure!(
        any || stop.is_cancelled(),
        "no usable gateway credentials, check storage or use --token-stdin"
    );
    Ok(())
}

struct Account {
    channel: Channel,
    pipe: Option<Zeroizing<Vec<u8>>>,
    #[cfg(feature = "test-support")]
    endpoint: Option<std::net::SocketAddr>,
}

impl Account {
    fn new(channel: Channel, pipe: Option<Zeroizing<Vec<u8>>>) -> Self {
        Self {
            channel,
            pipe,
            #[cfg(feature = "test-support")]
            endpoint: None,
        }
    }
}

fn accounts(piped: Option<(Channel, Zeroizing<Vec<u8>>)>) -> Result<Vec<Account>> {
    #[cfg(feature = "test-support")]
    if let Some(value) = std::env::var_os("KURU_GATEWAY_FIXTURE") {
        return fixtures(value.to_str().context("invalid gateway fixture")?, piped);
    }
    Ok(match piped {
        Some((channel, bytes)) => vec![Account::new(channel, Some(bytes))],
        None => Gateway::ENABLED
            .iter()
            .map(|&channel| Account::new(channel, None))
            .collect(),
    })
}

// One explicit synthetic token on a pipe, or two synthetic installations.
// Never mix a fixture endpoint with credentials from native storage.
#[cfg(feature = "test-support")]
fn fixtures(value: &str, piped: Option<(Channel, Zeroizing<Vec<u8>>)>) -> Result<Vec<Account>> {
    const TELEGRAM: &str = "17:SYNTHETIC-gateway";
    const DISCORD: &str = "fixture.bot.secret";
    const SLACK: &str = "xoxb-synthetic\nxapp-synthetic";
    let account = |channel, token: &str, address: &str| -> Result<Account> {
        let address = address.parse::<std::net::SocketAddr>()?;
        ensure!(
            address.ip().is_loopback() && address.port() > 0,
            "invalid gateway fixture"
        );
        Ok(Account {
            channel,
            pipe: Some(Zeroizing::new(token.as_bytes().to_vec())),
            endpoint: Some(address),
        })
    };
    if let Some((channel, bytes)) = piped {
        let token = std::str::from_utf8(&bytes)?.trim_end();
        ensure!(
            matches!(
                (channel, token),
                (Channel::Telegram, TELEGRAM)
                    | (Channel::Discord, DISCORD)
                    | (Channel::Slack, SLACK)
            ),
            "invalid gateway fixture"
        );
        return Ok(vec![account(channel, token, value)?]);
    }
    let (telegram, discord) = value
        .split_once(',')
        .context("fixture requires synthetic input")?;
    Ok(vec![
        account(Channel::Telegram, TELEGRAM, telegram)?,
        account(Channel::Discord, DISCORD, discord)?,
    ])
}

impl Service {
    async fn token(&self, pipe: Option<Zeroizing<Vec<u8>>>) -> Result<Option<Zeroizing<String>>> {
        let bytes = if let Some(bytes) = pipe {
            bytes
        } else {
            let receiver = self.receiver.clone();
            let channel = self.channel;
            match tokio::task::spawn_blocking(move || credentials::installed(&receiver, channel))
                .await?
            {
                Ok(Some(bytes)) => bytes,
                missing => {
                    self.report(if missing.is_err() {
                        State::Unreadable
                    } else {
                        State::Missing
                    })
                    .await?;
                    return Ok(None);
                }
            }
        };
        let token = Zeroizing::new(std::str::from_utf8(&bytes)?.trim_end().to_owned());
        Ok(Some(token))
    }

    async fn serve(&self, account: Account) -> Result<bool> {
        let Some(token) = self.token(account.pipe).await? else {
            return Ok(false);
        };
        let mut delay = Backoff::default();
        while !self.stop.is_cancelled() {
            self.receiver.access(|_| Ok(())).await?;
            let connect = async {
                #[cfg(feature = "test-support")]
                if let Some(address) = account.endpoint {
                    return Gateway::fixture(self.channel, token.clone(), address).await;
                }
                Gateway::connect(self.channel, token.clone()).await
            };
            let (bot, source) = tokio::select! {
                biased;
                () = self.stop.cancelled() => break,
                result = connect => match result {
                    Ok(connection) => connection,
                    Err(issue) => {
                        self.recover(issue, &mut delay).await?;
                        continue;
                    }
                }
            };
            self.report(State::Connected).await?;
            let mut inbox = Inbox {
                source,
                interrupted: None,
            };
            let runner = Runner {
                service: self,
                bot: &bot,
            };
            // Telegram supplies a backlog on startup. Wait for its first
            // empty page so a held stop is handled before any due contact.
            let (ready, status) = tokio::sync::watch::channel(self.channel != Channel::Telegram);
            let (result, ()) = tokio::join!(
                async {
                    let result = runner.listen(&mut inbox, &mut delay, ready).await;
                    if result.is_err() {
                        // Let an active scheduled turn wind down before we
                        // propagate the receiver failure to the other tasks.
                        self.stop.cancel();
                    }
                    result
                },
                Box::pin(runner.periodic(status))
            );
            result?;
        }
        Ok(true)
    }
}

#[derive(Default)]
struct Backoff(u64);
impl Backoff {
    async fn pause(&mut self, issue: Issue, stop: &CancellationToken) {
        let Some(until) = tokio::time::Instant::now().checked_add(self.wait(issue)) else {
            // An unrepresentable reset time never permits an early reconnect.
            return stop.cancelled().await;
        };
        tokio::select! {
            () = stop.cancelled() => {},
            () = tokio::time::sleep_until(until) => {},
        }
    }

    fn wait(&mut self, issue: Issue) -> Duration {
        self.0 = (self.0 * 2).clamp(1, 30);
        if let Issue::RateLimited(Some(wait)) = issue {
            wait.max(Duration::from_secs(self.0))
        } else {
            Duration::from_secs(self.0)
        }
    }
}

impl Service {
    pub(super) async fn report(&self, state: State) -> Result<()> {
        let receiver = self.receiver.clone();
        let channel = self.channel;
        tokio::task::spawn_blocking(move || receiver.report(channel, state)).await?
    }

    pub(super) async fn check(&self, target: &Target) -> Result<()> {
        ensure!(!self.stop.is_cancelled(), "gateway stopped");
        let target = target.clone();
        self.receiver
            .access(move |store| {
                store.inspect(|book| {
                    ensure!(book.current(&target), "gateway destination changed");
                    Ok(())
                })
            })
            .await
    }

    async fn recover(&self, issue: Issue, delay: &mut Backoff) -> Result<()> {
        self.report(match issue {
            Issue::Credentials => State::Rejected,
            Issue::Conflict => State::Conflict,
            Issue::RateLimited(_) => State::Throttled,
            Issue::Unavailable => State::Offline,
            Issue::Expired => State::Expired,
            Issue::Invalid | Issue::TooLarge => State::Invalid,
        })
        .await?;
        if matches!(issue, Issue::Credentials) {
            self.stop.cancelled().await;
        } else {
            delay.pause(issue, &self.stop).await;
        }
        Ok(())
    }
}

/// A failed review poll closes that question immediately. Leave reconnect and
/// any server-mandated delay to the owning loop after the turn winds down.
pub(super) struct Inbox {
    pub source: kuru_gateway::Inbox,
    pub interrupted: Option<Issue>,
}

pub(super) struct Runner<'a> {
    pub service: &'a Service,
    pub bot: &'a Gateway,
}

#[derive(Clone, Copy)]
pub(super) enum Recipient<'a> {
    // Only a pairing code or a fixed notice uses this route.
    Public(&'a Address),
    Sender(&'a Target),
    Reviewer(&'a Target, &'a Approver),
}

impl Runner<'_> {
    async fn listen(
        &self,
        inbox: &mut Inbox,
        delay: &mut Backoff,
        ready: tokio::sync::watch::Sender<bool>,
    ) -> Result<()> {
        loop {
            let step = if let Some(issue) = inbox.interrupted.take() {
                Err(issue)
            } else {
                tokio::select! {
                    biased;
                    () = self.service.stop.cancelled() => return Ok(()),
                    poll = inbox.source.next() => poll
                }
            };
            let progress = match step {
                Ok(progress) => progress,
                Err(issue) => {
                    ready.send_replace(false);
                    self.service.recover(issue, delay).await?;
                    if inbox.source.disconnected() {
                        return Ok(());
                    }
                    continue;
                }
            };
            if delay.0 != 0 && !inbox.source.replaying() {
                *delay = Backoff::default();
                self.service.report(State::Connected).await?;
            }
            let caught_up = match progress {
                Poll::Idle => {
                    // Empty Telegram page or verified end of Discord replay.
                    self.service.receiver.access(|_| Ok(())).await?;
                    true
                }
                Poll::Blocked => {
                    bail!("gateway cannot advance while a delivery is unsettled")
                }
                Poll::Update(row) => {
                    let push = self.service.channel != Channel::Telegram;
                    if !push {
                        ready.send_replace(false);
                    }
                    match row.message {
                        Ok(Some(event)) => {
                            let off = super::review::off(&event.body).is_some();
                            if let Err(error) = Box::pin(self.handle(event, inbox)).await {
                                // Never confirm a held off request we could not apply.
                                if off {
                                    return Err(error);
                                }
                                self.service.report(State::Failed).await?;
                            }
                        }
                        Ok(None) => {}
                        Err(_) => self.service.report(State::Invalid).await?,
                    }
                    inbox.source.settle(row.receipt)?;
                    // A permission review may have consumed the recovery
                    // while handling this update. Settle the row first.
                    push && !inbox.source.replaying() && inbox.interrupted.is_none()
                }
            };
            if caught_up && !inbox.source.disconnected() {
                ready.send_if_modified(|state| !std::mem::replace(state, true));
            }
        }
    }

    pub(super) async fn send(
        &self,
        recipient: Recipient<'_>,
        id: Uuid,
        text: &str,
    ) -> Result<bool> {
        let address = match recipient {
            Recipient::Public(address) => address,
            Recipient::Sender(target) => &target.address,
            Recipient::Reviewer(_, reviewer) => &reviewer.address,
        };
        for part in self.bot.replies(address, id, text)? {
            let mut retried = false;
            loop {
                if self.service.stop.is_cancelled() {
                    return Ok(false);
                }
                match recipient {
                    Recipient::Public(_) => self.service.receiver.access(|_| Ok(())).await?,
                    Recipient::Sender(target) => self.service.check(target).await?,
                    Recipient::Reviewer(target, reviewer) => {
                        self.may_answer(target, reviewer, address).await?
                    }
                }
                let outcome = tokio::select! {
                    biased;
                    () = self.service.stop.cancelled() => return Ok(false),
                    outcome = part.send() => outcome,
                };
                let state = match outcome {
                    SendOutcome::Sent => break,
                    SendOutcome::RateLimited(Some(wait)) if !retried => {
                        retried = true;
                        self.service.report(State::Throttled).await?;
                        tokio::select! {
                            () = self.service.stop.cancelled() => return Ok(false),
                            () = tokio::time::sleep(wait) => continue,
                        }
                    }
                    SendOutcome::RateLimited(_) => State::Throttled,
                    SendOutcome::Uncertain => State::Uncertain,
                    SendOutcome::Rejected => State::Failed,
                };
                self.service.report(state).await?;
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) async fn route(&self, event: &Incoming, id: Uuid) -> Result<Option<(Target, bool)>> {
        let checked = event.address.clone();
        let sent = event.sent;
        let off = super::review::off(&event.body);
        let (decision, stopped) = self
            .service
            .receiver
            .access(move |store| {
                let decision = store.edit(|book| book.receive(&checked, true, id, sent, now()?))?;
                // A platform can reject the first notice. Save a valid stop
                // before any send, rechecking authority under the policy lock.
                let stopped = match (off, &decision) {
                    (Some(all), Decision::Inform(_)) => {
                        Some(store.pending_off(&checked, all, id, sent)?)
                    }
                    (Some(all), Decision::Ready(target)) if !all || target.own => {
                        Some(store.reply_off(target, all, sent)?)
                    }
                    _ => None,
                };
                Ok((decision, stopped))
            })
            .await?;
        let reply = if let Some(stopped) = stopped {
            Some(if stopped.count == 0 {
                "No check-ins matched that request. If you just enabled one, send off again."
            } else if stopped.finish().await.is_err() {
                "The off request was saved. Retry off locally to finish wake-up removal."
            } else if off == Some(true) {
                "The requested check-ins are off."
            } else {
                "Check-ins are off in this conversation."
            })
        } else {
            None
        };
        let routed = self.disclose(&event.address, id, decision).await?;
        if let (Some(all), Some((sender, _))) = (off, &routed) {
            let line = if all && !sender.own {
                "Only the paired owner can turn off every check-in."
            } else {
                reply.context("missing check-in decision")?
            };
            self.send(Recipient::Sender(sender), id, line).await?;
            return Ok(None);
        }
        Ok(routed)
    }

    async fn disclose(
        &self,
        address: &Address,
        id: Uuid,
        decision: Decision,
    ) -> Result<Option<(Target, bool)>> {
        let message = match decision {
            Decision::Ignore => return Ok(None),
            Decision::Invite(code) => format!("Pairing code: {code}"),
            Decision::Resend => {
                "Access changed. Please resend your message after this second.".into()
            }
            Decision::Inform(notice) => {
                if !self
                    .send(
                        Recipient::Public(address),
                        id,
                        &self.service.notice(address),
                    )
                    .await?
                {
                    return Ok(None);
                }
                let target = self
                    .service
                    .receiver
                    .access(move |store| store.edit(|book| book.acknowledge(&notice)))
                    .await?;
                return Ok(Some((target, true)));
            }
            Decision::Ready(target) => return Ok(Some((*target, false))),
        };
        self.send(Recipient::Public(address), id, &message).await?;
        Ok(None)
    }

    async fn handle(&self, event: Incoming, inbox: &mut Inbox) -> Result<()> {
        let delivery = delivery(&event.address, &event.id)?;
        let id = delivery.turn()?;
        let Some((mut target, informed)) = self.route(&event, id).await? else {
            return Ok(());
        };
        if self.command(&event, &target, informed, id, None).await? {
            return Ok(());
        }
        let snapshot = target.clone();
        let fresh = self
            .service
            .receiver
            .access(move |store| store.fresh(&snapshot, id, event.sent))
            .await?;
        self.service.check(&target).await?;
        let (prompt, images) = match self.prepare(event.body).await {
            Ok(input) => input,
            Err(message) => {
                self.send(Recipient::Sender(&target), id, message).await?;
                return Ok(());
            }
        };
        self.service.report(State::Working).await?;
        let input = DeliveryInput {
            delivery: &delivery,
            prompt: &prompt,
            target: &target,
            fresh,
        };
        let scaling = images.items().first().and_then(scaling_notice);
        let admission = Box::pin(self.service.open(input, images)).await;
        let work = dispatch::Work {
            prompt,
            delivery,
            sent: event.sent,
            fresh,
        };
        let result = match admission {
            Ok(Admission::Denied) => bail!("delivery refused by local settings"),
            Ok(Admission::UnsupportedImage) => {
                if self
                    .send(
                        Recipient::Sender(&target),
                        id,
                        "Image input is unavailable for this provider. Please send text.",
                    )
                    .await?
                {
                    self.service.report(State::Connected).await?;
                }
                return Ok(());
            }
            Ok(Admission::Hosted(input)) => {
                Box::pin(self.attached(&target, work, *input, Some(inbox))).await
            }
            Ok(Admission::Driver(ready)) => {
                Box::pin(self.dispatch(ready, &mut target, work, Some(inbox))).await
            }
            Err(error) => Err(error),
        };
        if self.service.stop.is_cancelled() {
            return Ok(());
        }
        let (message, reading, state) = match result {
            Ok(reply) => {
                let reading = self.service.voice().and_then(|mode| mode.reading(&reply));
                let new_answer = fresh && !reply.reused;
                let mut message = public(reply);
                if new_answer && let Some(notice) = scaling {
                    message.push_str(&notice);
                }
                (message, reading, State::Connected)
            }
            Err(_) => (
                "Kuru couldn't confirm this turn. Check the session, permissions and workspace on the local machine before resending.".into(),
                None,
                State::Failed,
            ),
        };
        if self.send(Recipient::Sender(&target), id, &message).await? {
            let state = match reading {
                Some(reading) => self.speak(&target, reading).await?,
                None => state,
            };
            self.service.report(state).await?;
        }
        Ok(())
    }

    async fn prepare(
        &self,
        body: Body,
    ) -> std::result::Result<(String, Attachments), &'static str> {
        let mut images = Attachments::default();
        let text = match body {
            Body::Text(value) => value,
            Body::Unsupported => {
                return Err("Unsupported message. Send text or one supported image.");
            }
            Body::Attachment { caption, file } => {
                if file.kind() == MediaKind::Voice {
                    return self.transcribe(file).await.map(|text| (text, images));
                }
                let failed =
                    "This image could not be prepared. Send a supported still image up to 20 MiB.";
                let mut bytes = tokio::select! {
                    () = self.service.stop.cancelled() => return Err("Gateway stopped."),
                    result = self.bot.fetch(&file, MAX_SOURCE_BYTES) => result.map_err(|_| failed)?,
                };
                let image = PreparedImage::from_bytes(std::mem::take(&mut bytes))
                    .await
                    .map_err(|_| failed)?;
                images.push(image).map_err(|_| failed)?;
                if caption.trim().is_empty() {
                    "Describe this image.".to_owned()
                } else {
                    caption
                }
            }
        };
        Ok((text, images))
    }
}

fn scaling_notice(image: &PreparedImage) -> Option<String> {
    let (w, h) = image.original_dimensions();
    let (width, height) = image.dimensions();
    ((w, h) != (width, height))
        .then(|| format!("\n[Image scaled from {w}×{h} to {width}×{height}.]"))
}

fn public(reply: Reply) -> String {
    let mut message = reply.text;
    if reply.truncated {
        message.push_str("\n[Reply shortened]")
    }
    if reply.permission_required {
        message.push_str("\n[Permission required. No tool approval was available.]")
    }
    if reply.denied {
        message.push_str("\n[Tool permission denied.]")
    }
    if reply.reused {
        message.push_str("\n[Recovered previous result.]")
    }
    if message.trim().is_empty() {
        "[No public response.]".into()
    } else {
        message
    }
}

#[cfg(test)]
mod image_tests {
    use super::*;
    use kuru_connectors::images::fixture_png;

    #[tokio::test]
    async fn scaling_notice_only_reports_a_reduction_in_the_original_orientation() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let small = PreparedImage::from_bytes(fixture_png(3, 2)).await?;
            assert!(scaling_notice(&small).is_none());
            let tall = PreparedImage::from_bytes(fixture_png(4, 4096)).await?;
            assert_eq!(
                scaling_notice(&tall).as_deref(),
                Some("\n[Image scaled from 4×4096 to 2×2048.]")
            );
            Ok(())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn receiver_honors_long_minima_and_stops_while_throttled() {
        kuru_memory::test_support::closing(async {
            use tokio::time::Instant;
            let mut delay = Backoff::default();
            let stop = CancellationToken::new();
            let before = Instant::now();
            let reset = Duration::from_secs(14_400);
            delay.pause(Issue::RateLimited(Some(reset)), &stop).await;
            assert_eq!(before.elapsed(), reset);
            assert_eq!(
                delay.wait(Issue::RateLimited(Some(Duration::from_secs(1)))),
                Duration::from_secs(2)
            );
            assert_eq!(delay.wait(Issue::Unavailable), Duration::from_secs(4));
            for wait in [reset, Duration::MAX] {
                let cancel = CancellationToken::new();
                let before = Instant::now();
                tokio::join!(
                    delay.pause(Issue::RateLimited(Some(wait)), &cancel),
                    async {
                        tokio::task::yield_now().await;
                        cancel.cancel();
                    }
                );
                assert!(before.elapsed().is_zero());
            }
        })
        .await
    }
}
