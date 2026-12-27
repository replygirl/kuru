//! Live unit changes are conditional membership writes. Their public receipt
//! describes attributes and identities only. A selected contribution travels
//! once, in the same write, to a fresh actor's own namespace.
use super::*;
use kuru_connectors::project_text;
use kuru_core::units::{Change, Set, Standing};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitChange {
    pub revision: Uuid,
    pub cause: String,
    pub standing: Standing,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    received: bool,
}

impl UnitChange {
    pub(crate) fn from_public(revision: Uuid) -> Self {
        Self {
            revision,
            cause: "public-origin".into(),
            standing: Standing::Active,
            received: true,
        }
    }

    pub(crate) fn from_stage(
        previous: Option<&Self>,
        revision: Uuid,
        cause: String,
        standing: Standing,
    ) -> Self {
        Self {
            revision,
            cause,
            standing,
            received: previous.is_some_and(|change| change.received),
        }
    }

    /// This identity carries contributions stored under its own key.
    pub(crate) fn received(&self) -> bool {
        self.received
    }

    pub(crate) fn valid(&self) -> bool {
        !self.cause.is_empty()
            && self.cause.len() <= 64
            && self
                .cause
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    }
}

pub(super) fn validate_changes(topology: &Topology) -> Result<()> {
    for (id, change) in &topology.changes {
        ensure!(
            change.valid()
                && topology
                    .parts
                    .iter()
                    .any(|p| &p.id == id && p.active == (change.standing == Standing::Active)),
            "unit standing does not match membership"
        );
    }
    Ok(())
}

impl Topology {
    pub fn standing(&self, part: &Part) -> Standing {
        self.changes.get(&part.id).map_or_else(
            || {
                if part.active {
                    Standing::Active
                } else {
                    Standing::Archived
                }
            },
            |change| change.standing,
        )
    }

    fn participant(&self, who: &str) -> Result<&Part> {
        let mut matches = self
            .parts
            .iter()
            .filter(|p| p.id == who || p.name.eq_ignore_ascii_case(who));
        let unit = matches.next().context("unknown unit name or ID")?;
        ensure!(matches.next().is_none(), "ambiguous unit name, use an ID");
        Ok(unit)
    }
}

/// The reversible delta has no instructions, grants, notes or histories.
#[derive(Serialize, Deserialize, PartialEq, Eq)]
struct Attributes {
    name: String,
    role: String,
    standing: Standing,
}

