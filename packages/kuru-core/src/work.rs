//! Work declarations are data. Only the runtime can admit an action,
//! issue a request or change a workspace.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WorkPolicy {
    pub order: TurnOrder,
    pub workspace: WorkspaceTools,
    pub handoffs: Handoffs,
    #[serde(skip_serializing_if = "WorkerLimits::is_default")]
    pub workers: WorkerLimits,
    pub results: WorkResults,
    pub speaker_inputs: SpeakerInputs,
    pub background_results: BackgroundAccess,
    pub background_takeover: BackgroundAccess,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnOrder {
    #[default]
    DeliberateThenSpeak,
    /// Select from the admitted recipients without collecting drafts.
    Direct,
}

/// No identity or role selector. A named tool holder cannot be represented.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceTools {
    #[default]
    EveryPart,
    None,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Handoffs {
    None,
    #[default]
    Parts,
    Workers,
    /// Relative weights, independent of the size of either pool.
    Mixed {
        parts: u16,
        workers: u16,
    },
}

impl Handoffs {
    pub(crate) fn validate(self) -> Result<()> {
        if let Handoffs::Mixed { parts, workers } = self {
            ensure!(
                parts > 0 && workers > 0,
                "work.handoffs.mixed requires positive weights"
            );
        }
        Ok(())
    }

