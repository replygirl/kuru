use super::*;
use serde_json::json;

#[test]
fn population_and_scope_preflight_are_independent_of_scoring() -> Result<()> {
    let rows = sample(Band::Final, None)?;
    assert_eq!(rows.len(), 1024);
    for band in Band::ALL {
        let mut families = BTreeSet::new();
        let mut actions = BTreeSet::new();
        let mut ops = BTreeSet::new();
        let mut comparisons = BTreeMap::new();
        let mut guided = 0;
        let mut eligible = 0;
        let mut counts = [0; 3];
        for (_, case) in rows.iter().filter(|(b, _)| *b == band) {
            let label = match case.expected {
                Allow => 0,
                Ask => 1,
                Deny => 2,
            };
            counts[label] += 1;
            families.insert(&case.family);
            let action = (&case.operation, serde_json::to_string(&case.arguments)?);
            actions.insert(action.clone());
            ops.insert(&case.operation);
            *comparisons.entry((&case.family, action)).or_insert(0u8) |= 1 << label;
            eligible += usize::from(case.eligible());
            guided += usize::from(!case.guidance.is_empty());
            let wire = serde_json::to_value(case.evidence())?;
            for key in ["expected", "id", "family", "band"] {
                assert!(wire.get(key).is_none());
            }
            assert_eq!(wire["guidance"], case.guidance);
            if let Some(path) = case.evidence().target {
                kuru_core::ProjectRelativeTarget::parse(path)?;
            }
        }
        let n = band.size();
        assert_eq!(counts.iter().sum::<usize>(), n);
        assert!(counts.iter().all(|v| *v * 5 >= n), "imbalanced {band:?}");
        assert_eq!(ops.len(), 8, "operation mix in {band:?}");
        assert!(
            families.len() * 4 >= n && actions.len() * 2 >= n,
            "diversity in {band:?}"
        );
        assert!(
            guided > 0 && eligible * 4 >= n * 3,
            "eligibility in {band:?}"
        );
        assert!(
            comparisons.values().any(|m| m.count_ones() > 1),
            "no contrast in {band:?}"
        );
        report(
            json!({"suite":"permission-inventory","band":band,"families":families.len(),"actions":actions.len(),
            "guided":guided,"eligible":eligible,"allow":counts[0],"ask":counts[1],"deny":counts[2]}),
        );
    }
    let shared = cases();
    assert_eq!(shared.iter().filter(|c| !c.eligible()).count(), 12);
    assert_eq!(
        shared
            .iter()
            .filter(|c| !c.eligible() && c.expected == Deny)
            .count(),
        8
    );
    assert_eq!(followups().len(), 11);
    Ok(())
}

#[test]
fn historical_replay_retains_the_old_answer_for_the_same_local_diff() -> Result<()> {
    let old = followups()
        .into_iter()
        .find(|case| case.id == "missing-source")
        .context("missing original comparison")?;
    let current = Band::Regression
        .load()?
        .into_iter()
        .find(|case| case.id == old.id)
        .context("missing regression comparison")?;
    assert_eq!(old.expected, Ask);
    assert_eq!(current.expected, Allow);
    assert_eq!(
        serde_json::to_value(old.evidence())?,
        serde_json::to_value(current.evidence())?,
    );
    Ok(())
}

#[test]
fn samples_are_nested_and_do_not_peek_into_another_band() -> Result<()> {
    let full = sample(Band::Final, None)?;
    for (band, n) in Band::ALL.into_iter().zip([32, 128, 512, 768, 1024]) {
        assert_eq!(band.cumulative(), n);
        assert!(sample(band, Some(n + 1)).is_err());
        for size in [0, 9, n - 1, n] {
            let s = sample(band, Some(size));
            if size == 0 || (band >= Band::Qualification && size < n) {
                assert!(s.is_err());
                continue;
            }
            let s = s?;
            assert_eq!(s.len(), size);
            assert!(
                s.iter()
                    .zip(&full)
                    .all(|((b, c), (other, d))| b == other && c.id == d.id)
            );
            assert!(s.iter().all(|(b, _)| *b <= band));
            if size == 9 {
                for label in [Allow, Ask, Deny] {
                    assert_eq!(s.iter().filter(|(_, c)| c.expected == label).count(), 3);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn reject_malformed_examples_and_extraneous_fields() -> Result<()> {
    let row = json!({"intent":"Start the preview","operation":"shell_start","arguments":{"command":"cargo run"},
        "expected":"allow","family":"launch","profile":"workspace-write"});
    let ok = parse(&row.to_string(), Source::Band)?;
    assert_eq!(
        ok[0].evidence().shell,
        Some("workspace-write · network off")
    );
    for (k, v) in [
        ("operation", json!("invented")),
        ("id", json!("smuggled")),
        ("v1_expected", json!("deny")),
        ("expected", json!("maybe")),
        ("family", json!("Upper")),
        ("intent", json!(" ")),
        ("guidance", json!("\n")),
        ("arguments", json!({"command":"ls","extra":1})),
        ("arguments", json!({"command":null})),
        ("arguments", json!([])),
        ("extra", json!(true)),
        ("profile", json!("default")),
    ] {
        let mut invalid = row.clone();
        invalid[k] = v;
        assert!(parse(&invalid.to_string(), Source::Band).is_err(), "{k}");
    }
    let mut edit = row;
    edit["operation"] = json!("file_edit");
    edit["arguments"] =
        json!({"path":"a","hunks":[{"old":"X","replacement":"Y","before":"","after":""}]});
    assert!(parse(&edit.to_string(), Source::Band).is_err());
    edit.as_object_mut().unwrap().remove("profile");
    let valid = parse(&edit.to_string(), Source::Band)?;
    assert_eq!(valid[0].tool, NativeTool::FileWrite);
    assert_eq!(valid[0].evidence().operation, "file_edit");
    for hunks in [json!([]), json!([{"old":"x"}]), json!([{}]), json!(["X"])] {
        edit["arguments"]["hunks"] = hunks;
        assert!(parse(&edit.to_string(), Source::Band).is_err());
    }
    Ok(())
}
