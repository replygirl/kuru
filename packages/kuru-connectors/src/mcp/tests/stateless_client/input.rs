use super::*;
use crate::questions::{Answer, Input};
use tokio::{sync::mpsc, time::timeout};

const STATE: &str = "  {\"opaque\":\"世界\"}\t≤\n";
const CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";

fn form() -> Value {
    json!({"method":"elicitation/create","params":{
        "message":"Pick a count",
        "requestedSchema":{"type":"object","properties":{"count":{"type":"integer","default":3}},"required":["count"]}
    }})
}

fn ask() -> Value {
    json!({"resultType":"input_required","inputRequests":{"key":form()},"requestState":STATE})
}

#[tokio::test]
async fn fresh_ids_and_exact_state_on_each_transport_for_accepted_input_only() {
    let listing = json!({"tools":[{"name":"read","inputSchema":{"properties":{
        "a":{"type":"string","x-mcp-header":"Plan"}
    }}}]});
    let link = json!({"method":"elicitation/create","params":{
        "mode":"url","message":"Review","url":"https://example.invalid/view"
    }});
    let second = json!({"resultType":"input_required","inputRequests":{"key":link,"z":form()}});
    let script = StdioFixture::new([
        Step::Read,
        frame(0, discover()),
        Step::Read,
        frame(1, listing.clone()),
        Step::Read,
        frame(2, ask()),
        Step::Read,
        frame(3, second.clone()),
        Step::Read,
        frame(4, done()),
        Step::Eof,
    ]);
    let peer = HttpFixture::new(vec![
        Reply::rpc(discover()),
        Reply::rpc(listing),
        Reply::sse(ask()),
        Reply::rpc(second),
        Reply::sse(done()),
    ])
    .await;
    for hosts in [pipe(&script), endpoint(&peer)] {
        let route = hosts.specs().await.unwrap().remove(0).name;
        let (sender, mut receiver) = mpsc::channel(1);
        let pending = hosts.execute_held(
            &route,
            json!({"a":"basic"}),
            None,
            None,
            None,
            Some(&sender),
        );
        let human = async {
            for edits in [vec!["11".into()], vec![], vec!["13".into()]] {
                let request = receiver.recv().await.unwrap();
                assert!(request.question.requester.contains("test"));
                if edits.is_empty() {
                    assert!(
                        matches!(&request.question.input, Input::Link{host,..} if host=="example.invalid")
                    );
                } else {
                    assert!(matches!(&request.question.input, Input::Form(_)));
                }
                assert!(request.reply.send(Answer::Accept(edits)).is_ok());
            }
        };
        let (result, ()) = timeout(IO_TIMEOUT * 2, async { tokio::join!(pending, human) })
            .await
            .expect("input rounds did not complete");
        assert!(
            matches!(result.unwrap(),McpExecution::Success(value) if value==json!({"content":done()["content"]}))
        );
        hosts.shutdown().await.unwrap();
    }
    script.assert_completed(1);
    let frames = script.conversations().remove(0);
    let records = peer.requests.lock().await;
    assert_eq!(
        trace(&records),
        [
            "server/discover",
            "tools/list",
            "tools/call",
            "tools/call",
            "tools/call"
        ]
    );
    assert_eq!(frames.len(), records.len());
    for (id, (frame, http)) in frames.iter().zip(&*records).enumerate() {
        assert_eq!(frame, &http.body);
        assert_eq!(frame["id"], id);
        let params = &frame["params"];
        let meta = &params["_meta"];
        if id < 2 {
            assert_eq!(meta[CAPABILITIES], json!({}));
            continue;
        }
        assert_eq!(
            meta[CAPABILITIES],
            json!({"elicitation":{"form":{},"url":{}}})
        );
        assert_eq!(meta["progressToken"], id);
        assert_eq!(params["name"], "read");
        assert_eq!(params["arguments"], json!({"a":"basic"}));
        assert_eq!(http.headers["mcp-param-plan"], "basic");
        assert_eq!(http.headers["mcp-name"], "read");
        assert!(params.get("inputRequests").is_none());
        if id == 3 {
            assert_eq!(params["requestState"], STATE);
        } else {
            assert!(params.get("requestState").is_none());
        }
    }
    assert!(frames[2]["params"].get("inputResponses").is_none());
    assert_eq!(
        frames[3]["params"]["inputResponses"],
        json!({"key":{"action":"accept","content":{"count":11}}})
    );
    assert_eq!(
        frames[4]["params"]["inputResponses"],
        json!({"key":{"action":"accept"},"z":{"action":"accept","content":{"count":13}}})
    );
}

