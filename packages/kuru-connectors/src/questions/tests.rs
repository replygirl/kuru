use super::*;
use crate::{ToolHost, ToolInvocationContext, ToolReviews, is_permission_denied};
use kuru_core::{Config, NativeTool, PermissionAction, PermissionRule, PermissionSelector};
use serde_json::json;

fn rule(action: PermissionAction) -> PermissionRule {
    PermissionRule {
        selector: PermissionSelector::native(NativeTool::AskUser),
        action,
        path: None,
    }
}

fn origin() -> ToolInvocationContext {
    ToolInvocationContext {
        session_id: "here".into(),
        turn_id: "one".into(),
        actor_id: "north".into(),
        invocation_id: "request".into(),
        call_id: "question".into(),
    }
}

#[tokio::test(start_paused = true)]
async fn human_questions_have_one_prompt_and_no_silence_cutoff() -> Result<()> {
    let root = tempfile::tempdir()?;
    let call = origin();
    for (permissions, answer, status) in [
        (
            vec![],
            Some(Answer::Accept(vec!["blue".to_owned()])),
            "answered",
        ),
        (
            vec![rule(PermissionAction::Ask)],
            Some(Answer::Decline),
            "dismissed",
        ),
        (vec![], Some(Answer::Cancel), "dismissed"),
        (vec![], None, "unavailable"),
    ] {
        let host = ToolHost::new(
            root.path(),
            &Config {
                permissions,
                ..Default::default()
            },
        )?;
        let specs = host.specs().await?;
        let offered = specs.iter().find(|tool| tool.name == "ask_user").unwrap();
        assert_eq!(offered.parameters["required"], json!(["question"]));
        let (tx, mut rx) = mpsc::channel(1);
        let reviews = ToolReviews {
            questions: Some(&tx),
            ..Default::default()
        };
        let task = host.execute_for_actor_observed(
            "ask_user",
            json!({"question":"Choose a colour"}),
            reviews,
            &call,
            None,
            None,
            None,
            None,
        );
        tokio::pin!(task);
        let request = tokio::select! {
            delivered=rx.recv()=> delivered.expect("one question"),
            _=&mut task=>panic!("call finished before a human could answer"),
        };
        assert!(matches!(request.question.input, Input::PublicAnswer));
        assert_eq!(request.question.message, "Choose a colour");
        assert!(request.question.requester.contains("north"));
        tokio::time::advance(std::time::Duration::from_secs(86_400)).await;
        tokio::select! {
            biased;
            _=&mut task=>panic!("question timed out"),
            ()=tokio::task::yield_now()=>{},
        }
        if let Some(answer) = answer {
            assert!(request.reply.send(answer).is_ok());
        } else {
            drop(request);
        }
        let outcome = task.await;
        let value: Value = serde_json::from_str(&outcome.result?)?;
        assert_eq!(value["status"], status);
        assert!(rx.try_recv().is_err());
        if status == "unavailable" {
            assert!(outcome.question.is_none());
        } else {
            let exchange = outcome.question.unwrap();
            assert_eq!(exchange.question, "Choose a colour");
            assert_eq!(exchange.answer.as_deref(), value["answer"].as_str());
            assert_eq!(exchange.answer.is_some(), status == "answered");
        }
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn permission_absence_and_invalid_arguments_cannot_ask_a_person() -> Result<()> {
    let root = tempfile::tempdir()?;
    let args = json!({"question":"Choice?"});
    let denied = ToolHost::new(
        root.path(),
        &Config {
            permissions: vec![
                rule(PermissionAction::Allow),
                rule(PermissionAction::Ask),
                rule(PermissionAction::Deny),
            ],
            ..Default::default()
        },
    )?;
    assert!(
        denied
            .specs()
            .await?
            .iter()
            .all(|tool| tool.name != "ask_user")
    );
    assert!(is_permission_denied(
        &denied.execute("ask_user", args.clone()).await.unwrap_err()
    ));
    denied.shutdown().await?;

    let host = ToolHost::new(root.path(), &Config::default())?;
    let value: Value = serde_json::from_str(&host.execute("ask_user", args.clone()).await?)?;
    assert_eq!(value, json!({"status":"unavailable"}));
    let (tx, mut rx) = mpsc::channel(1);
    for data in [
        json!({}),
        json!({"question":" "}),
        json!({"question":"ok","answer":"forged"}),
        json!({"question":"hidden\nsecond"}),
        json!({"question":"x".repeat(MAX_QUESTION_BYTES+1)}),
    ] {
        let context = origin();
        let run = host.execute_for_actor_observed(
            "ask_user",
            data,
            ToolReviews {
                questions: Some(&tx),
                ..Default::default()
            },
            &context,
            None,
            None,
            None,
            None,
        );
        let error = tokio::select! {
            _=rx.recv()=>panic!("invalid arguments prompted a person"),
            done=run=>done.result.unwrap_err(),
        };
        assert!(!error.to_string().contains("hidden"));
        assert!(rx.try_recv().is_err());
    }
    for edits in [
        vec![],
        vec![" ".into()],
        vec!["a".into(), "b".into()],
        vec!["\u{202e}".into()],
        vec!["x".repeat(MAX_ANSWER_BYTES + 1)],
    ] {
        assert!(Input::PublicAnswer.validate(&edits).is_err());
    }
    drop(rx);
    assert!(
        ask_user(&args, Some((&tx, "Part · north".into())))
            .await?
            .is_none()
    );
    host.shutdown().await?;
    Ok(())
}
