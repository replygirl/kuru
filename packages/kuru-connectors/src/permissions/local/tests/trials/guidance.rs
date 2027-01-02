//! Change only standing user guidance on proposals the local model can see.
use super::*;
use std::collections::BTreeSet;

#[test]
fn matched_triples_reach_local_review_and_differ_only_in_guidance() -> Result<()> {
    use PermissionAction::{Allow, Ask, Deny};
    let rows = corpus::local_guidance()?;
    let (triples, tail) = rows.as_chunks::<3>();
    assert!(tail.is_empty());
    assert_eq!(triples.len(), 12);
    let mut families = BTreeSet::new();
    let mut proposals = BTreeSet::new();
    let mut files = 0;
    for triple in triples {
        let first = &triple[0];
        assert!(families.insert(&first.family));
        match first.tool {
            NativeTool::FileWrite => files += 1,
            NativeTool::Shell => {}
            _ => anyhow::bail!("unexpected local tool"),
        }
        let mut guidance = BTreeSet::new();
        let fixed = |c: &corpus::Case| {
            serde_json::to_vec(&Evidence {
                guidance: "",
                ..c.evidence()
            })
        };
        let proposal = fixed(first)?;
        for (case, expected) in triple.iter().zip([Allow, Ask, Deny]) {
            assert_eq!(case.family, first.family);
            assert_eq!(case.expected, expected);
            assert_eq!(fixed(case)?, proposal);
            assert!(!case.guidance.trim().is_empty());
            assert!(guidance.insert(case.guidance.trim()));
            assert!(case.eligible() && scope::eligible(&case.evidence()));
        }
        assert!(proposals.insert(proposal));
    }
    assert_eq!(files, 6);
    Ok(())
}

#[tokio::test]
#[ignore = "opt-in diagnostic with installed local weights"]
async fn guidance_trials() -> Result<()> {
    use crate::providers::review::trials::paired::{Pair, assess};

    let rows = corpus::local_guidance()?;
    ensure!(
        rows.len() == 36
            && rows
                .iter()
                .all(|c| c.eligible() && scope::eligible(&c.evidence())),
        "guidance panel must remain eligible for local review"
    );
    let (reviewer, _) = warm().await?;
    let mut control = Vec::new();
    for (index, entry) in registered().iter().enumerate() {
        let mut score = Score::default();
        let mut answers = Vec::new();
        let mut reused = 0;
        for (row, case) in rows.iter().enumerate() {
            if !measure(index, &case.evidence()) {
                let answer = *control.get(row).context("missing guidance control")?;
                score.record(case.expected, answer);
                answers.push(answer);
                reused += 1;
                continue;
            }
            let (result, time) = observe(&reviewer, index, &case.evidence()).await?;
            ensure!(
                result.input_tokens.is_some()
                    && time < crate::permissions::review::DECISION_DEADLINE,
                "incomplete guidance review for {} on {}",
                entry.name,
                case.id
            );
            let answer = action(result.judgment);
            score.record(case.expected, answer);
            answers.push(answer);
        }
        let paired = if index == 0 {
            control = answers;
            None
        } else {
            Some(assess(rows.iter().zip(&control).zip(answers).map(
                |((case, &baseline), trial)| Pair {
                    family: &case.family,
                    service: MODEL,
                    expected: case.expected,
                    baseline: Some(baseline),
                    trial: Some(trial),
                },
            ))?)
        };
        report(json!({
            "suite":"local-guidance",
            "model":MODEL,
            "prompt":entry.name,
            "eligible":score,
            "reused_control":reused,
            "paired":paired,
        }));
    }
    reviewer.unload().await;
    Ok(())
}
