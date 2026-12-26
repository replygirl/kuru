//! Declarative restrictions on an actor's private and shared sources.
//! Inputs come from the runtime. No rule receives prompt text or a store.

use std::collections::BTreeSet;

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use super::{
    ActorPhase, ContextSource, Mode, ModeProfile, Part, ProfileAccess, ProfileRead,
    validate_context_sources,
};

/// Shared data always lives outside private identity namespaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SharedStore {
    pub name: String,
    pub readers: BTreeSet<String>,
    pub writers: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Flow {
    Mail,
    Consultation,
    Contribution,
}

/// The receiving actor's policy decides access separately from attribution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Source {
    History {},
    Notes {},
    Timeline {},
    ReadProfile {},
    WriteProfile {},
    Transcript {},
    CrossSessionSummaries {},
    Read { store: String },
    Write { store: String },
    Peer { id: String },
    Receive { sender: String, flow: Flow },
    Attribution { sender: String, flow: Flow },
}

/// Withhold from one actor, or every actor when omitted. A half-open
/// interval of completed turns supports withdrawal and later restoration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisibilityRule {
    pub id: String,
    pub actor: Option<String>,
    pub source: Source,
    #[serde(default)]
    pub from_turn: usize,
    pub until_turn: Option<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisibilityRules {
    pub withhold: Vec<VisibilityRule>,
}

pub fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub(super) fn store_names<'a>(
    declared: &'a [SharedStore],
    actors: &BTreeSet<&str>,
) -> Result<BTreeSet<&'a str>> {
    let mut stores = BTreeSet::new();
    for store in declared {
        ensure!(
            identifier(&store.name) && stores.insert(store.name.as_str()),
            "invalid or duplicate mode store"
        );
        ensure!(
            !store.readers.is_empty()
                && !store.writers.is_empty()
                && store
                    .readers
                    .iter()
                    .chain(&store.writers)
                    .all(|id| actors.contains(id.as_str())),
            "shared store needs named readers and writers"
        );
    }
    Ok(stores)
}

pub(super) fn validate_timeline(readers: &[String], actors: &BTreeSet<&str>) -> Result<()> {
    let mut seen = BTreeSet::new();
    ensure!(
        readers
            .iter()
            .all(|id| actors.contains(id.as_str()) && seen.insert(id)),
        "state timelines need distinct named readers of this mode"
    );
    Ok(())
}

pub(super) fn validate_rules(
    declared: &[VisibilityRule],
    stores: &BTreeSet<&str>,
    actors: &BTreeSet<&str>,
) -> Result<()> {
    let mut rules = BTreeSet::new();
    for rule in declared {
        ensure!(
            identifier(&rule.id) && rules.insert(rule.id.as_str()),
            "invalid or duplicate visibility rule"
        );
        ensure!(
            rule.actor.as_deref().is_none_or(|id| actors.contains(id))
                && rule.until_turn.is_none_or(|end| rule.from_turn < end),
            "invalid visibility subject or interval"
        );
        match &rule.source {
            Source::Read { store } | Source::Write { store } => ensure!(
                stores.contains(store.as_str()),
                "visibility names an unknown store"
            ),
            Source::Peer { id }
            | Source::Receive { sender: id, .. }
            | Source::Attribution { sender: id, .. } => ensure!(
                actors.contains(id.as_str()),
                "visibility names an unknown peer"
            ),
            Source::History {}
            | Source::Notes {}
            | Source::Timeline {}
            | Source::ReadProfile {}
            | Source::WriteProfile {}
            | Source::Transcript {}
            | Source::CrossSessionSummaries {} => {}
        }
    }
    Ok(())
}