impl Attributes {
    fn read(topology: &Topology, part: &Part) -> Self {
        let (name, role) = topology_state::own_label(topology, part);
        Self {
            name,
            role,
            standing: topology.standing(part),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Delta {
    before: Option<Attributes>,
    after: Attributes,
}

#[derive(Default)]
struct Edits {
    affected: BTreeSet<String>,
    expected: Vec<(String, StateExpectation)>,
    updates: Vec<(String, Value)>,
}

fn record_key(keys: &StateKeys, revision: Uuid) -> String {
    format!("{}/changes/{revision}", keys.membership)
}

fn offer_key(
    keys: &StateKeys,
    event: &str,
    changes: &[Change],
    sender: &str,
    topology: &Topology,
) -> Result<String> {
    let binding = serde_json::to_vec(&(event, changes, sender, topology.changes.get(sender)))?;
    Ok(format!(
        "{}/offers/{}",
        keys.membership,
        fingerprint(&binding)
    ))
}

/// Named by the unit itself, because a new memory layout moves its history.
pub(crate) fn received_key(scope: &str, mode: Mode, actor: &str) -> Result<String> {
    let owner = serde_json::to_vec(&(scope, mode, actor))?;
    Ok(format!("unit-received/{}", fingerprint(&owner)))
}

fn contribution(text: &str) -> Result<()> {
    ensure!(
        text.len() <= 1024 && !text.contains('\0'),
        "unit contribution exceeds the private text limit"
    );
    ensure!(
        project_text(text).is_ok_and(|clean| clean == text),
        "unit contribution contains protected data"
    );
    Ok(())
}

impl Harness {
    pub fn unit_events(&self) -> impl Iterator<Item = &str> {
        self.profile.units.roster.events.keys().map(String::as_str)
    }

    pub(super) async fn offer_unit_text(
        &mut self,
        sender: &str,
        event: &str,
        text: &str,
    ) -> Result<String> {
        let changes = self
            .profile
            .units
            .roster
            .events
            .get(event)
            .context("unknown unit event")?;
        ensure!(
            changes
                .iter()
                .flat_map(Change::origins)
                .any(|id| id == sender)
                && self
                    .topology
                    .parts
                    .iter()
                    .any(|p| p.id == sender && p.active),
            "only an active origin may choose a unit contribution"
        );
        contribution(text)?;
        let keys = checked_state_keys(&self.scope, &self.profile)?;
        let key = offer_key(&keys, event, changes, sender, &self.topology)?;
        self.tool_batches
            .serial_effect(sender)?
            .store(true, Ordering::Release);
        let memory = super::writers::by(&self.memory, &self.tool_writer(sender)?)?;
        if let Err(error) = memory.put(&key, &json!(text)).await {
            self.resolve_cognitive_write(error).await?;
        }
        Ok(
            "Selected your contribution for this unit event. You may replace it until the event."
                .into(),
        )
    }

    pub(super) async fn received_unit_notes(
        &self,
        memory: &MemoryStore,
        access: &kuru_memory::ActorMemory,
        topology: &Topology,
    ) -> Result<Vec<Message>> {
        let grant = access.grant();
        if !grant.notes()
            || !topology
                .changes
                .get(grant.request().actor)
                .is_some_and(|c| c.received)
        {
            return Ok(vec![]);
        }
        let value = memory
            .get(&received_key(
                &self.scope,
                grant.storage_mode(),
                grant.request().actor,
            )?)
            .await?
            .context("missing selected unit contributions")?;
        if value.is_object() {
            return self.public_origin_notes(topology, access, serde_json::from_value(value)?);
        }
        let texts: Vec<String> = serde_json::from_value(value)?;
        ensure!(texts.len() <= 2, "invalid unit contributions");
        texts
            .into_iter()
            .map(|text| {
                contribution(&text)?;
                Ok(Message::text(
                    "shared",
                    format!("Contribution selected at formation: {text}"),
                ))
            })
            .collect()
    }

    /// Apply a named cause to a fresh snapshot. A concurrent application or
    /// replaced offer invalidates this exact request, including an undo.
    pub async fn apply_unit_event(&mut self, cause: &str) -> Result<Vec<String>> {
        let changes = self
            .profile
            .units
            .roster
            .events
            .get(cause)
            .context("unknown unit event")?
            .clone();
        self.change_units(Request::Apply(cause, changes)).await
    }

    pub async fn undo_unit_event(&mut self, unit: &str) -> Result<Vec<String>> {
        self.change_units(Request::Undo(unit)).await
    }

    pub async fn archive_unit(&mut self, unit: &str) -> Result<Vec<String>> {
        self.change_units(Request::Standing(unit, Standing::Archived))
            .await
    }

    pub async fn restore_unit(&mut self, unit: &str) -> Result<Vec<String>> {
        self.change_units(Request::Standing(unit, Standing::Active))
            .await
    }

    async fn change_units(&mut self, request: Request<'_>) -> Result<Vec<String>> {
        self.reconcile().await?;
        ensure!(
            !self.active_turn.load(Ordering::Acquire),
            "unit changes require a settled turn"
        );
        let _lease = self.memory.acquire_dream_lease().await?;
        let keys = checked_state_keys(&self.scope, &self.profile)?;
        // Each part's change is recorded with its owner, so any mode that
        // includes the part can undo it.
        let mut homes = BTreeMap::from([(self.profile.mode, keys.clone())]);
        for (member, _) in self.profile.existing_members() {
            homes.insert(member.mode, checked_state_keys(&self.scope, member)?);
        }
        let snapshot = topology_state::load(
            &self.memory,
            &keys,
            &self.profile,
            Some(&format!("{}/session/{}", self.scope, self.session.id)),
            self.report_inventory.as_ref(),
        )
        .await?;
        let current = &snapshot.topology;
        validate_topology_with_profile(current, &self.config, &self.profile)?;
        let mut next = current.clone();
        let mut edits = Edits::default();
        let cause = match request {
            Request::Apply(cause, changes) => {
                edits.apply(self, &keys, &mut next, cause, &changes).await?;
                cause
            }
            Request::Undo(who) => {
                edits.reverse(&self.memory, &homes, &mut next, who).await?;
                "undo"
            }
            Request::Standing(who, standing) => {
                ensure!(
                    self.profile.units.roster.set != Set::Closed,
                    "unit set is closed"
                );
                let part = current.participant(who)?;
                ensure!(
                    current.standing(part) != standing,
                    "unit already has that standing"
                );
                edits.stand(&mut next, &part.id, standing)?;
                if standing == Standing::Active {
                    "restore"
                } else {
                    "archive"
                }
            }
        };

        let revision = Uuid::new_v4();
        let owners = topology_state::borrowed(&next);
        let mut records = BTreeMap::<Mode, BTreeMap<_, _>>::new();
        for id in &edits.affected {
            let new = next
                .parts
                .iter()
                .find(|p| &p.id == id)
                .context("missing affected unit")?;
            let before = current
                .parts
                .iter()
                .find(|p| &p.id == id)
                .map(|p| Attributes::read(current, p));
            let after = Attributes::read(&next, new);
            next.changes.insert(
                id.clone(),
                UnitChange {
                    revision,
                    cause: cause.into(),
                    standing: after.standing,
                    received: next.changes.get(id).is_some_and(|c| c.received),
                },
            );
            let owner = owners.get(id).copied().unwrap_or(self.profile.mode);
            let changes = records.entry(owner).or_default();
            changes.insert(id, Delta { before, after });
        }
        ensure!(!records.is_empty(), "no affected units");
        for (owner, changes) in records {
            let home = homes.get(&owner).context("missing unit change owner")?;
            edits
                .updates
                .push((record_key(home, revision), serde_json::to_value(changes)?));
        }
        self.persist_checked_membership(
            next,
            snapshot.expectation,
            edits.updates,
            true,
            None,
            edits.expected,
        )
        .await?;
        self.report_inventory = None;
        Ok(edits.affected.into_iter().collect())
    }
}

enum Request<'a> {
    Apply(&'a str, Vec<Change>),
    Undo(&'a str),
    Standing(&'a str, Standing),
}

impl Edits {
    fn stand(&mut self, next: &mut Topology, id: &str, standing: Standing) -> Result<()> {
        let part = next
            .parts
            .iter_mut()
            .find(|p| p.id == id)
            .context("unknown unit")?;
        part.active = standing == Standing::Active;
        self.affected.insert(id.into());
        next.changes
            .entry(id.into())
            .or_insert_with(|| UnitChange {
                revision: Uuid::nil(),
                cause: String::new(),
                standing,
                received: false,
            })
            .standing = standing;
        Ok(())
    }

    async fn apply(
        &mut self,
        harness: &Harness,
        keys: &StateKeys,
        next: &mut Topology,
        event: &str,
        changes: &[Change],
    ) -> Result<()> {
        let profile = &harness.profile;
        for change in changes {
            if let Change::Revise {
                id,
                name,
                role,
                standing,
            } = change
            {
                if let Some(name) = name {
                    profile.units.roster.screen_name(name, &next.parts, id)?;
                }
                let part = next
                    .parts
                    .iter_mut()
                    .find(|p| &p.id == id)
                    .context("missing unit")?;
                if let Some(name) = name {
                    part.name.clone_from(name);
                }
                if let Some(role) = role {
                    part.role.clone_from(role);
                }
                self.affected.insert(id.clone());
                topology_state::qualify_labels(next);
                if let Some(standing) = standing {
                    self.stand(next, id, *standing)?;
                }
                continue;
            }

            let peer = change.addition().context("event lacks a new peer")?;
            let instruction =
                kuru_core::screen_dream_addition(&peer.name, &peer.instruction, &next.parts)?;
            let mut selected = vec![];
            for id in change.origins() {
                ensure!(
                    next.parts.iter().any(|p| p.id == *id && p.active),
                    "unit event needs active origins"
                );
                let key = offer_key(keys, event, changes, id, next)?;
                let row = harness
                    .memory
                    .get_versioned(&key)
                    .await?
                    .context("each origin must first choose its contribution")?;
                let text = row
                    .value
                    .as_str()
                    .context("unit contribution was already used")?;
                contribution(text)?;
                if !text.is_empty() {
                    selected.push(text.to_owned());
                }
                self.expected
                    .push((key.clone(), StateExpectation::Version(row.version)));
                self.updates.push((key, Value::Null));
                self.affected.insert(id.clone());
                if matches!(change, Change::Succeed { .. }) {
                    self.stand(next, id, Standing::Archived)?;
                }
            }
            let id = Uuid::new_v4().to_string();
            next.parts.push(Part {
                id: id.clone(),
                name: peer.name.clone(),
                role: peer.role.clone(),
                instruction,
                active: true,
            });
            self.affected.insert(id.clone());
            if !change.origins().is_empty() {
                let key = received_key(&harness.scope, profile.mode, &id)?;
                self.expected.push((key.clone(), StateExpectation::Absent));
                self.updates.push((key, json!(selected)));
                self.stand(next, &id, Standing::Active)?;
                next.changes
                    .get_mut(&id)
                    .context("missing new identity")?
                    .received = true;
            }
        }
        Ok(())
    }

    async fn reverse(
        &mut self,
        memory: &MemoryStore,
        homes: &BTreeMap<Mode, StateKeys>,
        next: &mut Topology,
        who: &str,
    ) -> Result<()> {
        let id = &next.participant(who)?.id;
        let revision = next
            .changes
            .get(id)
            .context("no reversible change for this unit")?
            .revision;
        let mut record = BTreeMap::<String, Delta>::new();
        for keys in homes.values() {
            if let Some(value) = memory.get(&record_key(keys, revision)).await? {
                record.extend(serde_json::from_value::<BTreeMap<_, _>>(value)?);
            }
        }
        ensure!(!record.is_empty(), "missing unit change record");
        ensure!(
            record.contains_key(id),
            "unit does not belong to that change"
        );
        for (id, delta) in record {
            let index = next
                .parts
                .iter()
                .position(|p| p.id == id)
                .context("unit missing from membership")?;
            ensure!(
                next.changes
                    .get(&id)
                    .is_some_and(|change| change.revision == revision)
                    && Attributes::read(next, &next.parts[index]) == delta.after,
                "a later change affects this unit event"
            );
            let standing = if let Some(previous) = delta.before {
                next.parts[index].name = previous.name;
                next.parts[index].role = previous.role;
                previous.standing
            } else {
                Standing::Archived
            };
            self.stand(next, &id, standing)?;
        }
        topology_state::qualify_labels(next);
        Ok(())
    }
}
