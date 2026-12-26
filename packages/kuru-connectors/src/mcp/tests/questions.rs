use super::*;
use crate::questions::{Answer, Input};

fn form(id: usize) -> Value {
    json!({"jsonrpc":"2.0","method":"elicitation/create","id":id,"params":{
        "message":"Choose a label",
        "requestedSchema":{"type":"object","properties":{
            "label":{"type":"string","default":"NEVER_DEFAULT"}
        }, "required":["label"]}
    }})
}

fn link() -> Value {
    json!({"jsonrpc":"2.0","method":"elicitation/create","id":"link","params":{
        "message":"Visit this page","mode":"url","url":"https://example.invalid/private","elicitationId":"session"
    }})
}

#[tokio::test]
async fn stdio_and_http_questions_are_negotiated_bound_and_human_only() {
    for &version in SUPPORTED {
        let init = json!({"protocolVersion":version,"capabilities":{"tools":{}}});
        let listing = json!({"tools":[tool("choose")]});
        let answer = json!({"content":[{"type":"text","text":"ok"}]});
        let sampling = json!({"jsonrpc":"2.0","id":8,"method":"sampling/createMessage"});
        let stdio = StdioFixture::legacy_mcp([
            Step::Read,
            Step::Write(json!({"jsonrpc":"2.0","id":1,"result":init})),
            Step::Read,
            Step::Read,
            Step::Write(json!({"jsonrpc":"2.0","id":2,"result":listing})),
            Step::Read,
            Step::Write(form(3)),
            Step::Read,
            Step::Write(link()),
            Step::Read,
            Step::Write(sampling.clone()),
            Step::Read,
            Step::Write(json!({"jsonrpc":"2.0","id":3,"result":answer})),
            Step::Read,
            Step::Write(form(5)),
            Step::Read,
            Step::Write(json!({"jsonrpc":"2.0","id":4,"result":answer})),
            Step::Eof,
        ]);
        let mut first = Reply::sse(answer.clone());
        first.body = format!(
            "data: {}\n\ndata: {}\n\ndata: {sampling}\n\n{}",
            form(3),
            link(),
            first.body
        );
        let mut second = Reply::sse(answer.clone());
        second.body = format!("data: {}\n\n{}", form(5), second.body);
        let ack = || Reply::json(json!({}));
        let mut ready = Reply::rpc(init);
        ready.session = true;
        let http = HttpFixture::legacy_mcp(vec![
            ready,
            ack(),
            Reply::rpc(listing),
            first,
            ack(),
            ack(),
            ack(),
            second,
            ack(),
            ack(),
        ])
        .await;
        let mut config = http_config(&http.url);
        config.insert(
            "pipe".into(),
            McpConfig {
                command: Some(stdio.command().into()),
                ..Default::default()
            },
        );
        let hosts = McpHosts::new(Path::new("."), &config).unwrap();
        assert_eq!(hosts.specs().await.unwrap().len(), 2);
        let forms = matches!(version, "2025-06-18" | "2025-11-25");
        for alias in ["test", "pipe"] {
            let name = projected_name(alias, "choose");
            let (sender, mut receiver) = tokio::sync::mpsc::channel(1);
            let interaction = hosts.execute_held(&name, json!({}), None, None, None, Some(&sender));
            let respond = async {
                if forms {
                    let request = receiver.recv().await.unwrap();
                    assert_eq!(request.question.requester, format!("MCP · {alias}"));
                    // Let the real transport outlive one ordinary idle window.
                    crate::test_support::advance_gap(crate::IO_TIMEOUT + Duration::from_secs(1))
                        .await;
                    assert!(
                        matches!(&request.question.input,Input::Form(fields) if fields.len()==1 && fields[0].label=="label · text")
                    );
                    assert!(
                        request
                            .reply
                            .send(Answer::Accept(vec!["PRIVATE_RESPONSE".into()]))
                            .is_ok()
                    );
                }
                if version == "2025-11-25" {
                    let request = receiver.recv().await.unwrap();
                    assert!(
                        matches!(&request.question.input,Input::Link{host,..} if host=="example.invalid")
                    );
                    assert!(request.reply.send(Answer::Decline).is_ok());
                }
            };
            let (outcome, ()) = tokio::time::timeout(crate::IO_TIMEOUT * 2, async {
                tokio::join!(interaction, respond)
            })
            .await
            .expect("MCP did not settle human input");
            assert!(matches!(outcome.unwrap(),McpExecution::Success(value) if value==answer));
            assert!(receiver.try_recv().is_err());
            assert!(
                matches!(hosts.execute_held(&name,json!({}),None,None,None,None).await.unwrap(),McpExecution::Success(value) if value==answer)
            );
        }
        hosts.shutdown().await.unwrap();
        stdio.assert_completed(1);
        let pipe = stdio.conversations().remove(0);
        let wire = http.requests.lock().await;
        let http = wire.iter().map(|r| r.body.clone()).collect::<Vec<_>>();
        for sent in [pipe, http] {
            assert_eq!(sent[4]["id"], 3);
            if forms {
                assert_eq!(
                    sent[4]["result"],
                    json!({"action":"accept","content":{"label":"PRIVATE_RESPONSE"}})
                );
                assert_eq!(sent[8]["result"], json!({"action":"cancel"}));
                assert_eq!(
                    sent.iter()
                        .filter(|r| r.to_string().contains("PRIVATE_RESPONSE"))
                        .count(),
                    1
                );
            } else {
                assert_eq!(sent[4]["error"]["code"], -32601);
                assert_eq!(sent[8]["error"]["code"], -32601);
            }
            assert_eq!(sent[5]["id"], "link");
            if version == "2025-11-25" {
                assert_eq!(sent[5]["result"], json!({"action":"decline"}));
            } else {
                assert!(sent[5].get("error").is_some());
            }
            assert_eq!(sent[6]["error"]["code"], -32601);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn only_active_human_wait_is_exempt_from_stale_traffic_clock() {
    let (sender, mut inbox) = tokio::sync::mpsc::channel(1);
    let (_, mut notices) = Request::tool("choose", json!({}), None)
        .with_questions(elicitation::Support::Form.for_tool("desk", Some(&sender)))
        .frame(&json!(1));
    let ask = form(2);
    // Progress starts the clock. Only an old number can then run it out.
    let progress =
        json!({"method":"notifications/progress","params":{"progressToken":1,"progress":1}});
    assert!(notices.receive(&progress).unwrap());
    assert_eq!(
        notifications::client_reply(&ask, None).await.unwrap()["error"]["code"],
        -32601
    );
    assert!(!notices.receive(&ask).unwrap());
    let (reply, ()) = tokio::join!(
        notifications::client_reply(&ask, Some(&mut notices)),
        async {
            let request = inbox.recv().await.unwrap();
            tokio::time::advance(crate::IO_TIMEOUT * 3).await;
            drop(request);
        }
    );
    assert_eq!(reply.unwrap()["result"], json!({"action":"cancel"}));
    assert!(!notices.receive(&progress).unwrap());
    let repeat = notifications::client_reply(&ask, Some(&mut notices))
        .await
        .unwrap();
    assert_eq!(repeat["error"]["code"], -32602);
    assert!(inbox.try_recv().is_err());
    let pending = form(4);
    let pending = notifications::client_reply(&pending, Some(&mut notices));
    let mut pending = Box::pin(pending);
    let request = tokio::select! {req=inbox.recv()=>req.unwrap(), _=&mut pending=>panic!("question was auto-answered")};
    drop(pending);
    assert!(request.reply.is_closed());
    tokio::time::advance(crate::IO_TIMEOUT).await;
    assert!(!notices.receive(&ask).unwrap());
    assert!(notices.receive(&progress).is_err());
}

fn sign_in(step: &str) -> Value {
    json!({"mode":"url","elicitationId":step,"message":"Connect your account",
        "url":format!("https://example.invalid/{step}")})
}

#[tokio::test]
async fn a_call_refused_until_a_link_is_opened_offers_it_and_keeps_the_session() {
    let both = json!([sign_in("first"), sign_in("second")]);
    let form =
        json!({"mode":"form","message":"Name","requestedSchema":{"type":"object","properties":{}}});
    // Whether anyone can answer, each decision, and what the part is told.
    let cases: [(Value, bool, &[bool], &str); 6] = [
        (both.clone(), true, &[true, true], "has opened"),
        (both.clone(), true, &[false], "was not opened"),
        (both.clone(), false, &[], "was not opened"),
        (json!([sign_in("first"), form]), true, &[], "cannot show"),
        (json!([]), true, &[], "cannot show"),
        (Value::Null, true, &[], "cannot show"),
    ];
    let init = json!({"protocolVersion":VERSION,"capabilities":{"tools":{}}});
    let listing = json!({"tools":[tool("fetch")]});
    let answer = json!({"content":[]});
    let refusals = cases
        .iter()
        .map(|(links, ..)| links)
        // One more call is cancelled while its link is on screen.
        .chain([&both])
        .map(|links| {
            json!({"jsonrpc":"2.0","id":"$ID","error":{"code":-32042,
                "message":"PRIVATE","data":{"elicitations":links}}})
        })
        .collect::<Vec<_>>();

    let mut steps = vec![
        Step::Read,
        Step::Write(json!({"jsonrpc":"2.0","id":1,"result":init})),
        Step::Read,
        Step::Read,
        Step::Write(json!({"jsonrpc":"2.0","id":2,"result":listing})),
    ];
    for (index, refusal) in refusals.iter().enumerate() {
        let mut refusal = refusal.clone();
        refusal["id"] = json!(index + 3);
        steps.extend([Step::Read, Step::Write(refusal)]);
    }
    steps.extend([
        Step::Read,
        Step::Write(json!({"jsonrpc":"2.0","id":refusals.len() + 3,"result":answer})),
        Step::Eof,
    ]);
    let stdio = StdioFixture::legacy_mcp(steps);

    let mut ready = Reply::rpc(init);
    ready.session = true;
    let mut replies = vec![ready, Reply::json(json!({})), Reply::rpc(listing)];
    replies.extend(refusals.into_iter().enumerate().map(|(index, refusal)| {
        let mut reply = Reply::json(refusal);
        if index % 2 == 1 {
            reply.body = format!("data: {}\n\n", reply.body);
            reply.content_type = "text/event-stream";
        }
        reply
    }));
    replies.extend([Reply::rpc(answer), Reply::json(json!({}))]);
    let count = replies.len();
    let http = HttpFixture::legacy_mcp(replies).await;
    let mut config = http_config(&http.url);
    config.insert(
        "pipe".into(),
        McpConfig {
            command: Some(stdio.command().into()),
            ..Default::default()
        },
    );
    let hosts = McpHosts::new(Path::new("."), &config).unwrap();
    assert_eq!(hosts.specs().await.unwrap().len(), 2);
    for alias in ["test", "pipe"] {
        let name = projected_name(alias, "fetch");
        for (_, attended, decisions, expected) in &cases {
            let effect = AtomicBool::new(false);
            let (sender, mut inbox) = tokio::sync::mpsc::channel(1);
            let call = async {
                // Own the sender so a call that never asks ends the wait.
                let sender = sender;
                hosts
                    .execute_held(
                        &name,
                        json!({}),
                        None,
                        Some(&effect),
                        None,
                        attended.then_some(&sender),
                    )
                    .await
            };
            let person = async {
                for (open, step) in decisions.iter().zip(["first", "second"]) {
                    let request = inbox.recv().await.expect("the link never reached a person");
                    assert_eq!(request.question.requester, format!("MCP · {alias}"));
                    assert_eq!(request.question.message, "Connect your account");
                    assert!(matches!(&request.question.input, Input::Link { url, .. }
                            if url == &format!("https://example.invalid/{step}")));
                    // The server already refused, so nothing is in flight.
                    assert!(!effect.load(Ordering::Acquire));
                    let answer = if *open {
                        Answer::Accept(vec![])
                    } else {
                        Answer::Decline
                    };
                    assert!(request.reply.send(answer).is_ok());
                }
                assert!(inbox.recv().await.is_none(), "unexpected question");
            };
            let (outcome, ()) = tokio::join!(call, person);
            let failure = outcome.unwrap_err();
            assert_eq!(failure.kind, ToolFailureKind::McpCall);
            let text = failure.error.to_string();
            assert!(text.contains(expected), "{expected}: {text}");
            assert!(text.contains("did not run"), "{text}");
            assert!(!text.contains("PRIVATE") && !text.contains("example.invalid"));
            assert!(!effect.load(Ordering::Acquire));
        }
        let (sender, mut inbox) = tokio::sync::mpsc::channel(1);
        let pending = {
            let call = hosts.execute_held(&name, json!({}), None, None, None, Some(&sender));
            tokio::pin!(call);
            tokio::select! {
                request = inbox.recv() => request.unwrap(),
                _ = &mut call => panic!("a pending link was settled without its person"),
            }
        };
        assert!(pending.reply.is_closed());
        hosts.execute(&name, json!({})).await.unwrap();
    }
    hosts.shutdown().await.unwrap();
    stdio.assert_completed(1);
    let requests = http.requests.lock().await;
    assert_eq!(requests.len(), count);
    let last = &requests[count - 2];
    assert_eq!(last.body["method"], "tools/call");
    assert_eq!(last.headers["mcp-session-id"], "fixture-session-1");
}
