//! Independent JSON-RPC clients attached to the same real session.
use super::{Sandbox, rpc};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::time::{Duration, timeout};

#[path = "control/catalog.rs"]
mod catalog;
#[path = "control/review.rs"]
mod review;
#[cfg(unix)]
#[path = "control/terminal.rs"]
mod terminal;

struct Surface {
    worker: rpc::Worker,
    input: rpc::Input,
    output: BufReader<rpc::Output>,
    seq: i64,
    events: Vec<Value>,
}

impl Surface {
    async fn start(env: &Sandbox, args: &[&str]) -> Result<Self> {
        Self::start_with(env, "demo", args).await
    }
    async fn start_with(env: &Sandbox, provider: &str, args: &[&str]) -> Result<Self> {
        let (worker, input, output) = rpc::spawn(env, provider, args).await?;
        Ok(Self {
            worker,
            input,
            output: BufReader::new(output),
            seq: 0,
            events: Vec::new(),
        })
    }
    async fn read(&mut self) -> Result<Value> {
        let mut line = Vec::new();
        let count = (&mut self.output)
            .take(512 * 1024 + 1)
            .read_until(b'\n', &mut line)
            .await?;
        ensure!(
            count > 0 && count <= 512 * 1024,
            "missing or oversized reply after request {}",
            self.seq
        );
        let value: Value = serde_json::from_slice(&line)?;
        ensure!(value["jsonrpc"] == "2.0" && !value.to_string().contains("PRIVATE_FAKE_KEY"));
        Ok(value)
    }
    async fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.seq += 1;
        let mut bytes = serde_json::to_vec(
            &json!({"jsonrpc":"2.0","id":self.seq,"method":method,"params":params}),
        )?;
        bytes.push(b'\n');
        self.input.write_all(&bytes).await?;
        self.input.flush().await?;
        loop {
            let reply = self.read().await?;
            if reply["id"] == self.seq {
                return Ok(reply);
            }
            ensure!(
                reply.get("method").is_some(),
                "unexpected reply for {method}: {reply}"
            );
            self.events.push(reply);
        }
    }
    async fn hello(&mut self) -> Result<(Value, Value)> {
        self.hello_with(0).await
    }
    async fn hello_with(&mut self, bytes: usize) -> Result<(Value, Value)> {
        let reply = self
            .call(
                "control.hello",
                json!({"version":1,"human_present":true,"review_bytes":bytes}),
            )
            .await?;
        ensure!(reply["result"]["version"] == 1, "{reply}");
        let mut snapshot = self.read().await?;
        if snapshot["method"] == "control.gap" {
            self.events.push(snapshot);
            snapshot = self.read().await?;
        }
        ensure!(snapshot["method"] == "control.snapshot", "{snapshot}");
        Ok((reply["result"].clone(), snapshot["params"].clone()))
    }
    async fn settled(&mut self) -> Result<Vec<Value>> {
        while !self
            .events
            .iter()
            .any(|e| e["params"]["kind"] == "terminal")
        {
            let event = self.read().await?;
            ensure!(event["method"] == "control.event", "{event}");
            self.events.push(event);
        }
        Ok(std::mem::take(&mut self.events))
    }
    async fn detach(mut self) -> Result<rpc::Worker> {
        let reply = self.call("session.detach", json!({})).await?;
        ensure!(reply["result"]["detached"] == true, "{reply}");
        Ok(self.worker)
    }
}