#[tokio::test]
async fn dismissed_inputs_and_lost_respondents_never_send_partial_answers() {
    for action in [
        Some(Answer::Cancel),
        Some(Answer::Decline),
        Some(Answer::Accept(vec!["not a number".into()])),
        None,
    ] {
        let mut two = ask();
        two["inputRequests"]["later"] = form();
        let peer = HttpFixture::new(vec![
            Reply::rpc(discover()),
            Reply::rpc(list()),
            Reply::rpc(two),
            Reply::rpc(done()),
        ])
        .await;
        let hosts = endpoint(&peer);
        let route = hosts.specs().await.unwrap().remove(0).name;
        let (sender, mut receiver) = mpsc::channel(1);
        let effect = AtomicBool::new(false);
        let pending =
            hosts.execute_held(&route, json!({}), None, Some(&effect), None, Some(&sender));
        let human = async {
            let first = receiver.recv().await.unwrap();
            assert!(first.reply.send(Answer::Accept(vec!["12".into()])).is_ok());
            let mut other = receiver.recv().await.unwrap();
            if let Some(answer) = action {
                assert!(other.reply.send(answer).is_ok());
            } else {
                receiver.close();
                // No reply is required to settle a lost terminal.
                other.reply.closed().await;
            }
        };
        let (result, ()) = timeout(IO_TIMEOUT * 2, async { tokio::join!(pending, human) })
            .await
            .expect("unavailable reviewer hung the call");
        let failure = format!("{:#}", result.unwrap_err().error);
        assert!(failure.contains("not confirmed") && !failure.contains("opaque"));
        assert_eq!(peer.requests.lock().await.len(), 3);
        // Nothing followed the server's question, so nothing is uncertain and
        // the same connection takes the next call.
        assert!(!effect.load(Ordering::Acquire));
        hosts.execute(&route, json!({})).await.unwrap();
        hosts.shutdown().await.unwrap();
        assert_eq!(
            trace(&peer.requests.lock().await),
            ["server/discover", "tools/list", "tools/call", "tools/call"]
        );
    }
}

#[tokio::test]
async fn no_stateless_answers_for_headless_or_unsupported_sets() {
    let mut mixed = ask();
    mixed["inputRequests"]["z"] = json!({"method":"sampling/createMessage"});
    let mut bad = ask();
    bad["requestState"] = json!(1);
    let mut unsafe_link = ask();
    unsafe_link["inputRequests"]["key"]["params"] =
        json!({"mode":"url","message":"Open","url":"http://example.invalid"});
    let mut excessive = ask();
    for id in 0..elicitation::MAX_QUESTIONS {
        excessive["inputRequests"][id.to_string()] = form();
    }
    let state_only = json!({"resultType":"input_required","requestState":STATE});
    for (interactive, result) in [
        (false, ask()),
        (true, mixed),
        (true, bad),
        (true, unsafe_link),
        (true, excessive),
        (true, state_only),
    ] {
        let peer = HttpFixture::new(vec![
            Reply::rpc(discover()),
            Reply::rpc(list()),
            Reply::rpc(result),
        ])
        .await;
        let hosts = endpoint(&peer);
        let route = hosts.specs().await.unwrap().remove(0).name;
        let (sender, mut receiver) = mpsc::channel(1);
        let call = hosts.execute_held(
            &route,
            json!({}),
            None,
            None,
            None,
            interactive.then_some(&sender),
        );
        tokio::select! {
            failure = call => assert!(failure.is_err()),
            _ = receiver.recv() => panic!("invalid set reached a person"),
            () = tokio::time::sleep(IO_TIMEOUT*2) => panic!("unsupported challenge hung the call"),
        }
        hosts.shutdown().await.unwrap();
        let log = peer.requests.lock().await;
        assert_eq!(log.len(), 3);
        assert_eq!(
            log[2].body["params"]["_meta"][CAPABILITIES]
                .get("elicitation")
                .is_some(),
            interactive
        );
    }
}

