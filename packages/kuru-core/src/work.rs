//! Work declarations are data. Only the runtime can admit an action,
//! issue a request or change a workspace.
use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WorkPolicy {
    pub order: TurnOrder,
    pub workspace: WorkspaceTools,
    pub handoffs: Handoffs,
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

/// Controls the access of other peers to a future background command.
/// This declaration alone never starts or transfers a process.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundAccess {
    #[default]
    InitiatorOnly,
    ActivePeers,
}

impl WorkPolicy {
    pub fn validate(self) -> Result<()> {
        match self.handoffs {
            Handoffs::None | Handoffs::Parts => return Ok(()),
            Handoffs::Workers => {}
            Handoffs::Mixed { parts, workers } => {
                ensure!(
                    parts > 0 && workers > 0,
                    "work.handoffs.mixed requires positive weights"
                );
            }
        }
        bail!("work.handoffs requests unavailable workers")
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
    fn retained_worker_preference_is_refused_before_activation() {
        let mut profile = ModeProfile::builtin(Mode::Ifs);
        for preference in [json!("workers"), json!({"mixed":{"parts":1,"workers":7}})] {
            profile.work.handoffs = serde_json::from_value(preference.clone()).unwrap();
            assert_eq!(
                serde_json::to_value(profile.work.handoffs).unwrap(),
                preference
            );
            let error = profile.validate(128).unwrap_err().to_string();
            assert!(error.contains("work.handoffs") && error.contains("unavailable workers"));
        }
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