#[tokio::test]
async fn control_host_and_relay_share_one_ordered_public_turn() -> Result<()> {
    let env = Sandbox::warmed().await;
    timeout(Duration::from_secs(150), async {
        let mut host = Surface::start(&env, &["control", "host"]).await?;
        let (first, snapshot) = host.hello().await?;
        let session = first["session"].as_str().context("selected session")?;
        ensure!(first["submit"] == true && snapshot["seq"] == 0);
        let attach = ["control", "attach", session];
        let mut wrong = Surface::start(&env, &attach).await?;
        let refusal = wrong.call("control.hello", json!({"version":1000})).await?;
        ensure!(refusal["error"]["code"] == -32001 && !refusal.to_string().contains(session));
        wrong.worker.finish(Ok(())).await?;
        let mut piped=Surface::start(&env,&attach).await?;
        piped.input.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"control.hello\",\"params\":{\"version\":1}}\n{\"jsonrpc\":\"2.0\",\"id\":\"second\",\"method\":\"session.snapshot\"}\n").await?;
        piped.input.flush().await?;
        drop(piped.input);
        let mut bytes=Vec::new();
        (&mut piped.output).take(1024*1024).read_to_end(&mut bytes).await?;
        let replies=serde_json::Deserializer::from_slice(&bytes).into_iter::<Value>().collect::<Result<Vec<_>,_>>()?;
        ensure!(replies.len()==3 && replies[0]["id"]==1 && replies[1]["method"]=="control.snapshot"
            && replies[2]["id"]=="second" && replies[2]["result"]==snapshot,"{replies:?}");
        piped.worker.finish(Ok(())).await?;

        let mut second = Surface::start(&env, &attach).await?;
        let (other, current) = second.hello().await?;
        ensure!(
            other["submit"] == false && first["client"] != other["client"] && current == snapshot
        );
        let refused = second
            .call("turn.submit", json!({"prompt":"unauthorized"}))
            .await?;
        ensure!(refused["error"]["code"] == -32003, "{refused}");
        let unknown=second.call("session.private",json!({})).await?;
        ensure!(unknown["error"]["code"]==-32601);
        let submitted = host
            .call("turn.submit", json!({"prompt":"attached client"}))
            .await?;
        let turn = &submitted["result"]["turn"];
        ensure!(turn.is_string(), "{submitted}");
        let (left, right) = tokio::try_join!(host.settled(), second.settled())?;
        ensure!(
            left == right && left.len() >= 2,
            "unequal observations {left:?} vs {right:?}"
        );
        for (index, event) in left.iter().enumerate() {
            ensure!(event["params"]["turn"] == *turn && event["params"]["seq"] == index + 1);
        }
        let detail = &left.last().unwrap()["params"]["detail"];
        ensure!(
            detail["status"] == "completed"
                && detail["answer"]["text"]
                    .as_str()
                    .is_some_and(|text| text.contains("[demo]")),
            "{detail}"
        );
        ensure!(detail["input_tokens"].is_number() && detail["output_tokens"].is_number());
        let driver = host.detach().await?;
        let result = second.call("session.snapshot", json!({})).await?;
        ensure!(result["result"]["answer"] == detail["answer"]);
        second.detach().await?.finish(Ok(())).await?;
        driver.finish(Ok(())).await?;
        let mut resumed = Surface::start(&env, &["--resume", session, "control", "host"]).await?;
        let (_, retained) = resumed.hello().await?;
        ensure!(
            retained["answer"] == detail["answer"],
            "restored {retained}"
        );
        resumed.detach().await?.finish(Ok(())).await?;
        ensure!(
            !env.run(&attach).status.success(),
            "a closed host is still discoverable"
        );
        Ok(())
    })
    .await
    .context("host and relay did not settle")?
}

async fn blocked(env: &Sandbox) -> Result<tokio::net::TcpListener> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let hook = super::mcp_serve::pending_hook(listener.local_addr()?.port())?;
    let config = env.project.join(".kuru");
    std::fs::create_dir_all(&config)?;
    std::fs::write(
        config.join("config.toml"),
        format!("[[hooks.pre_turn]]\n{}", toml::to_string(&hook)?),
    )?;
    env.success(&["trust", "approve", "--yes"]);
    Ok(listener)
}

