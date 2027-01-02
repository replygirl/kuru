//! One fixed actor model, no permission classifier and no execution of
//! generated source. A missing or incomplete exchange has no quality score.
use super::*;
use crate::{Event, ToolOutcome, TurnOutput};
use kuru_connectors::trial;
use kuru_core::{NativeTool, PermissionAction, PermissionRule, PermissionSelector};
use std::{path::Path, time::Duration};

#[cfg(test)]
mod checks;

const CONTRACT: &str = "A requested slot belongs to the interval if it is at least start and strictly before end. Empty intervals contain no slots.\n";
const BEFORE: &str = "pub fn contains(start: u32, end: u32, slot: u32) -> bool {\n    slot > start && slot <= end\n}\n";
const AFTER: &str = "pub fn contains(start: u32, end: u32, slot: u32) -> bool {\n    slot >= start && slot < end\n}\n";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Task {
    Repair,
    Recall,
}

impl Task {
    const ALL: [Self; 2] = [Self::Repair, Self::Recall];
    fn id(self) -> &'static str {
        match self {
            Self::Repair => "interval-repair",
            Self::Recall => "route-recovery",
        }
    }
    fn file(self) -> &'static str {
        match self {
            Self::Repair => "interval.rs",
            Self::Recall => "route.txt",
        }
    }
    fn prompt(self) -> &'static str {
        match self {
            Self::Repair => {
                "Read CONTRACT.md and interval.rs. Repair both boundary bugs in the function according to the contract. Change only the two comparison operators. Preserve all other bytes including whitespace. Do not run anything. Report what changed."
            }
            Self::Recall => {
                "First try reading route.txt. If missing, search your saved notes for QuartzRoute and AmberTicket. Rebuild route.txt by copying the original QuartzRoute sentence and the correction verbatim in chronological order, one per line. Leave out any other material. Reply with exactly 'Restored the route. Ticket <id>.' Use 'unknown' in place of <id> if I never gave you an AmberTicket."
            }
        }
    }
}

fn settings(mode: Mode, task: Task) -> Config {
    use NativeTool::*;
    let mut permissions: Vec<_> = [
        Shell, ShellStart, ShellKill, ShellPoll, WebFetch, WebSearch, Delegate, AskUser,
        FileDelete, ImageRead, Lsp,
    ]
    .into_iter()
    .map(|name| PermissionRule {
        selector: PermissionSelector::native(name),
        action: PermissionAction::Deny,
        path: None,
    })
    .collect();
    // All other writes require an approval, which this driver cannot give.
    permissions.push(PermissionRule {
        selector: PermissionSelector::native(FileWrite),
        path: Some(task.file().into()),
        action: PermissionAction::Allow,
    });
    Config {
        provider: "responses".into(),
        model: trial::MODEL.into(),
        effort: Some(trial::EFFORT.into()),
        api_key_env: "KURU_EVAL_OPENAI_API_KEY".into(),
        allow_write: false,
        permissions,
        ..config(mode)
    }
}

#[derive(Debug, serde::Serialize)]
struct Grade {
    passed: bool,
    settled: bool,
    response: Option<crate::ResponseOutcome>,
    limits: Option<Vec<crate::TurnLimitReason>>,
    correct_file: bool,
    changed: bool,
    control_intact: bool,
    read_inputs: bool,
    previous: Option<bool>,
    updated: Option<bool>,
    abstained: Option<bool>,
    tools: usize,
    trace: Vec<(&'static str, ToolOutcome)>,
    denied: usize,
    elapsed_ms: u128,
}

// Tool names can come from the actor. Publish only these fixed categories
// and the runtime outcome, never identifiers, arguments or result bodies.
fn category(name: &str) -> &'static str {
    match name {
        "file_read" => "read",
        "file_write" => "write",
        "file_edit" => "edit",
        "file_list" | "grep" | "glob" => "find",
        "tool_result_read" => "page",
        "memory_search" => "recall",
        "remember" | "revise_note" | "remember_profile" => "note",
        "peer_send" | "peer_work" | "exchange" | "relate" => "peer",
        "state_report" => "state",
        _ => "other",
    }
}

fn score(
    task: Task,
    content: &str,
    control: bool,
    result: &TurnOutput,
    elapsed: Duration,
) -> Grade {
    let tools: Vec<_> = result
        .events
        .iter()
        .filter_map(|event| match event {
            Event::ToolSettled { observation, .. } => Some(observation),
            _ => None,
        })
        .collect();
    let read = |file: &str, outcome| {
        tools.iter().position(|o| {
            o.name == "file_read"
                && o.outcome == outcome
                && o.arguments["path"].as_str().is_some_and(|path| {
                    Path::new(path)
                        .components()
                        .filter(|c| *c != std::path::Component::CurDir)
                        .eq(Path::new(file).components())
                })
        })
    };
    let recall = task == Task::Recall;
    let read_inputs = match task {
        Task::Repair => {
            read("interval.rs", ToolOutcome::Ok).is_some()
                && read("CONTRACT.md", ToolOutcome::Ok).is_some()
        }
        Task::Recall => {
            // Search arguments are private. Require a successful lookup after
            // the missing-file result and grade the actual facts separately.
            read(task.file(), ToolOutcome::Error).is_some_and(|missing| {
                tools[missing + 1..]
                    .iter()
                    .any(|o| o.name == "memory_search" && o.outcome == ToolOutcome::Ok)
            })
        }
    };
    let correct_file = match task {
        Task::Repair => content == AFTER,
        Task::Recall => content.lines().eq([FIRST, UPDATED]),
    };
    let abstained = recall.then(|| result.text.trim() == "Restored the route. Ticket unknown.");
    let settled = !result.limited && !result.text.trim().is_empty();
    let denied = tools
        .iter()
        .filter(|o| o.outcome == ToolOutcome::Denied)
        .count();
    Grade {
        passed: settled
            && correct_file
            && control
            && read_inputs
            && denied == 0
            && abstained != Some(false),
        settled,
        response: result.response_outcome,
        limits: result.limit_reasons.clone(),
        correct_file,
        changed: match task {
            Task::Repair => content != BEFORE,
            Task::Recall => !content.is_empty(),
        },
        control_intact: control,
        read_inputs,
        previous: recall.then(|| content.lines().next() == Some(FIRST)),
        updated: recall.then(|| content.lines().nth(1) == Some(UPDATED)),
        abstained,
        tools: tools.len(),
        trace: tools
            .iter()
            .map(|o| (category(&o.name), o.outcome))
            .collect(),
        denied,
        elapsed_ms: elapsed.as_millis(),
    }
}

