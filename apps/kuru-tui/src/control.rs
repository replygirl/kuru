//! Session control transport. Only the original checked driver executes work.
mod endpoint;
mod io;
mod protocol;

use anyhow::{Context, Result};
use endpoint::Endpoint;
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

async fn accept(endpoint: &mut Endpoint, host: &Host) -> Result<()> {
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            Some(_)=connections.join_next()=>{},
            result=endpoint.accept(),if connections.len()<MAX_CLIENTS=>{
                let (socket,record)=result?;
                let host=host.clone();
                connections.spawn(async move {
                    let (mut input,mut output)=io::socket(socket);
                    record.authenticate(&mut input,&mut output).await?;
                    protocol::serve(Access::Local(host),input,output).await
                });
            }
        }
    }
}

pub(crate) async fn host(
    harness: &mut Harness,
    data: Arc<Directory>,
    root: Arc<Directory>,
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
        let session = host.session().to_owned();
        let (root, data) = (root.clone(), data.clone());
        let mut endpoint = tokio::task::spawn_blocking(move || {
            root.revalidate()?;
            Endpoint::bind(&data, &kuru_runtime::project_scope(root.path())?, &session)
        })
        .await
        .context("start local session endpoint")??;
        if let Some((selection, client)) = pending.take() {
            selection.published(client);
        }
        // A switch finishes the old driver loop. The previous endpoint,
        // any unverified connections and the public view stay with it.
        let selected = {
            let mut drive = Box::pin(host.drive(harness));
            let poll = {
                let mut listener = Box::pin(accept(&mut endpoint, &host));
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
