use super::*;

fn query(lookup: Lookup, text: &str) -> Query {
    Query {
        root: "file:///project/".into(),
        language: "rust".into(),
        uri: "file:///project/src.rs".into(),
        text: text.into(),
        lookup,
        position: Some(Position {
            line: 0,
            character: 2,
        }),
    }
}

async fn frames(values: impl IntoIterator<Item = Value>) -> Vec<u8> {
    let mut stream = Vec::new();
    for mut message in values {
        message["jsonrpc"] = json!("2.0");
        wire::send(&mut stream, message, crate::IO_TIMEOUT)
            .await
            .unwrap();
    }
    stream
}

async fn sent(mut bytes: &[u8]) -> Vec<Value> {
    let mut reader = wire::Reader::default();
    let mut messages = Vec::new();
    while !bytes.is_empty() {
        messages.push(reader.read(&mut bytes, None).await.unwrap());
    }
    messages
}

#[tokio::test]
async fn language_protocol_rejects_bad_headers_and_resumes_partial_reads() {
    use tokio::io::{AsyncWriteExt as _, BufReader};
    for header in [
        "Content-Length: 0",
        "Content-Length: 2097153",
        "Content-Length: +12",
        "Content-Length: 1\r\nCONTENT-LENGTH: 1",
        "Other: 125",
        "Missing colon",
        "Content-Type: application/json; charset=UTF-16\r\nContent-Length: 2",
        "💔",
        &"x".repeat(8193),
    ] {
        let bytes = format!("{header}\r\n\r\n{{}}");
        assert!(
            wire::Reader::default()
                .read(&mut bytes.as_bytes(), None)
                .await
                .is_err()
        );
    }
    let data = frames([json!({"id":1,"result":"🌱"})]).await;
    let (mut input, output) = tokio::io::duplex(256);
    let mut output = BufReader::with_capacity(1, output);
    let mut reader = wire::Reader::default();
    let mut cursor = 0;
    for split in [8, data.len() - 2] {
        input.write_all(&data[cursor..split]).await.unwrap();
        tokio::select! {
            biased;
            result=reader.read(&mut output,None)=>panic!("partial frame yielded {result:?}"),
            ()=tokio::task::yield_now()=>{}
        }
        cursor = split;
    }
    input.write_all(&data[cursor..]).await.unwrap();
    assert_eq!(
        reader
            .read(&mut output, Some(crate::IO_TIMEOUT))
            .await
            .unwrap()["result"],
        "🌱"
    );
}

#[tokio::test(start_paused = true)]
async fn language_protocol_refuses_side_effects_tracks_versions_and_uses_utf16_ranges() {
    use tokio::io::{AsyncWriteExt as _, BufReader};
    let uri = "file:///project/src.rs";
    let notice = |uri: &str, version: u32, msg: &str| {
        json!({"method":"textDocument/publishDiagnostics","params":{
            "uri":uri,"version":version,"diagnostics":[{"message":msg}]
        }})
    };
    let bytes = frames([
        json!({"id":1,"result":{"capabilities":{"textDocumentSync":{"change":2}}}}),
        json!({"id":1,"method":"workspace/configuration","params":{"items":[{},{}]}}),
        json!({"id":2,"method":"workspace/applyEdit","params":{"edit":{"changes":{uri:[]}}}}),
        json!({"id":3,"method":"workspace/executeCommand","params":{"command":"touch something"}}),
        notice("file:///other", 1, "secret"),
        notice(uri, 1, "before"),
        notice(uri, 1, "stale"),
        notice(uri, 2, "after"),
        json!({"id":2,"result":[]}),
    ])
    .await;
    let mut state = Connection::default();
    let mut input = Vec::new();
    let (mut server, output) = tokio::io::duplex(bytes.len());
    server.write_all(&bytes).await.unwrap();
    let mut output = BufReader::new(output);
    let mut peer = Peer {
        state: &mut state,
        input: &mut input,
        output: &mut output,
        idle: crate::IO_TIMEOUT,
    };
    for (text, expected) in [("one\r\na🌱", "before"), ("two", "after")] {
        let diagnostics = peer.query(query(Lookup::Diagnostics, text)).await.unwrap();
        assert_eq!(
            diagnostics.for_comparison().unwrap()[0]["message"],
            expected
        );
    }
    assert_eq!(
        peer.query(query(Lookup::References, "two"))
            .await
            .unwrap()
            .value,
        json!([])
    );
    // The peer listens for late progress after the first empty result.
    server
        .write_all(&frames([json!({"id":3,"result":null})]).await)
        .await
        .unwrap();
    peer.shutdown().await.unwrap();
    let messages = sent(&input).await;
    assert_eq!(messages[3]["result"], json!([null, null]));
    assert_eq!(messages[4]["result"]["applied"], false);
    assert_eq!(messages[5]["error"]["code"], -32601);
    assert_eq!(
        messages[6]["params"]["contentChanges"][0]["range"]["end"],
        json!({"line":1,"character":3})
    );
    assert_eq!(messages[7]["params"]["context"]["includeDeclaration"], true);
    assert_eq!(messages[8]["method"], "textDocument/didClose");
    assert_eq!(messages[9]["method"], "shutdown");
    assert_eq!(messages[10]["method"], "exit");
}