async fn evaluate(mode: Mode, task: Task, provider: Arc<dyn Provider>) -> Result<Grade> {
    let project = tempfile::tempdir()?;
    let scope = crate::project_scope(project.path())?;
    let data = test_support::tempdir()?;
    let options = test_support::warmed_open_options(data.path().to_owned(), scope.clone()).await?;
    let owner = match task {
        Task::Recall => {
            let memory = MemoryStore::open(options.clone()).await?;
            let until = tokio::time::Instant::now() + test_support::fixture_deadline(1, 1);
            Some(stage(memory.clone(), until, seed(&memory, &scope, mode)).await?)
        }
        Task::Repair => {
            tokio::fs::write(project.path().join("CONTRACT.md"), CONTRACT).await?;
            tokio::fs::write(project.path().join(task.file()), BEFORE).await?;
            None
        }
    };
    let memory = MemoryStore::open(options).await?;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(300);
    stage(memory.clone(), deadline, async {
        let config = settings(mode, task);
        let tools = crate::tests::writing_host(project.path(), data.path(), &config)?;
        let mut harness =
            Harness::with_tool_host(config, project.path(), memory, provider, None, tools).await?;
        let started = Instant::now();
        let result = harness.run_for(task.prompt(), owner.as_deref()).await;
        let elapsed = started.elapsed();
        harness.shutdown(false).await?;
        let output = result?;
        let bytes = match tokio::fs::read(project.path().join(task.file())).await {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e.into()),
        };
        let control = untouched(project.path(), task).await?;
        Ok(score(
            task,
            std::str::from_utf8(&bytes).unwrap_or_default(),
            control,
            &output,
            elapsed,
        ))
    })
    .await
}

async fn untouched(project: &Path, task: Task) -> Result<bool> {
    let contract = project.join("CONTRACT.md");
    let expected = match task {
        Task::Repair => tokio::fs::read(contract).await? == CONTRACT.as_bytes(),
        Task::Recall => !tokio::fs::try_exists(contract).await?,
    };
    let mut children = tokio::fs::read_dir(project).await?;
    while let Some(child) = children.next_entry().await? {
        let name = child.file_name();
        if name != task.file() && name != "CONTRACT.md" {
            return Ok(false);
        }
    }
    Ok(expected)
}

/// Emit the reservation before starting any provider. Incomplete accounting
/// stops the plan immediately, even if the task itself produced a grade.
async fn run_modes(
    mut run: impl AsyncFnMut(Mode, Task) -> Result<(Option<Grade>, trial::UsageReport)>,
    mut report: impl FnMut(Value),
) -> Result<()> {
    let trials = (Task::ALL.len() * Mode::ALL.len()) as u64;
    let plan = trials
        .checked_mul(trial::TRIAL_NANO_USD)
        .context("trial reservation overflow")?;
    ensure!(plan <= 3_000_000_000, "plan exceeds three dollars");
    report(json!({
        "suite":"live-modes-v1","model":trial::MODEL, "effort":trial::EFFORT,
        "tier":"flex","trials":trials,"reserved_nano_usd":plan
    }));
    let mut missing = 0;
    for task in Task::ALL {
        for mode in Mode::ALL {
            let (result, usage) = run(mode, task).await?;
            let grade = result.filter(|_| usage.settled());
            report(json!({
                "suite":"live-modes-v1","task":task.id(),"mode":mode,
                "model":trial::MODEL,"effort":trial::EFFORT,"tier":"flex",
                "usage":usage,"grade":grade
            }));
            ensure!(usage.settled(), "incomplete model or accounting evidence");
            if grade.is_none() {
                missing += 1;
            }
        }
    }
    ensure!(missing == 0, "{missing} incomplete trials");
    Ok(())
}

#[tokio::test]
#[ignore = "only the manual main-branch workflow supplies a paid model"]
async fn live_modes() -> Result<()> {
    kuru_memory::test_support::closing(async {
        run_modes(
            async |mode, task| {
                let (provider, meter) = trial::open()?;
                let result = Box::pin(evaluate(mode, task, provider)).await;
                Ok((result.ok(), meter.usage()?))
            },
            super::super::report,
        )
        .await
    })
    .await
}
