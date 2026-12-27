//! Resolve temporary relationships without granting a model control over
//! routing or storage. Cue-driven changes commit with a completed turn.
use super::*;
use kuru_core::edges::EdgeRule;

#[derive(Default)]
pub(super) enum Change {
    #[default]
    Unchanged,
    Release,
    Engage {
        focus: Focus,
        level: Option<f64>,
    },
}

impl Focus {
    pub(super) fn edge(relation: &Relationship, rule: &EdgeRule, first: Option<&str>) -> Self {
        Self {
            id: relation.id.clone(),
            remaining: usize::from(rule.focus_turns),
            first_member: rule.sides.as_ref().and_then(|_| first.map(str::to_owned)),
        }
    }
}

impl Topology {
    pub(super) fn first_member<'a>(
        &'a self,
        relation: &'a Relationship,
        focus: Option<&'a Focus>,
    ) -> &'a str {
        focus
            .filter(|current| current.id == relation.id)
            .and_then(|current| current.first_member.as_deref())
            .or_else(|| self.first_members.get(&relation.id).map(String::as_str))
            .unwrap_or_else(|| relation.members.first().map_or("", String::as_str))
    }
}

impl Harness {
    pub(super) fn effective_focus(&self) -> Option<&Focus> {
        if self.active_turn.load(Ordering::Acquire) {
            match &self.activation.edge {
                Change::Engage { focus, .. } => return Some(focus),
                Change::Release => return None,
                Change::Unchanged => {}
            }
        }
        self.topology.focus.as_ref()
    }

    pub(super) fn focus_identity(&self, id: String) -> Result<Focus> {
        if let Some(relation) = self.topology.relationships.iter().find(|r| r.id == id) {
            let rule = self.profile.peering.edges().rule(relation.kind)?;
            return Ok(Focus::edge(
                relation,
                rule,
                Some(self.topology.first_member(relation, self.effective_focus())),
            ));
        }
        Ok(Focus {
            id,
            remaining: 3,
            first_member: None,
        })
    }

    /// A relationship has no place of its own among the units. It reaches
    /// what every one of its members reaches, and nothing beyond that.
    pub(super) fn reaches(&self, sender: &str, recipient: &str) -> bool {
        self.endpoints(sender)
            .all(|from| self.profile.units.reachable(from, recipient))
    }

    pub(super) fn allows_route(
        &self,
        sender: &str,
        recipient: &str,
        live: &BTreeSet<String>,
    ) -> bool {
        if !self.reaches(sender, recipient)
            || !self.profile.peering.allows_direct(sender, recipient, live)
            || !self.arrangement_allows(sender, recipient)
        {
            return false;
        }
        let Some(focus) = self.effective_focus().filter(|f| f.remaining > 0) else {
            return true;
        };
        let Some(relation) = self
            .topology
            .relationships
            .iter()
            .find(|r| r.id == focus.id)
        else {
            return true;
        };
        self.profile
            .peering
            .edges()
            .rule(relation.kind)
            .is_ok_and(|rule| {
                rule.allows(
                    relation,
                    self.topology.first_member(relation, Some(focus)),
                    sender,
                    recipient,
                )
            })
    }

    /// Evaluate prompts after pre-turn rewriting, then current reports after
    /// deliberation. Ignore persisted reports. A tie follows canonical ID.
    pub(super) fn update_edge(&mut self, cue: Option<&str>) -> Result<()> {
        let edges = self.profile.peering.edges();
        if !edges.reacts() || (cue.is_none() && self.activation.reports.is_empty()) {
            return Ok(());
        }
        let current = self.effective_focus();
        if current.is_some_and(|f| self.topology.parts.iter().any(|p| p.id == f.id)) {
            return Ok(());
        }
        let mut selected: Option<(&Relationship, &EdgeRule, &str)> = None;
        let mut release = false;
        for relation in &self.topology.relationships {
            if !self.actors.get(&relation.id).is_some_and(Actor::available) {
                continue;
            }
            let rule = edges.rule(relation.kind)?;
            let first = self.topology.first_member(relation, current);
            if rule.triggered(&rule.end, relation, first, cue, &self.activation.reports) {
                release |= current.is_some_and(|f| f.id == relation.id);
                continue;
            }
            if rule.triggered(
                &rule.activate,
                relation,
                first,
                cue,
                &self.activation.reports,
            ) && selected.is_none_or(|(best, _, _)| relation.id < best.id)
            {
                selected = Some((relation, rule, first));
            }
        }
        if let Some((relation, rule, first)) = selected {
            let engaged = relation.id.clone();
            self.activation.edge = Change::Engage {
                focus: Focus::edge(relation, rule, Some(first)),
                level: rule.activation,
            };
            self.engage_conflict(&engaged);
        } else if release {
            self.activation.edge = Change::Release;
        }
        Ok(())
    }
}