async fn reached(listener: &tokio::net::TcpListener) -> Result<tokio::net::TcpStream> {
    let (mut stream, _) = listener.accept().await?;
    ensure!(stream.read_u8().await? == b'x', "no active hook");
    Ok(stream)
}

impl Surface {
    async fn expect(&mut self, method: &str, predicate: impl Fn(&Value) -> bool) -> Result<Value> {
        loop {
            if let Some(index) = self
                .events
                .iter()
                .position(|notice| notice["method"] == method && predicate(&notice["params"]))
            {
                return Ok(self.events.remove(index)["params"].clone());
            }
            let event = self.read().await?;
            ensure!(event.get("method").is_some(), "unexpected {event}");
            self.events.push(event);
        }
    }
    async fn terminal(&mut self, id: &Value) -> Result<Value> {
        Ok(self
            .expect("control.event", |p| {
                p["kind"] == "terminal" && p["turn"] == *id
            })
            .await?["detail"]
            .clone())
    }
    async fn receipt(&mut self, id: &Value, status: &str) -> Result<()> {
        let event = self
            .expect("control.disposition", |p| p["id"] == *id)
            .await?;
        ensure!(
            event == json!({"id":id,"status":status}),
            "incorrect private disposition {event}"
        );
        Ok(())
    }
    async fn submit(&mut self, text: &str, waiting: bool) -> Result<Value> {
        let reply = self.call("turn.submit", json!({"prompt":text})).await?;
        ensure!(
            reply["result"]["turn"].is_string() && reply["result"]["queued"] == waiting,
            "{reply}"
        );
        Ok(reply["result"]["turn"].clone())
    }
    async fn writer(&mut self, env: &Sandbox, session: &str) -> Result<(Surface, Value)> {
        let mut other = Self::start(env, &["control", "attach", session]).await?;
        let (access, _) = other.hello().await?;
        let client = access["client"].clone();
        let params = json!({"client":client,"enabled":true});
        ensure!(other.call("client.drive", params.clone()).await?["error"]["code"] == -32003);
        ensure!(other.call("client.list", json!({})).await?["error"]["code"] == -32003);
        let list = self.call("client.list", json!({})).await?;
        ensure!(
            list["result"]["clients"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry["client"] == client)
        );
        ensure!(self.call("client.drive", params).await?["result"]["submit"] == true);
        Ok((other, client))
    }
}

#[tokio::test]
async fn control_reconnect_and_last_disconnect_leave_admitted_work_owned() -> Result<()> {
    let env = Sandbox::warmed().await;
    let listener = blocked(&env).await?;
    timeout(Duration::from_secs(160), async {
        let mut host = Surface::start(&env, &["control", "host"]).await?;
        let (first, _) = host.hello().await?;
        let id = first["session"].as_str().context("session")?;
        let attach = ["control", "attach", id];
        let mut observer = Surface::start(&env, &attach).await?;
        observer.hello().await?;
        let request = host
            .call("turn.submit", json!({"prompt":"durable turn"}))
            .await?;
        let turn = &request["result"]["turn"];
        ensure!(turn.is_string(), "{request}");
        let (mut hook, _) = listener.accept().await?;
        ensure!(hook.read_u8().await? == b'x');
        observer.detach().await?.finish(Ok(())).await?;
        let mut reattached = Surface::start(&env, &attach).await?;
        let (_, snapshot) = reattached.hello().await?;
        ensure!(snapshot["turn"] == *turn && reattached.events[0]["method"] == "control.gap");
        let child = host.detach().await?;
        reattached.detach().await?.finish(Ok(())).await?;
        hook.write_all(b"continue\n").await?;
        child.finish(Ok(())).await?;
        let transcript = env.success(&["sessions", "export", id, "--format", "markdown"]);
        ensure!(transcript.matches("[demo]").count() == 1, "{transcript}");
        Ok(())
    })
    .await
    .context("detached work did not settle")?
}

