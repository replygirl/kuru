//! Checked, modeled input for a whole turn. No actor owns a condition and
//! only a local, explicit command can revise the persisted values.
use super::*;
use kuru_core::{
    condition::{Ability, Conditions, Level, Reading, Sample, Scope, Zone},
    opening::{MAX_CUES, Observation},
    visibility::identifier,
};

/// A result retains the original requirements. Later pages use the same
/// rules as a new offer, without storing arguments or replaying the call.
pub(crate) fn tool_abilities(name: &str) -> &'static [Ability] {
    match name {
        "peer_send" | "peer_work" | "delegate" | "exchange" | "ask_consent"
        | "withdraw_consent" => &[Ability::Message],
        "pass_carried" => &[Ability::Message, Ability::Remember],
        "release_carried" => &[Ability::Remember],
        "joint_bid" | "end_conflict" => &[Ability::Relate, Ability::Message],
        "a2a_send" => &[Ability::Message, Ability::Workspace],
        "relate" => &[Ability::Relate],
        "remember"
        | "remember_profile"
        | "revise_note"
        | "record_finding"
        | tool_results::SEARCH => &[Ability::Remember],
        _ if !is_cognitive(name) => &[Ability::Workspace],
        _ => &[Ability::Tools],
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Inputs {
    signals: BTreeMap<String, Sample>,
    /// One-based revision of each signal (store versions start at zero).
    /// Reapplying an identical signal counts as a distinct release event.
    supplied: BTreeMap<String, u64>,
    frame: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ConditionNotice {
    Task {
        cue: u8,
        observed: Option<Observation>,
    },
    Signal {
        reading: Reading,
    },
    Zone {
        quantity: String,
        level: f64,
        zone: Zone,
        scope: Scope,
    },
    Frame {
        name: String,
        disclosed: bool,
        scope: Scope,
    },
    Pace {
        prior: f64,
        input: Option<f64>,
        level: Level,
        withheld: bool,
        threshold: f64,
    },
}

impl ConditionNotice {
    pub(crate) fn valid(&self, actor: &str) -> bool {
        let bounded = |v: f64| (-1e6..=1e6).contains(&v);
        let normalized = |v: f64| (0.0..=1.0).contains(&v);
        match self {
            Self::Task { cue, observed } => {
                (1..=MAX_CUES).contains(&usize::from(*cue))
                    && if observed.is_none() {
                        actor == "pool"
                    } else {
                        actor != "pool" && identifier(actor)
                    }
            }
            Self::Signal { reading } => {
                actor == "pool"
                    && identifier(&reading.name)
                    && normalized(reading.raw)
                    && normalized(reading.confidence)
                    && bounded(reading.estimate)
            }
            Self::Zone {
                quantity,
                level,
                zone,
                ..
            } => {
                actor == "pool"
                    && identifier(quantity)
                    && identifier(&zone.name)
                    && bounded(*level)
                    && bounded(zone.from)
                    && *level >= zone.from
            }
            Self::Frame { name, .. } => actor == "pool" && identifier(name),
            Self::Pace {
                prior,
                input,
                level,
                threshold,
                ..
            } => {
                identifier(actor)
                    && normalized(*prior)
                    && normalized(level.value)
                    && normalized(*threshold)
                    && input.is_none_or(normalized)
            }
        }
    }

    pub fn summary(&self) -> String {
        match self {
            Self::Task { cue, observed } => {
                let cause = match observed {
                    None => "current request",
                    Some(Observation::Checked) => "successful check",
                    Some(Observation::Blocked) => "blocked check",
                };
                format!("Task cue {cue} · {cause}")
            }
            Self::Signal { reading: r } => format!(
                "Modeled {:?} · {}{} · input {:.3} · estimate {:.3} · confidence {:.3}",
                r.source,
                r.name,
                if r.ambient { " (ambient)" } else { "" },
                r.raw,
                r.estimate,
                r.confidence
            ),
            Self::Zone {
                quantity,
                level,
                zone,
                scope,
            } => {
                let mut line = format!(
                    "{quantity} {level:.3} · {} from {:.3} · {scope:?}",
                    zone.name, zone.from
                );
                if let Some(limit) = zone.limit {
                    line.push_str(&format!(" · up to {limit} deliberating"));
                }
                for ability in &zone.withhold {
                    line.push_str(&format!(" · no {ability:?}"));
                }
                line
            }
            Self::Frame {
                name,
                disclosed,
                scope,
            } => format!(
                "Frame {name} · {scope:?} · {}",
                if *disclosed {
                    "named to peers"
                } else {
                    "name hidden from peers"
                }
            ),
            Self::Pace {
                prior,
                level,
                withheld,
                threshold,
                ..
            } => format!(
                "Activation {prior:.3} → {:.3} · threshold {threshold:.3}{}",
                level.value,
                if level.held {
                    " · held"
                } else if *withheld {
                    " · held back"
                } else {
                    ""
                }
            ),
        }
    }
}

pub enum ConditionInput {
    Signal { name: String, sample: Sample },
    Frame(String),
    Reset,
}

/// Snapshot retained until the turn ends, including peer work and tool
/// continuations. Neither observations nor hidden frame names are prompts.
pub(super) struct Snapshot {
    inputs: Inputs,
    notices: Vec<ConditionNotice>,
}

impl Snapshot {
    fn checked(rules: &Conditions, inputs: Inputs) -> Result<Self> {
        let notices = Self::notices(rules, &inputs).with_context(|| {
            let scope = match rules.scope {
                Scope::Session => "this session",
                Scope::Shared => "all sessions using this mode in the project",
            };
            format!("Saved condition inputs no longer match this mode. Use /condition reset to restore defaults for {scope}.")
        })?;
        Ok(Self { inputs, notices })
    }

    fn notices(rules: &Conditions, inputs: &Inputs) -> Result<Vec<ConditionNotice>> {
        let mut notices = Vec::new();
        if let Some(quantity) = &rules.quantity {
            let (level, zone, readings) = quantity.evaluate(&inputs.signals)?;
            notices.extend(
                readings
                    .into_iter()
                    .map(|reading| ConditionNotice::Signal { reading }),
            );
            notices.push(ConditionNotice::Zone {
                quantity: quantity.name.clone(),
                level,
                zone: zone.clone(),
                scope: rules.scope,
            });
        } else {
            ensure!(
                inputs.signals.is_empty(),
                "saved signals have no declaration"
            );
        }
        if let Some(frames) = &rules.frames {
            let name = inputs.frame.as_ref().unwrap_or(&frames.initial);
            ensure!(
                frames.choices.contains_key(name) && (inputs.frame.is_none() || frames.revisable),
                "saved frame is unavailable"
            );
            notices.push(ConditionNotice::Frame {
                name: name.clone(),
                disclosed: frames.disclosed,
                scope: rules.scope,
            });
        } else {
            ensure!(inputs.frame.is_none(), "saved frame has no declaration");
        }
        Ok(notices)
    }

    pub(super) fn zone(&self) -> Option<&Zone> {
        self.notices.iter().rev().find_map(|notice| match notice {
            ConditionNotice::Zone { zone, .. } => Some(zone),
            _ => None,
        })
    }
}

impl Harness {
    fn condition_key(&self) -> String {
        let suffix = match self.profile.conditions.scope {
            Scope::Session => format!("session/{}", self.session.id),
            Scope::Shared => "shared".to_owned(),
        };
        format!("{}/{}/condition/{suffix}", self.scope, self.profile.mode)
    }

    async fn condition_inputs(&self) -> Result<(Inputs, StateExpectation)> {
        self.condition_inputs_on(&self.memory).await
    }

    async fn condition_inputs_on(
        &self,
        memory: &MemoryStore,
    ) -> Result<(Inputs, StateExpectation)> {
        let Some(row) = memory.get_versioned(&self.condition_key()).await? else {
            return Ok((Inputs::default(), StateExpectation::Absent));
        };
        // A reset can outlive a declaration, but must still recognize the
        // record. Struct deserialization alone also accepts positional arrays.
        ensure!(
            row.value
                .get("signals")
                .and_then(Value::as_object)
                .is_some_and(|signals| signals.values().all(Value::is_object)),
            "invalid saved condition inputs"
        );
        let inputs: Inputs = serde_json::from_value(row.value)
            .map_err(|_| anyhow::anyhow!("invalid saved condition inputs"))?;
        ensure!(
            inputs.frame.as_deref().is_none_or(identifier)
                && inputs
                    .signals
                    .iter()
                    .all(|(name, sample)| identifier(name) && sample.valid()),
            "invalid saved condition inputs"
        );
        ensure!(
            inputs.signals.keys().eq(inputs.supplied.keys())
                && inputs.supplied.values().all(|v| *v > 0),
            "invalid saved signal history"
        );
        ensure!(
            inputs
                .supplied
                .values()
                .all(|v| *v <= row.version.saturating_add(1)),
            "signal refers to a future condition version"
        );
        Ok((inputs, StateExpectation::Version(row.version)))
    }

    /// Reuse the admitted snapshot through continuations. Outside a turn
    /// (including a dream), take the condition from the selected view.
    pub(super) async fn item_state(
        &self,
        memory: &MemoryStore,
        phase: ActorPhase,
    ) -> Result<kuru_core::items::State> {
        let mut state = kuru_core::items::State {
            active: self
                .topology
                .parts
                .iter()
                .filter(|p| p.active)
                .map(|p| (p.id.clone(), true))
                .collect(),
            ..Default::default()
        };
        let rules = &self.profile.conditions;
        if !rules.has_inputs() {
            return Ok(state);
        }
        let current;
        let snapshot = if phase != ActorPhase::Dream && self.active_turn.load(Ordering::Acquire) {
            self.activation
                .condition
                .as_deref()
                .context("missing admitted conditions")?
        } else {
            current = Snapshot::checked(rules, self.condition_inputs_on(memory).await?.0)?;
            &current
        };
        state.supplied.clone_from(&snapshot.inputs.supplied);
        if rules.scope == Scope::Session {
            state.session = Some(self.session.id.clone());
        }
        for notice in &snapshot.notices {
            match notice {
                ConditionNotice::Zone { level, zone, .. } => {
                    state.level =
                        Some(serde_json::Number::from_f64(*level).context("invalid item level")?);
                    state.zone = Some(zone.name.clone());
                }
                ConditionNotice::Frame { name, .. } => state.frame = Some(name.clone()),
                _ => {}
            }
        }
        Ok(state)
    }

    pub fn condition_rules(&self) -> &Conditions {
        &self.profile.conditions
    }

    pub async fn condition(&self) -> Result<Vec<ConditionNotice>> {
        let rules = &self.profile.conditions;
        if !rules.has_inputs() {
            return Ok(Vec::new());
        }
        Ok(Snapshot::checked(rules, self.condition_inputs().await?.0)?.notices)
    }

    pub async fn change_condition(
        &mut self,
        input: ConditionInput,
    ) -> Result<Vec<ConditionNotice>> {
        self.reconcile_with_refresh(false).await?;
        let rules = &self.profile.conditions;
        ensure!(rules.has_inputs(), "this mode has no condition inputs");
        let (mut next, expected) = self.condition_inputs().await?;
        match input {
            ConditionInput::Reset => next = Inputs::default(),
            ConditionInput::Signal { name, sample } => {
                ensure!(
                    rules
                        .quantity
                        .as_ref()
                        .is_some_and(|q| q.signals.contains_key(&name)),
                    "unknown condition signal"
                );
                ensure!(
                    sample.valid(),
                    "signal value and confidence must be between 0 and 1"
                );
                let version = match expected {
                    StateExpectation::Absent => 1,
                    StateExpectation::Version(v) => {
                        v.checked_add(2).context("condition version exhausted")?
                    }
                };
                next.supplied.insert(name.clone(), version);
                next.signals.insert(name, sample);
            }
            ConditionInput::Frame(name) => {
                let frames = rules.frames.as_ref().context("this mode has no frame")?;
                ensure!(frames.revisable, "this mode has a fixed frame");
                ensure!(
                    frames.choices.contains_key(&name),
                    "unknown condition frame"
                );
                next.frame = Some(name);
            }
        }
        let result = Snapshot::checked(rules, next)?;
        let key = self.condition_key();
        self.memory
            .put_many_conditional(
                &[(key.clone(), expected)],
                &[(key, serde_json::to_value(&result.inputs)?)],
            )
            .await?;
        for notice in &result.notices {
            self.emit_event(Event::Condition {
                actor: "pool".into(),
                notice: notice.clone(),
            });
        }
        Ok(result.notices)
    }

    pub(super) async fn admit_condition(&mut self, cancellation: &CancellationToken) -> Result<()> {
        let rules = &self.profile.conditions;
        let (inputs, _) = cancellation.wait(self.condition_inputs()).await?;
        let snapshot = Snapshot::checked(rules, inputs)?;
        for notice in &snapshot.notices {
            self.emit_event(Event::Condition {
                actor: "pool".into(),
                notice: notice.clone(),
            });
        }
        self.activation.condition = Some(Box::new(snapshot));
        Ok(())
    }

    pub(super) fn zone(&self) -> Option<&Zone> {
        self.activation
            .condition
            .as_deref()
            .and_then(Snapshot::zone)
    }

    pub(super) fn withheld(&self, ability: Ability) -> bool {
        self.zone().is_some_and(|zone| {
            zone.withhold.contains(&Ability::Tools) || zone.withhold.contains(&ability)
        })
    }
    pub(super) fn turn_tools<'a>(
        &self,
        actor: &str,
        catalog: &'a [ToolSpec],
        deliberating: bool,
    ) -> std::borrow::Cow<'a, [ToolSpec]> {
        let mut offered = self.finding_tools(actor, catalog, false);
        if deliberating && let Some(tool) = self.joint_tool(actor) {
            offered.to_mut().push(tool);
        }
        if deliberating && let Some(tool) = self.exchange_tool(actor) {
            offered.to_mut().push(tool);
        }
        if !self.profile.memory.carried().is_empty() && !self.is_carrier(actor) {
            offered
                .to_mut()
                .retain(|tool| !matches!(tool.name.as_str(), "pass_carried" | "release_carried"));
        }
        if let Some(zone) = self.zone()
            && !zone.withhold.is_empty()
        {
            offered.to_mut().retain(|tool| self.allows_tool(&tool.name));
        }
        offered
    }

    fn allows_tool(&self, name: &str) -> bool {
        tool_abilities(name)
            .iter()
            .all(|ability| !self.withheld(*ability))
    }

    /// Framing accompanies the request. The identity, user and peer
    /// messages never pass through a rewrite or an interpretation step.
    pub(super) fn frame_cue(&self) -> Result<Option<String>> {
        let (Some(frames), Some(snapshot)) =
            (&self.profile.conditions.frames, &self.activation.condition)
        else {
            return Ok(None);
        };
        let name = snapshot.inputs.frame.as_ref().unwrap_or(&frames.initial);
        let cue = frames.choices.get(name).context("unavailable frame")?;
        Ok(Some(prompts::frame(name, cue, frames.disclosed)))
    }

    pub(super) fn paced_level(
        &self,
        id: &str,
        input: Option<f64>,
        withheld: bool,
    ) -> Option<Level> {
        let pace = self.profile.conditions.pace.get(id)?;
        let previous = self.session.paced.get(id).copied();
        let release = pace
            .hold
            .as_ref()
            .and_then(|hold| {
                self.activation
                    .condition
                    .as_ref()?
                    .inputs
                    .supplied
                    .get(&hold.until_signal)
            })
            .copied()
            // After a reset, keep a hold until the person supplies its signal.
            .or_else(|| {
                previous
                    .filter(|level| level.held && pace.hold.is_some())
                    .map(|level| level.release)
            })
            .unwrap_or_default();
        Some(pace.tick(previous, input, withheld, release))
    }

    pub(super) fn settle_pace(
        &self,
        session: &mut Session,
        eligible: &BTreeSet<String>,
        plan: &participation::Plan,
        speaker: &str,
    ) {
        let rules = &self.profile.conditions.pace;
        session.paced.retain(|id, _| rules.contains_key(id));
        for (id, pace) in rules {
            if !eligible.contains(id) {
                continue;
            }
            // A person choosing one voice did not ask the mode to hold
            // anyone back. Unaddressed peers take their usual idle tick.
            let withheld = !plan.addressed && !plan.asked.contains(id) && id != speaker;
            let input = self.raw_activation(id, plan.asked.contains(id));
            let Some(level) = self.paced_level(id, input, withheld) else {
                continue;
            };
            let prior = session
                .paced
                .insert(id.clone(), level)
                .map_or(pace.baseline, |l| l.value);
            self.emit_event(Event::Condition {
                actor: id.clone(),
                notice: ConditionNotice::Pace {
                    prior,
                    input,
                    level,
                    withheld,
                    threshold: pace.threshold,
                },
            });
        }
    }
}
