//! Session control transport. Only the original checked driver executes work.
mod endpoint;
mod io;
pub(crate) mod pixels;
mod protocol;

use anyhow::{Context, Result};
pub(crate) use endpoint::channel;
use endpoint::{Endpoint, Route};
pub(crate) use io::{Input, Output};
use kuru_platform::fs::Directory;
use kuru_runtime::{
    Harness,
    control::{Client, Host, MAX_CLIENTS, catalog::Selection, review::ReviewAuthority},
};
use protocol::Access;
use std::sync::Arc;
use tokio::task::JoinSet;

pub(crate) async fn attach(data: std::path::PathBuf, scope: &str, session: &str) -> Result<()> {
    let (input, output) = endpoint::connect(data, scope, session).await?;
    protocol::relay(input, output).await
}

async fn accept(endpoint: &mut Endpoint, host: &Host, local: &Local) -> Result<()> {
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            Some(_)=connections.join_next()=>{},
            result=endpoint.accept(),if connections.len()<MAX_CLIENTS=>{
                let (socket,record)=result?;
                let host=host.clone();
                let local=local.clone();
                connections.spawn(async move {
                    let (mut input,mut output)=io::socket(socket);
                    match record.authenticate(&mut input,&mut output).await? {
                        Route::Control => protocol::serve(Access::Local(host),input,output).await,
                        Route::Channel => crate::cli::serve_delivery(local, host, input, output).await,
                    }
                });
            }
        }
    }
}

/// Retained startup authority is reused when the original client selects
/// another session. Neither an attachment nor its arguments choose a path.
#[derive(Clone)]
pub(crate) struct Local {
    pub(crate) data: Arc<Directory>,
    pub(crate) root: Arc<Directory>,
    pub(crate) snapshot: Arc<kuru_core::ConfigSnapshot>,
    pub(crate) config: Arc<kuru_core::Config>,
}

impl Local {
    async fn bind(&self, host: &Host) -> Result<Endpoint> {
        let session = host.session().to_owned();
        let (root, data) = (self.root.clone(), self.data.clone());
        tokio::task::spawn_blocking(move || {
            root.revalidate()?;
            Endpoint::bind(&data, &kuru_runtime::project_scope(root.path())?, &session)
        })
        .await
        .context("start local session endpoint")?
    }

    pub(crate) async fn listen(&self, host: Host) -> Result<Listener> {
        let mut endpoint = self.bind(&host).await?;
        let local = self.clone();
        let (stop, done) = tokio::sync::oneshot::channel();
        let task = tokio::spawn(async move {
            let result = tokio::select! {
                stopped=accept(&mut endpoint,&host,&local)=>stopped,
                _=done=>Ok(()),
            };
            let cleanup = tokio::task::spawn_blocking(move || endpoint.retire()).await?;
            result.and(cleanup)
        });
        Ok(Listener { stop, task })
    }
}

pub(crate) struct Listener {
    stop: tokio::sync::oneshot::Sender<()>,
    task: tokio::task::JoinHandle<Result<()>>,
}

impl Listener {
    pub(crate) async fn close(self) -> Result<()> {
        let _ = self.stop.send(());
        self.task.await.context("session listener")?
    }
}

pub(crate) async fn host(
    harness: &mut Harness,
    local: Local,
    authority: ReviewAuthority,
) -> Result<()> {
    let (mut host, client) = Host::new(harness).await?;
    let (input, output) = io::stdio()?;
    let mut initial = Box::pin(protocol::serve(
        Access::Initial(client, authority),
        input,
        output,
    ));
    let mut pending: Option<(Selection, Client)> = None;
    let mut outcome = None;
    loop {
        let mut endpoint = local.bind(&host).await?;
        if let Some((selection, client)) = pending.take() {
            selection.published(client);
        }
        // A switch finishes the old driver loop. The previous endpoint,
        // any unverified connections and the public view stay with it.
        let selected = {
            let mut drive = Box::pin(host.drive(harness));
            let poll = {
                let mut listener = Box::pin(accept(&mut endpoint, &host, &local));
                loop {
                    tokio::select! {
                        biased;
                        result=&mut initial, if outcome.is_none()=>outcome=Some(result),
                        result=&mut drive=>break Ok(result),
                        result=&mut listener=>break Err(result),
                        result=crate::cli::ctrl_c_cancellation()=>{
                            // No client outlives this loop to cancel the
                            // active turn, so the signal has to.
                            host.interrupt();
                            break Err(result);
                        },
                    }
                }
            };
            match poll {
                Ok(selection) => selection,
                Err(stop) => {
                    // Withdraw all client queues. Keep the driver and its
                    // lease until any already admitted operation settles.
                    drop(initial);
                    let settled = drive.await;
                    let cleanup = tokio::task::spawn_blocking(move || endpoint.retire()).await?;
                    return settled.and(stop).and(cleanup);
                }
            }
        };
        let cleanup = tokio::task::spawn_blocking(move || endpoint.retire()).await?;
        let Some(selection) = selected? else {
            return outcome.unwrap_or(Ok(())).and(cleanup);
        };
        cleanup?;
        let (next, client) = Host::new(harness).await?;
        pending = Some((selection, client));
        host = next;
    }
}
