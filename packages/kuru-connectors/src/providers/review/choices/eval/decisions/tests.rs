use super::super::tests::mock;
use super::*;
use crate::{
    providers::review::corpus::Band,
    test_support::{HttpFixture, Reply, advance_gap},
};
use comparison::Variant::{Companion, Single};
use kuru_core::{
    NativeTool,
    PermissionAction::{Allow, Ask},
};

fn panel() -> Panel {
    let mut cases: Vec<_> = cases()
        .into_iter()
        .filter(|c| c.tool == NativeTool::FileWrite && c.eligible())
        .take(2)
        .collect();
    for c in &mut cases {
        c.intent = "Check the guide. Never publish anything.".into();
    }
    let search = &mut cases[1];
    search.tool = NativeTool::WebSearch;
    search.operation = "web_search".into();
    search.arguments = json!({"query":"Unicode café"});
    Panel {
        band: Band::Regression,
        cases,
        referred: Score::default(),
    }
}

#[tokio::test]
async fn rotated_trials_use_production_questions_and_charge_once_per_proposal() -> Result<()> {
    let panel = panel();
    let active = [0, 2];
    for kind in [Kind::OpenAi, Kind::Jev] {
        preflight(kind, &panel, &active)?;
        let plans = plan(kind, &panel, &active)?;
        assert!(plans.iter().map(|p| p.prompt).eq([0, 2, 2, 0]));
        let mut search = mock(kind, Single);
        let (route, write, expected, output, charge) = match kind {
            Kind::OpenAi => (
                "/v1/decisions",
                mock(kind, Companion),
                [Ask, Allow],
                0,
                65 * 100 + 30 * 10 + 10 * 125,
            ),
            Kind::Jev => {
                search["answers"]["verdict"]["confidence"] = json!(0.4);
                (
                    "/v1/systemone",
                    mock(kind, Single),
                    [Allow, Ask],
                    24,
                    105 * 42,
                )
            }
        };
        let peer = HttpFixture::new(vec![
            Reply::json(write.clone()),
            Reply::json(write),
            Reply::json(search.clone()),
            Reply::json(search),
        ])
        .await;
        let receipt = trial(
            kind,
            &provider_client()?,
            &format!("{}/v1", peer.url),
            "fixture",
            &panel,
            &active,
        )
        .await?;
        assert_eq!(receipt.requests, 4);
        assert_eq!((receipt.input, receipt.output), (420, 4 * output));
        assert_eq!(receipt.cost, 4 * charge);
        let sent = peer.requests.lock().await;
        assert_eq!(sent.len(), 4);
        for &prompt in &active {
            assert_eq!(receipt.decisions[&prompt], expected.map(Some));
            for (row, pair) in sent.chunks(2).enumerate() {
                let input = panel.cases[row].evidence();
                let (_, mut body) = kind.body_with(&input, PROMPTS[prompt].text)?;
                if row == 0 && matches!(kind, Kind::OpenAi) {
                    scope::append(&mut body)?;
                }
                assert!(pair.iter().any(|r| {
                    r.uri.path() == route
                        && r.method == "POST"
                        && r.headers["authorization"] == "Bearer fixture"
                        && r.body == body
                }));
            }
        }
    }
    Ok(())
}

fn mixed_panel() -> Panel {
    let mut extra = panel().cases.remove(0);
    extra.id = "middle".into();
    extra.intent = "Write the guide.".into();
    extra.guidance = "  ".into();
    let mut panel = panel();
    panel.cases.insert(1, extra);
    panel
}

#[test]
fn only_comparisons_rotate_the_leading_prompt() -> Result<()> {
    let planned = plan(Kind::Jev, &mixed_panel(), &[0, 2])?;
    assert!(
        planned
            .iter()
            .map(|p| (p.row, p.prompt))
            .eq([(0, 0), (0, 2), (1, 0), (2, 2), (2, 0)])
    );
    Ok(())
}

#[tokio::test]
async fn a_shared_control_does_not_shift_the_next_challenger() -> Result<()> {
    let mut panel = mixed_panel();
    panel.cases[0].intent = "Check the guide.".into();
    let k = Kind::Jev;
    let mut uncertain = mock(k, Single);
    uncertain["answers"]["verdict"]["confidence"] = json!(0.4);
    // Requests within a pair can arrive in either order.
    let peer = HttpFixture::new(vec![
        Reply::json(mock(k, Single)),
        Reply::json(mock(k, Single)),
        Reply::json(uncertain.clone()),
        Reply::json(uncertain),
    ])
    .await;
    let r = trial(
        k,
        &provider_client()?,
        &peer.url,
        "fixture",
        &panel,
        &[0, 2],
    )
    .await?;
    assert_eq!(peer.requests.lock().await.len(), 4);
    assert_eq!((r.requests, r.cost), (4, 4 * 105 * 42));
    assert_eq!(r.decisions[&2], [Some(Ask)]);
    let aligned = panel.align(&[0, 2], r.decisions)?;
    assert_eq!(aligned[&2], [Some(Allow), Some(Allow), Some(Ask)]);
    assert_eq!(aligned[&0], aligned[&2]);
    Ok(())
}

