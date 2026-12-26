//! Resolve independent, serializable choices into the ordinary policy objects.
//! The account is human-facing. Only statement keys and rule names enter events.
use super::*;
use crate::{ActivationPolicy, ActivationSource, DirectionPriority, SilentChoice, SpeakerPassing};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "standing",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Statement {
    Value(Value),
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeDeclaration {
    pub mode: Mode,
    /// A display label. Resolution always binds it to a computed digest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version_label: Option<String>,
    #[serde(default)]
    pub statements: BTreeMap<String, Statement>,
    #[serde(default)]
    pub claims: BTreeMap<String, Claim>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    pub sources: Vec<String>,
    pub disputed_because: Option<String>,
    pub departure: Option<Departure>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Departure {
    pub rule: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefaultChoice {
    pub source: String,
    pub choice: Statement,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeInspection {
    pub declaration: ModeDeclaration,
    pub defaults: BTreeMap<String, DefaultChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composition: Option<Box<composition::Resolved>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleOrigin {
    Declaration,
    Runtime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refusal {
    pub statement: String,
    pub origin: RuleOrigin,
    pub rule: String,
    pub reason: String,
}

impl Refusal {
    fn new(statement: &str, rule: &str, reason: &str) -> Self {
        Self {
            statement: statement.into(),
            rule: rule.into(),
            origin: if rule.starts_with("runtime.") {
                RuleOrigin::Runtime
            } else {
                RuleOrigin::Declaration
            },
            reason: reason.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusals(pub Vec<Refusal>);

impl std::fmt::Display for Refusals {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for fault in &self.0 {
            writeln!(fmt, "{} [{}] {}", fault.statement, fault.rule, fault.reason)?;
        }
        Ok(())
    }
}
impl std::error::Error for Refusals {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeNotice {
    pub defaults: BTreeMap<String, String>,
    pub departures: BTreeMap<String, String>,
}

impl ModeNotice {
    /// Event payloads contain only known statement, rule and default names.
    /// Reject free text when replaying an untrusted or old journal.
    pub fn valid(&self) -> bool {
        static SOURCES: LazyLock<Option<BTreeMap<String, String>>> = LazyLock::new(|| {
            let profile = ModeDeclaration::empty(Mode::default())
                .resolve(usize::MAX)
                .ok()?;
            Some(
                profile
                    .inspection
                    .defaults
                    .iter()
                    .map(|(key, value)| (key.clone(), value.source.clone()))
                    .collect(),
            )
        });
        let Some(sources) = SOURCES.as_ref() else {
            return false;
        };
        !(self.defaults.is_empty() && self.departures.is_empty())
            && self
                .defaults
                .iter()
                .all(|(key, source)| sources.get(key) == Some(source))
            && self
                .departures
                .iter()
                .all(|(key, rule)| departure_applies(key, rule) && !self.defaults.contains_key(key))
    }
}

impl ModeInspection {
    pub fn notice(&self) -> Option<ModeNotice> {
        let departures: BTreeMap<_, _> = self
            .declaration
            .claims
            .iter()
            .filter_map(|(key, claim)| Some((key.clone(), claim.departure.as_ref()?.rule.clone())))
            .collect();
        if self.defaults.is_empty() && departures.is_empty() {
            return None;
        }
        Some(ModeNotice {
            defaults: self
                .defaults
                .iter()
                .map(|(key, value)| (key.clone(), value.source.clone()))
                .collect(),
            departures,
        })
    }
}

struct Reader<'a> {
    declaration: &'a ModeDeclaration,
    defaults: BTreeMap<String, DefaultChoice>,
    known: BTreeSet<&'static str>,
    errors: Vec<Refusal>,
}

impl Reader<'_> {
    /// A missing entry uses its named default. Supplying none only works for
    /// statements with a defined absence behavior. Continue after a bad value
    /// to diagnose independent entries, and never release a partial profile.
    fn choice<T: DeserializeOwned + Serialize>(
        &mut self,
        key: &'static str,
        source: &'static str,
        default: T,
        none: Option<T>,
    ) -> T {
        self.known.insert(key);
        match self.declaration.statements.get(key) {
            None => {
                let Ok(value) = serde_json::to_value(&default) else {
                    self.errors.push(Refusal::new(
                        key,
                        "declaration.default",
                        "the reference choice cannot be serialized",
                    ));
                    return default;
                };
                let choice = if value.is_null() {
                    Statement::None
                } else {
                    Statement::Value(value)
                };
                self.defaults.insert(
                    key.into(),
                    DefaultChoice {
                        source: source.into(),
                        choice,
                    },
                );
            }
            Some(Statement::None) => match none {
                Some(value) => return value,
                None => self.errors.push(Refusal::new(
                    key,
                    "declaration.required",
                    "this choice cannot be disabled",
                )),
            },
            Some(Statement::Value(value)) => {
                if key == "units.roster"
                    && (!value.is_object()
                        || value
                            .get("public_origin")
                            .is_some_and(|rule| !rule.is_object()))
                {
                    self.errors.push(Refusal::new(
                        key,
                        "runtime.membership",
                        "a roster and its public origin need named fields",
                    ));
                    return default;
                }
                if key == "flow.opening"
                    && (!value.is_object()
                        || value.get("exchange").is_some_and(|rule| !rule.is_object())
                        || value
                            .get("cues")
                            .and_then(Value::as_array)
                            .is_some_and(|entries| entries.iter().any(|entry| !entry.is_object())))
                {
                    self.errors.push(Refusal::new(
                        key,
                        "runtime.participation",
                        "an opening, its exchange and its cues need named fields",
                    ));
                    return default;
                }
                if matches!(
                    key,
                    "memory.items" | "memory.ties" | "memory.carried" | "peering.holds"
                ) && let Err(rule) = items::check_shape(value)
                {
                    self.errors.push(Refusal::new(
                        key,
                        rule,
                        "item declarations must preserve source and cannot grant private access",
                    ));
                    return default;
                }
                if !value.is_null() && let Ok(decoded) = serde_json::from_value::<T>(value.clone())
                    // Require named bounds and prevent an authored seed
                    // from silently requesting an unsupported ability.
                    && (!matches!(key, "roles.seeds" | "work.workers") || serde_json::to_value(&decoded).ok().as_ref() == Some(value))
                {
                    return decoded;
                }
                if key == "expression.influences"
                    && value.as_object().is_some_and(|list| {
                        list.values().any(|entry| {
                            entry.get("visible_to_user").and_then(Value::as_bool) == Some(false)
                        })
                    })
                {
                    self.errors.push(Refusal::new(
                        key,
                        "runtime.public_drivers",
                        "every driver must be visible to the person",
                    ));
                    return default;
                }
                if key == "condition.level"
                    && value
                        .get("zones")
                        .and_then(Value::as_array)
                        .is_some_and(|zones| {
                            zones.iter().any(|zone| {
                                zone.get("grant").is_some() || zone.get("allow").is_some()
                            })
                        })
                {
                    self.errors.push(Refusal::new(
                        key,
                        "runtime.restriction",
                        "a zone can only withhold abilities and cannot grant them",
                    ));
                    return default;
                }
                if key == "units.roster"
                    && let Some(events) = value.get("events").and_then(serde_json::Value::as_object)
                    && let Some((cause, _)) = events.iter().find(|(_, changes)| {
                        changes.as_array().is_some_and(|items| {
                            items.iter().any(|action| {
                                action.get("join_histories").is_some()
                                    || action.get("action").and_then(serde_json::Value::as_str)
                                        == Some("join_histories")
                            })
                        })
                    })
                {
                    self.errors.push(Refusal::new(
                        key,
                        "runtime.isolation",
                        &format!("{cause}: private histories are never combined"),
                    ));
                    return default;
                }
                self.errors.push(Refusal::new(
                    key,
                    match key {
                        "expression.influences"
                        | "expression.voices"
                        | "expression.faces"
                        | "expression.observer" => "runtime.public_drivers",
                        "flow.contributions" if value.is_object() => "runtime.truthful_record",
                        "work.apparent_origin" => "runtime.truthful_record",
                        "work.workers" => "runtime.worker_limits",
                        "peering.relationships"
                            if value.as_object().is_some_and(|rules| {
                                rules.values().any(|rule| {
                                    ["command", "commands", "supervisor"]
                                        .iter()
                                        .any(|field| rule.get(field).is_some())
                                })
                            }) =>
                        {
                            "runtime.equal_peers"
                        }
                        "peering.relationships" => "runtime.valid_edges",
                        "peering.consent" => "runtime.equal_peers",
                        "attention.order" => "runtime.speaker_eligibility",
                        "attention.procedure" => "runtime.exercise_bounds",
                        "memory.development" => "runtime.development",
                        "memory.experience" => "runtime.experience",
                        "memory.items" | "memory.ties" | "memory.carried" | "peering.holds" => {
                            "runtime.item_rules"
                        }
                        "condition.level" => "runtime.restriction",
                        "condition.frames" | "condition.pace" => "runtime.condition",
                        "units.roster" => "runtime.membership",
                        "units.kinds" => "runtime.unit_kind",
                        "units.centre" | "units.inside" | "layout.order" | "layout.links"
                        | "layout.regions" | "layout.outside" => "runtime.equal_peers",
                        _ => "declaration.value",
                    },
                    "unsupported statement value",
                ));
            }
        }
        default
    }

    fn expression(&mut self, units: &units::Units, peers: &[Part]) -> expression::Expression {
        let expression = expression::Expression {
            influences: self.choice(
                "expression.influences",
                "no_wordless_labels",
                BTreeMap::new(),
                Some(BTreeMap::new()),
            ),
            voices: self.choice(
                "expression.voices",
                "usual_voice",
                BTreeMap::new(),
                Some(BTreeMap::new()),
            ),
            faces: self.choice(
                "expression.faces",
                "no_faces",
                BTreeMap::new(),
                Some(BTreeMap::new()),
            ),
            observer: self.choice("expression.observer", "no_observer", None, Some(None)),
        };
        for (key, result) in [
            ("expression.influences", expression.check_influences(units)),
            ("expression.voices", expression.check_voices(peers)),
            ("expression.faces", expression.check_faces(peers)),
        ] {
            if let Err(error) = result {
                self.errors.push(Refusal::new(
                    key,
                    "runtime.public_drivers",
                    &error.to_string(),
                ));
            }
        }
        expression
    }

    fn conditions(&mut self, peers: &[Part]) -> condition::Conditions {
        let conditions = condition::Conditions {
            scope: self.choice(
                "condition.scope",
                "this_session",
                condition::Scope::Session,
                None,
            ),
            quantity: self.choice("condition.level", "no_condition", None, Some(None)),
            frames: self.choice("condition.frames", "no_frame", None, Some(None)),
            pace: self.choice(
                "condition.pace",
                "unpaced",
                BTreeMap::new(),
                Some(BTreeMap::new()),
            ),
        };
        if let Some(quantity) = &conditions.quantity
            && let Err(error) = quantity.validate()
        {
            self.errors.push(Refusal::new(
                "condition.level",
                "runtime.restriction",
                &error.to_string(),
            ));
        }
        if let Some(frames) = &conditions.frames
            && let Err(error) = frames.validate()
        {
            self.errors.push(Refusal::new(
                "condition.frames",
                "runtime.condition",
                &error.to_string(),
            ));
        }
        if let Err(error) = conditions.check_pace(peers) {
            self.errors.push(Refusal::new(
                "condition.pace",
                "runtime.condition",
                &error.to_string(),
            ));
        }
        conditions
    }

    fn work_policy(&mut self) -> crate::WorkPolicy {
        let defaults = crate::WorkPolicy::default();
        let work = crate::WorkPolicy {
            order: self.choice("work.order", "deliberate_then_speak", defaults.order, None),
            workspace: self.choice(
                "work.workspace",
                "all_parts",
                defaults.workspace,
                Some(crate::WorkspaceTools::None),
            ),
            handoffs: self.choice(
                "work.handoffs",
                "parts",
                defaults.handoffs,
                Some(crate::Handoffs::None),
            ),
            workers: self.choice("work.workers", "runtime_limits", defaults.workers, None),
            results: self.choice("work.results", "requester", defaults.results, None),
            speaker_inputs: self.choice(
                "work.speaker_inputs",
                "own_or_members",
                defaults.speaker_inputs,
                Some(crate::SpeakerInputs::None),
            ),
            background_results: self.choice(
                "work.background_results",
                "initiator_only",
                defaults.background_results,
                Some(crate::BackgroundAccess::InitiatorOnly),
            ),
            background_takeover: self.choice(
                "work.background_takeover",
                "initiator_only",
                defaults.background_takeover,
                Some(crate::BackgroundAccess::InitiatorOnly),
            ),
        };
        if let Err(error) = work.handoffs.validate() {
            self.errors.push(Refusal::new(
                "work.handoffs",
                "runtime.handoff_weights",
                &error.to_string(),
            ));
        }
        if let Err(error) = work.workers.validate() {
            self.errors.push(Refusal::new(
                "work.workers",
                "runtime.worker_limits",
                &error.to_string(),
            ));
        }
        work
    }

    fn scoped_memory(
        &mut self,
        seeds: &[Part],
        units: &[Part],
        limit: usize,
        conditions: &condition::Conditions,
    ) -> DeclaredMemory {
        let personal: Option<PersonalMemory> =
            self.choice("memory.personal", "project_only", None, Some(None));
        let profile: Option<ProfilePolicy> =
            self.choice("memory.profile", "no_profile", None, Some(None));
        let timeline = self.choice("memory.timeline", "no_report_readers", vec![], Some(vec![]));
        let stores = self.choice("memory.stores", "private_only", vec![], Some(vec![]));
        let consolidation: Option<ConsolidationPlan> =
            self.choice("memory.consolidation", "own_history", None, Some(None));
        let digests: Option<DigestPolicy> =
            self.choice("memory.digests", "no_digests", None, Some(None));
        if let Some(policy) = &digests
            && let Err(error) = policy.validate()
        {
            self.errors.push(Refusal::new(
                "memory.digests",
                "runtime.consolidation",
                &error.to_string(),
            ));
        }
        let development: Vec<development::DevelopmentTrack> =
            self.choice("memory.development", "no_tracks", vec![], Some(vec![]));
        let experience: Vec<development::Parameter> =
            self.choice("memory.experience", "fixed_values", vec![], Some(vec![]));
        let roster = seeds.iter().map(|part| part.id.clone()).collect();
        let ceiling = consolidation
            .as_ref()
            .map_or(MAX_PROPOSALS, |plan| plan.max_proposals_per_part);
        let proposals = self.choice("memory.proposals", "bounded_proposals", ceiling, Some(0));
        if let Some(plan) = &consolidation
            && let Err(error) = validate_consolidation_plan(plan, &roster)
        {
            self.errors.push(Refusal::new(
                "memory.consolidation",
                "runtime.consolidation",
                &error.to_string(),
            ));
        }
        if proposals > MAX_PROPOSALS || consolidation.is_some() && proposals != ceiling {
            self.errors.push(Refusal::new("memory.proposals", "runtime.proposal_limit",
                "the proposal limit must match the selected plan and remain within the runtime ceiling"));
        }
        if let Err(error) = development::validate(&development, &roster) {
            self.errors.push(Refusal::new(
                "memory.development",
                "runtime.development",
                &error.to_string(),
            ));
        } else if self.declaration.statements.contains_key("memory.proposals")
            && development
                .iter()
                .flat_map(|track| &track.steps)
                .filter_map(|step| step.plan.as_ref())
                .any(|plan| plan.max_proposals_per_part > proposals)
        {
            self.errors.push(Refusal::new(
                "memory.development",
                "runtime.development",
                "a stage plan exceeds the declared proposal limit",
            ));
        }
        if let Err(error) =
            development::validate_experience(&experience, &development, &roster, limit)
        {
            self.errors.push(Refusal::new(
                "memory.experience",
                "runtime.experience",
                &error.to_string(),
            ));
        }
        let items: Vec<items::Kind> =
            self.choice("memory.items", "recent_notes", vec![], Some(vec![]));
        if let Err(error) = items::validate(
            &items,
            &roster,
            conditions,
            &development,
            personal.as_ref(),
            units,
        ) {
            self.errors.push(Refusal::new(
                "memory.items",
                "runtime.item_rules",
                &error.to_string(),
            ));
        }
        DeclaredMemory {
            ties: self.choice("memory.ties", "separate_accounts", vec![], Some(vec![])),
            carried: self.choice("memory.carried", "no_carriers", vec![], Some(vec![])),
            personal,
            profile,
            timeline,
            items,
            stores,
            consolidation,
            digests,
            development,
            experience,
            proposal_limit: Some(proposals),
            ..DeclaredMemory::default()
        }
    }

    fn check_claims(&mut self) {
        if let Some(label) = &self.declaration.version_label
            && !super::version::valid_label(label)
        {
            self.errors.push(Refusal::new(
                "version_label",
                "declaration.value",
                "use a trimmed single line of 1–80 bytes",
            ));
        }
        for key in self.declaration.statements.keys() {
            if key == "memory.join_histories" {
                self.errors.push(Refusal::new(
                    key,
                    "runtime.isolation",
                    "private histories are never combined",
                ));
            } else if !self.known.contains(key.as_str()) {
                self.errors.push(Refusal::new(
                    key,
                    "declaration.known",
                    "unsupported statement",
                ));
            }
        }
        for (key, account) in &self.declaration.claims {
            if !self.declaration.statements.contains_key(key) || !self.known.contains(key.as_str())
            {
                self.errors.push(Refusal::new(
                    key,
                    "declaration.claim",
                    "claim must identify a declared choice",
                ));
            }
            if account.sources.is_empty()
                || account.sources.iter().any(|s| s.trim().is_empty())
                || account
                    .disputed_because
                    .as_ref()
                    .is_some_and(|s| s.trim().is_empty())
            {
                self.errors.push(Refusal::new(
                    key,
                    "declaration.sources",
                    "name the source and grounds for any dispute",
                ));
            }
            if let Some(departure) = &account.departure
                && (departure.reason.trim().is_empty() || !departure_applies(key, &departure.rule))
            {
                self.errors.push(Refusal::new(
                    key,
                    "declaration.departure",
                    "name an applicable rule and explain the departure",
                ));
            }
        }
    }
}

fn departure_applies(key: &str, rule: &str) -> bool {
    match key {
        "roles.seeds" => matches!(
            rule,
            "runtime.equal_peers" | "runtime.part_limit" | "runtime.identity"
        ),
        "roles.required" => rule == "runtime.role_coverage",
        "units.kinds" => rule == "runtime.unit_kind",
        "expression.influences"
        | "expression.voices"
        | "expression.faces"
        | "expression.observer" => rule == "runtime.public_drivers",
        "condition.level" => rule == "runtime.restriction",
        "condition.pace" | "condition.frames" => rule == "runtime.condition",
        "units.roster" => rule == "runtime.membership",
        "units.centre" | "units.inside" => rule == "runtime.equal_peers",
        "roles.order" => rule == "runtime.order",
        "layout.order" => matches!(rule, "runtime.order" | "runtime.equal_peers"),
        "layout.regions" | "layout.links" => {
            matches!(rule, "runtime.reach" | "runtime.equal_peers")
        }
        "layout.outside" => matches!(rule, "runtime.current_signal" | "runtime.equal_peers"),
        "facing.source" | "facing.history" => rule == "runtime.current_signal",
        "memory.proposals" => rule == "runtime.proposal_limit",
        "memory.personal"
        | "memory.profile"
        | "memory.timeline"
        | "memory.stores"
        | "visibility.withhold" => rule == "runtime.isolation",
        "memory.development" => matches!(
            rule,
            "runtime.development" | "runtime.membership" | "runtime.role_coverage"
        ),
        "memory.experience" => rule == "runtime.experience",
        "memory.items" | "memory.ties" | "memory.carried" | "peering.holds" => matches!(
            rule,
            "runtime.item_rules" | "runtime.isolation" | "runtime.truthful_record"
        ),
        "facing.dynamic" | "facing.eligible" => rule == "runtime.speaker_eligibility",
        "models.codex_parts" => rule == "runtime.model_selection",
        "attention.order" => rule == "runtime.speaker_eligibility",
        "conversation.exercises" | "attention.procedure" => rule == "runtime.exercise_bounds",
        "flow.participation" | "flow.opening" => rule == "runtime.participation",
        "roles.registers" => rule == "runtime.register",
        "flow.contributors" => rule == "runtime.isolation",
        "work.handoffs" => rule == "runtime.handoff_weights",
        "work.workers" => rule == "runtime.worker_limits",
        "work.workspace" | "work.results" | "work.speaker_inputs" => rule == "runtime.equal_peers",
        "memory.consolidation" | "memory.digests" => rule == "runtime.consolidation",
        "peering.direct" | "peering.consent" => rule == "runtime.equal_peers",
        "flow.contributions" => matches!(rule, "runtime.equal_peers" | "runtime.truthful_record"),
        "work.apparent_origin" => rule == "runtime.truthful_record",
        "peering.relationships" => matches!(rule, "runtime.valid_edges" | "runtime.equal_peers"),
        "visibility.history" | "visibility.notes" | "visibility.transcript" => {
            rule == "runtime.isolation"
        }
        _ => false,
    }
}

impl ModeDeclaration {
    pub fn empty(mode: Mode) -> Self {
        Self {
            mode,
            version_label: None,
            statements: BTreeMap::new(),
            claims: BTreeMap::new(),
        }
    }

    /// Spell out every choice, including deliberate absences. New statements
    /// are registered only once, at the point that supplies them to a policy.
    ///
    /// # Panics
    /// Requires a shipped mode from [`Mode::ALL`]. File definitions supply
    /// their own seeds and use [`Self::resolve`] instead.
    pub fn reference(mode: Mode) -> Self {
        let empty = Self::empty(mode);
        #[expect(
            clippy::expect_used,
            reason = "Only Mode::ALL seed tables and constant reference choices reach this constructor, validated in full by the mode goldens"
        )]
        let reference = empty.resolve(usize::MAX).expect("valid reference defaults");
        let statements = reference
            .inspection
            .defaults
            .iter()
            .map(|(key, default)| (key.clone(), default.choice.clone()))
            .collect();
        Self {
            statements,
            ..empty
        }
    }

    /// Shipped policies start with explicit choices on every axis.
    ///
    /// # Panics
    /// Requires a member of [`Mode::ALL`] just like [`Self::reference`].
    pub fn builtin(mode: Mode) -> Self {
        let mut declaration = Self::reference(mode);
        builtins::tailor(&mut declaration);
        declaration
    }

    pub fn replace_contested(
        &self,
        key: &str,
        statement: Statement,
        account: Claim,
        max_parts: usize,
    ) -> Result<ModeProfile, Refusals> {
        if !self
            .claims
            .get(key)
            .is_some_and(|claim| claim.disputed_because.is_some())
        {
            return Err(Refusals(vec![Refusal::new(
                key,
                "declaration.contested",
                "no dispute was declared for this choice",
            )]));
        }
        let mut next = self.clone();
        next.statements.insert(key.into(), statement);
        next.claims.insert(key.into(), account);
        next.resolve(max_parts)
    }

    pub fn resolve(&self, max_parts: usize) -> Result<ModeProfile, Refusals> {
        let mut reader = Reader {
            declaration: self,
            defaults: BTreeMap::new(),
            known: BTreeSet::new(),
            errors: Vec::new(),
        };
        let seeds = reader.choice(
            "roles.seeds",
            "framework_seeds",
            crate::framework::builtin_seed_parts(self.mode),
            None,
        );
        let order = reader.choice(
            "roles.order",
            "seed_order",
            seeds.iter().map(|part| part.id.clone()).collect::<Vec<_>>(),
            None,
        );
        let required = reader.choice(
            "roles.required",
            "seed_roles",
            seeds
                .iter()
                .map(|part| part.role.clone())
                .collect::<BTreeSet<_>>(),
            None,
        );
        let units = units::Units {
            roster: reader.choice(
                "units.roster",
                "known_roles",
                units::Roster::default(),
                Some(units::Roster {
                    set: units::Set::Closed,
                    ..Default::default()
                }),
            ),
            kinds: reader.choice(
                "units.kinds",
                "ordinary_peers",
                BTreeMap::new(),
                Some(BTreeMap::new()),
            ),
            centre: reader.choice(
                "units.centre",
                "no_centre",
                units::Centre::default(),
                Some(units::Centre::default()),
            ),
            inside: reader.choice(
                "units.inside",
                "flat",
                BTreeMap::new(),
                Some(BTreeMap::new()),
            ),
        };
        if let Err(error) = units.validate_roster(&seeds, max_parts) {
            reader.errors.push(Refusal::new(
                "units.roster",
                "runtime.membership",
                &format!("{error:#}"),
            ));
        }
        if let Err(error) = units.validate_kinds(&seeds) {
            reader.errors.push(Refusal::new(
                "units.kinds",
                "runtime.unit_kind",
                &error.to_string(),
            ));
        }
        for (key, result) in [
            ("units.centre", units.validate_centre(&seeds)),
            ("units.inside", units.validate_contents(&seeds)),
        ] {
            if let Err(error) = result {
                reader
                    .errors
                    .push(Refusal::new(key, "runtime.equal_peers", &error.to_string()));
            }
        }
        let peers = units.peers(&seeds);
        reader
            .errors
            .extend(role_faults(&seeds, &order, &required, &units, max_parts));
        let registers = reader.choice(
            "roles.registers",
            "seed_wording",
            BTreeMap::new(),
            Some(BTreeMap::new()),
        );
        if let Err(error) = opening::check_registers(&registers, &peers) {
            reader.errors.push(Refusal::new(
                "roles.registers",
                "runtime.register",
                &error.to_string(),
            ));
        }
        let direct = reader.choice("peering.direct", "active_peers", true, Some(false));
        let edges = reader.choice(
            "peering.relationships",
            "reference_relationships",
            edges::Edges::default(),
            Some(edges::Edges(BTreeMap::new())),
        );
        if let Err(error) = edges
            .validate()
            .and_then(|()| edges.validate_voices(&peers))
        {
            reader.errors.push(Refusal::new(
                "peering.relationships",
                "runtime.valid_edges",
                &format!("{error:#}"),
            ));
        }
        let interactions = interaction::Rules {
            consent: reader.choice(
                "peering.consent",
                "no_consent_steps",
                BTreeMap::new(),
                Some(BTreeMap::new()),
            ),
            apparent_origin: reader.choice(
                "work.apparent_origin",
                "true_origin",
                BTreeMap::new(),
                Some(BTreeMap::new()),
            ),
        };
        if let Err(error) = interactions.validate(&peers) {
            reader.errors.push(Refusal::new(
                "work.apparent_origin",
                "runtime.truthful_record",
                &error.to_string(),
            ));
        }
        let contributions = reader.choice(
            "flow.contributions",
            "own_and_member_drafts",
            true,
            Some(false),
        );
        let activation = ActivationPolicy {
            source: reader.choice(
                "facing.source",
                "current_report",
                ActivationSource::Report,
                None,
            ),
            history: reader.choice("facing.history", "no_carryover", None, Some(None)),
            precedence: reader.choice(
                "facing.precedence",
                "target_then_focus",
                DirectionPriority::TargetThenFocus,
                None,
            ),
            fallback: reader.choice(
                "facing.fallback",
                "authored_order",
                SilentChoice::AuthoredOrder,
                Some(SilentChoice::StableId),
            ),
            passing: reader.choice(
                "facing.passing",
                "fixed",
                SpeakerPassing::Fixed,
                Some(SpeakerPassing::Fixed),
            ),
        };
        for (key, check) in [
            (
                "facing.source",
                ActivationPolicy {
                    source: activation.source,
                    ..Default::default()
                },
            ),
            (
                "facing.history",
                ActivationPolicy {
                    history: activation.history,
                    ..Default::default()
                },
            ),
        ] {
            if let Err(error) = check.validate() {
                reader.errors.push(Refusal::new(
                    key,
                    "runtime.current_signal",
                    &error.to_string(),
                ));
            }
        }
        let codex_parts = reader
            .choice::<Option<crate::PartModels>>(
                "models.codex_parts",
                "no_part_override",
                None,
                Some(None),
            )
            .unwrap_or_default();
        if let Err(error) = crate::config::selection::validate_parts(&codex_parts) {
            reader.errors.push(Refusal::new(
                "models.codex_parts",
                "runtime.model_selection",
                &error.to_string(),
            ));
        }
        let conditions = Arc::new(reader.conditions(&peers));
        let expression = Arc::new(reader.expression(&units, &peers));
        let work = reader.work_policy();
        let participation = reader.choice::<Option<participation::Participation>>(
            "flow.participation",
            "work_order",
            None,
            Some(None),
        );
        if let Some(rule) = &participation
            && let Err(error) = rule.validate(work.order)
        {
            reader.errors.push(Refusal::new(
                "flow.participation",
                "runtime.participation",
                &error.to_string(),
            ));
        }
        let opening = reader.choice::<Option<opening::Opening>>(
            "flow.opening",
            "ordinary_invitation",
            None,
            Some(None),
        );
        if let Some(rule) = &opening
            && let Err(error) = rule.validate(&peers, work.order, participation.as_ref())
        {
            reader.errors.push(Refusal::new(
                "flow.opening",
                "runtime.participation",
                &error.to_string(),
            ));
        }
        let contributors = reader.choice::<Option<Vec<String>>>(
            "flow.contributors",
            "eligible_senders",
            None,
            Some(None),
        );
        if let Some(ids) = &contributors
            && (ids.is_empty()
                || work.speaker_inputs != crate::SpeakerInputs::AllContributions
                || validate_recipients(ids, &seeds.iter().map(|p| p.id.clone()).collect()).is_err())
        {
            reader.errors.push(Refusal::new(
                "flow.contributors",
                "runtime.isolation",
                "specify distinct seed identities with all_contributions",
            ));
        }
        if edges
            .0
            .values()
            .any(|rule| rule.public_voice == edges::PublicVoice::Joint)
            && (!contributions || work.speaker_inputs == crate::SpeakerInputs::None)
        {
            reader.errors.push(Refusal::new(
                "peering.relationships",
                "runtime.valid_edges",
                "joint speech requires member contributions",
            ));
        }
        if !contributions && work.speaker_inputs == crate::SpeakerInputs::AllContributions {
            reader.errors.push(Refusal::new(
                "work.speaker_inputs",
                "flow.contributions",
                "cannot share all contributions when the flow withholds them",
            ));
        }
        let eligible = reader.choice(
            "facing.eligible",
            "all_active",
            facing::SpeakerEligibility::All,
            None,
        );
        let dynamic = reader.choice(
            "facing.dynamic",
            "peer_choice",
            facing::FacingDynamic::Peers,
            Some(facing::FacingDynamic::Peers),
        );
        for (key, result) in [
            ("facing.eligible", eligible.validate(&peers)),
            (
                "facing.dynamic",
                facing::validate_policy(&dynamic, &peers, &eligible),
            ),
        ] {
            if let Err(error) = result {
                reader.errors.push(Refusal::new(
                    key,
                    "runtime.speaker_eligibility",
                    &error.to_string(),
                ));
            }
        }
        if let Err(error) = expression.check_exchanges(&peers, &eligible) {
            reader.errors.push(Refusal::new(
                "expression.voices",
                "runtime.public_drivers",
                &error.to_string(),
            ));
        }
        let attention = attention::Rules {
            order: reader.choice("attention.order", "no_matter_order", None, Some(None)),
            procedure: reader.choice("attention.procedure", "no_procedure", None, Some(None)),
        };
        for (key, rule, check) in [
            (
                "attention.order",
                "runtime.speaker_eligibility",
                attention.check_order(&peers, &eligible, dynamic.designation().is_some()),
            ),
            (
                "attention.procedure",
                "runtime.exercise_bounds",
                attention.check_procedure(),
            ),
        ] {
            if let Err(error) = check {
                reader
                    .errors
                    .push(Refusal::new(key, rule, &error.to_string()));
            }
        }
        let arrangement = arrangement::Arrangement {
            order: reader.choice("layout.order", "no_ranking", None, Some(None)),
            regions: reader.choice(
                "layout.regions",
                "no_regions",
                BTreeMap::new(),
                Some(BTreeMap::new()),
            ),
            links: reader.choice("layout.links", "no_links", vec![], Some(vec![])),
            outside: reader.choice(
                "layout.outside",
                "no_outside_contacts",
                vec![],
                Some(vec![]),
            ),
        };
        for (key, rule, check) in
            arrangement.checks(&peers, &eligible, dynamic.designation().is_some())
        {
            if let Err(error) = check {
                reader
                    .errors
                    .push(Refusal::new(key, rule, &error.to_string()));
            }
        }
        let memory = reader.scoped_memory(&peers, &seeds, max_parts, &conditions);
        let holds = reader.choice("peering.holds", "immediate_delivery", vec![], Some(vec![]));
        let voiced = peers.iter().map(|part| part.id.clone()).collect();
        for (statement, check) in items::transfer::checks(&memory, &holds, &voiced, &conditions) {
            if let Err(error) = check {
                reader.errors.push(Refusal::new(
                    statement,
                    "runtime.item_rules",
                    &error.to_string(),
                ));
            }
        }
        if let Err((rule, error)) =
            development::validate_effects(&memory.development, &units, &seeds, &required, max_parts)
        {
            reader.errors.push(Refusal::new(
                "memory.development",
                rule,
                &format!("{error:#}"),
            ));
        }
        let withhold: Vec<VisibilityRule> = reader.choice(
            "visibility.withhold",
            "no_withdrawals",
            vec![],
            Some(vec![]),
        );
        let actors = peers.iter().map(|part| part.id.as_str()).collect();
        if let Err(error) = visibility::validate_timeline(memory.timeline_readers(), &actors) {
            reader.errors.push(Refusal::new(
                "memory.timeline",
                "runtime.isolation",
                &error.to_string(),
            ));
        }
        let names = visibility::store_names(&memory.stores, &actors).unwrap_or_else(|error| {
            reader.errors.push(Refusal::new(
                "memory.stores",
                "runtime.isolation",
                &error.to_string(),
            ));
            memory
                .stores
                .iter()
                .map(|store| store.name.as_str())
                .collect()
        });
        if let Some(personal) = memory.personal()
            && let Err(error) = personal.validate(&actors, &names)
        {
            reader.errors.push(Refusal::new(
                "memory.personal",
                "runtime.isolation",
                &error.to_string(),
            ));
        }
        if let Some(profile) = memory.profile()
            && let Err(error) = profile.validate(&actors)
        {
            reader.errors.push(Refusal::new(
                "memory.profile",
                "runtime.isolation",
                &error.to_string(),
            ));
        }
        if let Err(error) = visibility::validate_rules(&withhold, &names, &actors) {
            reader.errors.push(Refusal::new(
                "visibility.withhold",
                "runtime.isolation",
                &error.to_string(),
            ));
        }
        let visibility = ReferenceVisibility {
            withhold,
            history: reader.choice("visibility.history", "own_history", true, Some(false)),
            notes: reader.choice("visibility.notes", "own_notes", true, Some(false)),
            transcript: reader.choice(
                "visibility.transcript",
                "public_transcript",
                true,
                Some(false),
            ),
        };
        let exercises: Vec<crate::conversation::Exercise> = reader.choice(
            "conversation.exercises",
            "no_exercises",
            vec![],
            Some(vec![]),
        );
        if let Err(error) = crate::conversation::validate_exercises(&exercises) {
            reader.errors.push(Refusal::new(
                "conversation.exercises",
                "runtime.exercise_bounds",
                &error.to_string(),
            ));
        }
        reader.check_claims();
        if !reader.errors.is_empty() {
            return Err(Refusals(reader.errors));
        }
        let profile = ModeProfile {
            mode: self.mode,
            ownership: Default::default(),
            roles: Arc::new(ReferenceRoles {
                registers,
                seeds,
                order,
                required,
            }),
            units,
            conditions,
            expression,
            attention: Arc::new(attention),
            arrangement: Arc::new(arrangement),
            interactions: Arc::new(interactions),
            peering: Arc::new(ReferencePeering {
                direct,
                edges,
                holds,
            }),
            flow: Arc::new(ReferenceFlow {
                opening,
                contributions,
                contributors,
                participation,
            }),
            facing: Arc::new(dynamic),
            eligible,
            codex_parts,
            exercises: exercises.into(),
            work,
            activation,
            visibility: Arc::new(visibility),
            memory: Arc::new(memory),
            inspection: Arc::new(ModeInspection {
                declaration: self.clone(),
                defaults: reader.defaults,
                composition: None,
            }),
        };
        profile.validate(max_parts).map_err(|error| {
            Refusals(vec![Refusal::new(
                "roles.seeds",
                "runtime.identity",
                &error.to_string(),
            )])
        })?;
        Ok(profile)
    }
}

pub(super) fn builtin(mode: Mode) -> ModeProfile {
    static PROFILES: LazyLock<Vec<ModeProfile>> = LazyLock::new(|| {
        Mode::ALL
            .into_iter()
            .map(|mode| {
                #[expect(
                    clippy::expect_used,
                    reason = "Mode::ALL resolves shipped constants only and the mode golden tests cover every entry"
                )]
                let profile = ModeDeclaration::builtin(mode)
                    .resolve(usize::MAX)
                    .expect("valid built-in statements");
                profile
            })
            .collect()
    });
    #[expect(
        clippy::expect_used,
        reason = "The caller selects a shipped Mode::ALL entry and PROFILES maps each one exactly once, file modes use the checked catalog"
    )]
    let profile = PROFILES
        .iter()
        .find(|profile| profile.mode == mode)
        .expect("registered mode");
    profile.clone()
}

pub(super) fn role_faults(
    seeds: &[Part],
    authored: &[String],
    required: &BTreeSet<String>,
    units: &units::Units,
    max_parts: usize,
) -> Vec<Refusal> {
    let mut errors = Vec::new();
    if seeds.is_empty() || seeds.len() > max_parts {
        errors.push(Refusal::new(
            "roles.seeds",
            "runtime.part_limit",
            "invalid mode seed count",
        ));
    }
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    for (index, part) in seeds.iter().enumerate() {
        let key = format!("roles.seeds[{index}]");
        if part.id.contains('/') || matches!(part.id.as_str(), "." | "..") {
            errors.push(Refusal::new(
                &key,
                "runtime.identity",
                "invalid identity namespace subject",
            ));
        }
        if !ids.insert(part.id.as_str()) {
            errors.push(Refusal::new(
                &key,
                "runtime.identity",
                "duplicate mode seed ID",
            ));
        }
        if !names.insert(part.name.to_ascii_lowercase()) {
            errors.push(Refusal::new(
                &key,
                "runtime.identity",
                "duplicate mode seed name",
            ));
        }
        if !part.active
            || part.id.trim().is_empty()
            || part.id.contains('\0')
            || part.name.trim().is_empty()
            || part.name.contains('\0')
            || part.role.trim().is_empty()
            || if units.voiced(&part.id) {
                !crate::canonical_peer_instruction(&part.instruction)
                    .is_ok_and(|wrapped| wrapped == part.instruction)
            } else {
                !part.instruction.is_empty()
            }
        {
            errors.push(Refusal::new(
                &key,
                "runtime.equal_peers",
                "invalid mode seed identity or instruction",
            ));
        }
    }
    if authored.len() != seeds.len()
        || authored.iter().collect::<BTreeSet<_>>().len() != seeds.len()
        || !authored.iter().all(|id| ids.contains(id.as_str()))
    {
        errors.push(Refusal::new(
            "roles.order",
            "runtime.order",
            "invalid authored seed order",
        ));
    }
    if required.is_empty()
        || !required
            .iter()
            .all(|role| seeds.iter().any(|part| &part.role == role))
    {
        errors.push(Refusal::new(
            "roles.required",
            "runtime.role_coverage",
            "required mode role is uncovered",
        ));
    }
    errors
}
