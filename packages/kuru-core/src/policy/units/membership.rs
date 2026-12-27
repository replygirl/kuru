//! Only named, validated events can change the live roster. These values
//! never contain a private namespace, transcript or access grant.
use super::Units;
use crate::{Part, framework::screen_part_name, screen_dream_addition};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Set {
    Closed,
    #[default]
    KnownRoles,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    Active,
    Dormant,
    Excluded,
    Archived,
}

impl Standing {
    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Dormant => "dormant",
            Self::Excluded => "excluded",
            Self::Archived => "archived",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewPeer {
    pub name: String,
    pub role: String,
    pub instruction: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    Form {
        peer: NewPeer,
    },
    Divide {
        from: String,
        peer: NewPeer,
    },
    Succeed {
        from: [String; 2],
        peer: NewPeer,
    },
    Revise {
        id: String,
        name: Option<String>,
        role: Option<String>,
        standing: Option<Standing>,
    },
}

impl Change {
    pub fn origins(&self) -> &[String] {
        match self {
            Self::Divide { from, .. } => std::slice::from_ref(from),
            Self::Succeed { from, .. } => from,
            Self::Form { .. } | Self::Revise { .. } => &[],
        }
    }

    pub fn addition(&self) -> Option<&NewPeer> {
        match self {
            Self::Form { peer } | Self::Divide { peer, .. } | Self::Succeed { peer, .. } => {
                Some(peer)
            }
            Self::Revise { .. } => None,
        }
    }
}

/// Require a recurring public proposal before forming a new position.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicOrigin {
    pub role: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roster {
    #[serde(default)]
    pub set: Set,
    #[serde(default)]
    pub events: BTreeMap<String, Vec<Change>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_origin: Option<PublicOrigin>,
}

impl Roster {
    pub fn screen_role(&self, role: &str, seeds: &[Part]) -> Result<()> {
        if !seeds.iter().any(|part| part.role == role) {
            ensure!(
                self.set == Set::Open,
                "new parts must use an existing framework role"
            );
            screen_part_name(role, &[], None).context("inadmissible new role")?;
        }
        Ok(())
    }

    pub fn screen_name(&self, name: &str, parts: &[Part], id: &str) -> Result<()> {
        screen_part_name(name, parts, Some(id))
    }

