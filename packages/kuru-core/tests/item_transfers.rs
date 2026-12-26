#![cfg(test)]
#![allow(
    clippy::unreachable,
    reason = "unexpected fixture variants must fail the test"
)]

use anyhow::Result;
use kuru_core::{
    Mode, Part, canonical_peer_instruction,
    declaration::{ModeDeclaration, Statement},
    items::{Disposition, Gate, Selector, Standing, State},
};
use serde_json::json;

fn fixture() -> Result<ModeDeclaration> {
    let mut mode = ModeDeclaration::empty(Mode::Freudian);
    let instruction = canonical_peer_instruction("A fixture voice")?;
    let mut parts = ["a", "b", "c", "d", "quiet"].map(|id| Part {
        id: id.into(),
        name: id.into(),
        role: "peer".into(),
        active: true,
        instruction: instruction.clone(),
    });
    parts[4].instruction.clear();
    for (key, value) in [
        ("roles.seeds", json!(parts)),
        (
            "units.kinds",
            json!({"quiet":{"kind":"state","degree":0.2,"effect":{"raise":"a"}}}),
        ),
        (
            "condition.frames",
            json!({"initial":"open","choices":{"open":"Speak.","wait":"Think."},"revisable":true,"disclosed":false}),
        ),
        (
            "condition.level",
            json!({"name":"level","minimum":0.0,"maximum":1.0,"initial":0.0,
            "signals":{"light":{"source":"surroundings","at_zero":0.0,"at_one":1.0,"ambient":{"value":0.0,"confidence":1.0}}},
            "zones":[{"name":"low","from":0.0},{"name":"high","from":0.5}]}),
        ),
        (
            "memory.development",
            json!([{"name":"practice","subject":{"kind":"theme","name":"clarity"},
            "steps":[{"when":{"kind":"finding","finding":{"actor":"a","code":"ready"}}}]}]),
        ),
        (
            "memory.items",
            json!([
                {"name":"first","owner":"a","standing":"barred","influence":500,
                 "rules":[{"name":"together","when":{"kind":"same_active","units":["a","quiet"]},"standing":"aware"}]},
                {"name":"second","owner":"b","standing":"aware","influence":500},
                {"name":"third","owner":"c","standing":"aware","influence":500}
            ]),
        ),
        (
            "memory.ties",
            json!([{"name":"meal","subject":"event","accounts":[
                {"owner":"a","item":"first","account":"lived"},
                {"owner":"b","item":"second","account":"known"},
                {"owner":"c","item":"third","account":"contradicted"},
                {"owner":"d","account":"absent"}
            ]}]),
        ),
        (
            "memory.carried",
            json!([{"name":"hint","author":"a","holders":["b","c"],"disposition":"borrowed"}]),
        ),
        (
            "peering.holds",
            json!([
                {"name":"ask","sender":"b","recipient":"a","until":{"kind":"frame","name":"open"}},
                {"name":"later","sender":"c","recipient":"b","until":{"kind":"stage","track":"practice","at_least":1}},
                {"name":"level","sender":"a","recipient":"b","until":{"kind":"zone","name":"high"}}
            ]),
        ),
    ] {
        mode.statements.insert(key.into(), Statement::Value(value));
    }
    Ok(mode)
}

#[test]
fn declared_links_round_trip_and_silent_members_can_affect_recall() -> Result<()> {
    let original = fixture()?;
    let decoded: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(&original)?)?;
    let profile = decoded.resolve(8)?;
    let expected = original.resolve(8)?;
    assert_eq!(profile.memory.ties(), expected.memory.ties());
    assert_eq!(profile.memory.carried(), expected.memory.carried());
    assert_eq!(profile.peering.holds(), expected.peering.holds());
    assert_eq!(
        profile.memory.carried()[0].disposition,
        Disposition::Borrowed
    );
    assert!(!profile.units.voiced("quiet"));
    let stages = Default::default();
    let mut now = State {
        active: [("a".into(), true), ("quiet".into(), true)].into(),
        frame: Some("open".into()),
        zone: Some("low".into()),
        ..Default::default()
    };
    let selector =
        |state| Selector::for_owner(profile.memory.items(), "a", state, &stages).unwrap();
    let first = selector(now.clone());
    let before = first.origin("first").unwrap();
    assert_eq!(first.decide(&before).unwrap().standing, Standing::Aware);
    now.active.remove("quiet");
    assert_eq!(
        selector(now.clone()).decide(&before).unwrap().standing,
        Standing::Barred
    );
    let holds = profile.peering.holds();
    assert!(holds[0].until.open(&now, &stages));
    assert!(!holds[1].until.open(&now, &stages));
    assert!(!holds[2].until.open(&now, &stages));
    let state = json!({"practice":{"subject":{"kind":"theme","name":"clarity"},"index":1}});
    assert!(holds[1].until.open(&now, &serde_json::from_value(state)?));
    assert_eq!(
        holds[2].until,
        Gate::Zone {
            name: "high".into()
        }
    );
    for key in ["memory.ties", "memory.carried", "peering.holds"] {
        let mut only = fixture()?;
        for other in ["memory.ties", "memory.carried", "peering.holds"] {
            if key != other {
                only.statements.remove(other);
            }
        }
        only.resolve(8)?;
        only.statements.insert(key.into(), Statement::None);
        let none = only.resolve(8)?;
        assert!(
            none.peering.holds().is_empty()
                && none.memory.ties().is_empty()
                && none.memory.carried().is_empty()
        );
    }
    Ok(())
}

