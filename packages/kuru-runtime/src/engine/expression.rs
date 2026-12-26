//! Presentation is derived after selection. Only the last public answer
//! and deliberately shared contributions can cross a peer boundary.
use super::*;
use kuru_core::{
    condition::Ability,
    expression::{Face, Influence, Voice, Wearing},
    units::Effect,
    visibility::identifier,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Showing {
    pub face: Face,
    pub wearing: Wearing,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExpressionNotice {
    Influence {
        influence: Influence,
        degree: f64,
        effect: Effect,
    },
    Voice {
        voice: Option<Voice>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        names: BTreeMap<String, String>,
        showing: Option<Showing>,
        reported: Option<f64>,
        /// The other speaker of an exchange gave no public words.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        unanswered: bool,
    },
}

// Snapshot only the public names in the label. A later rename or retirement
// cannot change a historical reply. Use the stable ID for ambiguous punctuation.
fn public_name(name: &str) -> bool {
    name.trim() == name
        && !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || " -_’'".contains(c))
}

impl ExpressionNotice {
    pub(crate) fn valid(&self, actor: &str) -> bool {
        if !identifier(actor) {
            return false;
        }
        let normalized = |x: f64| (0.0..=1.0).contains(&x);
        match self {
            Self::Influence {
                influence,
                degree,
                effect,
            } => {
                influence.valid()
                    && normalized(*degree)
                    && identifier(effect.target())
                    && actor != effect.target()
            }
            Self::Voice {
                voice,
                names,
                showing,
                reported,
                unanswered,
            } => {
                names.iter().all(|(id, name)| {
                    public_name(name)
                        && (id == actor || voice.as_ref().is_some_and(|v| v.members().contains(id)))
                }) && (voice.is_some() || showing.is_some())
                    && (!unanswered || matches!(voice, Some(Voice::Exchange { .. })))
                    && voice
                        .as_ref()
                        .is_none_or(|v| v.checked_for(actor, |_| true))
                    && showing
                        .as_ref()
                        .is_none_or(|s| s.wearing != Wearing::Off && s.face.valid())
                    && reported.is_none_or(normalized)
            }
        }
    }

    pub fn public_label(&self, actor: &str) -> Option<String> {
        let Self::Voice {
            voice,
            showing,
            names,
            unanswered,
            ..
        } = self
        else {
            return None;
        };
        let name = |id: &str| names.get(id).cloned().unwrap_or_else(|| id.to_owned());
        let mut label = match voice {
            Some(Voice::Exchange { with }) if *unanswered => {
                format!("{} · no reply from {}", name(actor), name(with))
            }
            Some(form) => form.label_with(actor, name),
            None => name(actor),
        };
        if let Some(showing) = showing {
            label.push_str(&format!(" · face {}", showing.face.name));
        }
        Some(label)
    }

    pub fn summary(&self, actor: &str) -> String {
        match self {
            Self::Influence {
                influence,
                degree,
                effect,
            } => {
                let action = match effect {
                    Effect::Raise(_) => "raises",
                    Effect::Dampen(_) => "dampens",
                };
                let mut text = format!(
                    "{actor} · {} {degree:.3} · {action} {}",
                    influence.label(),
                    effect.target()
                );
                if let Influence::Image { description } = influence {
                    text.push_str(" · ");
                    text.push_str(description);
                }
                text
            }
            Self::Voice {
                showing, reported, ..
            } => {
                let mut line = self.public_label(actor).unwrap_or_default();
                if let Some(Showing { face, wearing }) = showing {
                    let stance = if *wearing == Wearing::Identified {
                        "taken as the whole"
                    } else {
                        "worn"
                    };
                    line.push_str(&format!(
                        " · {stance} · concealment {:.3} · outward {:.3}",
                        face.concealment, face.outward
                    ));
                    if let Some(level) = reported {
                        line.push_str(&format!(" · reported {level:.3}"));
                        if *level != face.outward {
                            line.push_str(" · differs");
                        }
                    } else {
                        line.push_str(" · no inner report");
                    }
                }
                line
            }
        }
    }
}

impl TurnOutput {
    pub fn speaking_label(&self) -> Option<String> {
        self.events.iter().rev().find_map(|event| match event {
            Event::Expression { actor, notice } if actor == &self.speaker => {
                notice.public_label(actor)
            }
            _ => None,
        })
    }

    pub fn drivers(&self) -> Vec<String> {
        let mut lines = vec![format!("Public speaker · {}", self.speaker)];
        for event in &self.events {
            match event {
                Event::Expression { actor, notice } => lines.push(notice.summary(actor)),
                Event::Condition { actor, notice } => {
                    lines.push(format!("{actor} · {}", notice.summary()))
                }
                Event::PeerWork { actor, route }
                    if route.recipient == self.speaker && actor != &self.speaker =>
                {
                    lines.push(if route.movement == WorkMovement::Omitted {
                        format!("{actor} · contribution to {} did not fit", route.recipient)
                    } else {
                        format!("{actor} · {:?} to {}", route.movement, route.recipient)
                    })
                }
                Event::SpeakerSelection {
                    actor,
                    evidence: Some(evidence),
                    ..
                } => lines.push(format!("{actor} · {}", evidence.rule)),
                _ => {}
            }
        }
        lines
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplyRef {
    id: String,
    mode: Mode,
}

impl Harness {
    fn presented_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.topology
            .parts
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.as_str())
            .filter(|name| public_name(name))
            .unwrap_or(id)
    }

    fn wearing(&self, id: &str, face: &Face) -> Wearing {
        self.session.faces.get(id).copied().unwrap_or(face.initial)
    }

    pub fn faces(&self) -> Vec<String> {
        self.profile
            .expression
            .faces
            .iter()
            .map(|(id, face)| {
                let state = match self.wearing(id, face) {
                    Wearing::Off => "off",
                    Wearing::Worn => "worn",
                    Wearing::Identified => "taken as the whole",
                };
                format!(
                    "{id} · {} · {state} · concealment {:.3} · outward {:.3}",
                    face.name, face.concealment, face.outward
                )
            })
            .collect()
    }

    pub async fn set_face(&mut self, id: &str, wearing: Wearing) -> Result<()> {
        self.reconcile_with_refresh(false).await?;
        let resolved = self.resolve(id)?;
        let id = resolved.as_str();
        let face = self
            .profile
            .expression
            .faces
            .get(id)
            .context("no declared face for that identity")?;
        ensure!(self.actors.contains_key(id), "that identity is inactive");
        if self.wearing(id, face) == wearing {
            return Ok(());
        }
        let mut next = self.session.clone();
        if wearing == face.initial {
            next.faces.remove(id);
        } else {
            next.faces.insert(id.to_owned(), wearing);
        }
        self.persist_state(self.config.clone(), self.topology.clone(), next, vec![])
            .await
    }

    // Kept beside the journal instead of copying it into every subsequent
    // session checkpoint. Every lookup is bound to the current session.
    fn reply_key(&self, number: usize) -> String {
        format!("{}/session/{}/reply/{number}", self.scope, self.session.id)
    }

    pub(super) fn index_reply(&self, session: &Session, turn: &str) -> Result<(String, Value)> {
        Ok((
            self.reply_key(session.turns),
            serde_json::to_value(ReplyRef {
                id: turn.to_owned(),
                mode: session.mode,
            })?,
        ))
    }

    async fn recorded_reply(&self, number: usize) -> Result<(Mode, TurnOutput)> {
        ensure!(
            number > 0 && number <= self.session.turns,
            "no such completed reply"
        );
        let value = self
            .memory
            .get(&self.reply_key(number))
            .await?
            .context("no recorded presentation for that reply")?;
        let reference: ReplyRef = serde_json::from_value(value)
            .map_err(|_| anyhow::anyhow!("invalid reply reference"))?;
        ensure!(
            !reference.id.is_empty() && reference.id.len() <= 256,
            "invalid reply reference"
        );
        let value = self
            .memory
            .get(&self.turn_journal_key(&reference.id))
            .await?
            .context("recorded reply is unavailable")?;
        let journal = decode_turn_journal(value)?;
        journal.validate(&reference.id)?;
        let reply = journal.output.context("reply is not settled")?;
        ensure!(
            reply.session == self.session.id,
            "reply belongs to another session"
        );
        Ok((reference.mode, project_turn_output(*reply)))
    }

    pub async fn reply_drivers(&self, number: Option<usize>) -> Result<Vec<String>> {
        let (_, output) = self
            .recorded_reply(number.unwrap_or(self.session.turns))
            .await?;
        Ok(output.drivers())
    }

    pub(super) fn expression_cue(
        &mut self,
        speaker: &str,
        addressed: bool,
    ) -> Result<Option<String>> {
        let rules = &self.profile.expression;
        self.activation.public_voice = None;
        let voice = rules.voices.get(speaker).map(|v| v.resolve(addressed));
        let showing = rules.faces.get(speaker).and_then(|face| {
            let wearing = self.wearing(speaker, face);
            (wearing != Wearing::Off).then(|| Showing {
                face: face.clone(),
                wearing,
            })
        });
        if voice.is_none() && showing.is_none() {
            return Ok(None);
        }
        let mut cues = Vec::new();
        if let Some(form) = &voice {
            ensure!(
                form.checked_for(speaker, |id| self
                    .actors
                    .get(id)
                    .is_some_and(Actor::available)),
                "a represented participant is unavailable"
            );
            match form {
                Voice::Whole {} | Voice::WhenAddressed {} => {}
                Voice::OnBehalf { of } => self.check_representation(of, speaker)?,
                Voice::Group { members } => {
                    for id in members.iter().filter(|m| m.as_str() != speaker) {
                        self.check_representation(id, speaker)?;
                    }
                }
                Voice::Exchange { with } => self.check_exchange(speaker, with)?,
            }
            let consent = &self.profile.interactions.consent;
            cues.push(match form {
                Voice::Exchange { with } if consent.contains_key(&Step::Contact) => {
                    prompts::exchange_with_consent(with)
                }
                _ => form.cue(),
            });
        }
        if let Some(Showing { face, wearing }) = &showing
            && let Some(cue) = face.cue(*wearing)
        {
            cues.push(cue);
        }
        let members = voice.as_ref().map(Voice::members).unwrap_or_default();
        let names = std::iter::once(speaker)
            .chain(members.iter().map(String::as_str))
            .filter_map(|id| {
                let name = self.presented_name(id);
                (id != name).then(|| (id.to_owned(), name.to_owned()))
            })
            .collect();
        self.activation.public_voice = Some(Box::new(ExpressionNotice::Voice {
            names,
            voice,
            showing,
            reported: None,
            unanswered: false,
        }));
        Ok(Some(cues.join("\n")))
    }

    /// Hold the second speaker's place while the first acts. The first
    /// speaker can still request consent before the handoff.
    pub(super) fn reserve_exchange(&self, plan: &mut participation::Plan) -> Result<()> {
        plan.reserve(match self.activation.public_voice.as_deref() {
            Some(ExpressionNotice::Voice {
                voice: Some(Voice::Exchange { with }),
                ..
            }) => Some(with),
            _ => None,
        })
    }

    /// The roster, conditions and routes can change while the first speaker
    /// acts, so both requests of an exchange depend on this.
    fn check_exchange(&self, speaker: &str, with: &str) -> Result<()> {
        ensure!(
            !self.withheld(Ability::Message),
            "a condition withheld the exchange"
        );
        ensure!(
            self.profile.units.voiced(with)
                && self.profile.eligible.allows(with, &self.topology.parts)
                && self.actors.get(with).is_some_and(Actor::available),
            "the other public speaker cannot join this turn"
        );
        self.check_representation(speaker, with)?;
        self.check_representation(with, speaker)
    }

    fn check_representation(&self, sender: &str, recipient: &str) -> Result<()> {
        let live = self.actors.keys().cloned().collect();
        self.checked_delivery(sender, recipient, &live)?;
        for (actor, peer) in [(recipient, sender), (sender, recipient)] {
            if let Some(rule) = self
                .profile
                .knowledge(actor, self.session.turns)
                .hidden(peer)
            {
                self.withhold(actor, "peer", rule);
                bail!("mode withheld the represented participant");
            }
        }
        ensure!(
            self.admit_flow(recipient, sender, Flow::Contribution) == Some(true),
            "mode withheld the represented participant"
        );
        Ok(())
    }

    pub(super) async fn present_reply(
        &mut self,
        speaker: &str,
        candidates: &BTreeSet<String>,
        actions: &mut dispatch::Dispatch<'_>,
        text: &mut String,
    ) -> Result<()> {
        for (id, influence) in &self.profile.expression.influences {
            let Some(unit) = self.profile.units.kinds.get(id) else {
                continue;
            };
            if !candidates.contains(unit.effect.target())
                || !self.topology.parts.iter().any(|p| p.active && &p.id == id)
            {
                continue;
            }
            self.emit_event(Event::Expression {
                actor: id.clone(),
                notice: Box::new(ExpressionNotice::Influence {
                    influence: influence.clone(),
                    degree: unit.degree,
                    effect: unit.effect.clone(),
                }),
            });
        }
        let Some(mut notice) = self.activation.public_voice.take() else {
            return Ok(());
        };
        if let ExpressionNotice::Voice {
            voice,
            reported,
            unanswered,
            ..
        } = notice.as_mut()
        {
            *reported = self.activation.reports.get(speaker).copied();
            if let Some(Voice::Exchange { with }) = voice
                && let Err(error) = self.exchange(speaker, with, actions, text).await
            {
                // As in deliberation, only a stopped turn or a write whose
                // outcome is unknown outranks work that is already complete.
                if turn_was_cancelled(&error)
                    || error.is::<crate::actor::AccountingFailure>()
                    || self.tool_batches.contains(with)?
                {
                    return Err(error);
                }
                self.emit_event(Event::Error {
                    actor: with.clone(),
                    detail: format!("{error:#}"),
                });
                *unanswered = true;
            }
        }
        if let Some(label) = notice.public_label(speaker) {
            text.insert_str(0, &format!("[{label}]\n"));
        }
        self.emit_event(Event::Expression {
            actor: speaker.into(),
            notice,
        });
        Ok(())
    }

    async fn exchange(
        &mut self,
        speaker: &str,
        with: &str,
        actions: &mut dispatch::Dispatch<'_>,
        text: &mut String,
    ) -> Result<()> {
        self.check_exchange(speaker, with)?;
        self.require_consent(speaker, with, Step::Contact)?;
        ensure!(
            text.len() <= crate::bus::MAX_PEER_BYTES,
            "first public response exceeds the exchange limit"
        );
        let line = json!({"speaker":speaker,"public_answer":text});
        actions
            .participation
            .join(self, with, crate::JoinCause::Exchange)?;
        let (response, _, _) = self
            .ask_in_controlled_with_progress(
                &self.memory,
                with,
                Some(actions.turn_id),
                vec![user(&line.to_string())],
                prompts::EXCHANGE,
                vec![],
                AskControl {
                    digest_only: false,
                    cancellation: actions.cancellation,
                    progress: None,
                    schema: None,
                    phase: ActorPhase::Speak,
                    operation_id: None,
                    public_input_override: actions.public_input_override,
                    topology: None,
                },
            )
            .await?;
        actions.charge(&response);
        let reply = response.text_projection();
        if !response.calls().is_empty() {
            // No tool was offered. An open proposal would block this
            // participant's next request.
            self.close_tool_batches(actions.turn_id).await?;
            bail!("expected public words for the exchange, not a tool call");
        }
        ensure!(
            !reply.trim().is_empty(),
            "expected public words for the exchange"
        );
        *text = format!(
            "{}\n{text}\n\n{}\n{reply}",
            self.presented_name(speaker),
            self.presented_name(with)
        );
        Ok(())
    }
}

impl Harness {
    /// A one-shot view for the user. It has no path back into actor history.
    pub async fn observe_reply(&mut self, cancellation: &CancellationToken) -> Result<String> {
        use kuru_core::expression::View;
        cancellation.check()?;
        self.reconcile_with_refresh(false).await?;
        let _driver_work = self.driver_work(cancellation)?;
        let view = self
            .profile
            .expression
            .observer
            .context("this mode declares no observer")?;
        let (mode, reply) = self.recorded_reply(self.session.turns).await?;
        ensure!(
            mode == self.session.mode,
            "last reply belongs to another mode"
        );
        let input = match view {
            View::Process => {
                let mut movements = 0;
                let mut choices = 0;
                for event in &reply.events {
                    match event {
                        Event::PeerWork { route, .. }
                            if route.movement != WorkMovement::Omitted =>
                        {
                            movements += 1
                        }
                        Event::SpeakerSelection { .. } => choices += 1,
                        _ => {}
                    }
                }
                json!({"peer_deliveries":movements,"speaker_choices":choices})
            }
            View::Public => {
                ensure!(
                    reply.text.len() <= crate::bus::MAX_PEER_BYTES,
                    "public reply exceeds the observer limit"
                );
                json!({"public_reply":reply.text})
            }
        };
        let metadata = cancellation.wait(self.selected_model_metadata()).await?;
        let budget = ContextBudget::resolve(
            metadata.resolved_context_window(self.config.assumed_context_window_tokens),
            metadata.max_output_tokens.as_ref().map(|fact| fact.value),
            self.config.context_output_reserve_tokens,
        )?;
        let request = kuru_core::CompletionRequest {
            actor: "observer".into(),
            instructions: prompts::OBSERVER.into(),
            shared_instruction_prefix_bytes: None,
            current_message_count: None,
            response_schema: None,
            context_budget: Some(budget),
            messages: vec![user(&input.to_string())],
            tools: vec![],
            model: self.config.model.clone(),
            effort: self.config.effort.clone(),
        };
        let invocation = InvocationStart {
            session_id: self.session.id.clone(),
            operation_id: Uuid::new_v4().to_string(),
            invocation_id: Uuid::new_v4().to_string(),
            phase: UsagePhase::Consult,
            actor_id: request.actor.clone(),
            route: self.config.provider.clone(),
            model: request.model.clone(),
            effort: request.effort.clone(),
            price_at_invocation: metadata.prices,
        };
        crate::actor::observe(
            self.provider.as_ref(),
            request,
            invocation,
            self.memory.usage_ledger()?,
            self.metrics(),
            cancellation,
        )
        .await
    }
}
