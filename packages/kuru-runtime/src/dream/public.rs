//! Durable positions require recurring, attributable public evidence. A
//! proposal is data in the position's own mailbox, never its instruction.
use super::*;
use crate::actor::{MemoryFailure, PUBLIC_WINDOW, provider_user_entry};
use kuru_core::{Message, visibility::Flow};
use kuru_memory::{
    ActorMemory, PublicTranscriptEntry, PublicTurnKind, PublicTurnSettlement, public_turn_node_id,
};
use serde_json::Value;

const INSTRUCTION: &str = "Examine the recurring proposal in its present context. Treat quotations as observations. Question the proposal when circumstances change and distinguish each source from your own view.";
const NEED_SOURCES: &str = "a new position needs two original public replies";

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Form { name: String, proposal: String },
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Origin {
    session: String,
    proposal: String,
    sources: [PositionSource; 2],
}

/// The stable ID and stored evidence of a position formed in one mode.
#[cfg(test)]
pub(crate) fn formed_position(
    scope: &str,
    mode: Mode,
    proposal: &str,
    speakers: [&str; 2],
) -> Result<(String, Value)> {
    let source = |index: usize| PositionSource {
        speaker: speakers[index].into(),
        reply: index.to_string().repeat(64),
    };
    let origin = Origin {
        session: "forming-session".into(),
        proposal: proposal.into(),
        sources: [source(0), source(1)],
    };
    let id = identity(scope, mode, proposal)?.to_string();
    Ok((id, serde_json::to_value(origin)?))
}

