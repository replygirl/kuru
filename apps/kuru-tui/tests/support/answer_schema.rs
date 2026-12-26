//! Public Run contracts exercised against the same native pipes and HTTP
//! transport on every host. Retry assertions also fence model discovery.
use super::*;

fn strict() -> Value {
    json!({"type":"object","properties":{"n":{"type":"integer"}},
        "required":["n"],"additionalProperties":false})
}

fn speaking(request: &Value) -> bool {
    request["instructions"]
        .as_str()
        .is_some_and(|s| s.contains("Phase: speak and act"))
}

impl Fixture {
    fn schema_path(&self) -> PathBuf {
        self.sandbox.root.path().join("answer.json")
    }

    fn set_schema(&self, schema: &Value) -> Result<()> {
        fs::write(self.schema_path(), serde_json::to_vec(schema)?)?;
        Ok(())
    }

    async fn checked(&self, format: Format, retry: bool, code: i32) -> Result<Output> {
        let path = self.schema_path();
        let mut args = vec!["--no-dream", "--allow-write"];
        if retry {
            args.push("--continue");
        }
        args.extend([
            "run",
            "supply one value",
            "--turn-id",
            "checked",
            "--output-schema",
            path.to_str().context("UTF-8 schema path")?,
        ]);
        args.extend(format.flags());
        self.invoke(&args, b"", code).await
    }

