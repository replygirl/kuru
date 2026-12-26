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
    Approver, Body, ConnectionIssue as Issue, Decision, Incoming, MediaKind, SendOutcome, Telegram,
    TelegramInbox, TelegramPoll,
};
use kuru_runtime::control::channel::Reply;
use std::time::Duration;
use zeroize::Zeroizing;

pub(in crate::cli) async fn run(
    cli: Cli,
    root: Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
    user: User,
    pipe: Option<Platform>,
    mut interrupt: RunSignal,
) -> Result<()> {
    let channel = Channel::Telegram;
    ensure!(
        pipe.is_none_or(|p| p.channel() == channel),
        "only Telegram can run in this build"
    );
    let state = exclusion.clone();
    let receiver =
        tokio::task::spawn_blocking(move || Receiver::open(Store::open(&root, &state)?)).await??;
    let bytes = if pipe.is_some() {
        tokio::select! {
            signal = &mut interrupt => return signal,
            bytes = credentials::piped(channel) => bytes?,
        }
    } else {
        #[cfg(feature = "test-support")]
        ensure!(
            std::env::var_os("KURU_GATEWAY_FIXTURE").is_none(),
            "fixture requires synthetic input"
        );
        let (r, value) = tokio::task::spawn_blocking(move || {
            let result = credentials::installed(&receiver, channel);
            (receiver, result)
        })
        .await?;
        let value = value?;
        return serve(cli, user, exclusion, r, value, interrupt).await;
    };
    serve(cli, user, exclusion, receiver, bytes, interrupt).await
}

async fn serve(
    cli: Cli,
    user: User,
    exclusion: Arc<DirectoryExclusion>,
    receiver: Receiver,
    bytes: Zeroizing<Vec<u8>>,
    mut interrupt: RunSignal,
) -> Result<()> {
    let token = Zeroizing::new(std::str::from_utf8(&bytes)?.trim_end().to_owned());
    drop(bytes);
    #[cfg(feature = "test-support")]
    let fixture = std::env::var_os("KURU_GATEWAY_FIXTURE")
        .map(|raw| -> Result<_> {
            let address = raw
                .to_str()
                .context("invalid gateway fixture")?
                .parse::<std::net::SocketAddr>()?;
            ensure!(
                address.ip().is_loopback()
                    && address.port() > 0
                    && token.as_str() == "17:SYNTHETIC-gateway",
                "invalid gateway fixture"
            );
            Ok(address)
        })
        .transpose()?;
    let service = Service {
        cli,
        sources: Sources::new(user),
        exclusion,
        receiver: Arc::new(receiver),
        stop: CancellationToken::new(),
    };
    let task = async {
        let mut delay = Backoff::default();
        let bot = loop {
            service.receiver.access(|_| Ok(())).await?;
            let connect = async {
                #[cfg(feature = "test-support")]
                if let Some(address) = fixture {
                    return Telegram::fixture(token.clone(), address).await;
                }
                Telegram::connect(token.clone()).await
            };
            tokio::select! {
                biased;
                () = service.stop.cancelled() => return Ok(()),
                result = connect => match result {
                    Ok(bot) => break Arc::new(bot),
                    Err(issue) => service.recover(issue, &mut delay).await?,
                }
            }
        };
        drop(token);
        service.report(State::Connected).await?;
        let mut inbox = Inbox {
            source: TelegramInbox::new(bot.clone()),
            interrupted: None,
        };
        Runner {
            service: &service,
            bot: &bot,
        }
        .listen(&mut inbox)
        .await
    };
    tokio::pin!(task);
    tokio::select! {
        signal = &mut interrupt => {
            service.stop.cancel();
            let stopped = task.await;
            signal?;
            stopped
        }
        result = &mut task => result,
    }
}

#[derive(Default)]
struct Backoff(u64);
impl Backoff {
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
        tokio::task::spawn_blocking(move || receiver.report(state)).await?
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
            tokio::select! {
                () = self.stop.cancelled() => {},
                () = tokio::time::sleep(delay.wait(issue)) => {},
            }
        }
        Ok(())
    }
}

/// A failed review poll closes that question immediately. Leave reconnect and
/// any server-mandated delay to the owning loop after the turn winds down.
pub(super) struct Inbox {
    pub source: TelegramInbox,
    pub interrupted: Option<Issue>,
}

pub(super) struct Runner<'a> {
    pub service: &'a Service,
    pub bot: &'a Telegram,
}

#[derive(Clone, Copy)]
pub(super) enum Recipient<'a> {
    // Only a pairing code or a fixed notice uses this route.
    Public(&'a Address),
    Sender(&'a Target),
    Reviewer(&'a Target, &'a Approver),
}

impl Runner<'_> {
    async fn listen(&self, inbox: &mut Inbox) -> Result<()> {
        let mut delay = Backoff::default();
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
                    self.service.recover(issue, &mut delay).await?;
                    continue;
                }
            };
            if delay.0 != 0 {
                delay = Backoff::default();
                self.service.report(State::Connected).await?;
            }
            match progress {
                TelegramPoll::Idle => {
                    // Every earlier row has settled, so this was an empty
                    // page. The service already held it for the long poll.
                    self.service.receiver.access(|_| Ok(())).await?;
                }
                TelegramPoll::Blocked => {
                    bail!("gateway cannot advance while a delivery is unsettled")
                }
                TelegramPoll::Update(row) => {
                    match row.message {
                        Ok(Some(event)) => {
                            if Box::pin(self.handle(event, inbox)).await.is_err() {
                                self.service.report(State::Failed).await?;
                            }
                        }
                        Ok(None) => {}
                        Err(_) => self.service.report(State::Invalid).await?,
                    }
                    inbox.source.settle(row.next_offset)?;
                }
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

    pub(super) async fn route(
        &self,
        address: &Address,
        id: Uuid,
        sent: u64,
    ) -> Result<Option<(Target, bool)>> {
        let checked = address.clone();
        let decision = self
            .service
            .receiver
            .access(move |store| store.edit(|book| book.receive(&checked, true, id, sent, now()?)))
            .await?;
        let message = match decision {
            Decision::Ignore => return Ok(None),
            Decision::Invite(code) => format!("Pairing code: {code}"),
            Decision::Resend => {
                "Access changed. Please resend your message after this second.".into()
            }
            Decision::Inform(notice) => {
                if !self
                    .send(Recipient::Public(address), id, &address.notice())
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
        let Some((mut target, informed)) = self.route(&event.address, id, event.sent).await? else {
            return Ok(());
        };
        if self
            .command(&event.body, &target, informed, id, None)
            .await?
        {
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
        let result = match Box::pin(self.service.open(input, images)).await {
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
            Ok(Admission::Driver(ready)) => {
                Box::pin(self.dispatch(
                    ready,
                    &mut target,
                    dispatch::Work {
                        prompt,
                        delivery,
                        sent: event.sent,
                        fresh,
                    },
                    inbox,
                ))
                .await
            }
            Err(error) => Err(error),
        };
        if self.service.stop.is_cancelled() {
            return Ok(());
        }
        let (message, state) = match result {
            Ok(reply) => (public(reply), State::Connected),
            Err(_) => (
                "Kuru couldn't confirm this turn. Check the session, permissions and workspace on the local machine before resending.".into(),
                State::Failed,
            ),
        };
        if self.send(Recipient::Sender(&target), id, &message).await? {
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
                    return Err("Voice input is unavailable. Please send text.");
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