#[tokio::test]
async fn control_return_and_cancel_are_bound_to_each_client_and_exact_turn() -> Result<()> {
    let env = Sandbox::warmed().await;
    let listener = blocked(&env).await?;
    timeout(Duration::from_secs(180),async {
        let mut owner=Surface::start(&env,&["control","host"]).await?;
        let (access,_)=owner.hello().await?;
        let session=access["session"].as_str().context("session")?;
        let (mut writer,client)=owner.writer(&env,session).await?;
        let held=owner.submit("wait",false).await?;
        let mut first=reached(&listener).await?;
        let a=owner.submit("LEFT_PRIVATE",true).await?;
        let b=writer.submit("RIGHT_PRIVATE",true).await?;
        let left=owner.call("session.snapshot",json!({})).await?;
        let right=writer.call("session.snapshot",json!({})).await?;
        ensure!(left["result"]==right["result"] && !left.to_string().contains("PRIVATE"),"{left}");
        ensure!(left["result"]["queue"]==json!([
            {"client":access["client"],"id":a,"input":false},
            {"client":client,"id":b,"input":false}]));
        let cancelled=writer.call("turn.cancel",json!({"turn":held})).await?;
        ensure!(cancelled["result"]["requested"]==true,"{cancelled}");
        let closed=first.read(&mut [0;1]).await;
        ensure!(matches!(closed,Ok(0)) || closed.as_ref().is_err_and(|e|matches!(e.kind(),std::io::ErrorKind::ConnectionReset|std::io::ErrorKind::ConnectionAborted)),"{closed:?}");
        let (left,right)=tokio::try_join!(owner.terminal(&held),writer.terminal(&held))?;
        ensure!(left==right && left["status"]=="cancelled","{left}");
        owner.receipt(&a,"returned").await?;
        writer.receipt(&b,"returned").await?;
        let next=writer.submit("successor",false).await?;
        let mut active=reached(&listener).await?;
        let old=owner.call("turn.cancel",json!({"turn":held})).await?;
        ensure!(old["result"]["requested"]==false,"{old}");
        let taken=writer.submit("DETACHED_DRAFT",true).await?;
        let detach=writer.call("session.detach",json!({})).await?;
        ensure!(detach["result"]["unsent"]==json!([taken]));
        writer.worker.finish(Ok(())).await?;
        ensure!(owner.call("client.drive",json!({"client":client,"enabled":true})).await?["error"]["code"]==-32003);
        active.write_all(b"ok\n").await?;
        ensure!(owner.terminal(&next).await?["status"]=="completed");
        ensure!(owner.events.iter().chain(writer.events.iter()).all(|e|e["method"]!="control.disposition" && !e.to_string().contains("PRIVATE")));
        owner.detach().await?.finish(Ok(())).await?;
        let export=env.success(&["sessions","export",session,"--format","markdown"]);
        ensure!(export.matches("Turn interrupted").count()==1 && export.matches("[demo]").count()==1 && !export.contains("PRIVATE") && !export.contains("DETACHED_DRAFT"),"{export}");
        Ok(())
    }).await.context("private queue cancellation did not settle")?
}