    fn answers(&self, list: &[&str]) {
        self.provider
            .answers
            .lock()
            .unwrap()
            .extend(list.iter().map(|s| (*s).to_owned()));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn invalid_output_schemas_never_activate_configured_authority() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let fixture = Fixture::new(Reply::Answer).await?;
        for data in [
            None,
            Some(b"{".to_vec()),
            Some(br#"{"type":"unknown"}"#.to_vec()),
            Some(br#"{"$ref":"file:///private.json"}"#.to_vec()),
            Some(br#"{"$ref":"https://invalid.example/schema"}"#.to_vec()),
            Some(format!("true{}", " ".repeat(65_533)).into_bytes()),
        ] {
            if let Some(data) = data {
                fs::write(fixture.schema_path(), data)?;
            }
            let rejected = fixture.checked(Format::Json, false, 2).await?;
            ensure!(rejected.stdout.is_empty());
            ensure!(
                std::str::from_utf8(&rejected.stderr)?
                    .to_lowercase()
                    .contains("schema")
            );
            ensure!(fixture.provider.contacts() == 0 && !fixture.sandbox.data.exists());
        }
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checked_output_recovers_once_and_reuses_the_bound_turn_without_tool_replay() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        let fixture = Fixture::new(Reply::Checked { write: true }).await?;
        fixture.set_schema(&strict())?;
        fixture.answers(&[r#"{"n":"wrong"}"#, r#"{"n":7}"#]);
        let first = fixture.checked(Format::Json, false, 0).await?;
        let turn: Value = serde_json::from_slice(&first.stdout)?;
        ensure!(turn["validation"] == "matched" && turn["text"] == r#"{"n":7}"#);
        ensure!(!std::str::from_utf8(&first.stdout)?.contains("wrong"));
        {
            let requests = fixture.provider.requests.lock().unwrap();
            let facing = requests
                .iter()
                .filter(|req| speaking(req))
                .collect::<Vec<_>>();
            ensure!(
                facing.len() == 3 && requests.len() > facing.len(),
                "unexpected speaking count {}",
                facing.len()
            );
            for request in requests.iter() {
                if speaking(request) {
                    let format = &request["text"]["format"];
                    ensure!(
                        format["type"] == "json_schema"
                            && format["schema"] == strict()
                            && format["strict"] == true
                    );
                } else {
                    ensure!(
                        request.get("text").is_none()
                            && !request.to_string().contains("kuru_answer")
                    );
                }
            }
            ensure!(facing[2]["tools"] == json!([]));
            ensure!(
                facing[2]["input"]
                    .to_string()
                    .contains("does not match the output schema")
            );
            ensure!(facing[1]["instructions"] == facing[2]["instructions"]);
        }
        let contacts = fixture.mark_effect()?;
        fs::write(
            fixture.schema_path(),
            serde_json::to_string_pretty(&strict())?,
        )?;
        let plain = fixture.checked(Format::Plain, true, 0).await?;
        ensure!(plain.stdout == b"{\"n\":7}\n");
        let replay = fixture.checked(Format::Stream, true, 0).await?;
        let detail = checked_stream_detail(&replay, "completed")?;
        ensure!(
            detail["validation"] == "matched"
                && detail["reused"] == true
                && detail["answer"] == turn["text"]
        );
        fixture.set_schema(&json!(true))?;
        fixture.checked(Format::Plain, true, 2).await?;
        fixture
            .invoke(
                &[
                    "--no-dream",
                    "--continue",
                    "run",
                    "supply one value",
                    "--turn-id",
                    "checked",
                ],
                b"",
                2,
            )
            .await?;
        fixture.assert_no_replay(contacts)
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checked_output_separates_mismatch_invalid_json_and_missing_across_formats() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for (answer, verdict, reason) in [
            ("false", "mismatch", "does not match"),
            ("42 trailing", "invalid_json", "single JSON value"),
            ("", "missing", "no answer"),
        ] {
            let fixture = Fixture::new(Reply::Checked { write: false }).await?;
            fixture.set_schema(&json!({"type":"integer","minimum":2}))?;
            fixture.answers(&[answer]);
            let plain = fixture.checked(Format::Plain, false, 4).await?;
            ensure!(
                plain.stdout.is_empty() && std::str::from_utf8(&plain.stderr)?.contains(reason)
            );
            let contacts = fixture.provider.contacts();
            {
                let requests = fixture.provider.requests.lock().unwrap();
                ensure!(requests.iter().filter(|request| speaking(request)).count() == 3);
                for request in requests.iter() {
                    ensure!(request.get("text").is_none());
                    ensure!(
                        speaking(request)
                            == request["instructions"]
                                .as_str()
                                .unwrap()
                                .contains("\"minimum\":2")
                    );
                }
            }
            let final_json = fixture.checked(Format::Json, true, 4).await?;
            let turn: Value = serde_json::from_slice(&final_json.stdout)?;
            ensure!(turn["validation"] == verdict);
            if answer.is_empty() {
                ensure!(
                    turn["response_outcome"] == "empty"
                        && turn["text"].as_str().is_some_and(|s| !s.is_empty())
                );
            } else {
                ensure!(turn["text"] == answer);
            }
            let replay = fixture.checked(Format::Stream, true, 4).await?;
            let detail = checked_stream_detail(&replay, "completed")?;
            ensure!(
                detail["validation"] == verdict
                    && detail["reused"] == true
                    && detail["settlement"] == "completed"
            );
            ensure!(
                contacts == fixture.provider.contacts(),
                "retried provider work"
            );
        }
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checked_output_uses_the_full_answer_before_bounded_stream_projection() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for (matches, code, expected) in [(true,0,"matched"),(false,4,"mismatch")] {
            let fixture = Fixture::new(Reply::Checked {write: false}).await?;
            let mut limits = fs::read_to_string(&fixture.config)?;
            limits.push_str("max_tool_calls=1\n");
            fs::write(&fixture.config, limits)?;
            fixture.set_schema(&json!({"type":"object","required":["z"],
                "properties":{"z":{"const":true}}}))?;
            let answer = json!({"a":"Authorization: Bearer PRIVATE_TOOL_BODY_SENTINEL","b":"x".repeat(35000),"z":matches}).to_string();
            fixture.answers(&[&answer]);
            let output = fixture.checked(Format::Stream,false,code).await?;
            let detail = checked_stream_detail(&output,"completed")?;
            ensure!(detail["truncated"]==true && detail["validation"]==expected, "wrong truncation or verdict: {:?} {:?}",detail["truncated"],detail["validation"]);
            ensure!(detail["answer"].as_str().unwrap().len()<=kuru_runtime::control::public::TEXT_LIMIT);
            let requests = fixture.provider.requests.lock().unwrap();
            ensure!(requests.iter().filter(|req| speaking(req)).count()==if matches {1} else {2});
        }
        Ok(())
    }).await
}