#[tokio::test]
async fn language_protocol_pulls_diagnostics_and_routes_navigation_on_current_document() {
    let mut values = vec![
        json!({"id":1,"result":{"capabilities":{"diagnosticProvider":{},"textDocumentSync":1}}}),
        json!({"id":2,"result":{"kind":"full","items":[{"message":"warning"}]}}),
    ];
    values.extend((3..=7).map(|id| json!({"id":id,"result":null})));
    let bytes = frames(values).await;
    let mut state = Connection::default();
    let mut input = Vec::new();
    let mut output = bytes.as_slice();
    let mut peer = Peer {
        state: &mut state,
        input: &mut input,
        output: &mut output,
        idle: crate::IO_TIMEOUT,
    };
    assert_eq!(
        peer.query(query(Lookup::Diagnostics, "first"))
            .await
            .unwrap()
            .for_comparison()
            .unwrap()[0]["message"],
        "warning"
    );
    for lookup in [
        Lookup::Definition,
        Lookup::Implementation,
        Lookup::TypeDefinition,
        Lookup::Hover,
        Lookup::Symbols,
    ] {
        let mut next = query(lookup, "second");
        next.uri = "file:///project/other.rs".into();
        assert!(peer.query(next).await.unwrap().value.is_null());
    }
    let messages = sent(&input).await;
    assert_eq!(messages[4]["method"], "textDocument/didClose");
    assert_eq!(messages[5]["method"], "textDocument/didOpen");
    assert_eq!(
        messages[6..]
            .iter()
            .map(|m| m["method"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "textDocument/definition",
            "textDocument/implementation",
            "textDocument/typeDefinition",
            "textDocument/hover",
            "textDocument/documentSymbol"
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn language_protocol_refuses_mismatched_exchanges_and_unrelated_noise() {
    for message in [
        json!({"id":1,"error":{"code":-123}}),
        json!({"id":2,"result":{"capabilities":{}}}),
        json!({"id":1,"result":{"capabilities":{"positionEncoding":"utf-8"}}}),
        json!({"id":1,"result":{}}),
        json!({"id":1,"method":"workspace/configuration","params":{"items":vec![1;129]}}),
    ] {
        let bytes = frames([message]).await;
        let mut state = Connection::default();
        let mut input = Vec::new();
        let mut output = bytes.as_slice();
        let mut peer = Peer {
            state: &mut state,
            input: &mut input,
            output: &mut output,
            idle: crate::IO_TIMEOUT,
        };
        assert!(peer.query(query(Lookup::Symbols, "no")).await.is_err());
    }
    let mut state = Connection::default();
    let mut input = Vec::new();
    let (_silent, output) = tokio::io::duplex(64);
    let mut output = tokio::io::BufReader::new(output);
    let mut peer = Peer {
        state: &mut state,
        input: &mut input,
        output: &mut output,
        idle: crate::IO_TIMEOUT,
    };
    let quiet = peer.pending_frame(crate::IO_TIMEOUT, 0).await.unwrap_err();
    assert!(quiet.is::<tokio::time::error::Elapsed>());
    peer.state.reader.received = 5 * crate::MAX_BYTES as u64;
    assert!(
        peer.pending_frame(crate::IO_TIMEOUT, 0)
            .await
            .unwrap_err()
            .to_string()
            .contains("traffic")
    );
}

/// Drive one peer by script. Each item is a pause and then a message.
async fn play(
    script: Vec<(Duration, Value)>,
    queries: Vec<Query>,
) -> (Vec<Result<Answer>>, Vec<Value>) {
    use tokio::io::{AsyncWriteExt as _, BufReader};
    let (mut writer, output) = tokio::io::duplex(1 << 20);
    let server = tokio::spawn(async move {
        for (pause, message) in script {
            tokio::time::sleep(pause).await;
            let bytes = frames([message]).await;
            writer.write_all(&bytes).await.unwrap();
        }
        writer
    });
    let mut output = BufReader::new(output);
    let mut state = Connection::default();
    let mut input = Vec::new();
    let mut answers = Vec::new();
    for query in queries {
        let mut peer = Peer {
            state: &mut state,
            input: &mut input,
            output: &mut output,
            idle: crate::IO_TIMEOUT,
        };
        answers.push(peer.query(query).await);
    }
    server.abort();
    (answers, sent(&input).await)
}

const SECOND: Duration = Duration::from_secs(1);

fn log(text: &str) -> Value {
    json!({"method":"window/logMessage","params":{"type":3,"message":text}})
}

fn published(version: u32, message: &str) -> Value {
    json!({"method":"textDocument/publishDiagnostics","params":{
        "uri":"file:///project/src.rs","version":version,"diagnostics":[{"message":message}]
    }})
}

#[tokio::test(start_paused = true)]
async fn a_slow_server_can_publish_after_any_amount_of_visible_work() {
    let mut script = vec![(
        Duration::ZERO,
        json!({"id":1,"result":{"capabilities":{"textDocumentSync":1}}}),
    )];
    script.extend((0..20).map(|step| (2 * SECOND, log(&format!("step {step}")))));
    script.push((2 * SECOND, published(1, "found late")));
    let (mut answers, _) = play(script, vec![query(Lookup::Diagnostics, "one")]).await;
    let answer = answers.remove(0).unwrap();
    assert_eq!(answer.evidence, Evidence::Current);
    assert_eq!(answer.value[0]["message"], "found late");
}

#[tokio::test(start_paused = true)]
async fn a_quiet_server_answers_that_it_published_nothing_and_stays_usable() {
    let hold = Duration::from_secs(3600);
    let script = vec![
        (
            Duration::ZERO,
            json!({"id":1,"result":{"capabilities":{"textDocumentSync":1}}}),
        ),
        // Nothing for the first text, then one publication for it.
        (5 * SECOND, published(1, "first text")),
        (hold, log("unused")),
    ];
    let diagnostics = |text| query(Lookup::Diagnostics, text);
    let (answers, messages) = play(
        script,
        vec![
            diagnostics("one"),
            diagnostics("one"),
            diagnostics("two"),
            diagnostics("three"),
        ],
    )
    .await;
    let seen: Vec<_> = answers
        .iter()
        .map(|answer| {
            let answer = answer.as_ref().unwrap();
            (answer.evidence, answer.value.as_array().unwrap().len())
        })
        .collect();
    assert_eq!(
        seen,
        [
            (Evidence::Absent, 0),
            (Evidence::Current, 1),
            (Evidence::Earlier, 1),
            (Evidence::Earlier, 1),
        ]
    );
    for answer in answers {
        let answer = answer.unwrap();
        let current = answer.evidence == Evidence::Current;
        assert_eq!(answer.evidence.warning().is_none(), current);
        assert_eq!(answer.for_comparison().is_ok(), current);
    }
    let changes = messages
        .iter()
        .filter(|m| m["method"] == "textDocument/didChange");
    assert_eq!(changes.count(), 2);
}

#[tokio::test]
async fn language_protocol_repeats_only_requests_that_the_server_cancelled() {
    let refuse = |id: u64, code: i64, again: bool| json!({"id":id,"error":{"code":code,"message":"private","data":{"retriggerRequest":again}}});
    for (reply, repeated) in [
        (refuse(2, -32801, false), true),
        (refuse(2, -32802, true), true),
        (refuse(2, -32802, false), false),
        (refuse(2, -32601, true), false),
    ] {
        let bytes = frames([
            json!({"id":1,"result":{"capabilities":{}}}),
            reply,
            json!({"id":3,"result":[{"name":"item"}]}),
        ])
        .await;
        let mut state = Connection::default();
        let mut input = Vec::new();
        let mut output = bytes.as_slice();
        let mut peer = Peer {
            state: &mut state,
            input: &mut input,
            output: &mut output,
            idle: crate::IO_TIMEOUT,
        };
        let answer = peer.query(query(Lookup::Symbols, "text")).await;
        assert_eq!(answer.is_ok(), repeated);
        if let Err(error) = answer {
            assert!(error.is::<Rejected>() && !error.to_string().contains("private"));
        }
    }
    let mut always = vec![json!({"id":1,"result":{"capabilities":{}}})];
    always.extend((2..=20).map(|id| refuse(id, -32801, false)));
    let bytes = frames(always).await;
    let mut state = Connection::default();
    let mut input = Vec::new();
    let mut output = bytes.as_slice();
    let mut peer = Peer {
        state: &mut state,
        input: &mut input,
        output: &mut output,
        idle: crate::IO_TIMEOUT,
    };
    let endless = peer.query(query(Lookup::Symbols, "text")).await;
    assert!(endless.err().unwrap().is::<Rejected>());
}

#[test]
fn a_publication_matches_its_file_however_the_uri_is_escaped() {
    let root = if cfg!(windows) {
        "file:///C:"
    } else {
        "file://"
    };
    let open = format!("{root}/app/[id]/(group)/@scope/page.tsx");
    let escaped = open
        .replace('[', "%5B")
        .replace(']', "%5D")
        .replace('(', "%28")
        .replace(')', "%29")
        .replace('@', "%40")
        .replace("file:///C:", "file:///c%3A");
    assert_ne!(open, escaped);
    for offered in [&open, &escaped] {
        assert!(same_file(&json!(offered), &open), "{offered}");
    }
    for other in [
        open.replace("[id]", "[other]"),
        open.replace("file://", "http://"),
        open.replace("file://", "file://host"),
        format!("{open}?query"),
        format!("{open}#part"),
        "not a uri".into(),
    ] {
        assert!(!same_file(&json!(other), &open), "{other}");
    }
    assert!(!same_file(&Value::Null, &open));
}

fn progress(token: &str, kind: &str) -> Value {
    json!({"method":"$/progress","params":{"token":token,"value":{"kind":kind}}})
}

fn started(capabilities: Value) -> (Duration, Value) {
    (
        Duration::ZERO,
        json!({"id":1,"result":{"capabilities":capabilities}}),
    )
}

/// rust-analyzer answers every request with an empty result until it has
/// loaded the workspace, and reports that loading as progress.
#[tokio::test(start_paused = true)]
async fn an_empty_answer_waits_until_the_server_has_loaded_the_project() {
    let empty = |id: u64| json!({"id":id,"result":{"kind":"full","items":[]}});
    let found = json!({"id":4,"result":{"kind":"full","items":[{"message":"real"}]}});
    let script = vec![
        started(json!({"diagnosticProvider":{}})),
        (Duration::ZERO, empty(2)),
        (
            SECOND,
            json!({"id":"p","method":"window/workDoneProgress/create","params":{"token":"load"}}),
        ),
        (Duration::ZERO, progress("load", "begin")),
        (50 * SECOND, progress("load", "report")),
        (50 * SECOND, progress("load", "end")),
        // A second phase begins only after the first one ended.
        (Duration::ZERO, empty(3)),
        (SECOND, progress("index", "begin")),
        (30 * SECOND, progress("index", "end")),
        (Duration::ZERO, found),
        // Later background work does not make a new answer incomplete.
        (Duration::ZERO, progress("check", "begin")),
        (Duration::ZERO, json!({"id":5,"result":[]})),
        (SECOND, log("unused")),
    ];
    let (answers, messages) = play(
        script,
        vec![
            query(Lookup::Diagnostics, "text"),
            query(Lookup::References, "text"),
        ],
    )
    .await;
    let seen: Vec<_> = answers.into_iter().map(Result::unwrap).collect();
    assert_eq!(seen[0].evidence, Evidence::Current);
    assert_eq!(seen[0].value[0]["message"], "real");
    assert_eq!(seen[1].evidence, Evidence::Current);
    assert_eq!(seen[1].value, json!([]));
    let window = &messages[0]["params"]["capabilities"]["window"];
    assert_eq!(window["workDoneProgress"], true);
    assert!(
        messages
            .iter()
            .any(|m| m["id"] == "p" && m["result"].is_null())
    );
}

#[tokio::test(start_paused = true)]
async fn a_server_that_goes_quiet_while_loading_never_claims_a_clean_file() {
    for capabilities in [json!({"diagnosticProvider":{}}), json!({})] {
        let pull = !capabilities["diagnosticProvider"].is_null();
        let mut script = vec![
            started(capabilities),
            (Duration::ZERO, progress("load", "begin")),
        ];
        if pull {
            script.push((
                Duration::ZERO,
                json!({"id":2,"result":{"kind":"full","items":[]}}),
            ));
        }
        script.push((Duration::from_secs(3600), log("unused")));
        let (mut answers, _) = play(script, vec![query(Lookup::Diagnostics, "text")]).await;
        let answer = answers.remove(0).unwrap();
        assert_eq!(answer.evidence, Evidence::Loading, "pull {pull}");
        assert!(answer.evidence.warning().unwrap().contains("still loading"));
        assert!(answer.for_comparison().is_err());
    }
}

/// Most servers report no progress. One quiet moment is enough for them.
#[tokio::test(start_paused = true)]
async fn an_empty_answer_without_loading_is_accepted_and_checked_only_once() {
    let script = vec![
        started(json!({})),
        (Duration::ZERO, json!({"id":2,"result":[]})),
        (10 * SECOND, json!({"id":3,"result":[]})),
        (Duration::from_secs(3600), log("unused")),
    ];
    let begun = tokio::time::Instant::now();
    let (answers, _) = play(
        script,
        vec![
            query(Lookup::References, "text"),
            query(Lookup::References, "text"),
        ],
    )
    .await;
    for answer in answers {
        let answer = answer.unwrap();
        assert_eq!(
            (answer.evidence, answer.value),
            (Evidence::Current, json!([]))
        );
    }
    assert_eq!(begun.elapsed().as_secs(), 10);
}