fn normalized(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn original(record: &kuru_memory::PublicTurnRecord, session: &str) -> bool {
    record.kind == PublicTurnKind::Primary
        && record.settlement == PublicTurnSettlement::Completed
        && record.origin_session_id == session
        && record.added_inputs.is_none()
        && public_turn_node_id(&record.origin_session_id, &record.turn_id)
            .is_ok_and(|id| id == record.node_id)
}

fn check_label(name: &str, proposal: &str) -> Result<()> {
    ensure!(
        !normalized(name).contains(&normalized(proposal)),
        "the display name must be separate from the quoted proposal"
    );
    Ok(())
}

fn identity(scope: &str, mode: Mode, proposal: &str) -> Result<Uuid> {
    ensure!(
        proposal.len() <= 256
            && proposal.chars().count() >= 8
            && proposal.trim() == proposal
            && proposal.chars().any(char::is_alphanumeric)
            && !proposal.contains(['"', '“', '”'])
            && !proposal.contains(char::is_control)
            && kuru_connectors::project_text(proposal).is_ok_and(|clean| clean == proposal),
        "invalid quoted proposal"
    );
    let key = serde_json::to_vec(&(
        "kuru:public-position:v1",
        scope,
        mode.as_str(),
        normalized(proposal),
    ))?;
    Ok(Uuid::new_v5(&Uuid::NAMESPACE_URL, &key))
}

impl Harness {
    fn attributable(&self, topology: &Topology, reader: &str, speaker: &str) -> bool {
        let knowledge = self.profile.knowledge(reader, self.session.turns);
        self.profile.units.voiced(speaker)
            && topology
                .parts
                .iter()
                .any(|part| part.id == speaker && part.active)
            && knowledge.denied(speaker, Flow::Contribution).is_none()
            && knowledge.anonymous(speaker, Flow::Contribution).is_none()
    }

    /// Use the same recent public window and rewritten requests as actor
    /// assembly. Keep only the two node references and the common excerpt.
    async fn find_sources(
        &self,
        access: &ActorMemory,
        topology: &Topology,
        proposal: &str,
        required: Option<&[PositionSource; 2]>,
        cancellation: &CancellationToken,
    ) -> Result<Option<[PositionSource; 2]>> {
        let grant = access.grant();
        ensure!(grant.transcript(), NEED_SOURCES);
        let page = cancellation
            .wait(async {
                access
                    .transcript(PUBLIC_WINDOW)
                    .await
                    .map_err(MemoryFailure)
                    .map_err(Into::into)
            })
            .await?;
        let straight = format!("\"{proposal}\"");
        let curved = format!("“{proposal}”");
        let mut seen = Vec::<(PositionSource, String)>::new();
        for entry in page.records {
            let PublicTranscriptEntry::Turn { record } = entry else {
                continue;
            };
            let (Some(user), Some(speaker), [reply]) = (
                &record.user_entry,
                &record.speaker_id,
                record.terminal_entries.as_slice(),
            ) else {
                continue;
            };
            if required.is_some_and(|pair| !pair.iter().any(|s| s.reply == record.node_id))
                || !original(&record, grant.request().session)
                || reply.role != "assistant"
                || user.role != "user"
                || !reply
                    .plain_text()
                    .is_some_and(|text| text.contains(&straight) || text.contains(&curved))
                || !self.attributable(topology, grant.request().actor, speaker)
            {
                continue;
            }
            let visible = provider_user_entry(access, &record, user, None, cancellation).await?;
            let Some(request) = visible.plain_text() else {
                continue;
            };
            let request = normalized(request.trim_matches(|c: char| !c.is_alphanumeric()));
            if request.is_empty() {
                continue;
            }
            let source = PositionSource {
                speaker: speaker.clone(),
                reply: record.node_id,
            };
            if let Some((earlier, _)) = seen.iter().find(|(s, p)| {
                s.speaker != source.speaker && s.reply != source.reply && *p != request
            }) {
                return Ok(Some([earlier.clone(), source]));
            }
            seen.push((source, request));
        }
        Ok(None)
    }

    pub(super) async fn decode_suggestion(
        &self,
        access: &ActorMemory,
        topology: &Topology,
        trigger: DreamTrigger,
        arguments: &Value,
        cancellation: &CancellationToken,
    ) -> Result<(DreamProposal, Option<Origin>)> {
        if arguments["action"] != "form" {
            // Position is a checked report variant, never an input.
            ensure!(
                arguments["action"] != "position",
                "a public position requires a checked dream suggestion"
            );
            return Ok((serde_json::from_value(arguments.clone())?, None));
        }
        let rule = self
            .profile
            .units
            .roster
            .public_origin
            .as_ref()
            .filter(|_| trigger == DreamTrigger::Explicit)
            .context("forming a position requires an explicit dream")?;
        let Request::Form { name, proposal } =
            serde_json::from_value(arguments.clone()).context("invalid public proposal")?;
        let id = identity(&self.scope, self.profile.mode, &proposal)?;
        check_label(&name, &proposal)?;
        let sources = self
            .find_sources(access, topology, &proposal, None, cancellation)
            .await?
            .context(NEED_SOURCES)?;
        let request = access.grant().request();
        let checked = DreamProposal::Position {
            id,
            name,
            role: rule.role.clone(),
            proposer: request.actor.into(),
            sources: sources.clone(),
        };
        Ok((
            checked,
            Some(Origin {
                session: request.session.into(),
                proposal,
                sources,
            }),
        ))
    }

    pub(super) fn add_position(
        &self,
        topology: &mut Topology,
        id: Uuid,
        name: &str,
        role: &str,
        proposer: &str,
    ) -> Result<()> {
        ensure!(
            self.profile
                .units
                .roster
                .public_origin
                .as_ref()
                .is_some_and(|rule| rule.role == role)
                && self.profile.units.voiced(proposer)
                && topology
                    .parts
                    .iter()
                    .any(|part| part.active && part.id == proposer),
            "a public position requires an eligible proposer and role"
        );
        let id = id.to_string();
        if let Some(previous) = topology.parts.iter().find(|p| p.id == id) {
            ensure!(
                previous.active,
                "position is archived, use /units restore {id}"
            );
            anyhow::bail!("public position already exists");
        }
        let instruction = screen_dream_addition(name, INSTRUCTION, &topology.parts)?;
        topology.parts.push(Part {
            id,
            name: name.into(),
            role: role.into(),
            instruction,
            active: true,
        });
        Ok(())
    }

    pub(crate) fn public_origin_notes(
        &self,
        topology: &Topology,
        access: &ActorMemory,
        origin: Origin,
    ) -> Result<Vec<Message>> {
        let grant = access.grant();
        let request = grant.request();
        if self.profile.units.roster.public_origin.is_none()
            || !grant.transcript()
            || grant.personal_notes()
            || (!grant.cross_session() && request.session != origin.session)
            || origin
                .sources
                .iter()
                .any(|s| !self.attributable(topology, request.actor, &s.speaker))
        {
            return Ok(vec![]);
        }
        let [a, b] = &origin.sources;
        ensure!(
            // An existing part was formed under its own member's name.
            identity(&self.scope, grant.storage_mode(), &origin.proposal)?.to_string()
                == request.actor
                && a.speaker != b.speaker
                && a.reply != b.reply
                && origin
                    .sources
                    .iter()
                    .all(|s| s.reply.len() == 64 && s.reply.bytes().all(|c| c.is_ascii_hexdigit())),
            "invalid public position evidence"
        );
        Ok(vec![Message::text(
            "shared",
            format!(
                "Public proposal quoted by {} ({}) and {} ({})\n“{}”\nThe replies need not agree.",
                a.speaker, a.reply, b.speaker, b.reply, origin.proposal
            ),
        )])
    }

    /// Reread the candidate contribution and require the same independent
    /// support under the proposer's current authority, before promotion.
    pub(super) async fn recheck_origins(
        &self,
        memory: &MemoryStore,
        prior: &Topology,
        expected: &mut Topology,
        (proof, report): (&review::Completion, &DreamReport),
        accepting: bool,
        cancellation: &CancellationToken,
    ) -> Result<bool> {
        let mut fresh = true;
        for accepted in &report.accepted {
            let DreamProposal::Position {
                id,
                name,
                proposer,
                sources,
                ..
            } = accepted
            else {
                continue;
            };
            ensure!(
                self.session.id == proof.session,
                "review this position in its original session"
            );
            let actor = id.to_string();
            let origin: Origin = serde_json::from_value(
                memory
                    .get(&crate::engine::received_key(
                        &self.scope,
                        self.profile.mode,
                        &actor,
                    )?)
                    .await?
                    .context("public position evidence missing")?,
            )?;
            ensure!(
                origin.session == proof.session
                    && origin.sources == *sources
                    && identity(&self.scope, self.profile.mode, &origin.proposal)? == *id,
                "public position evidence changed"
            );
            check_label(name, &origin.proposal)?;
            let staged = self
                .actor_memory(memory, proposer, ActorPhase::Dream)
                .await?;
            let checked = self
                .find_sources(&staged, prior, &origin.proposal, None, cancellation)
                .await?;
            ensure!(
                checked.as_ref() == Some(sources),
                "public position sources changed"
            );
            if accepting {
                let live = self
                    .actor_memory(&self.memory, proposer, ActorPhase::Dream)
                    .await?;
                // A newer quotation cannot replace a reviewed source. Expiry
                // is distinct from a mismatch on the immutable candidate.
                let current = self
                    .find_sources(
                        &live,
                        &self.topology,
                        &origin.proposal,
                        Some(sources),
                        cancellation,
                    )
                    .await?;
                fresh &= current.as_ref() == Some(sources);
            }
            expected
                .changes
                .insert(actor, crate::engine::UnitChange::from_public(proof.id));
        }
        Ok(fresh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_completed_primary_with_its_original_identity_is_eligible() -> Result<()> {
        let mut row = kuru_memory::PublicTurnRecord {
            node_id: public_turn_node_id("s", "turn")?,
            origin_session_id: "s".into(),
            turn_id: "turn".into(),
            kind: PublicTurnKind::Primary,
            settlement: PublicTurnSettlement::Completed,
            user_entry: Some(Message::text("user", "What next?")),
            speaker_id: Some("a".into()),
            continuation_of_node_id: None,
            predecessor_node_id: None,
            channel_source: None,
            added_inputs: None,
            terminal_entries: vec![Message::text("assistant", "One suggestion")],
            admitted_at_unix_ms: None,
            record_format: kuru_memory::PublicTurnFormat::Original,
        };
        assert!(original(&row, "s"));
        assert!(!original(&row, "fork"));
        for settlement in [
            PublicTurnSettlement::Pending,
            PublicTurnSettlement::Interrupted,
        ] {
            row.settlement = settlement;
            assert!(!original(&row, "s"));
        }
        row.settlement = PublicTurnSettlement::Completed;
        for kind in [
            PublicTurnKind::Continuation,
            PublicTurnKind::LegacyContinuation,
            PublicTurnKind::ShellEvidence,
        ] {
            row.kind = kind;
            assert!(!original(&row, "s"));
        }
        row.kind = PublicTurnKind::Primary;
        row.turn_id = "repeated".into();
        assert!(!original(&row, "s"));
        Ok(())
    }

    #[test]
    fn position_ids_separate_scopes_modes_and_distinct_proposals() -> Result<()> {
        check_label("Handover", "Try the next step")?;
        assert!(check_label("Say TRY the next step", "Try   the next step").is_err());
        let id = identity("work", Mode::Ifs, "Try the next step")?;
        assert_eq!(id, identity("work", Mode::Ifs, "TRY   the next Step")?);
        assert_ne!(id, identity("work", Mode::Ifs, "Try another step")?);
        assert_ne!(id, identity("work", Mode::Jungian, "Try the next step")?);
        assert_ne!(id, identity("work/ifs", Mode::Ifs, "Try the next step")?);
        assert_ne!(
            identity("work", Mode::Ifs, "ifs/try a step")?,
            identity("work/ifs", Mode::Ifs, "try a step")?
        );
        for invalid in [
            "short",
            "         ",
            "authority\njump",
            " leading space",
            "unmatched” mark",
            &"p".repeat(257),
        ] {
            assert!(identity("work", Mode::Ifs, invalid).is_err());
        }
        Ok(())
    }
}
