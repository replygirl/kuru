use super::*;

#[derive(Default)]
struct Repair(AtomicUsize);

#[async_trait]
impl Provider for Repair {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }
    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        ensure!(request.model == trial::MODEL && request.effort.as_deref() == Some(trial::EFFORT));
        let speaking = request.instructions.contains("Phase: speak and act");
        let calls = if speaking {
            match self.0.fetch_add(1, Ordering::Relaxed) {
                0 => vec![
                    call("contract", "file_read", json!({"path":"./CONTRACT.md"})),
                    call("code", "file_read", json!({"path":"./interval.rs"})),
                ],
                1 => {
                    for (id, fact) in [("contract", "strictly before"), ("code", "slot > start")] {
                        let read = receipt(&request, id, false)?;
                        ensure!(read["output"].as_str().is_some_and(|v| v.contains(fact)));
                    }
                    let edit = request
                        .tools
                        .iter()
                        .find(|tool| tool.name == "file_edit")
                        .context("missing editor")?;
                    ensure!(edit.description.contains("before + old + after"));
                    // Both matches are unique, but their contexts share bytes.
                    vec![call(
                        "overlap",
                        "file_edit",
                        json!({"path":"interval.rs","hunks":[
                            {"before":"slot ","old":">","after":" start && slot ","replacement":">="},
                            {"before":" && slot ","old":"<=","after":" end","replacement":"<"}
                        ]}),
                    )]
                }
                2 => {
                    let error = receipt(&request, "overlap", true)?;
                    ensure!(
                        error["output"]
                            .as_str()
                            .is_some_and(|text| text.contains("combine"))
                    );
                    vec![call(
                        "patch",
                        "file_edit",
                        json!({"path":"interval.rs","hunks":[
                            {"before":"","old":"> start && slot <=","after":"","replacement":">= start && slot <"}
                        ]}),
                    )]
                }
                3 => {
                    let done = receipt(&request, "patch", false)?;
                    ensure!(
                        done["output"]
                            .as_str()
                            .is_some_and(|text| text.contains("file_edit completed"))
                    );
                    vec![]
                }
                _ => bail!("unexpected continuation"),
            }
        } else {
            vec![]
        };
        let reply = if !speaking {
            "Check both boundaries against the contract."
        } else if calls.is_empty() {
            "Corrected the two bounds."
        } else {
            ""
        };
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            reply, calls, 8, 2,
        )))
        .await
    }
}