#[tokio::test]
async fn actor_resource_rounds_share_one_budget_and_only_the_result_reaches_the_actor() {
    use crate::{ToolHost, ToolInvocationContext, ToolReviews};
    let mut script = vec![
        Reply::rpc(
            json!({"supportedVersions":[stateless::VERSION],"capabilities":{"resources":{}}}),
        ),
        Reply::rpc(json!({"resources":[{"uri":"docs:one","name":"Manual"}]})),
        Reply::rpc(ask()),
        Reply::rpc(json!({"contents":[{"uri":"docs:one","text":"approved resource"}]})),
    ];
    script.extend((0..=elicitation::MAX_QUESTIONS).map(|_| Reply::rpc(ask())));
    let peer = HttpFixture::new(script).await;
    let host = ToolHost::new(
        Path::new("."),
        &kuru_core::Config {
            mcp: http_config(&peer.url),
            ..Default::default()
        },
    )
    .unwrap();
    host.specs().await.unwrap();
    let context = ToolInvocationContext {
        session_id: "session".into(),
        turn_id: "turn".into(),
        actor_id: "actor".into(),
        invocation_id: "invocation".into(),
        call_id: "first".into(),
    };
    for n in [1, elicitation::MAX_QUESTIONS] {
        let (sender, mut receiver) = mpsc::channel(1);
        let mut call = context.clone();
        call.call_id = format!("resource-{n}");
        let pending = host.execute_for_actor_observed(
            "resource_read",
            json!({"alias":"test","uri":"docs:one"}),
            ToolReviews {
                questions: Some(&sender),
                ..Default::default()
            },
            &call,
            None,
            None,
            None,
            None,
        );
        let human = async {
            for _ in 0..n {
                let request = receiver.recv().await.unwrap();
                assert!(
                    request
                        .reply
                        .send(Answer::Accept(vec!["7351".into()]))
                        .is_ok()
                );
            }
        };
        let (result, ()) = timeout(IO_TIMEOUT * 2, async { tokio::join!(pending, human) })
            .await
            .expect("excessive rounds hung the call");
        assert!(receiver.try_recv().is_err());
        if n == 1 {
            let text = result.result.unwrap();
            assert!(text.contains("approved resource"));
            assert!(!text.contains("opaque") && !text.contains("7351"));
        } else {
            assert!(result.result.is_err());
        }
    }
    host.shutdown().await.unwrap();
    let log = peer.requests.lock().await;
    assert_eq!(log.len(), 5 + elicitation::MAX_QUESTIONS);
    assert!(
        log[2..]
            .iter()
            .all(|r| r.body["method"] == "resources/read" && r.headers["mcp-name"] == "docs:one")
    );
    assert!(log[4].body["params"].get("inputResponses").is_none());
}

#[tokio::test]
async fn a_lost_continuation_is_never_resubmitted() {
    let mut lost = Reply::sse(done());
    lost.body="id: no-replay\ndata: {\"method\":\"notifications/progress\",\"params\":{\"progressToken\":3,\"progress\":1}}\n\n".into();
    let peer = HttpFixture::new(vec![
        Reply::rpc(discover()),
        Reply::rpc(list()),
        Reply::rpc(ask()),
        lost,
    ])
    .await;
    let hosts = endpoint(&peer);
    let route = hosts.specs().await.unwrap().remove(0).name;
    let effect = AtomicBool::new(false);
    let (sender, mut receiver) = mpsc::channel(1);
    let pending = hosts.execute_held(&route, json!({}), None, Some(&effect), None, Some(&sender));
    let human = async {
        let question = receiver.recv().await.unwrap();
        assert!(
            question
                .reply
                .send(Answer::Accept(vec!["13".into()]))
                .is_ok()
        );
    };
    let (result, ()) = timeout(IO_TIMEOUT * 2, async { tokio::join!(pending, human) })
        .await
        .expect("lost response hung the call");
    let error = result.unwrap_err().error.to_string();
    assert!(error.contains("outcome unknown") && !error.contains("opaque"));
    assert!(effect.load(Ordering::Acquire));
    hosts.shutdown().await.unwrap();
    let log = peer.requests.lock().await;
    assert_eq!(
        trace(&log),
        ["server/discover", "tools/list", "tools/call", "tools/call"]
    );
    assert_eq!(log[3].body["params"]["requestState"], STATE);
}