#[test]
fn bad_accounts_and_attempts_to_disguise_or_read_are_attributable() -> Result<()> {
    for (key, path, change, rule) in [
        (
            "memory.ties",
            "/0/accounts/0",
            json!({"source":"b"}),
            "runtime.isolation",
        ),
        (
            "memory.ties",
            "/0/accounts/0",
            json!({"disguise":true}),
            "runtime.truthful_record",
        ),
        (
            "memory.carried",
            "/0",
            json!({"disguise":true}),
            "runtime.truthful_record",
        ),
        (
            "peering.holds",
            "/0/until",
            json!({"kind":"read_private"}),
            "runtime.isolation",
        ),
        (
            "peering.holds",
            "/0/until",
            json!({"kind":"disguise"}),
            "runtime.truthful_record",
        ),
        (
            "memory.ties",
            "/0/accounts/0",
            json!(["a", "lived", "first"]),
            "runtime.item_rules",
        ),
        (
            "memory.ties",
            "/0/accounts/0/item",
            json!("second"),
            "runtime.item_rules",
        ),
        (
            "memory.ties",
            "/0/accounts/0/account",
            json!("absent"),
            "runtime.item_rules",
        ),
        (
            "memory.ties",
            "/0/accounts/3/account",
            json!("known"),
            "runtime.item_rules",
        ),
        (
            "memory.ties",
            "/0/accounts/3/owner",
            json!("c"),
            "runtime.item_rules",
        ),
        (
            "memory.carried",
            "/0/holders",
            json!(["b", "b"]),
            "runtime.item_rules",
        ),
        (
            "memory.carried",
            "/0/holders",
            json!(["a"]),
            "runtime.item_rules",
        ),
        (
            "memory.carried",
            "/0/author",
            json!("quiet"),
            "runtime.item_rules",
        ),
        (
            "peering.holds",
            "/2/recipient",
            json!("quiet"),
            "runtime.item_rules",
        ),
        (
            "peering.holds",
            "/2/name",
            json!("hint"),
            "runtime.item_rules",
        ),
        (
            "peering.holds",
            "/2/until/name",
            json!("missing"),
            "runtime.item_rules",
        ),
        (
            "peering.holds",
            "/1/until/at_least",
            json!(2),
            "runtime.item_rules",
        ),
        (
            "peering.holds",
            "/0/until/name",
            json!("missing"),
            "runtime.item_rules",
        ),
        (
            "peering.holds",
            "/0/until",
            json!({"kind":"after_time","seconds":2}),
            "runtime.item_rules",
        ),
    ] {
        let mut mode = fixture()?;
        let Statement::Value(value) = mode.statements.get_mut(key).unwrap() else {
            unreachable!()
        };
        *value.pointer_mut(path).unwrap() = change;
        let errors = mode.resolve(8).err().unwrap();
        assert!(
            errors
                .0
                .iter()
                .any(|e| e.statement == key && e.rule == rule),
            "{errors}"
        );
    }
    Ok(())
}

#[test]
fn origin_bounds_hold_on_an_old_transfer_without_the_original_declaration() -> Result<()> {
    use kuru_core::items::Origin;
    let marker = json!({"owner":"a","kind":"question","state":{},"transfer":{
        "kind":"held","session":"one","recipient":"b","until":{"kind":"stage","track":"practice","at_least":1},"delivered":false
    }});
    let saved = serde_json::from_value::<Origin>(marker.clone())?;
    assert!(saved.valid());
    assert_eq!(saved.holder(), "a");
    assert_eq!(
        saved.annotation().as_deref(),
        Some("waiting question · a to b")
    );
    for (path, value) in [
        ("/owner", json!("b")),
        ("/state", json!({"frame":"open"})),
        ("/transfer/session", json!("")),
        ("/transfer/session", json!("é".repeat(65))),
        ("/transfer/recipient", json!("x/y")),
        ("/transfer/until/at_least", json!(0)),
        ("/transfer/until/track", json!("foreign words")),
    ] {
        let mut changed = marker.clone();
        *changed.pointer_mut(path).unwrap() = value;
        assert!(
            !serde_json::from_value::<Origin>(changed)?.valid(),
            "{path}"
        );
    }
    let mut shared = marker.clone();
    shared["transfer"]["wording"] = json!("secret");
    assert!(serde_json::from_value::<Origin>(shared).is_err());
    let mut linked = marker;
    linked["tie"] = json!({"subject":"person","name":"visitor","account":"known"});
    assert!(!serde_json::from_value::<Origin>(linked.clone())?.valid());
    linked.as_object_mut().unwrap().remove("transfer");
    let note = serde_json::from_value::<Origin>(linked.clone())?;
    assert!(note.valid());
    assert_eq!(note.annotation().as_deref(), Some("person visitor · known"));
    linked["tie"]["account"] = json!("absent");
    assert!(!serde_json::from_value::<Origin>(linked)?.valid());
    Ok(())
}