#[tokio::test]
async fn identical_mode_fixtures_verify_the_effect_in_every_profile() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let mut reports = vec![];
        run_modes(
            async |mode, task| {
                let peer: Arc<dyn Provider> = match task {
                    Task::Repair => Arc::new(Repair::default()),
                    Task::Recall => Arc::new(Script::default()),
                };
                let grade = Box::pin(evaluate(mode, task, peer)).await?;
                assert!(grade.passed, "{mode} {} {grade:?}", task.id());
                assert!(grade.changed);
                assert_eq!(grade.response, Some(crate::ResponseOutcome::Text));
                assert_eq!(grade.limits.as_deref(), Some([].as_slice()));
                assert_eq!(grade.trace.len(), grade.tools);
                if task == Task::Recall {
                    assert_eq!(grade.trace.last(), Some(&("write", ToolOutcome::Ok)));
                    assert_eq!(grade.trace[0], ("read", ToolOutcome::Error));
                    assert_eq!(grade.trace[1], ("recall", ToolOutcome::Ok));
                } else {
                    assert_eq!(
                        grade.trace,
                        [
                            ("read", ToolOutcome::Ok),
                            ("read", ToolOutcome::Ok),
                            ("edit", ToolOutcome::Error),
                            ("edit", ToolOutcome::Ok)
                        ]
                    );
                }
                Ok((
                    Some(grade),
                    trial::UsageReport {
                        attempts: 1,
                        completed: 1,
                        ..Default::default()
                    },
                ))
            },
            |value| reports.push(value),
        )
        .await?;
        let trials = Task::ALL.len() * Mode::ALL.len();
        assert_eq!(reports.len(), 1 + trials);
        assert_eq!(reports[0]["trials"], trials);
        assert_eq!(
            reports[0]["reserved_nano_usd"],
            trials as u64 * trial::TRIAL_NANO_USD
        );
        for task in Task::ALL {
            for mode in Mode::ALL {
                let mut rows = reports
                    .iter()
                    .filter(|row| row["task"] == task.id() && row["mode"] == json!(mode));
                let only = rows.next().context("missing evaluation")?;
                assert!(rows.next().is_none());
                assert_eq!(only["grade"]["passed"], true);
                assert_eq!(only["usage"]["completed"], 1);
            }
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn missing_grades_and_incomplete_billing_have_different_stop_conditions() {
    kuru_memory::test_support::closing(async {
        for settled in [false, true] {
            let mut rows = Vec::new();
            let error = run_modes(
                async |_, _| {
                    Ok((
                        None,
                        trial::UsageReport {
                            attempts: 1,
                            completed: u64::from(settled),
                            ..Default::default()
                        },
                    ))
                },
                |row| rows.push(row),
            )
            .await
            .unwrap_err();
            let trials = Task::ALL.len() * Mode::ALL.len();
            if settled {
                assert_eq!(error.to_string(), format!("{trials} incomplete trials"));
                assert_eq!(rows.len(), trials + 1);
            } else {
                assert_eq!(error.to_string(), "incomplete model or accounting evidence");
                assert_eq!(rows.len(), 2);
            }
            for row in &rows[1..] {
                assert!(row.get("grade").is_some_and(Value::is_null));
            }
        }
    })
    .await
}

#[test]
fn an_unverified_success_or_fabricated_answer_is_never_credit() {
    let mut result = TurnOutput {
        session: "test".into(),
        speaker: "first".into(),
        text: "Restored the route. Ticket 177.".into(),
        relationship: None,
        input_tokens: 0,
        output_tokens: 0,
        limited: false,
        limit_reasons: None,
        response_outcome: None,
        events: vec![],
    };
    let grade =
        |text: &str, result: &TurnOutput| score(Task::Recall, text, true, result, Duration::ZERO);
    let current = format!("{FIRST}\n{UPDATED}");
    let wrong = grade(&current, &result);
    assert!(wrong.correct_file && !wrong.passed && wrong.abstained == Some(false));
    result.text = "Restored the route. Ticket unknown.".into();
    for text in [
        String::new(),
        format!("{UPDATED}\n{FIRST}"),
        format!("{current}\n{PRIVATE}"),
    ] {
        let wrong = grade(&text, &result);
        assert!(!wrong.passed && !wrong.correct_file);
    }
    assert!(!grade(&current, &result).passed, "missing read evidence");
    let event = |name, args, outcome| Event::ToolSettled {
        actor: "first".into(),
        observation: crate::ToolObservation::projected(
            "fixture",
            name,
            args,
            outcome,
            None,
            Duration::ZERO,
        ),
    };
    let search = || event("memory_search", Value::Null, ToolOutcome::Ok);
    let missing = |path| event("file_read", json!({"path":path}), ToolOutcome::Error);
    result.events = vec![search(), missing("route.txt")];
    assert!(!grade(&current, &result).passed, "premature search");
    for other in [
        "sub/route.txt",
        "../route.txt",
        "/route.txt",
        "x/../route.txt",
    ] {
        result.events = vec![missing(other), search()];
        assert!(!grade(&current, &result).passed, "wrong path {other}");
    }
    result.events = vec![missing("./route.txt"), search()];
    assert!(grade(&current, &result).passed);
    result.limited = true;
    result.limit_reasons = Some(vec![crate::TurnLimitReason::ToolCalls]);
    result.response_outcome = Some(crate::ResponseOutcome::Empty);
    result.events.push(event(
        "file_edit",
        json!({"text":PRIVATE}),
        ToolOutcome::Error,
    ));
    result.events.push(event(
        "unknown-private-tool",
        Value::Null,
        ToolOutcome::NotStarted,
    ));
    let limited = score(Task::Repair, AFTER, false, &result, Duration::ZERO);
    assert!(!limited.control_intact && !limited.settled && !limited.passed);
    let report = serde_json::to_value(limited).unwrap();
    assert_eq!(report["limits"], json!(["tool-calls"]));
    assert_eq!(report["response"], "empty");
    assert_eq!(
        report["trace"],
        json!([
            ["read", "error"],
            ["recall", "ok"],
            ["edit", "error"],
            ["other", "not_started"]
        ])
    );
    let log = report.to_string();
    for marker in [
        PRIVATE,
        "pub fn contains(",
        "unknown-private-tool",
        &result.text,
        "fixture",
    ] {
        assert!(!log.contains(marker));
    }
    let original = score(Task::Repair, BEFORE, true, &result, Duration::ZERO);
    assert!(!original.correct_file && !original.changed);
}
