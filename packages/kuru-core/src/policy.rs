//! Pure decisions for built-in profiles and the explicit reference policies.

use crate::{Mode, Part, Relationship, RelationshipKind};
use anyhow::{Result, ensure};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

pub mod arrangement;
pub mod attention;
mod builtins;
pub mod composition;
pub mod condition;
pub mod declaration;
pub mod edges;
pub mod expression;
pub mod facing;
pub mod interaction;
pub mod opening;
pub mod participation;
pub mod units;
mod version;
pub use version::ModeVersion;

const MAX_PROPOSALS: usize = 2;
pub mod development;
pub mod items;
mod layout;
mod profile;
pub use layout::{
    ActorLocations, DurableLocation, MemoryLayout, MemoryScope, MemoryScopeKind, NoteRevision,
    PersonalMemory,
};
pub use profile::{ProfileAccess, ProfilePolicy, ProfileRead, ProfileReaders};
pub mod visibility;
use visibility::{SharedStore, VisibilityRule, VisibilityRules};

pub trait RolesPolicy: Send + Sync {
    /// A register is scoped to an authored identity and ordinary work.
    fn registers(&self) -> &BTreeMap<String, String> {
        static EMPTY: BTreeMap<String, String> = BTreeMap::new();
        &EMPTY
    }
    fn seeds(&self) -> Vec<Part>;
    /// Look up an original by stable ID, even after a rename or retirement.
    /// Added members have no authored instruction.
    fn authored_instruction(&self, id: &str) -> Option<Cow<'_, str>> {
        self.seeds()
            .into_iter()
            .find(|part| part.id == id)
            .map(|part| Cow::Owned(part.instruction))
    }
    fn authored_order(&self) -> Vec<String> {
        self.seeds().into_iter().map(|part| part.id).collect()
    }
    fn required_roles(&self) -> BTreeSet<String> {
        self.seeds().into_iter().map(|part| part.role).collect()
    }
    fn accepts_role(&self, role: &str) -> bool {
        self.required_roles().contains(role)
    }
}

pub trait PeeringPolicy: Send + Sync {
    fn holds(&self) -> &[items::Hold] {
        &[]
    }
    fn edges(&self) -> &edges::Edges {
        static REFERENCE: std::sync::LazyLock<edges::Edges> =
            std::sync::LazyLock::new(edges::Edges::default);
        &REFERENCE
    }

    fn allows_direct(&self, sender: &str, recipient: &str, active: &BTreeSet<String>) -> bool;
    fn relationship(
        &self,
        origin: &RelationshipOrigin,
        kind: RelationshipKind,
        members: Vec<String>,
        active_parts: &BTreeSet<String>,
    ) -> Result<Relationship>;
}

