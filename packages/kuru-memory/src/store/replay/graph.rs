//! A physical hash is specific to one ciphertext history. A project keeps
//! its public commit names, including references embedded in older state.
use super::*;
use crate::backup::{BackupRef, BackupRefKind};

pub(super) struct Step {
    pub branch: usize,
    pub commit: String,
    pub parent: String,
    pub merge: Option<String>,
}

pub(super) struct Graph {
    pub root: String,
    pub steps: Vec<Step>,
    pub refs: BTreeMap<String, String>,
}

impl Graph {
    pub async fn read(main: &MemoryPool, refs: &[BackupRef]) -> Result<Self> {
        let mut parents = BTreeMap::<String, Vec<String>>::new();
        let mut rows=sqlx::query_as::<_, (String,Option<String>,i64)>(
            "SELECT commit_hash,parent_hash,parent_index FROM dolt_commit_ancestors ORDER BY commit_hash,parent_index"
        ).fetch(main);
        while let Some((commit, parent, position)) = rows.try_next().await? {
            migrations::commit_hash(&commit)?;
            let slots = parents.entry(commit).or_default();
            ensure!(
                position == i64::try_from(slots.len())? && position < 2,
                "unsupported memory ancestry"
            );
            if let Some(parent) = parent {
                migrations::commit_hash(&parent)?;
                slots.push(parent);
            }
        }
        Self::order(parents, refs)
    }

    // An explicit stack keeps the process stack independent of the number
    // of retained turns. Temporary branch zero follows main's first parents.
    fn order(mut parents: BTreeMap<String, Vec<String>>, refs: &[BackupRef]) -> Result<Self> {
        let mut tips = BTreeMap::new();
        for reference in refs {
            ensure!(
                reference.kind == BackupRefKind::Branch
                    && reference
                        .working
                        .as_ref()
                        .is_some_and(|w| !w.dirty && w.working_root == w.staged_root),
                "sealing requires clean project branches without external tags or remotes"
            );
            ensure!(
                allowed(&reference.name),
                "sealing found a branch outside the project inventory"
            );
            ensure!(
                tips.insert(reference.name.clone(), reference.head.clone())
                    .is_none(),
                "duplicate project branch"
            );
        }
        let main = tips.get("main").context("missing project main branch")?;
        let mut steps = Vec::new();
        let mut completed = BTreeSet::new();
        let mut root = None;
        let mut branch = 0usize;
        enum Visit {
            Start(String, usize),
            Finish(Step),
        }
        for tip in std::iter::once(main).chain(tips.values()) {
            let mut pending = vec![Visit::Start(tip.clone(), branch)];
            while let Some(visit) = pending.pop() {
                let (commit, here) = match visit {
                    Visit::Start(commit, here) => (commit, here),
                    Visit::Finish(step) => {
                        completed.insert(step.commit.clone());
                        steps.push(step);
                        continue;
                    }
                };
                if completed.contains(&commit) {
                    continue;
                }
                let links = parents
                    .remove(&commit)
                    .context("missing or cyclic memory ancestry")?;
                let Some(parent) = links.first() else {
                    ensure!(root.is_none() && here == 0, "unrelated project roots");
                    completed.insert(commit.clone());
                    root = Some(commit);
                    continue;
                };
                pending.push(Visit::Finish(Step {
                    branch: here,
                    commit,
                    parent: parent.clone(),
                    merge: links.get(1).cloned(),
                }));
                if let Some(other) = links.get(1) {
                    branch += 1;
                    pending.push(Visit::Start(other.clone(), branch));
                }
                pending.push(Visit::Start(parent.clone(), here));
            }
            branch += 1;
        }
        ensure!(
            parents.is_empty(),
            "memory contains unreachable native commits"
        );
        Ok(Self {
            root: root.context("missing project root")?,
            steps,
            refs: tips,
        })
    }
}

fn allowed(name: &str) -> bool {
    name == "main"
        || name == usage_ledger::BRANCH
        || migrations::backup_reserved_branch(name)
        || CandidateNames::from_status_or_open(name).is_ok()
}