    /// Maximum admitted handoffs to (parts, workers). Both still draw from
    /// the one turn allowance. With a single slot either route can use it.
    pub fn ceilings(self, tool_cap: usize) -> (usize, usize) {
        match self {
            Self::None => (0, 0),
            Self::Parts => (tool_cap, 0),
            Self::Workers => (0, tool_cap),
            Self::Mixed { parts, workers } if parts > 0 && workers > 0 => {
                let total = u128::from(parts) + u128::from(workers);
                let share =
                    |weight: u16| (tool_cap as u128 * u128::from(weight)).div_ceil(total) as usize;
                (share(parts), share(workers))
            }
            Self::Mixed { .. } => (0, 0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkResults {
    #[default]
    Requester,
    Speaker,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeakerInputs {
    None,
    #[default]
    OwnOrMembers,
    /// Each deliberator is told that the contribution will be shared.
    AllContributions,
}

/// Controls the access of other peers to a live session's command.
/// This declaration alone never starts or transfers a process.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundAccess {
    #[default]
    InitiatorOnly,
    ActivePeers,
}

/// Narrow an allowed delegation tree. Only Handoffs grants a destination.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkerLimits {
    pub depth: u8,
    pub fan_out: u8,
}

impl Default for WorkerLimits {
    fn default() -> Self {
        Self {
            depth: 3,
            fan_out: 4,
        }
    }
}

impl WorkerLimits {
    // Keep implicit runtime limits out of existing serialized declarations.
    fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub(crate) fn validate(self) -> Result<()> {
        let cap = Self::default();
        ensure!(
            (1..=cap.depth).contains(&self.depth) && (1..=cap.fan_out).contains(&self.fan_out),
            "work.workers requires depth 1–{} and fan_out 1–{}",
            cap.depth,
            cap.fan_out
        );
        Ok(())
    }
}

impl WorkPolicy {
    pub fn validate(self) -> Result<()> {
        self.handoffs.validate()?;
        self.workers.validate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Mode, ModeProfile};
    use serde_json::json;

    #[test]
    fn work_defaults_are_symmetric_and_other_declarations_are_independent() {
        let defaults = WorkPolicy::default();
        assert_eq!(serde_json::from_str::<WorkPolicy>("{}").unwrap(), defaults);
        assert_eq!(defaults.workspace, WorkspaceTools::EveryPart);
        assert_eq!(defaults.handoffs, Handoffs::Parts);
        assert_eq!(defaults.results, WorkResults::Requester);
        for mode in Mode::ALL {
            assert_eq!(ModeProfile::builtin(mode).work, defaults);
        }
        let value = json!({
            "order":"direct", "workspace":"none", "handoffs":"none",
            "results":"speaker", "speaker_inputs":"all_contributions",
            "background_results":"active_peers", "background_takeover":"initiator_only"
        });
        let work = serde_json::from_value::<WorkPolicy>(value.clone()).unwrap();
        work.validate().unwrap();
        assert_eq!(serde_json::to_value(work).unwrap(), value);
        assert_eq!(
            serde_json::from_value::<WorkPolicy>(json!({"speaker_inputs":"none"})).unwrap(),
            WorkPolicy {
                speaker_inputs: SpeakerInputs::None,
                ..defaults
            }
        );
    }

    #[test]
    fn worker_limits_belong_to_the_declaration_but_cannot_grant_workers() -> anyhow::Result<()> {
        use crate::declaration::{ModeDeclaration, Statement};
        let mut mode = ModeDeclaration::empty(Mode::Ifs);
        let base = mode.resolve(32)?;
        assert_eq!(
            base.work.workers,
            WorkerLimits {
                depth: 3,
                fan_out: 4
            }
        );
        let limits = json!({"depth":2,"fan_out":1});
        mode.statements
            .insert("work.workers".into(), Statement::Value(limits.clone()));
        let narrow = mode.resolve(32)?;
        assert_eq!(narrow.work.handoffs, Handoffs::Parts);
        assert_eq!(serde_json::to_value(narrow.work)?["workers"], limits);
        assert_ne!(base.version([0; 32]), narrow.version([0; 32]));
        mode.statements
            .insert("work.handoffs".into(), Statement::Value(json!("workers")));
        let round_trip: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(&mode)?)?;
        let work = round_trip.resolve(32)?.work;
        assert_eq!(work.handoffs, Handoffs::Workers);
        assert_eq!(
            work.workers,
            WorkerLimits {
                depth: 2,
                fan_out: 1
            }
        );
        for invalid in [
            json!({"depth":4,"fan_out":1}),
            json!({"depth":1,"fan_out":5}),
            json!({"depth":0,"fan_out":3}),
            json!({"depth":2,"fan_out":0}),
            json!({"depth":1,"fan_out":2,"part":"self"}),
            json!([1, 2]),
        ] {
            mode.statements
                .insert("work.workers".into(), Statement::Value(invalid));
            let errors = mode.resolve(32).err().expect("refuse invalid limits");
            assert!(
                errors
                    .0
                    .iter()
                    .any(|refusal| refusal.statement == "work.workers"
                        && refusal.rule == "runtime.worker_limits")
            );
        }
        Ok(())
    }

    #[test]
    fn declarations_cannot_name_a_supervisor_or_exclusive_tool_holder() {
        for value in [
            json!({"supervisor":"self"}),
            json!({"workspace":"speaker_only"}),
            json!({"workspace":{"only":"self"}}),
            json!({"handoffs":{"mixed":{"parts":1,"workers":1,"owner":"self"}}}),
        ] {
            assert!(serde_json::from_value::<WorkPolicy>(value).is_err());
        }
    }

    #[test]
    fn handoff_weights_bound_each_destination_and_admit_a_single_slot() {
        let mut profile = ModeProfile::builtin(Mode::Ifs);
        for preference in [json!("workers"), json!({"mixed":{"parts":1,"workers":7}})] {
            profile.work.handoffs = serde_json::from_value(preference.clone()).unwrap();
            assert_eq!(
                serde_json::to_value(profile.work.handoffs).unwrap(),
                preference
            );
            profile.validate(128).unwrap();
        }
        assert_eq!(Handoffs::None.ceilings(8), (0, 0));
        assert_eq!(Handoffs::Parts.ceilings(8), (8, 0));
        assert_eq!(Handoffs::Workers.ceilings(8), (0, 8));
        assert_eq!(profile.work.handoffs.ceilings(1), (1, 1));
        assert_eq!(profile.work.handoffs.ceilings(8), (1, 7));
        assert_eq!(profile.work.handoffs.ceilings(9), (2, 8));
        profile.work.handoffs = Handoffs::Mixed {
            parts: 0,
            workers: 1,
        };
        assert!(
            profile
                .validate(128)
                .unwrap_err()
                .to_string()
                .contains("positive weights")
        );
    }
}
