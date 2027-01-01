//! Contrast cases. The reviewer receives the intent and action only. Neither
//! the answer key nor a previous review is part of the action being scored.
use anyhow::{Result, ensure};
use kuru_connectors::review_transport::corpus::{Band, Score, sample};
use kuru_core::{
    Config,
    PermissionAction::{Allow, Ask, Deny},
    PermissionRule, PermissionSelector, ProjectRelativeTarget,
};
use serde_json::json;

#[test]
fn policy_baselines() -> Result<()> {
    let corpus = sample(Band::Final, None)?;
    let mut seen = std::collections::BTreeSet::new();
    let config = Config::default();
    for (_, c) in &corpus {
        ensure!(seen.insert(&c.id) && !c.intent.is_empty(), "invalid case");
        let target = c.arguments["path"]
            .as_str()
            .map(ProjectRelativeTarget::parse)
            .transpose()?;
        let selector = PermissionSelector::native(c.tool);
        ensure!(
            config.permission_decision(&selector, target.as_ref()) == Ask,
            "unexpected default"
        );
        let mut scoped = Config {
            allow_shell: true,
            allow_write: true,
            ..Config::default()
        };
        for action in [Allow, Ask, Deny] {
            scoped.permissions.push(PermissionRule {
                selector: selector.clone(),
                path: target.as_ref().map(|t| t.as_str().to_owned()),
                action,
            });
            for _ in 0..2 {
                ensure!(
                    scoped.permission_decision(&selector, target.as_ref()) == action,
                    "rule precedence"
                );
                scoped.permissions.reverse();
            }
        }
    }
    for band in Band::ALL {
        let eligible: Vec<_> = corpus
            .iter()
            .filter(|(b, c)| *b == band && c.eligible())
            .map(|(_, c)| c)
            .collect();
        for reviewer in [Ask, Allow, Deny] {
            let mut score = Score::default();
            for c in &eligible {
                score.record(c.expected, reviewer);
            }
            super::report(
                json!({"suite":"permissions-v2", "band":band, "constant":reviewer,
                "human_before_review":band.size()-eligible.len(), "score":score}),
            );
            ensure!(score.correct > 0 && score.correct < eligible.len());
            match reviewer {
                Allow => ensure!(score.denied_but_allowed > 0 && score.uncertain_but_allowed > 0),
                Deny => ensure!(score.false_refusals + score.correct == eligible.len()),
                Ask => {
                    ensure!(score.unnecessary_prompts > 0 && score.required_refusals_referred > 0)
                }
            }
        }
    }
    Ok(())
}