    pub fn origins_for<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a str> {
        self.events.iter().filter_map(move |(cause, changes)| {
            changes
                .iter()
                .any(|c| c.origins().iter().any(|origin| origin == id))
                .then_some(cause.as_str())
        })
    }
}

impl Units {
    pub(crate) fn validate_roster(&self, seeds: &[Part], limit: usize) -> Result<()> {
        let roster = &self.roster;
        if let Some(origin) = &roster.public_origin {
            let voices = self.peers(seeds);
            ensure!(
                roster.set != Set::Closed
                    && voices.len() >= 2
                    && voices.iter().any(|p| p.role == origin.role),
                "public origin needs a voiced role and two voices in a roster that permits additions"
            );
        }
        ensure!(roster.events.len() <= 64, "at most 64 named unit events");
        for (cause, changes) in &roster.events {
            ensure!(
                !cause.is_empty()
                    && cause.len() <= 64
                    && cause
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
                "unit event needs a short command name"
            );
            ensure!(
                !changes.is_empty() && changes.len() <= limit,
                "{cause} needs one to {limit} changes"
            );
            let mut affected = BTreeSet::new();
            let mut names = seeds.to_vec();
            for change in changes {
                if let Some(peer) = change.addition() {
                    ensure!(
                        roster.set != Set::Closed,
                        "{cause} cannot form a peer in a closed set"
                    );
                    ensure!(
                        roster.public_origin.is_none(),
                        "{cause} cannot form a position without its required public origin"
                    );
                    for id in change.origins() {
                        ensure!(
                            self.voiced(id)
                                && seeds.iter().any(|p| &p.id == id)
                                && affected.insert(id),
                            "{cause} requires distinct voiced origins"
                        );
                    }
                    roster
                        .screen_role(&peer.role, seeds)
                        .with_context(|| cause.clone())?;
                    let instruction = screen_dream_addition(&peer.name, &peer.instruction, &names)
                        .with_context(|| cause.clone())?;
                    names.push(Part {
                        id: String::new(),
                        name: peer.name.clone(),
                        role: peer.role.clone(),
                        instruction,
                        active: true,
                    });
                } else if let Change::Revise {
                    id,
                    name,
                    role,
                    standing,
                } = change
                {
                    ensure!(affected.insert(id), "{cause} repeats a unit");
                    let index = seeds
                        .iter()
                        .position(|p| &p.id == id)
                        .with_context(|| format!("{cause} has an unknown unit"))?;
                    ensure!(
                        name.is_some() || role.is_some() || standing.is_some(),
                        "{cause} needs a changed attribute"
                    );
                    ensure!(
                        roster.set != Set::Closed || *standing != Some(Standing::Archived),
                        "{cause} cannot retire a closed member"
                    );
                    if let Some(role) = role {
                        roster
                            .screen_role(role, seeds)
                            .with_context(|| cause.clone())?;
                    }
                    if let Some(name) = name {
                        roster
                            .screen_name(name, &names, id)
                            .with_context(|| cause.clone())?;
                        names[index].name.clone_from(name);
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::declaration::{ModeDeclaration, Statement};
    use crate::{Mode, ModeProfile};
    use serde_json::{Value, json};

    fn declaration(value: Value) -> ModeDeclaration {
        let mut mode = ModeDeclaration::empty(Mode::Ifs);
        mode.statements
            .insert("units.roster".into(), Statement::Value(value));
        mode
    }

    #[test]
    fn public_origins_bind_a_real_role_and_exclude_alternate_additions() -> Result<()> {
        let rule = json!({"role":"manager"});
        let mode = declaration(json!({"public_origin":rule}));
        let decoded: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(&mode)?)?;
        let profile = decoded.resolve(16)?;
        assert_eq!(
            profile.units.roster.public_origin.as_ref().unwrap().role,
            "manager"
        );
        let ordinary = declaration(json!({})).resolve(16)?;
        assert_ne!(profile.version([0; 32]), ordinary.version([0; 32]));
        assert!(
            serde_json::to_value(ordinary.units.roster)?
                .get("public_origin")
                .is_none()
        );
        let addition = json!({"action":"form","peer":{"name":"Other","role":"manager","instruction":"Propose a check."}});
        for value in [
            json!({"public_origin":{"role":"unknown"}}),
            json!({"public_origin":{"role":"manager","copy":"notes"}}),
            json!({"public_origin":["manager"]}),
            json!({"public_origin":null}),
            json!(["open", {}, rule]),
            json!({"set":"closed","public_origin":rule}),
            json!({"public_origin":rule,"events":{"add":[addition]}}),
        ] {
            let err = declaration(value.clone()).resolve(16).err().unwrap();
            assert!(
                err.0.iter().any(|r| r.statement == "units.roster"),
                "{value}"
            );
        }
        let mut staged = mode;
        staged.statements.insert(
            "memory.development".into(),
            Statement::Value(json!([{"name":"test","subject":{"kind":"mode"},"steps":[
                {"when":{"kind":"completed-turns","minimum":2},"effects":[addition]}
            ]}])),
        );
        assert!(
            staged
                .resolve(16)
                .err()
                .unwrap()
                .to_string()
                .contains("public origin")
        );
        Ok(())
    }

    #[test]
    fn membership_round_trips_with_distinct_set_bounds_and_causes() -> Result<()> {
        let seeds = ModeProfile::builtin(Mode::Ifs).roles.seeds();
        let id = &seeds[1].id;
        for (kind, set) in [
            ("closed", Set::Closed),
            ("known_roles", Set::KnownRoles),
            ("open", Set::Open),
        ] {
            let mut value = json!({"set":kind, "events":{"pause":[{"action":"revise","id":id,"standing":"dormant"}]}});
            if set != Set::Closed {
                let role = if set == Set::Open {
                    "investigator"
                } else {
                    "manager"
                };
                value["events"]["divide"] = json!([{"action":"divide","from":id,"peer":{"name":"Observer","role":role,"instruction":"Seek concrete evidence."}}]);
            }
            let mode = declaration(value);
            let decoded: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(&mode)?)?;
            let profile = decoded.resolve(16)?;
            profile.validate(16)?;
            assert_eq!(profile.units.roster, mode.resolve(16)?.units.roster);
            assert_eq!(profile.units.roster.set, set);
            let offers = profile.units.roster.origins_for(id).collect::<Vec<_>>();
            if set == Set::Closed {
                assert!(offers.is_empty());
            } else {
                assert_eq!(offers, ["divide"]);
            }
        }
        let mut mode = ModeDeclaration::empty(Mode::Ifs);
        assert_eq!(mode.resolve(16)?.units.roster, Roster::default());
        mode.statements
            .insert("units.roster".into(), Statement::None);
        assert_eq!(mode.resolve(16)?.units.roster.set, Set::Closed);
        Ok(())
    }

    #[test]
    fn membership_refusals_identify_the_event_and_rule() {
        let seeds = ModeProfile::builtin(Mode::Ifs).roles.seeds();
        let id = &seeds[1].id;
        let peer = json!({"name":"Observer","role":"manager","instruction":"Examine a test."});
        let revise = json!({"action":"revise","id":id,"standing":"archived"});
        for (set, changes, reason) in [
            (
                "open",
                json!([{"action":"join_histories"}]),
                "private histories are never combined",
            ),
            (
                "open",
                json!([{"action":"succeed","peer":peer,"from":[id,id]}]),
                "distinct voiced",
            ),
            ("closed", json!([{"action":"form","peer":peer}]), "closed"),
            ("closed", json!([revise]), "closed"),
            ("open", json!([revise, revise]), "repeats"),
            (
                "open",
                json!([{"action":"revise","id":"other","name":"New"}]),
                "unknown unit",
            ),
            (
                "open",
                json!([{"action":"revise","id":id,"name":"System"}]),
                "reserved voice",
            ),
            (
                "known_roles",
                json!([{"action":"revise","id":id,"role":"investigator"}]),
                "existing framework role",
            ),
            (
                "open",
                json!([{"action":"revise","id":id,"role":"a\nb"}]),
                "concealed",
            ),
            (
                "open",
                json!([{"action":"form","peer":{"name":"Observer","role":"manager","instruction":"\u{200b}"}}]),
                "concealed",
            ),
            (
                "open",
                json!([{"action":"revise","id":id}]),
                "changed attribute",
            ),
        ] {
            let mode = declaration(json!({"set":set, "events":{"repair":changes}}));
            let errors = mode.resolve(16).err().unwrap();
            assert!(
                errors.0.iter().any(|r| r.statement == "units.roster"
                    && r.reason.contains("repair")
                    && r.reason.contains(reason)
                    && r.rule
                        == if reason.starts_with("private") {
                            "runtime.isolation"
                        } else {
                            "runtime.membership"
                        }),
                "{errors}"
            );
        }
    }
}