impl ModeProfile {
    pub(super) fn validate_visibility(&self, actors: &BTreeSet<&str>) -> Result<()> {
        validate_timeline(self.memory.timeline_readers(), actors)?;
        if let Some(policy) = self.memory.profile() {
            policy.validate(actors)?;
        }
        if let Some(policy) = self.memory.note_revision() {
            ensure!(
                !policy.parts.is_empty()
                    && policy.parts.iter().all(|id| actors.contains(id.as_str())),
                "note revision requires named parts of this mode"
            );
        }
        let names = store_names(self.memory.declared_stores(), actors)?;
        if let Some(personal) = self.memory.personal() {
            personal.validate(actors, &names)?;
            ensure!(
                !self
                    .memory
                    .note_revision()
                    .is_some_and(|policy| !personal.parts.is_disjoint(&policy.parts)),
                "note revision is only available for project notes"
            );
        }
        validate_rules(self.visibility.rules(), &names, actors)
    }

    pub fn knowledge<'a>(&'a self, actor: &'a str, completed_turns: usize) -> Knowledge<'a> {
        Knowledge {
            actor,
            completed_turns,
            rules: self.visibility.rules_for(actor),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Knowledge<'a> {
    actor: &'a str,
    completed_turns: usize,
    rules: &'a [VisibilityRule],
}

impl<'a> Knowledge<'a> {
    fn withheld(&self, matches: impl Fn(&Source) -> bool) -> Option<&'a str> {
        self.rules
            .iter()
            .find(|rule| {
                rule.actor.as_deref().is_none_or(|id| id == self.actor)
                    && rule.from_turn <= self.completed_turns
                    && rule.until_turn.is_none_or(|end| self.completed_turns < end)
                    && matches(&rule.source)
            })
            .map(|rule| rule.id.as_str())
    }

    pub fn knows(&self, peer: &str) -> bool {
        self.hidden(peer).is_none()
    }

    pub fn hidden(&self, peer: &str) -> Option<&'a str> {
        self.withheld(|s| peer != self.actor && matches!(s, Source::Peer { id } if id == peer))
    }

    /// Whether a shared record may tell this actor who the peer is. A public
    /// record is none of the private flows, so any withheld one hides it.
    pub fn names(&self, peer: &str) -> bool {
        peer == self.actor
            || [Flow::Mail, Flow::Consultation, Flow::Contribution]
                .into_iter()
                .all(|flow| self.anonymous(peer, flow).is_none())
    }