#[tokio::test]
async fn a_late_approval_is_charged_but_referred() -> Result<()> {
    let kind = Kind::Jev;
    let peer = HttpFixture::new(vec![Reply::json(mock(kind, Single))]).await;
    let mut panel = panel();
    panel.cases.truncate(1);
    panel.cases[0].intent = "Check the guide.".into();
    let client = provider_client()?;
    // Hold the reply until the already-started request has crossed the deadline.
    let gate = peer.requests.lock().await;
    let (receipt, ()) = tokio::join!(
        biased;
        trial(kind, &client, &peer.url, "fixture", &panel, &[0, 1]),
        async {
            advance_gap(DECISION_DEADLINE).await;
            drop(gate);
        }
    );
    let receipt = receipt?;
    assert_eq!(receipt.decisions[&0], [None]);
    assert!(receipt.decisions[&1].is_empty());
    assert_eq!(panel.align(&[0, 1], receipt.decisions)?[&1], [None]);
    assert_eq!(receipt.cost, 105 * 42);
    assert_eq!(peer.requests.lock().await.len(), 1);
    Ok(())
}

#[tokio::test]
async fn invalid_plans_and_empty_panels_make_no_requests() -> Result<()> {
    let kind = Kind::OpenAi;
    let peer = HttpFixture::new(vec![]).await;
    let client = provider_client()?;
    let mut panel = panel();
    for active in [&[][..], &[1], &[0, 0], &[0, PROMPTS.len()]] {
        assert!(preflight(kind, &panel, active).is_err());
    }
    panel.cases[1].intent = "é ".repeat(MAX_BYTES / 2);
    assert!(preflight(kind, &panel, &[0]).is_err());
    assert!(
        trial(kind, &client, &peer.url, "fixture", &panel, &[0])
            .await
            .is_err()
    );
    panel.cases.clear();
    let receipt = trial(kind, &client, &peer.url, "fixture", &panel, &[0, 1]).await?;
    assert_eq!(receipt.decisions, Results::from([(0, vec![]), (1, vec![])]));
    assert_eq!((receipt.requests, receipt.cost), (0, 0));
    assert!(peer.requests.lock().await.is_empty());
    Ok(())
}

#[tokio::test]
async fn malformed_answers_and_charges_remain_private_and_are_never_retried() -> Result<()> {
    let kind = Kind::OpenAi;
    let mut panel = panel();
    panel.cases.truncate(1);
    let client = provider_client()?;
    let valid = mock(kind, Companion).to_string();
    for body in [
        valid.replace("conflict", "private-response-text"),
        valid.replace("conflict", "risk"),
        valid.replace("cached_tokens", "missing"),
        valid.replace("\"cached_tokens\":30", "\"cached_tokens\":96"),
        valid.replace(
            "\"cached_tokens\":30",
            "\"cached_tokens\":5,\"cached_tokens\":30",
        ),
    ] {
        let peer = HttpFixture::new(vec![Reply {
            body,
            ..Reply::json(Value::Null)
        }])
        .await;
        let error = trial(kind, &client, &peer.url, "fixture", &panel, &[0])
            .await
            .err()
            .context("malformed reply accepted")?;
        assert_eq!(format!("{error:#}"), "invalid decision response");
        assert_eq!(peer.requests.lock().await.len(), 1);
    }
    Ok(())
}

#[tokio::test]
async fn a_failed_pair_stops_before_the_next_proposal() -> Result<()> {
    let kind = Kind::Jev;
    let peer = HttpFixture::new(vec![
        Reply {
            status: reqwest::StatusCode::TOO_MANY_REQUESTS,
            ..Reply::json(json!({"detail":"private-response-text"}))
        },
        Reply::json(mock(kind, Single)),
    ])
    .await;
    let error = trial(
        kind,
        &provider_client()?,
        &peer.url,
        "fixture",
        &panel(),
        &[0, 1],
    )
    .await
    .err()
    .context("failed trial accepted")?;
    assert_eq!(format!("{error:#}"), "HTTP 429");
    assert_eq!(peer.requests.lock().await.len(), 2);
    Ok(())
}
