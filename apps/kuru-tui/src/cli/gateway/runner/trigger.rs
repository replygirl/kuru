//! A single wake-up is a caller of the gateway. It never opens a second
//! inbox, carries a prompt, or keeps a process waiting for the clock.
use super::*;
use kuru_gateway::checkins::{Block, Outcome};

pub(super) async fn once(
    key: Uuid,
    cli: Cli,
    root: Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
    mut user: User,
    mut interrupt: RunSignal,
) -> Result<()> {
    let profile = user.name.clone();
    let state = exclusion.clone();
    let start = tokio::task::spawn_blocking(move || -> Result<_> {
        let store = Store::open(&root, &state)?;
        Receiver::idle(store, key, &profile)
    })
    .await??;
    let Some((receiver, due)) = start else {
        return Ok(());
    };
    let receiver = Arc::new(receiver);
    user.directory = due.job.config;
    #[cfg(feature = "test-support")]
    let accounts = if due.job.fixture {
        // A synthetic job cannot fall back to a native account.
        if std::env::var_os("KURU_GATEWAY_FIXTURE").is_some() {
            accounts(None)?
        } else {
            Vec::new()
        }
    } else {
        ensure!(
            std::env::var_os("KURU_GATEWAY_FIXTURE").is_none(),
            "unexpected gateway fixture"
        );
        accounts(None)?
    };
    #[cfg(not(feature = "test-support"))]
    let accounts = accounts(None)?;
    let stop = CancellationToken::new();
    let command = Arc::new(cli);
    let sources = Sources::new(user);
    let pass = async {
        for &channel in Gateway::ENABLED {
            let mut ids = due
                .plans
                .iter()
                .filter_map(|&(platform, id)| (channel == platform).then_some(id))
                .peekable();
            if ids.peek().is_none() {
                continue;
            }
            let service = Service {
                channel,
                cli: command.clone(),
                sources: sources.clone(),
                receiver: receiver.clone(),
                exclusion: exclusion.clone(),
                stop: stop.clone(),
            };
            let mut account = accounts.iter().find(|a| a.channel == channel);
            let mut bot = None;
            for id in ids {
                if stop.is_cancelled() {
                    return Ok::<(), anyhow::Error>(());
                }
                let Some(job) = receiver
                    .access(move |store| store.start_checkin(id))
                    .await?
                else {
                    continue;
                };
                // Suppressed attempts, other accounts and future plans
                // require neither credentials nor a platform request.
                if let Some(account) = account.take() {
                    bot = service.sender(account).await?;
                }
                if let Some(bot) = &bot {
                    Runner {
                        service: &service,
                        bot,
                    }
                    .run_checkin(job, None)
                    .await?;
                } else {
                    job.finish(&receiver, Outcome::Blocked(Block::Unavailable))
                        .await?;
                }
            }
        }
        receiver.access(Store::cleanup).await?.finish().await
    };
    tokio::pin!(pass);
    tokio::select! {
        signal = &mut interrupt => {
            stop.cancel();
            pass.await?;
            signal
        },
        result = &mut pass => result,
    }
}

impl Service {
    async fn sender(&self, account: &Account) -> Result<Option<Gateway>> {
        let Some(token) = self.token(account.pipe.clone()).await? else {
            return Ok(None);
        };
        self.receiver.access(|_| Ok(())).await?;
        let open = async {
            #[cfg(feature = "test-support")]
            if let Some(endpoint) = account.endpoint {
                return Gateway::fixture_sender(self.channel, token, endpoint).await;
            }
            Gateway::sender(self.channel, token).await
        };
        tokio::select! {
            biased;
            () = self.stop.cancelled() => Ok(None),
            result = open => Ok(result.ok())
        }
    }
}