/// The checked source of a relationship proposal.
///
/// `Peer` is constructed by the runtime only after it has resolved the live
/// actor. A part supplies an empty `sender_members`; a relationship actor
/// supplies its canonical member list. The policy still validates that context
/// before applying the participation rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelationshipOrigin {
    User,
    Peer {
        sender: String,
        sender_members: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contribution {
    pub sender: String,
    pub text: String,
}

pub trait FlowPolicy: Send + Sync {
    fn opening(&self) -> Option<&opening::Opening> {
        None
    }
    /// Absent declarations retain the existing work order.
    fn participation(&self) -> Option<&participation::Participation> {
        None
    }
    /// Where work permits broader sharing, select among actual, eligible
    /// contributors without giving a policy access to their private text.
    fn contribution_senders(&self, eligible: &BTreeSet<String>) -> Vec<String> {
        eligible.iter().cloned().collect()
    }
    fn initial_recipients(&self, target: Option<&str>, active_parts: &[String]) -> Vec<String>;
    fn next_recipients(&self, pending: &BTreeSet<String>) -> Vec<String>;
    /// Select only from requests the current flow already scheduled.
    fn added_input_recipients(&self, scheduled: &BTreeSet<String>) -> Vec<String> {
        scheduled.iter().cloned().collect()
    }
    fn consultation_recipients(
        &self,
        recipient: &str,
        live_identities: &BTreeSet<String>,
    ) -> Vec<String>;
    fn shared_contributions(
        &self,
        speaker: &str,
        relationship: Option<&Relationship>,
        drafts: &BTreeMap<String, String>,
    ) -> Vec<Contribution>;
}

pub struct FacingInput<'a> {
    pub target: Option<&'a str>,
    pub focus: Option<(&'a str, usize)>,
    pub live: &'a BTreeSet<String>,
    /// Eligible identities, from successful drafts or direct admission.
    pub candidates: &'a BTreeSet<String>,
    pub activation: &'a BTreeMap<String, f64>,
    pub previous_completed: Option<&'a str>,
    pub authored_order: &'a [String],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacingDecision {
    pub speaker: String,
    pub reason: &'static str,
    /// Bounded label for public status. The reason remains private.
    pub public_rule: &'static str,
}

pub trait FacingPolicy: Send + Sync {
    fn public_id(&self) -> &'static str {
        "custom"
    }
    fn designation(&self) -> Option<&facing::Designation> {
        None
    }
    fn validate(&self) -> Result<()> {
        Ok(())
    }
    fn choose(&self, input: FacingInput<'_>) -> Result<FacingDecision>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorPhase {
    Deliberate,
    Speak,
    Consult,
    Dream,
    Compact,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextSource {
    OwnHistory(String),
    OwnNotes(String),
    PublicTranscript,
    ExplicitInput,
}

pub trait VisibilityPolicy: Send + Sync {
    fn context_sources(&self, identity: &str, phase: ActorPhase) -> Vec<ContextSource>;
    fn context_sources_at(
        &self,
        identity: &str,
        phase: ActorPhase,
        _stages: &development::Stages,
    ) -> Vec<ContextSource> {
        self.context_sources(identity, phase)
    }
    fn allows_delivery(&self, sender: &str, recipient: &str, active: &BTreeSet<String>) -> bool;
    fn rules(&self) -> &[VisibilityRule] {
        &[]
    }
    fn rules_for(&self, _actor: &str) -> &[VisibilityRule] {
        self.rules()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateKeys {
    pub topology: String,
    pub dream_undo: String,
    pub membership: String,
    pub state_prefix: String,
}

impl StateKeys {
    pub fn for_mode(scope: &str, mode: Mode) -> Self {
        Self {
            topology: format!("{scope}/{mode}/topology"),
            dream_undo: format!("{scope}/{mode}/dream-undo"),
            membership: format!("{scope}/{mode}/membership"),
            state_prefix: format!("{scope}/{mode}/state/"),
        }
    }

    pub fn report_timeline(&self, identity: &str) -> String {
        format!("{}/timeline", self.state_report(identity))
    }

    /// Bound SQL keys without changing the exact retained identity.
    pub fn state_report(&self, identity: &str) -> String {
        use sha2::{Digest, Sha256};
        let suffix = Sha256::digest(identity.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        format!("{}{suffix}", self.state_prefix)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsolidationPlan {
    pub participants: Vec<String>,
    pub prompt: String,
    pub phase: String,
    pub max_proposals_per_part: usize,
}

/// Extra source-linked consolidation is independent of the ordinary
/// reflection plan. Declaring it never grants a participant note access.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DigestPolicy {
    pub trigger: DigestTrigger,
    pub substitute: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DigestTrigger {
    Count { above: u16 },
    Findings { codes: Vec<String> },
}

impl DigestPolicy {
    fn validate(&self) -> Result<()> {
        match &self.trigger {
            DigestTrigger::Count { above } => ensure!(
                (1..=256).contains(above),
                "digest count must be between 1 and 256"
            ),
            DigestTrigger::Findings { codes } => ensure!(
                (1..=16).contains(&codes.len())
                    && codes.iter().all(|c| visibility::identifier(c))
                    && codes.iter().collect::<BTreeSet<_>>().len() == codes.len(),
                "digest findings require 1 to 16 distinct codes"
            ),
        }
        Ok(())
    }
}

pub trait MemoryPolicy: Send + Sync {
    fn digests(&self) -> Option<&DigestPolicy> {
        None
    }

    fn timeline_readers(&self) -> &[String] {
        &[]
    }
    fn ties(&self) -> &[items::Tie] {
        &[]
    }
    fn carried(&self) -> &[items::Carried] {
        &[]
    }
    fn personal(&self) -> Option<&PersonalMemory> {
        None
    }
    fn profile(&self) -> Option<&ProfilePolicy> {
        None
    }
    fn layout(&self) -> MemoryLayout {
        MemoryLayout::default()
    }
    fn note_revision(&self) -> Option<&NoteRevision> {
        None
    }
    fn notify_on_correction(&self) -> bool {
        false
    }
    fn development(&self) -> &[development::DevelopmentTrack] {
        &[]
    }
    fn items(&self) -> &[items::Kind] {
        &[]
    }
    fn experience(&self) -> &[development::Parameter] {
        &[]
    }
    fn declared_stores(&self) -> &[SharedStore] {
        &[]
    }
    fn identity_namespace(&self, scope: &str, mode: Mode, identity: &str) -> String {
        self.layout().history(scope, mode, identity)
    }
    fn transcript_namespace(&self, scope: &str, session: &str) -> String;
    fn state_keys(&self, scope: &str, mode: Mode) -> StateKeys;
    fn consolidation_plan(&self, active_parts: &[String]) -> ConsolidationPlan;
    /// Preserve a custom consolidation plan. Default prompts may reflect the
    /// live roster's permitted actions without freezing its participant IDs.
    fn consolidation_for(
        &self,
        active_parts: &[String],
        _roster: &units::Roster,
    ) -> ConsolidationPlan {
        self.consolidation_plan(active_parts)
    }
}

#[derive(Clone)]
pub struct ModeProfile {
    pub mode: Mode,
    pub ownership: composition::Ownership,
    pub inspection: Arc<declaration::ModeInspection>,
    pub roles: Arc<dyn RolesPolicy>,
    pub units: units::Units,
    pub conditions: Arc<condition::Conditions>,
    pub expression: Arc<expression::Expression>,
    pub attention: Arc<attention::Rules>,
    pub arrangement: Arc<arrangement::Arrangement>,
    pub interactions: Arc<interaction::Rules>,
    pub peering: Arc<dyn PeeringPolicy>,
    pub flow: Arc<dyn FlowPolicy>,
    pub facing: Arc<dyn FacingPolicy>,
    pub eligible: facing::SpeakerEligibility,
    pub activation: crate::ActivationPolicy,
    pub work: crate::WorkPolicy,
    pub exercises: Arc<[crate::conversation::Exercise]>,
    /// Optional Codex-only defaults by stable identity. A person's settings win.
    pub codex_parts: crate::PartModels,
    pub visibility: Arc<dyn VisibilityPolicy>,
    pub memory: Arc<dyn MemoryPolicy>,
}

impl ModeProfile {
    pub fn consolidation_plan(&self, active_parts: &[String]) -> ConsolidationPlan {
        self.memory
            .consolidation_for(active_parts, &self.units.roster)
    }

    /// Reads a shipped policy. Resolve saved and user-selected modes through
    /// [`crate::Config::mode_profile`] so a missing definition returns an error.
    ///
    /// # Panics
    /// Requires a member of [`Mode::ALL`].
    pub fn builtin(mode: Mode) -> Self {
        declaration::builtin(mode)
    }

    pub fn validate(&self, max_parts: usize) -> Result<()> {
        self.activation.validate()?;
        self.peering.edges().validate()?;
        self.work.validate()?;
        crate::conversation::validate_exercises(&self.exercises)?;
        if let Some(rule) = self.flow.participation() {
            rule.validate(self.work.order)?;
        }
        crate::config::selection::validate_parts(&self.codex_parts)?;
        let seeds = self.roles.seeds();
        self.units.validate_kinds(&seeds)?;
        self.units.validate_centre(&seeds)?;
        self.units.validate_contents(&seeds)?;
        self.units.validate_roster(&seeds, max_parts)?;
        let peers = self.units.peers(&seeds);
        opening::check_registers(self.roles.registers(), &peers)?;
        if let Some(rule) = self.flow.opening() {
            rule.validate(&peers, self.work.order, self.flow.participation())?;
        }
        if let Some(quantity) = &self.conditions.quantity {
            quantity.validate()?;
        }
        if let Some(frames) = &self.conditions.frames {
            frames.validate()?;
        }
        self.conditions.check_pace(&peers)?;
        self.expression.check_influences(&self.units)?;
        self.expression.check_voices(&peers)?;
        self.expression.check_faces(&peers)?;
        self.peering.edges().validate_voices(&peers)?;
        self.interactions.validate(&peers)?;
        self.eligible.validate(&peers)?;
        self.expression.check_exchanges(&peers, &self.eligible)?;
        self.attention
            .check_order(&peers, &self.eligible, self.facing.designation().is_some())?;
        self.attention.check_procedure()?;
        for (_, _, check) in
            self.arrangement
                .checks(&peers, &self.eligible, self.facing.designation().is_some())
        {
            check?;
        }
        facing::validate_policy(self.facing.as_ref(), &peers, &self.eligible)?;
        if let Some(fault) = declaration::role_faults(
            &seeds,
            &self.roles.authored_order(),
            &self.roles.required_roles(),
            &self.units,
            max_parts,
        )
        .first()
        {
            anyhow::bail!("{}", fault.reason);
        }
        let ids = peers
            .iter()
            .map(|part| part.id.as_str())
            .collect::<BTreeSet<_>>();
        self.validate_visibility(&ids)?;
        for seed in peers.iter() {
            for phase in [
                ActorPhase::Deliberate,
                ActorPhase::Speak,
                ActorPhase::Consult,
                ActorPhase::Dream,
                ActorPhase::Compact,
            ] {
                validate_context_sources(
                    &seed.id,
                    &self.visibility.context_sources(&seed.id, phase),
                )?;
            }
            self.locations("project/example", &seed.id)?;
        }
        ensure!(
            self.memory
                .transcript_namespace("project/example", "session")
                == "project/example/transcript/session",
            "invalid mode transcript namespace"
        );
        let state = self.memory.state_keys("project/example", self.mode);
        ensure!(
            state.topology == format!("project/example/{}/topology", self.mode)
                && state.dream_undo == format!("project/example/{}/dream-undo", self.mode)
                && state.membership == format!("project/example/{}/membership", self.mode)
                && state.state_prefix == format!("project/example/{}/state/", self.mode),
            "invalid mode state keys"
        );
        let active = peers.iter().map(|part| part.id.clone()).collect::<Vec<_>>();
        let active_set = active.iter().cloned().collect::<BTreeSet<_>>();
        validate_consolidation_plan(&self.consolidation_plan(&active), &active_set)?;
        if let Some(policy) = self.memory.digests() {
            policy.validate()?;
        }
        let tracks = self.memory.development();
        development::validate(tracks, &active_set)?;
        if !tracks.is_empty() {
            development::validate_effects(
                tracks,
                &self.units,
                &seeds,
                &self.roles.required_roles(),
                max_parts,
            )
            .map_err(|(_, error)| error)?;
        }
        development::validate_experience(self.memory.experience(), tracks, &active_set, max_parts)?;
        items::validate(
            self.memory.items(),
            &active_set,
            &self.conditions,
            tracks,
            self.memory.personal(),
            &seeds,
        )?;
        for (_, check) in items::transfer::checks(
            self.memory.as_ref(),
            self.peering.holds(),
            &active_set,
            &self.conditions,
        ) {
            check?;
        }
        Ok(())
    }
}

pub fn validate_context_sources(identity: &str, sources: &[ContextSource]) -> Result<()> {
    let mut seen = BTreeSet::new();
    for source in sources {
        let key = match source {
            ContextSource::OwnHistory(id) if id == identity => 0,
            ContextSource::OwnNotes(id) if id == identity => 1,
            ContextSource::PublicTranscript => 2,
            ContextSource::ExplicitInput => 3,
            _ => anyhow::bail!("mode policy requested another identity's private context"),
        };
        ensure!(seen.insert(key), "duplicate mode context source");
    }
    ensure!(seen.contains(&3), "mode policy omitted explicit input");
    Ok(())
}

pub fn validate_consolidation_plan(
    plan: &ConsolidationPlan,
    active_parts: &BTreeSet<String>,
) -> Result<()> {
    ensure!(
        plan.participants
            .iter()
            .all(|participant| active_parts.contains(participant)),
        "mode consolidation plan selected an inactive participant"
    );
    ensure!(
        plan.participants.iter().collect::<BTreeSet<_>>().len() == plan.participants.len(),
        "mode consolidation plan repeated a participant"
    );
    ensure!(
        !plan.prompt.trim().is_empty() && !plan.phase.trim().is_empty(),
        "mode consolidation plan has blank prompt or phase"
    );
    ensure!(
        plan.max_proposals_per_part <= MAX_PROPOSALS,
        "mode consolidation plan exceeds proposal ceiling"
    );
    Ok(())
}

pub fn validate_identity_namespace(
    scope: &str,
    mode: Mode,
    identity: &str,
    namespace: &str,
) -> Result<()> {
    ensure!(
        !scope.starts_with("personal/"),
        "personal memory cannot hold private actor history"
    );
    ensure!(
        !identity.is_empty()
            && !identity.contains('/')
            && !namespace.contains('\0')
            && namespace.len() <= 1024,
        "invalid identity namespace subject"
    );
    let prefix = format!("{scope}/{mode}/identity/{identity}");
    let group = format!("{scope}/{mode}/private/{identity}/");
    ensure!(
        namespace == prefix
            || namespace.starts_with(&format!("{prefix}/"))
            || namespace
                .strip_prefix(&group)
                .is_some_and(visibility::identifier),
        "mode namespace escapes its identity scope"
    );
    ensure!(
        !namespace
            .split('/')
            .any(|piece| piece == ".." || piece == "." || piece.is_empty()),
        "invalid mode namespace component"
    );
    Ok(())
}

pub fn validate_recipients(recipients: &[String], live: &BTreeSet<String>) -> Result<()> {
    ensure!(
        recipients.iter().all(|id| live.contains(id))
            && recipients.iter().collect::<BTreeSet<_>>().len() == recipients.len(),
        "mode selected inactive or duplicate recipients"
    );
    Ok(())
}

pub fn validate_peer_edge(sender: &str, recipient: &str, live: &BTreeSet<String>) -> Result<()> {
    ensure!(
        sender != recipient && live.contains(sender) && live.contains(recipient),
        "mode selected an invalid peer edge"
    );
    Ok(())
}

pub fn validate_relationship_members(
    relation: &Relationship,
    active_parts: &BTreeSet<String>,
) -> Result<()> {
    ensure!(
        relation.members.iter().all(|id| active_parts.contains(id)),
        "mode selected an inactive relationship member"
    );
    ensure!(
        *relation == Relationship::new(relation.kind, relation.members.clone())?,
        "mode selected a noncanonical relationship"
    );
    Ok(())
}

/// Flow may omit a contribution but cannot impersonate a sender or reveal a
/// draft to a speaking identity outside its explicit relationship membership.
pub fn validate_contributions(
    speaker: &str,
    relationship: Option<&Relationship>,
    drafts: &BTreeMap<String, String>,
    returned: &[Contribution],
) -> Result<()> {
    let mut senders = BTreeSet::new();
    for contribution in returned {
        ensure!(
            senders.insert(contribution.sender.as_str()),
            "mode repeated a contribution sender"
        );
        ensure!(
            relationship.map_or(contribution.sender == speaker, |relation| relation.id
                == speaker
                && relation.members.contains(&contribution.sender)),
            "mode shared a nonmember private contribution"
        );
        ensure!(
            drafts.get(&contribution.sender) == Some(&contribution.text),
            "mode changed a contributor's private draft"
        );
    }
    Ok(())
}

pub fn validate_facing(decision: &FacingDecision, live: &BTreeSet<String>) -> Result<()> {
    ensure!(
        facing::public_label(decision.public_rule),
        "invalid public facing rule"
    );
    ensure!(
        live.contains(&decision.speaker) && !decision.reason.is_empty(),
        "mode selected an inactive speaking identity"
    );
    Ok(())
}

struct ReferenceRoles {
    registers: BTreeMap<String, String>,
    seeds: Vec<Part>,
    order: Vec<String>,
    required: BTreeSet<String>,
}
impl RolesPolicy for ReferenceRoles {
    fn registers(&self) -> &BTreeMap<String, String> {
        &self.registers
    }
    fn seeds(&self) -> Vec<Part> {
        self.seeds.clone()
    }
    fn authored_instruction(&self, id: &str) -> Option<Cow<'_, str>> {
        self.seeds
            .iter()
            .find(|part| part.id == id)
            .map(|part| Cow::Borrowed(part.instruction.as_str()))
    }
    fn authored_order(&self) -> Vec<String> {
        self.order.clone()
    }
    fn required_roles(&self) -> BTreeSet<String> {
        self.required.clone()
    }
    fn accepts_role(&self, role: &str) -> bool {
        self.seeds.iter().any(|part| part.role == role)
    }
}

struct ReferencePeering {
    direct: bool,
    holds: Vec<items::Hold>,
    edges: edges::Edges,
}
impl PeeringPolicy for ReferencePeering {
    fn holds(&self) -> &[items::Hold] {
        &self.holds
    }
    fn edges(&self) -> &edges::Edges {
        &self.edges
    }

    fn allows_direct(&self, sender: &str, recipient: &str, active: &BTreeSet<String>) -> bool {
        self.direct && sender != recipient && active.contains(sender) && active.contains(recipient)
    }
    fn relationship(
        &self,
        origin: &RelationshipOrigin,
        kind: RelationshipKind,
        members: Vec<String>,
        active_parts: &BTreeSet<String>,
    ) -> Result<Relationship> {
        ensure!(
            members.iter().all(|id| active_parts.contains(id)),
            "relationship members must be active parts"
        );
        let relationship = Relationship::new(kind, members)?;
        self.edges.rule(kind)?.check_membership(&relationship)?;
        if let RelationshipOrigin::Peer {
            sender,
            sender_members,
        } = origin
        {
            let participates = if sender_members.is_empty() {
                active_parts.contains(sender) && relationship.members.contains(sender)
            } else {
                sender_members
                    .iter()
                    .all(|member| active_parts.contains(member))
                    && self.edges.0.keys().copied().any(|sender_kind| {
                        Relationship::new(sender_kind, sender_members.clone()).is_ok_and(
                            |sender_relationship| {
                                sender_relationship.id == *sender
                                    && sender_relationship.members == *sender_members
                            },
                        )
                    })
                    && sender_members
                        .iter()
                        .all(|member| relationship.members.contains(member))
            };
            ensure!(
                participates,
                "a peer can only propose a relationship it participates in"
            );
        }
        Ok(relationship)
    }
}

struct ReferenceFlow {
    opening: Option<opening::Opening>,
    contributions: bool,
    contributors: Option<Vec<String>>,
    participation: Option<participation::Participation>,
}
impl FlowPolicy for ReferenceFlow {
    fn opening(&self) -> Option<&opening::Opening> {
        self.opening.as_ref()
    }
    fn participation(&self) -> Option<&participation::Participation> {
        self.participation.as_ref()
    }

    fn contribution_senders(&self, eligible: &BTreeSet<String>) -> Vec<String> {
        match &self.contributors {
            None => eligible.iter().cloned().collect(),
            Some(ids) => ids
                .iter()
                .filter(|id| eligible.contains(*id))
                .cloned()
                .collect(),
        }
    }
    fn initial_recipients(&self, target: Option<&str>, active_parts: &[String]) -> Vec<String> {
        target.map_or_else(
            || {
                let mut recipients = active_parts.to_vec();
                recipients.sort();
                recipients
            },
            |id| vec![id.to_owned()],
        )
    }
    fn next_recipients(&self, pending: &BTreeSet<String>) -> Vec<String> {
        pending.iter().cloned().collect()
    }
    fn consultation_recipients(
        &self,
        recipient: &str,
        live_identities: &BTreeSet<String>,
    ) -> Vec<String> {
        if live_identities.contains(recipient) {
            vec![recipient.to_owned()]
        } else {
            vec![]
        }
    }
    fn shared_contributions(
        &self,
        speaker: &str,
        relationship: Option<&Relationship>,
        drafts: &BTreeMap<String, String>,
    ) -> Vec<Contribution> {
        if !self.contributions {
            return vec![];
        }
        let ids: Vec<&str> = relationship.map_or_else(
            || vec![speaker],
            |relation| relation.members.iter().map(String::as_str).collect(),
        );
        ids.into_iter()
            .filter_map(|id| {
                drafts.get(id).map(|text| Contribution {
                    sender: id.to_owned(),
                    text: text.clone(),
                })
            })
            .collect()
    }
}

struct ReferenceFacing;
impl FacingPolicy for ReferenceFacing {
    fn choose(&self, input: FacingInput<'_>) -> Result<FacingDecision> {
        if let Some(target) = input.target {
            ensure!(input.live.contains(target), "caller target is inactive");
            return Ok(FacingDecision {
                speaker: target.into(),
                public_rule: "caller-target",
                reason: "caller-target",
            });
        }
        if let Some((focus, remaining)) = input.focus
            && remaining > 0
            && input.live.contains(focus)
        {
            return Ok(FacingDecision {
                speaker: focus.into(),
                public_rule: "active-focus",
                reason: "active-focus",
            });
        }
        let maximum = input
            .candidates
            .iter()
            .filter_map(|id| input.activation.get(id).copied())
            .max_by(f64::total_cmp);
        let tied = input
            .candidates
            .iter()
            .filter(|id| input.activation.get(*id).copied() == maximum)
            .collect::<Vec<_>>();
        ensure!(!tied.is_empty(), "no eligible speaking peers");
        if tied.len() > 1 || maximum.is_none() {
            if let Some(previous) = input.previous_completed
                && maximum.is_some()
                && tied.iter().any(|id| id.as_str() == previous)
            {
                return Ok(FacingDecision {
                    speaker: previous.into(),
                    public_rule: "previous-completed-speaker",
                    reason: "previous-completed-speaker",
                });
            }
            if let Some(authored) = input.authored_order.iter().find(|id| tied.contains(id)) {
                return Ok(FacingDecision {
                    speaker: authored.clone(),
                    public_rule: "mode-authored-order",
                    reason: "mode-authored-order",
                });
            }
        }
        let public_rule = if tied.len() > 1 || maximum.is_none() {
            "stable-id-order"
        } else {
            "maximum-activation"
        };
        Ok(FacingDecision {
            speaker: (*tied[0]).clone(),
            public_rule,
            reason: public_rule,
        })
    }
}

impl VisibilityPolicy for VisibilityRules {
    fn rules(&self) -> &[VisibilityRule] {
        &self.withhold
    }

    fn context_sources(&self, identity: &str, _phase: ActorPhase) -> Vec<ContextSource> {
        vec![
            ContextSource::OwnHistory(identity.into()),
            ContextSource::OwnNotes(identity.into()),
            ContextSource::PublicTranscript,
            ContextSource::ExplicitInput,
        ]
    }
    fn allows_delivery(&self, sender: &str, recipient: &str, active: &BTreeSet<String>) -> bool {
        sender != recipient && active.contains(sender) && active.contains(recipient)
    }
}

struct ReferenceVisibility {
    history: bool,
    notes: bool,
    transcript: bool,
    withhold: Vec<VisibilityRule>,
}
impl VisibilityPolicy for ReferenceVisibility {
    fn rules(&self) -> &[VisibilityRule] {
        &self.withhold
    }

    fn context_sources(&self, identity: &str, _phase: ActorPhase) -> Vec<ContextSource> {
        let mut sources = Vec::with_capacity(4);
        if self.history {
            sources.push(ContextSource::OwnHistory(identity.into()));
        }
        if self.notes {
            sources.push(ContextSource::OwnNotes(identity.into()));
        }
        if self.transcript {
            sources.push(ContextSource::PublicTranscript);
        }
        sources.push(ContextSource::ExplicitInput);
        sources
    }
    fn allows_delivery(&self, sender: &str, recipient: &str, active: &BTreeSet<String>) -> bool {
        sender != recipient && active.contains(sender) && active.contains(recipient)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeclaredMemory {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub timeline: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub personal: Option<PersonalMemory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<ProfilePolicy>,
    #[serde(default)]
    pub layout: MemoryLayout,
    #[serde(default)]
    pub note_revision: Option<NoteRevision>,
    #[serde(default)]
    pub notify_on_correction: bool,
    #[serde(default)]
    pub stores: Vec<SharedStore>,
    #[serde(default)]
    pub proposal_limit: Option<usize>,
    #[serde(default)]
    pub consolidation: Option<ConsolidationPlan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digests: Option<DigestPolicy>,
    #[serde(default)]
    pub development: Vec<development::DevelopmentTrack>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub experience: Vec<development::Parameter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<items::Kind>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ties: Vec<items::Tie>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub carried: Vec<items::Carried>,
}

impl MemoryPolicy for DeclaredMemory {
    fn digests(&self) -> Option<&DigestPolicy> {
        self.digests.as_ref()
    }
    fn timeline_readers(&self) -> &[String] {
        &self.timeline
    }
    fn ties(&self) -> &[items::Tie] {
        &self.ties
    }
    fn carried(&self) -> &[items::Carried] {
        &self.carried
    }
    fn personal(&self) -> Option<&PersonalMemory> {
        self.personal.as_ref()
    }
    fn profile(&self) -> Option<&ProfilePolicy> {
        self.profile.as_ref()
    }
    fn layout(&self) -> MemoryLayout {
        self.layout.clone()
    }
    fn note_revision(&self) -> Option<&NoteRevision> {
        self.note_revision.as_ref()
    }
    fn notify_on_correction(&self) -> bool {
        self.notify_on_correction
    }
    fn development(&self) -> &[development::DevelopmentTrack] {
        &self.development
    }
    fn experience(&self) -> &[development::Parameter] {
        &self.experience
    }
    fn items(&self) -> &[items::Kind] {
        &self.items
    }
    fn declared_stores(&self) -> &[SharedStore] {
        &self.stores
    }

    fn transcript_namespace(&self, scope: &str, session: &str) -> String {
        format!("{scope}/transcript/{session}")
    }
    fn state_keys(&self, scope: &str, mode: Mode) -> StateKeys {
        StateKeys::for_mode(scope, mode)
    }
    fn consolidation_plan(&self, active_parts: &[String]) -> ConsolidationPlan {
        self.consolidation_for(active_parts, &units::Roster::default())
    }
    fn consolidation_for(
        &self,
        active_parts: &[String],
        roster: &units::Roster,
    ) -> ConsolidationPlan {
        if let Some(plan) = &self.consolidation {
            return plan.clone();
        }
        let proposals = self.proposal_limit.unwrap_or(MAX_PROPOSALS);
        if proposals == 0 || roster.set == units::Set::Closed {
            return ConsolidationPlan {
                participants: active_parts.to_vec(),
                prompt: if proposals == 0 {
                    "Review your own history. Write a concise durable memory summary of useful facts and unresolved concerns. No membership suggestions or other tools are available."
                } else {
                    "Review your own history. Write a concise durable memory summary of useful facts and unresolved concerns. Membership is fixed."
                }.into(),
                phase: "dream: consolidate your own memory".into(),
                max_proposals_per_part: proposals,
            };
        }
        if roster.public_origin.is_some() {
            return ConsolidationPlan {
                participants: active_parts.to_vec(),
                prompt: "Review your own history. Write a concise durable memory summary of useful facts and unresolved concerns. Use only the membership actions offered here. Forming a position requires an explicit dream and the same proposal in double quotes in two public replies from different speakers to different requests. For example, each might quote “make it easy to hand off”. A suggestion is optional.".into(),
                phase: "dream: consolidate your own memory, optionally propose membership changes".into(),
                max_proposals_per_part: proposals,
            };
        }
        ConsolidationPlan {
            participants: active_parts.to_vec(),
            prompt: "Review your own history. Write a concise durable memory summary of useful facts and unresolved concerns. You may suggest a new complementary member of an existing role or retire yourself if your role is redundantly covered. A suggestion is optional; do not manufacture changes. No other tools are available during dreaming.".into(),
            phase: "dream: consolidate your own memory, optionally propose membership changes".into(),
            max_proposals_per_part: proposals,
        }
    }
}
