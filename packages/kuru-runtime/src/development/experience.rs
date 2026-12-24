//! Fresh observations use the checked finding rows and their state versions.
//! Only dreams write the per-session cursor. The existing dream lease
//! serializes compensation against other candidates for that same mode.
use super::*;

type Versions = BTreeMap<String, u64>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Receipt {
    pub finding: Finding,
    version: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Consumption {
    pub session: String,
    pub used: Vec<Receipt>,
}

fn cursor(scope: &str, mode: Mode, session: &str) -> String {
    format!(
        "{}/observed/{}",
        key(scope, mode),
        uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, session.as_bytes())
    )
}

fn label(finding: &Finding) -> String {
    format!("{}/{}", finding.actor, finding.code)
}

impl Consumption {
    pub(crate) fn fresh(&self) -> BTreeSet<Finding> {
        self.used.iter().map(|r| r.finding.clone()).collect()
    }

    pub(crate) async fn restore(
        &self,
        memory: &MemoryStore,
        scope: &str,
        mode: Mode,
    ) -> Result<(String, Value)> {
        let key = cursor(scope, mode, &self.session);
        let mut seen: Versions = serde_json::from_value(
            memory
                .get(&key)
                .await?
                .context("missing observation record")?,
        )?;
        for receipt in &self.used {
            let name = label(&receipt.finding);
            let version = seen.get(&name).context("missing observation version")?;
            ensure!(*version >= receipt.version, "invalid observation version");
            if *version > receipt.version {
                // A subsequent report was observed without moving a value.
                continue;
            }
            // A finding row keeps only its latest version. Releasing
            // precisely this one cannot revive an earlier observation.
            seen.remove(&name);
        }
        Ok((key, serde_json::to_value(seen)?))
    }
}

impl Harness {
    pub(crate) fn fresh_findings(&self) -> impl Iterator<Item = &Finding> {
        let memory = &self.profile.memory;
        let stages = development::fresh_findings(memory.development());
        let learning = memory
            .experience()
            .iter()
            .flat_map(|param| &param.changes)
            .map(|change| &change.finding);
        stages.chain(learning)
    }

    pub(super) fn offered_findings(&self, dream: bool) -> impl Iterator<Item = &Finding> {
        let legacy = development::standing_findings(self.profile.memory.development());
        legacy.chain(self.fresh_findings().filter(move |_| !dream))
    }

    pub(super) fn finding_row(&self, session: &str, finding: &Finding) -> (String, Value) {
        let key = format!(
            "{}/{}/finding/{session}/{}",
            self.scope,
            self.profile.mode,
            label(finding)
        );
        let row = json!({"scope":self.scope,"mode":self.profile.mode,"session":session,"finding":finding});
        (key, row)
    }

    /// Check the exact same version set when staging and on reopening a
    /// candidate. Fresh codes are never offered to dream participants.
    pub(crate) async fn capture_fresh(
        &self,
        memory: &MemoryStore,
        topology: &Topology,
        session: &str,
        live: Option<&MemoryStore>,
    ) -> Result<Option<(Consumption, (String, Value))>> {
        let mut rows = BTreeMap::new();
        for finding in self.fresh_findings() {
            ensure!(
                topology.parts.iter().any(|p| p.id == finding.actor),
                "experience author missing"
            );
            let (key, value) = self.finding_row(session, finding);
            rows.insert(key, (value, finding));
        }
        if rows.is_empty() {
            return Ok(None);
        }
        let key = cursor(&self.scope, self.profile.mode, session);
        let mut keys: Vec<_> = rows.keys().cloned().collect();
        keys.push(key.clone());
        let mut batch = memory.get_many_versioned(&keys).await?;
        let (last, stored) = batch.pop().context("missing observation cursor")?;
        ensure!(
            last == key && batch.len() == rows.len(),
            "incomplete observation snapshot"
        );
        // During review the candidate already contains the proposed
        // cursor. Recompute it from live state under the dream lease.
        let recorded: Versions = stored
            .map(|v| serde_json::from_value(v.value))
            .transpose()?
            .unwrap_or_default();
        let mut seen = match live {
            Some(live) => live
                .get(&key)
                .await?
                .map(serde_json::from_value)
                .transpose()?
                .unwrap_or_default(),
            None => recorded.clone(),
        };
        let mut used = vec![];
        for (key, stored) in batch {
            let (expected, finding) = rows.remove(&key).context("unknown observation")?;
            let name = label(finding);
            let previous = seen.get(&name).copied();
            let Some(stored) = stored else {
                ensure!(previous.is_none(), "missing recorded observation");
                continue;
            };
            ensure!(
                stored.value == expected && previous.is_none_or(|v| v <= stored.version),
                "invalid experience observation"
            );
            if previous != Some(stored.version) {
                used.push(Receipt {
                    finding: finding.clone(),
                    version: stored.version,
                });
                seen.insert(name, stored.version);
            }
        }
        ensure!(rows.is_empty(), "incomplete experience observations");
        ensure!(
            live.is_none() || seen == recorded,
            "staged observation cursor changed"
        );
        if used.is_empty() {
            return Ok(None);
        }
        let record = Consumption {
            session: session.into(),
            used,
        };
        Ok(Some((record, (key, serde_json::to_value(seen)?))))
    }
}
