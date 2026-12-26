//! Session control JSON-RPC. Version negotiation is independent of memory,
//! MCP, A2A, and any model's declared capabilities.
use anyhow::{Result, ensure};
use kuru_memory::service::is_peer_closed;
use kuru_runtime::control::{
    Client, Host, Observation,
    catalog::Operation,
    review::{Decision, ReviewAuthority, ReviewEvent},
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::io::{Input, Output};

const VERSION: u32 = 1;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    jsonrpc: String,
    id: Value,
    method: String,
    #[serde(default = "empty")]
    params: Value,
}

fn empty() -> Value {
    json!({})
}

impl Request {
    fn parse(value: Value) -> Option<Self> {
        let r: Self = serde_json::from_value(value).ok()?;
        (r.jsonrpc == "2.0"
            && r.params.is_object()
            && (r.id.is_i64() || r.id.is_u64() || r.id.as_str().is_some_and(|id| id.len() <= 128)))
        .then_some(r)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Hello {
    version: u32,
    #[serde(default)]
    after: Option<u64>,
    #[serde(default)]
    generation: Option<uuid::Uuid>,
    #[serde(default, rename = "human_present")]
    _human_present: bool,
    #[serde(default)]
    review_bytes: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Delegate {
    request: uuid::Uuid,
    client: uuid::Uuid,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    request: uuid::Uuid,
    decision: Decision,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Submit {
    prompt: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Drive {
    client: uuid::Uuid,
    enabled: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Add {
    turn: uuid::Uuid,
    prompt: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    turn: uuid::Uuid,
}

fn success(id: &Value, result: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":result})
}
fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
fn notice(method: &str, params: &Value) -> Value {
    json!({"jsonrpc":"2.0","method":method,"params":params})
}

pub(super) enum Access {
    Initial(Client, ReviewAuthority),
    Local(Host),
}

async fn call(client: &mut Client, request: Request) -> (Value, bool) {
    let Request {
        method, id, params, ..
    } = request;
    let no_args = params.as_object().is_some_and(|obj| obj.is_empty());
    let result = match method.as_str() {
        "session.detach" if no_args => {
            let unsent = client.withdraw_waiting();
            return (success(&id, json!({"detached":true,"unsent":unsent})), true);
        }
        "session.snapshot" if no_args => success(&id, client.snapshot()),
        "session.close" if no_args => {
            if client.close().is_ok() {
                return (success(&id, json!({"closed":true})), true);
            }
            error(
                &id,
                -32003,
                "closing requires the original client alone and idle",
            )
        }
        "session.list" | "session.create" | "session.resume" | "session.rename"
        | "session.remove" | "session.restore" | "session.fork" => {
            if !client.original() {
                error(&id, -32003, "original surface required")
            } else {
                let key = method.trim_start_matches("session.");
                match serde_json::from_value::<Operation>(json!({(key):params})) {
                    Ok(operation) => match client.manage(operation).await {
                        Ok(result) => success(&id, result),
                        Err(_) => error(&id, -32004, "session operation unavailable"),
                    },
                    Err(_) => error(&id, -32602, "invalid session operation"),
                }
            }
        }
        "client.list" if no_args => match client.connections() {
            Ok(clients) => success(&id, json!({"clients":clients})),
            Err(_) => error(&id, -32003, "original surface required"),
        },
        "review.delegate" => match serde_json::from_value::<Delegate>(params) {
            Ok(r) if client.delegate_tool(r.request, r.client) => {
                success(&id, json!({"request":r.request}))
            }
            Ok(_) => error(&id, -32003, "delegation refused"),
            Err(_) => error(&id, -32602, "invalid delegation"),
        },
        "review.answer" => match serde_json::from_value::<Answer>(params) {
            Ok(r) if client.decide(r.request, r.decision) => {
                success(&id, json!({"request":r.request}))
            }
            Ok(_) => error(&id, -32003, "answer refused"),
            Err(_) => error(&id, -32602, "invalid review answer"),
        },
        "client.drive" => match serde_json::from_value::<Drive>(params) {
            Ok(grant) => match client.set_drive(grant.client, grant.enabled) {
                Ok(()) => success(&id, json!({"client":grant.client,"submit":grant.enabled})),
                Err(_) => error(&id, -32003, "drive grant refused"),
            },
            Err(_) => error(&id, -32602, "invalid drive grant"),
        },
        "turn.submit" | "turn.add" | "turn.cancel" if !client.can_submit() => {
            error(&id, -32003, "drive access required")
        }
        "turn.cancel" => match serde_json::from_value::<Target>(params) {
            Ok(target) => match client.cancel(target.turn) {
                Ok(requested) => success(&id, json!({"turn":target.turn,"requested":requested})),
                Err(_) => error(&id, -32003, "drive access required"),
            },
            Err(_) => error(&id, -32602, "invalid turn"),
        },
        "turn.submit" | "turn.add" => {
            let args = if method == "turn.add" {
                serde_json::from_value::<Add>(params).map(|p| (p.prompt, Some(p.turn)))
            } else {
                serde_json::from_value::<Submit>(params).map(|p| (p.prompt, None))
            };
            match args {
                Ok((prompt, during))
                    if !prompt.trim().is_empty()
                        && prompt.len() <= kuru_memory::MAX_COMPOSER_INPUT_BYTES =>
                {
                    match client.submit(prompt, during) {
                        Ok((turn, queued)) => success(&id, json!({"turn":turn,"queued":queued})),
                        Err(_) => error(&id, -32004, "submission unavailable"),
                    }
                }
                _ => error(&id, -32602, "invalid submission"),
            }
        }
        "session.snapshot" | "session.detach" | "session.close" | "client.list" => {
            error(&id, -32602, "invalid parameters")
        }
        _ => error(&id, -32601, "method not found"),
    };
    (result, false)
}

async fn recover(output: &mut Output, snapshot: &Value, gap: Option<Value>) -> Result<()> {
    if let Some(gap) = gap {
        output.send(&notice("control.gap", &gap)).await?;
    }
    output.send(&notice("control.snapshot", snapshot)).await
}

pub(super) async fn serve(access: Access, mut input: Input, mut output: Output) -> Result<()> {
    let Some(hello) = Request::parse(input.handshake().await?) else {
        return output
            .send(&error(&Value::Null, -32600, "invalid control handshake"))
            .await;
    };
    let Ok(params) = serde_json::from_value::<Hello>(hello.params) else {
        return output
            .send(&error(&hello.id, -32602, "invalid control handshake"))
            .await;
    };
    if hello.method != "control.hello" || params.version != VERSION {
        return output
            .send(&error(
                &hello.id,
                -32001,
                "control.hello with version 1 required",
            ))
            .await;
    }
    let (mut client, authority) = match access {
        Access::Initial(client, authority) => (client, authority),
        Access::Local(host) => match host.attach() {
            Ok(client) => (client, ReviewAuthority::default()),
            Err(_) => {
                return output
                    .send(&error(&hello.id, -32004, "session unavailable"))
                    .await;
            }
        },
    };
    // Keep room for the fixed notification envelope and terminating newline.
    let review_bytes = params.review_bytes.min(super::io::LIMIT - 128);
    client.configure_reviews(authority, review_bytes)?;
    let snapshot = client.snapshot();
    let seq = snapshot["seq"].as_u64().unwrap_or_default();
    let gap = params
        .after
        .map_or(seq > 0, |after| {
            after != seq
                || params.generation.is_none()
                || json!(params.generation) != snapshot["generation"]
        })
        .then(|| json!({"after":params.after,"through":seq}));
    output
        .send(&success(
            &hello.id,
            json!({"version":VERSION,"session":snapshot["session"],"client":client.id(),
        "submit":client.can_submit(),"review":authority,"review_bytes":review_bytes}),
        ))
        .await?;
    recover(&mut output, &snapshot, gap).await?;
    loop {
        tokio::select! {
            frame=input.read()=>{
                let Some(bytes)=frame? else { return Ok(()) };
                let (reply,close)=match serde_json::from_slice::<Value>(&bytes){
                    Err(_)=>(error(&Value::Null,-32700,"parse error"),false),
                    Ok(value)=>match Request::parse(value){
                        None=>(error(&Value::Null,-32600,"invalid request"),false),
                        Some(request)=>call(&mut client,request).await
                    }
                };
                output.send(&reply).await?;
                if close { return Ok(()); }
            },
            next=client.observe()=>match next{
                Some(Observation::Review(ReviewEvent::Open(question)))=>
                    output.send(&notice("control.review",&serde_json::to_value(question)?)).await?,
                Some(Observation::Review(ReviewEvent::Closed(request)))=>
                    output.send(&notice("control.review_closed",&json!({"request":request}))).await?,
                Some(Observation::Disposition(value))=>output.send(&notice("control.disposition",&value)).await?,
                Some(Observation::Event(event))=>output.send(&notice("control.event",&event)).await?,
                Some(Observation::Gap{missed,snapshot})=>recover(&mut output,&snapshot,Some(json!({"missed_at_least":missed,"through":snapshot["seq"]}))).await?,
                None=>return Ok(()),
            },
        }
    }
}

pub(super) async fn relay(local_in: Input, local_out: Output) -> Result<()> {
    forward(super::io::stdio()?, (local_in, local_out)).await
}

/// The host has gone. Only its answers show that it handled each request.
fn settled(owed: usize) -> Result<()> {
    ensure!(
        owed == 0,
        "session host left without answering {owed} request(s)"
    );
    Ok(())
}

async fn forward(
    (mut stdin, mut stdout): (Input, Output),
    (mut local_in, mut local_out): (Input, Output),
) -> Result<()> {
    // Named pipes have no portable write-half close. On stdin EOF, flush
    // earlier replies through a private detach request and hide its response.
    // The host may already have answered the client's own detach or close and
    // gone. The private request then fails to send, or resets the connection
    // because it was never read. Like EOF, both only end the replies. The host
    // answers each line once, so an owed answer is then lost.
    let mut sent = false;
    let mut owed = 0_usize;
    let mut closing = None;
    loop {
        tokio::select! {
            request=stdin.read(), if closing.is_none()=> {
                if let Some(bytes)=request? {
                    local_out.write(bytes).await?;
                    sent=true;
                    owed+=1;
                } else if sent {
                    let id = json!(uuid::Uuid::new_v4());
                    let detach = json!({"jsonrpc":"2.0","method":"session.detach","id":id});
                    match local_out.send(&detach).await {
                        Err(error) if !is_peer_closed(&error) => return Err(error),
                        _ => closing=Some(id),
                    }
                } else {
                    return Ok(());
                }
            }
            response=local_in.read()=> {
                let bytes = match response {
                    Ok(Some(bytes)) => bytes,
                    Ok(None) => return settled(owed),
                    Err(error) if closing.is_some() && is_peer_closed(&error) => return settled(owed),
                    Err(error) => return Err(error),
                };
                let value: Value=serde_json::from_slice(&bytes)
                    .map_err(|_| anyhow::anyhow!("invalid control frame"))?;
                if closing.as_ref().is_some_and(|id| value.get("id")==Some(id)) {
                    return settled(owed);
                }
                // Notices have a method and no ID. An answer to a line that
                // could not be read has a null ID.
                if value.get("id").is_some() {
                    owed=owed.saturating_sub(1);
                }
                stdout.write(bytes).await?;
                // The caller can close stdin as soon as the receipt lands.
                // Do not race that EOF against the host's final close.
                if value.get("id").is_some() && value["result"]["detached"] == true {
                    return settled(owed);
                }
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
        net::UnixStream,
        sync::mpsc,
    };

    type Typed = mpsc::Sender<std::io::Result<Vec<u8>>>;

    /// Relay one request. `host` has read it, and ends the client's input and
    /// its own connection in the order a case needs. Returns how the relay
    /// ended and what the client was shown.
    async fn relayed(
        host: impl AsyncFnOnce(Typed, UnixStream) -> Result<()>,
    ) -> Result<(Result<()>, Vec<Value>)> {
        let (local, remote) = UnixStream::pair()?;
        let (typed, stdin) = mpsc::channel(1);
        let (stdout, mut written) = mpsc::channel(1);
        typed.send(Ok(b"{\"id\":1}\n".to_vec())).await?;
        let relay = forward(
            (
                Input::Stdio(stdin, tokio::sync::watch::channel(0).1),
                Output::Stdio(stdout),
            ),
            super::super::io::socket(local),
        );
        let host = async {
            let mut remote = BufReader::new(remote);
            let mut request = String::new();
            remote.read_line(&mut request).await?;
            ensure!(request == "{\"id\":1}\n", "{request}");
            host(typed, remote.into_inner()).await
        };
        let client = async {
            let mut replies = Vec::new();
            while let Some((bytes, done, _)) = written.recv().await {
                let _: Result<_, _> = done.send(Ok(()));
                replies.push(serde_json::from_slice::<Value>(&bytes)?);
            }
            Ok::<_, anyhow::Error>(replies)
        };
        let (relayed, hosted, shown) = tokio::join!(relay, host, client);
        hosted?;
        Ok((relayed, shown?))
    }

    /// The host answers before `leave`. The answer must arrive and the relay
    /// must end without an error.
    async fn answered(leave: impl AsyncFnOnce(Typed, UnixStream) -> Result<()>) -> Result<()> {
        let (relayed, replies) = relayed(async |typed, mut remote| {
            remote.write_all(b"{\"id\":1,\"result\":{}}\n").await?;
            leave(typed, remote).await
        })
        .await?;
        relayed?;
        ensure!(replies == [json!({"id":1,"result":{}})], "{replies:?}");
        Ok(())
    }

    /// A notice is not an answer, and neither is part of one.
    #[tokio::test]
    async fn control_relay_reports_a_request_that_the_host_never_answered() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let notice = b"{\"method\":\"control.event\",\"params\":{}}\n";
            for input_ended in [false, true] {
                for last in [&b""[..], notice, b"{\"id\":1,\"res"] {
                    let (relayed, replies) = relayed(async |typed, mut remote| {
                        remote.write_all(last).await?;
                        if input_ended {
                            // Leave after the relay has asked to detach.
                            drop(typed);
                            remote.readable().await?;
                            drop(remote);
                        } else {
                            drop(remote);
                            typed.closed().await;
                        }
                        Ok(())
                    })
                    .await?;
                    ensure!(relayed.is_err(), "{input_ended} {last:?}");
                    ensure!(replies.len() == usize::from(last == notice), "{replies:?}");
                }
            }
            Ok(())
        })
        .await
    }

    /// Both ends are over before the relay runs again. It takes either first,
    /// so repeat until the private detach has met a closed connection.
    #[tokio::test]
    async fn control_relay_ends_cleanly_when_the_host_has_already_left() -> Result<()> {
        kuru_memory::test_support::closing(async {
            for _ in 0..32 {
                answered(async |typed, remote| {
                    drop((typed, remote));
                    Ok(())
                })
                .await?;
            }
            Ok(())
        })
        .await
    }

    /// Linux resets a connection whose last request was never read.
    #[tokio::test]
    async fn control_relay_ends_cleanly_when_its_private_detach_is_never_read() -> Result<()> {
        kuru_memory::test_support::closing(answered(async |typed, remote| {
            drop(typed);
            remote.readable().await?;
            drop(remote);
            Ok(())
        }))
        .await
    }
}

#[cfg(test)]
mod attachment_tests {
    use super::super::{endpoint, io};
    use super::*;
    use kuru_platform::fs::Directory;
    use kuru_runtime::{Harness, control::MAX_CLIENTS};
    use std::sync::Arc;

    #[tokio::test]
    async fn a_refused_attachment_answers_the_hello_before_it_disconnects() -> Result<()> {
        kuru_memory::test_support::closing(Box::pin(refused_attachment())).await
    }

    async fn refused_attachment() -> Result<()> {
        let root = tempfile::tempdir()?;
        let memory = {
            let _spawning = crate::spawn_gate::spawning().await;
            kuru_memory::MemoryStore::temporary().await?
        };
        let harness = Harness::new(
            kuru_core::Config {
                provider: "demo".into(),
                model: "demo".into(),
                dream_every: 0,
                ..Default::default()
            },
            root.path(),
            memory.clone(),
            Arc::new(kuru_connectors::DemoProvider),
            None,
        )
        .await?;
        let (host, original) = Host::new(&harness).await?;
        let mut others = Vec::new();
        while others.len() + 1 < MAX_CLIENTS {
            others.push(host.attach()?);
        }
        let data = Directory::ensure_private(&root.path().join("private"))?;
        let mut endpoint = endpoint::Endpoint::bind(&data, "scope", host.session())?;
        let serving = async {
            let (socket, record) = endpoint.accept().await?;
            let (mut input, mut output) = io::socket(socket);
            record.authenticate(&mut input, &mut output).await?;
            serve(Access::Local(host.clone()), input, output).await
        };
        let asking = async {
            let (mut input, mut output) =
                endpoint::connect(data.path().to_owned(), "scope", host.session()).await?;
            let hello = json!({"jsonrpc":"2.0","id":"late","method":"control.hello","params":{"version":VERSION}});
            output.send(&hello).await?;
            let reply = input.handshake().await?;
            Ok::<_, anyhow::Error>((reply, input.read().await?))
        };
        let (served, answered) = tokio::join!(serving, asking);
        served?;
        let (reply, after) = answered?;
        assert_eq!(reply, error(&json!("late"), -32004, "session unavailable"));
        assert!(after.is_none());
        endpoint.retire()?;
        drop((others, original));
        drop(harness);
        memory.close().await
    }
}

#[cfg(test)]
mod detach_tests {
    use super::*;
    use anyhow::{Context, ensure};
    use tokio::sync::mpsc;

    #[tokio::test]
    async fn acknowledged_detach_does_not_write_again_at_client_eof() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let (caller, stdin) = mpsc::channel(1);
            let (stdout, mut replies) = mpsc::channel(1);
            let (owner, upstream) = mpsc::channel(1);
            let (downstream, mut requests) = mpsc::channel(1);
            let forwarding = forward(
                (Input::Stdio(stdin, tokio::sync::watch::channel(0).1), Output::Stdio(stdout)),
                (Input::Stdio(upstream, tokio::sync::watch::channel(0).1), Output::Stdio(downstream)),
            );
            let exchange = async {
                let detach = b"{\"jsonrpc\":\"2.0\",\"method\":\"session.detach\",\"id\":3}\n";
                caller.send(Ok(detach.to_vec())).await?;
                let (forwarded, done, _) = requests.recv().await.context("missing detach")?;
                ensure!(forwarded == detach);
                done.send(Ok(())).unwrap();
                let receipt = b"{\"jsonrpc\":\"2.0\",\"result\":{\"detached\":true,\"unsent\":[]},\"id\":3}\n";
                owner.send(Ok(receipt.to_vec())).await?;
                let (reply, done, _) = replies.recv().await.context("missing receipt")?;
                ensure!(reply == receipt);
                done.send(Ok(())).unwrap();
                // Pin the race. The caller closes first, while the host's
                // final socket close has not yet reached this relay.
                drop(caller);
                ensure!(requests.recv().await.is_none(), "second detach after receipt");
                drop(owner);
                Ok::<_,anyhow::Error>(())
            };
            tokio::time::timeout(super::super::io::TIMEOUT,async{tokio::try_join!(forwarding,exchange)}).await??;
            Ok(())
        }).await
    }
}