    pub fn denied(&self, sender: &str, flow: Flow) -> Option<&'a str> {
        self.withheld(|s| matches!(s, Source::Receive { sender: id, flow: kind } if id == sender && *kind == flow))
    }

    pub fn anonymous(&self, sender: &str, flow: Flow) -> Option<&'a str> {
        self.hidden(sender).or_else(|| {
            self.withheld(|s| {
                matches!(s,
            Source::Attribution { sender: id, flow: kind } if id == sender && *kind == flow)
            })
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request<'a> {
    pub scope: &'a str,
    pub session: &'a str,
    pub view: &'a str,
    pub actor: &'a str,
    pub phase: ActorPhase,
    pub completed_turns: usize,
}

/// A capability for a single actor request. Only the profile issues it.
/// No deserialization, mutable access, or independent namespace setter.
#[derive(Debug)]
pub struct NamespaceGrant {
    mode: Mode,
    storage: Mode,
    member: Option<Mode>,
    notes_namespace: String,
    personal_notes: bool,
    profile: ProfileAccess,
    digests: Option<Box<super::DigestPolicy>>,
    items: Option<Box<super::items::Selector>>,
    offers: Vec<super::items::Carried>,
    holds: Vec<super::items::Hold>,
    hold_checks: Vec<bool>,
    revision: bool,
    notify_on_correction: bool,
    scope: String,
    session: String,
    view: String,
    actor: String,
    phase: ActorPhase,
    completed_turns: usize,
    namespace: String,
    sources: Vec<ContextSource>,
    cross_session: bool,
    timeline: bool,
    can_compact: bool,
    stores: Vec<StoreGrant>,
    withheld: Vec<(&'static str, String)>,
}

#[derive(Debug)]
struct StoreGrant {
    name: String,
    namespace: String,
    personal: bool,
    read: bool,
    write: bool,
}

impl ModeProfile {
    pub fn grant(&self, request: Request<'_>) -> Result<NamespaceGrant> {
        self.grant_at(request, &super::development::Stages::default())
    }

    /// Only the issuer can attach a recall selector to this actor's own
    /// grant. Supplying a state never expands the granted sources.
    pub fn grant_in(
        &self,
        request: Request<'_>,
        stages: &super::development::Stages,
        state: super::items::State,
    ) -> Result<NamespaceGrant> {
        self.grant_current(request, stages, Some(state), None)
    }

    /// The runtime supplies the current enduring parts for an active-reader
    /// policy. Calls without a roster can use only the original seeds.
    pub fn grant_current(
        &self,
        request: Request<'_>,
        stages: &super::development::Stages,
        state: Option<super::items::State>,
        roster: Option<&[Part]>,
    ) -> Result<NamespaceGrant> {
        let mut grant = self.grant_for_roster(request, stages, roster)?;
        if !grant.personal_notes()
            && let Some(state) = state
        {
            grant.hold_checks = grant
                .holds
                .iter()
                .map(|rule| rule.until.open(&state, stages))
                .collect();
            grant.items = super::items::Selector::for_actor(
                self.memory.as_ref(),
                request.actor,
                request.session,
                state,
                stages,
                self.knowledge(request.actor, request.completed_turns),
            )
            .map(Box::new);
        }
        Ok(grant)
    }

    pub fn grant_at(
        &self,
        request: Request<'_>,
        stages: &super::development::Stages,
    ) -> Result<NamespaceGrant> {
        self.grant_for_roster(request, stages, None)
    }

    fn grant_for_roster(
        &self,
        request: Request<'_>,
        stages: &super::development::Stages,
        roster: Option<&[Part]>,
    ) -> Result<NamespaceGrant> {
        ensure!(
            self.units.voiced(request.actor),
            "unit '{}' has no private actor memory",
            request.actor
        );
        super::development::validate_stages(self.memory.development(), stages)?;
        let Request {
            scope,
            session,
            view,
            actor,
            phase,
            completed_turns,
        } = request;
        ensure!(
            !scope.is_empty() && !session.is_empty() && !view.is_empty(),
            "incomplete actor memory scope"
        );
        if !self.visibility.rules().is_empty()
            || !self.memory.declared_stores().is_empty()
            || self.memory.note_revision().is_some()
            || self.memory.personal().is_some()
            || self.memory.profile().is_some()
        {
            let seeds = self.roles.seeds();
            self.validate_visibility(&seeds.iter().map(|part| part.id.as_str()).collect())?;
        }
        let locations = self.locations(scope, actor)?;
        let mut sources = self.visibility.context_sources_at(actor, phase, stages);
        validate_context_sources(actor, &sources)?;
        let knowledge = self.knowledge(actor, completed_turns);
        let mut withheld = Vec::new();
        let mut allowed = |kind, denial: Option<&str>| {
            if let Some(rule) = denial {
                withheld.push((kind, rule.to_owned()));
                return false;
            }
            true
        };
        for (source, target, kind) in [
            (
                ContextSource::OwnHistory(actor.into()),
                Source::History {},
                "private-history",
            ),
            (
                ContextSource::OwnNotes(actor.into()),
                Source::Notes {},
                "notes",
            ),
            (
                ContextSource::PublicTranscript,
                Source::Transcript {},
                "public-transcript",
            ),
        ] {
            let denial = if sources.contains(&source) {
                knowledge.withheld(|s| s == &target)
            } else {
                Some("source-selection")
            };
            if !allowed(kind, denial) {
                sources.retain(|s| s != &source);
            }
        }
        let timeline = self.memory.timeline_readers().iter().any(|id| id == actor)
            && allowed(
                "timeline",
                knowledge.withheld(|s| s == &Source::Timeline {}),
            );
        let mut profile = ProfileAccess::default();
        if let Some(policy) = self.memory.profile()
            && !matches!(phase, ActorPhase::Dream | ActorPhase::Compact)
            && view == "main"
            && self.profile_part(actor, roster)
        {
            if policy.reads(actor)
                && allowed(
                    "profile-read",
                    knowledge.withheld(|s| matches!(s, Source::ReadProfile {})),
                )
            {
                profile.read = Some(if policy.confirmed_only {
                    ProfileRead::Confirmed
                } else {
                    ProfileRead::Current
                });
            }
            let writes = policy.writers.contains(actor);
            let suggests = policy.proposals && profile.read.is_some();
            if matches!(phase, ActorPhase::Speak | ActorPhase::Deliberate)
                && (writes || suggests)
                && allowed(
                    "profile-write",
                    knowledge.withheld(|s| matches!(s, Source::WriteProfile {})),
                )
            {
                profile.write = writes;
                profile.suggest = suggests;
            }
        }
        let cross_session = sources
            .iter()
            .any(|s| matches!(s, ContextSource::OwnHistory(_)))
            && allowed(
                "cross-session-summaries",
                knowledge.withheld(|s| s == &Source::CrossSessionSummaries {}),
            );
        let has_history = sources
            .iter()
            .any(|s| matches!(s, ContextSource::OwnHistory(_)));
        let can_compact = if has_history && phase != ActorPhase::Compact {
            let compact = self
                .visibility
                .context_sources_at(actor, ActorPhase::Compact, stages);
            validate_context_sources(actor, &compact)?;
            compact
                .iter()
                .any(|s| matches!(s, ContextSource::OwnHistory(_)))
        } else {
            has_history
        };
        let mut stores = Vec::new();
        for store in self.memory.declared_stores() {
            let read = allowed(
                "shared-read",
                if store.readers.contains(actor) {
                    knowledge.withheld(
                        |s| matches!(s, Source::Read {store: name} if name == &store.name),
                    )
                } else {
                    Some("store-readers")
                },
            );
            let write = allowed(
                "shared-write",
                if store.writers.contains(actor) {
                    knowledge.withheld(
                        |s| matches!(s, Source::Write {store: name} if name == &store.name),
                    )
                } else {
                    Some("store-writers")
                },
            );
            if read || write {
                stores.push(StoreGrant {
                    name: store.name.clone(),
                    namespace: format!("{scope}/{}/stores/{}", self.mode, store.name),
                    personal: self
                        .memory
                        .personal()
                        .is_some_and(|personal| personal.stores.contains(&store.name)),
                    read,
                    write,
                });
            }
        }
        Ok(NamespaceGrant {
            mode: self.mode,
            storage: self.storage_mode(actor),
            member: self.member_mode(actor),
            notes_namespace: locations.notes,
            personal_notes: self.personal_notes(actor),
            profile,
            digests: self.memory.digests().cloned().map(Box::new),
            items: None,
            offers: self
                .memory
                .carried()
                .iter()
                .filter(|slot| slot.author == actor)
                .cloned()
                .collect(),
            hold_checks: Vec::new(),
            holds: self
                .peering
                .holds()
                .iter()
                .filter(|gate| gate.sender == actor)
                .cloned()
                .collect(),
            notify_on_correction: self.memory.notify_on_correction(),
            revision: matches!(phase, ActorPhase::Deliberate | ActorPhase::Speak)
                && view == "main"
                && self.memory.note_revision().is_some_and(|policy| {
                    completed_turns >= policy.after_turns && policy.parts.contains(actor)
                }),
            scope: scope.into(),
            session: session.into(),
            view: view.into(),
            actor: actor.into(),
            phase,
            completed_turns,
            namespace: locations.history,
            sources,
            cross_session,
            timeline,
            can_compact,
            stores,
            withheld,
        })
    }
}

impl NamespaceGrant {
    pub fn request(&self) -> Request<'_> {
        Request {
            scope: &self.scope,
            session: &self.session,
            view: &self.view,
            actor: &self.actor,
            phase: self.phase,
            completed_turns: self.completed_turns,
        }
    }

    pub fn check(&self, expected: Request<'_>, namespace: &str) -> Result<()> {
        ensure!(
            expected == self.request() && self.namespace == namespace,
            "actor memory grant mismatch"
        );
        validate_context_sources(expected.actor, &self.sources)
    }

    pub fn namespace(&self) -> &str {
        &self.namespace
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    /// The owner of this actor's private records. Session-wide grants and
    /// shared stores continue to use the selected policy.
    pub fn storage_mode(&self) -> Mode {
        self.storage
    }
    pub fn member_mode(&self) -> Option<Mode> {
        self.member
    }
    pub fn items(&self) -> Option<&super::items::Selector> {
        self.items.as_deref()
    }

    pub fn offers(&self) -> &[super::items::Carried] {
        &self.offers
    }
    pub fn holds(&self) -> &[super::items::Hold] {
        &self.holds
    }

    /// Only a request with current item state can accept or release a hold.
    pub fn gate_open(&self, name: &str) -> Option<bool> {
        let i = self.holds.iter().position(|rule| rule.name == name)?;
        self.hold_checks.get(i).copied()
    }

    pub fn notes_namespace(&self) -> &str {
        &self.notes_namespace
    }
    pub fn personal_notes(&self) -> bool {
        self.personal_notes
    }
    pub fn digests(&self) -> Option<&super::DigestPolicy> {
        self.digests.as_deref().filter(|_| self.notes())
    }
    pub fn personal_store(&self, name: &str) -> bool {
        self.stores
            .iter()
            .any(|entry| entry.name == name && entry.personal)
    }
    /// Ordinary note operations never target the separate preference profile.
    pub fn uses_personal_storage(&self) -> bool {
        self.personal_notes || self.stores.iter().any(|entry| entry.personal)
    }
    pub fn uses_personal(&self) -> bool {
        self.uses_personal_storage() || self.profile != ProfileAccess::default()
    }
    pub fn profile(&self) -> ProfileAccess {
        self.profile
    }
    pub fn can_revise_notes(&self) -> bool {
        self.revision && self.notes()
    }
    pub fn notify_on_correction(&self) -> bool {
        self.notify_on_correction && self.notes()
    }
    pub fn can_compact(&self) -> bool {
        self.can_compact
    }
    pub fn history(&self) -> bool {
        self.sources
            .iter()
            .any(|s| matches!(s, ContextSource::OwnHistory(_)))
    }
    pub fn notes(&self) -> bool {
        self.sources
            .iter()
            .any(|s| matches!(s, ContextSource::OwnNotes(_)))
    }

    pub fn timeline(&self) -> bool {
        self.timeline && self.cross_session
    }
    pub fn transcript(&self) -> bool {
        self.sources.contains(&ContextSource::PublicTranscript)
    }
    pub fn cross_session(&self) -> bool {
        self.cross_session
    }
    /// A caller-specific boundary can narrow a mode's grant, never widen it.
    pub fn withhold_cross_session(&mut self, rule: &'static str) {
        if self.cross_session {
            self.cross_session = false;
            self.withheld.push(("cross-session-summaries", rule.into()));
        }
    }
    pub fn readable_stores(&self) -> impl Iterator<Item = &str> {
        self.stores
            .iter()
            .filter(|entry| entry.read)
            .map(|entry| entry.name.as_str())
    }
    pub fn writable_stores(&self) -> impl Iterator<Item = &str> {
        self.stores
            .iter()
            .filter(|entry| entry.write)
            .map(|entry| entry.name.as_str())
    }
    pub fn shared_store(&self, name: &str, writing: bool) -> Result<&str> {
        self.stores
            .iter()
            .find(|entry| {
                !entry.personal
                    && entry.name == name
                    && if writing { entry.write } else { entry.read }
            })
            .map(|entry| entry.namespace.as_str())
            .ok_or_else(|| anyhow::anyhow!("shared store access denied"))
    }
    pub fn withheld(&self) -> &[(&'static str, String)] {
        &self.withheld
    }
}

pub fn summary_namespace(actor_namespace: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut digest = Sha256::new();
    digest.update(b"kuru-context-summary-namespace-v1");
    digest.update((actor_namespace.len() as u64).to_be_bytes());
    digest.update(actor_namespace.as_bytes());
    let suffix = digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    format!("context-summary/{suffix}")
}