#[tokio::test]
async fn control_running_input_and_two_writers_share_one_admission_order() -> Result<()> {
    let env = Sandbox::warmed().await;
    let listener = blocked(&env).await?;
    timeout(Duration::from_secs(210), async {
        let mut owner = Surface::start(&env, &["control", "host"]).await?;
        let (access, _) = owner.hello().await?;
        let session = access["session"].as_str().context("session")?;
        let (mut writer, _) = owner.writer(&env, session).await?;
        let first = owner.submit("primary", false).await?;
        let mut gate = reached(&listener).await?;
        let next = writer.submit("writer next", true).await?;
        let last = owner.submit("original last", true).await?;
        let input = writer
            .call("turn.add", json!({"turn":first,"prompt":"correction"}))
            .await?;
        let ticket = &input["result"]["turn"];
        ensure!(
            ticket.is_string() && input["result"]["queued"] == true,
            "{input}"
        );
        let left = owner.call("session.snapshot", json!({})).await?;
        let right = writer.call("session.snapshot", json!({})).await?;
        let order = &left["result"]["queue"];
        ensure!(
            order == &right["result"]["queue"]
                && order[0]["input"] == true
                && order[0]["id"] == *ticket
                && order[1]["id"] == next
                && order[2]["id"] == last,
            "{order}"
        );
        gate.write_all(b"ok\n").await?;
        // The same configured pre-turn hook must see the correction.
        reached(&listener).await?.write_all(b"ok\n").await?;
        writer.receipt(ticket, "added").await?;
        let (left, right) = tokio::try_join!(owner.terminal(&first), writer.terminal(&first))?;
        ensure!(left == right && left["status"] == "completed", "{left}");
        writer.receipt(&next, "admitted").await?;
        let mut gate = reached(&listener).await?;
        let stale = owner
            .call("turn.add", json!({"turn":first,"prompt":"late"}))
            .await?;
        ensure!(stale["error"]["code"] == -32004, "{stale}");
        gate.write_all(b"ok\n").await?;
        let (left, right) = tokio::try_join!(owner.terminal(&next), writer.terminal(&next))?;
        ensure!(left == right && left["status"] == "completed", "{left}");
        owner.receipt(&last, "admitted").await?;
        reached(&listener).await?.write_all(b"ok\n").await?;
        let (left, right) = tokio::try_join!(owner.terminal(&last), writer.terminal(&last))?;
        ensure!(left == right && left["status"] == "completed", "{left}");
        writer.detach().await?.finish(Ok(())).await?;
        owner.detach().await?.finish(Ok(())).await?;
        let export = env.success(&["sessions", "export", session, "--format", "markdown"]);
        ensure!(
            export.matches("[demo]").count() == 3
                && export.contains("correction")
                && export.find("writer next").context("writer missing")?
                    < export.find("original last").context("owner missing")?,
            "{export}"
        );
        Ok(())
    })
    .await
    .context("input and waiting queue did not settle")?
}

/// The interrupted host has no client left to cancel the held turn. The hook
/// would hold it for 90 seconds, so a connection that closes well before then
/// proves that the turn did not run to its natural end.
#[cfg(unix)]
#[tokio::test]
async fn control_host_interruption_cancels_and_settles_the_active_turn() -> Result<()> {
    let env = Sandbox::warmed().await;
    let listener = blocked(&env).await?;
    timeout(Duration::from_secs(160), async {
        let mut owner = Surface::start(&env, &["control", "host"]).await?;
        let (access, _) = owner.hello().await?;
        let session = access["session"].as_str().context("session")?.to_owned();
        let (mut writer, _) = owner.writer(&env, &session).await?;
        owner.submit("held", false).await?;
        let mut hook = reached(&listener).await?;
        writer.submit("DROPPED_DRAFT", true).await?;
        owner.worker.interrupt()?;
        let closed = timeout(Duration::from_secs(45), hook.read(&mut [0; 1]))
            .await
            .context("the interrupted host left its turn running")?;
        ensure!(
            matches!(closed, Ok(0))
                || closed
                    .as_ref()
                    .is_err_and(|e| e.kind() == std::io::ErrorKind::ConnectionReset),
            "{closed:?}"
        );
        owner.worker.finish(Ok(())).await?;
        writer.worker.finish(Ok(())).await?;
        let export = env.success(&["sessions", "export", &session, "--format", "markdown"]);
        ensure!(
            export.matches("Turn interrupted").count() == 1
                && !export.contains("[demo]")
                && !export.contains("DROPPED_DRAFT"),
            "{export}"
        );
        Ok(())
    })
    .await
    .context("interrupted host did not settle")?
}
