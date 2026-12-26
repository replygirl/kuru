//! An opted-in server has process authority. Only send checked sources and
//! project explicitly authorized locations before returning the tool result.
use std::{collections::BTreeMap, io::Read as _, path::Path, sync::Arc};

use anyhow::{Context as _, Result, ensure};
use kuru_core::{LanguageServerConfig, NativeTool, ProjectRelativeTarget, ToolSpec};
use serde_json::{Value, json};
use tokio::sync::{Mutex, OnceCell};
use url::Url;

use super::{
    FileTools, InstructionReviewSender, SearchCandidateAccess, ToolExecution, ToolFailure,
    ToolHost, spec, string,
};
use crate::{
    InvocationHold,
    lsp::{Answer, Lookup, Position, Query, Rejected},
    mcp::Admission,
    redaction,
    rpc::Rpc,
};
mod results;
#[cfg(test)]
mod tests;

const DOCUMENT_BYTES: usize = 512 * 1024;

pub(super) struct Servers {
    languages: BTreeMap<String, Server>,
    admission: Arc<Admission>,
}

struct Server {
    config: LanguageServerConfig,
    program: OnceCell<Option<String>>,
    rpc: Mutex<Option<Rpc>>,
}

impl Servers {
    pub(super) fn new(config: &BTreeMap<String, LanguageServerConfig>) -> Option<Self> {
        (!config.is_empty()).then(|| Self {
            languages: config
                .iter()
                .map(|(name, config)| {
                    (
                        name.clone(),
                        Server {
                            config: config.clone(),
                            program: OnceCell::new(),
                            rpc: Mutex::new(None),
                        },
                    )
                })
                .collect(),
            admission: Arc::new(Admission::new()),
        })
    }

    fn select(&self, target: &ProjectRelativeTarget) -> Option<(&str, &Server)> {
        let ext = Path::new(target.as_str()).extension()?.to_str()?;
        self.languages.iter().find_map(|(name, server)| {
            server
                .config
                .extensions
                .iter()
                .any(|e| e.eq_ignore_ascii_case(ext))
                .then_some((name.as_str(), server))
        })
    }

    pub(super) async fn offer(
        &self,
        files: &FileTools,
        notices: &mut Vec<String>,
    ) -> Result<Option<ToolSpec>> {
        let mut available = false;
        for server in self.languages.values() {
            if server.program(files).await?.is_some() {
                available = true;
            } else {
                notices.push(server.unavailable());
            }
        }
        Ok(available.then(|| {
            let mut tool=spec(
                "lsp",
                "Query the configured language server for a project file. For definitions, references, implementations and hover type information include a one-based line and UTF-16 column. Diagnostics and document symbols take only the path.",
                &["operation","path"], &["operation","path"],
            );
            let fields=&mut tool.parameters["properties"];
            fields["operation"]=json!({"type":"string","enum":[
                "diagnostics","definition","references","implementation","hover","type_definition","symbols"
            ]});
            for field in ["line","column"] {
                fields[field]=json!({"type":"integer","minimum":1});
            }
            tool
        }))
    }

    pub(super) async fn close(&self, hold: Option<InvocationHold>) -> Result<()> {
        self.admission.close_admission();
        let outcomes = futures::future::join_all(self.languages.values().map(|server| {
            let hold = hold.clone();
            async move {
                let mut slot = server.rpc.lock().await;
                if let Some(rpc) = slot.as_mut() {
                    rpc.close_held(hold).await?;
                    *slot = None;
                }
                Ok::<_, anyhow::Error>(())
            }
        }))
        .await;
        ensure!(
            outcomes.into_iter().all(|result| result.is_ok()),
            "language server cleanup remains unconfirmed"
        );
        Ok(())
    }

    async fn query(
        &self,
        files: &FileTools,
        target: &ProjectRelativeTarget,
        text: String,
        args: &Value,
        hold: Option<InvocationHold>,
    ) -> Result<Answer> {
        let (language, server) = self
            .select(target)
            .context("no language server configured for this file extension")?;
        let lookup = lookup(args)?;
        let position = position(lookup, args, &text)?;
        let query = Query {
            root: Url::from_directory_path(&files.root)
                .ok()
                .context("unsupported project path")?
                .to_string(),
            language: language.into(),
            uri: file_uri(files, target)?,
            text,
            lookup,
            position,
        };
        let program = server
            .program(files)
            .await?
            .ok_or_else(|| anyhow::anyhow!(server.unavailable()))?;
        let mut slot = server.rpc.lock().await;
        self.admission
            .enter()
            .map_err(|_| anyhow::anyhow!("language servers are closed"))?;
        files.check_root().await?;
        if let Some(rpc) = slot.as_mut()
            && !rpc.is_open()
        {
            rpc.close_held(hold.clone())
                .await
                .map_err(|_| anyhow::anyhow!("language server cleanup remains unconfirmed"))?;
            *slot = None;
        }
        if slot.is_none() {
            *slot = Some(
                Rpc::spawn_held(
                    program,
                    &server.config.args,
                    &BTreeMap::new(),
                    &files.root,
                    files.root_guard.clone(),
                    self.admission.clone(),
                    hold.clone(),
                )
                .map_err(|_| anyhow::anyhow!(server.unavailable()))?,
            );
        }
        let rpc = slot.as_mut().context("language server unavailable")?;
        rpc.ready()
            .await
            .map_err(|_| anyhow::anyhow!(server.unavailable()))?;
        // Never expose protocol errors, stderr, server suggestions or raw
        // responses to the actor. A failed worker retains its own cleanup.
        rpc.language(query, hold).await.map_err(|error| {
            if error.is::<Rejected>() {
                anyhow::anyhow!("{language} language server rejected this operation")
            } else {
                anyhow::anyhow!(
                    "{language} language server did not return a usable answer for this operation"
                )
            }
        })
    }
}

impl Server {
    async fn program(&self, files: &FileTools) -> Result<Option<&str>> {
        let found = self
            .program
            .get_or_try_init(|| async {
                let command = self.config.command.clone();
                files
                    .run_blocking(move |files| Ok(executable(&command, &files.root)))
                    .await
            })
            .await?;
        Ok(found.as_deref())
    }

    fn unavailable(&self) -> String {
        let written = self
            .config
            .command_source
            .as_deref()
            .unwrap_or(&self.config.command);
        let name = redaction::text(written)
            .ok()
            .filter(|name| name == written)
            .unwrap_or_else(|| "[withheld]".into());
        format!(
            "language server command unavailable: {}",
            redaction::truncate_tool_output(&name, 256)
        )
    }
}

#[cfg(unix)]
fn executable(command: &str, root: &Path) -> Option<String> {
    use std::os::unix::fs::PermissionsExt as _;
    let usable = |path: &Path| {
        path.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .then(|| path.to_str().map(str::to_owned))
            .flatten()
    };
    if command.contains('/') {
        return usable(&root.join(command));
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .filter(|dir| dir.is_absolute())
        .find_map(|dir| usable(&dir.join(command)))
}

#[cfg(windows)]
fn executable(command: &str, root: &Path) -> Option<String> {
    // The platform resolves bare names and .cmd / .bat wrappers with
    // precisely the same child PATH and PATHEXT rules as the eventual launch.
    crate::process::configured(command, &[], &BTreeMap::new(), root).ok()?;
    Some(command.to_owned())
}

fn file_uri(files: &FileTools, target: &ProjectRelativeTarget) -> Result<String> {
    Ok(Url::from_file_path(files.root.join(target.as_str()))
        .ok()
        .context("invalid document path")?
        .to_string())
}

fn lookup(args: &Value) -> Result<Lookup> {
    serde_json::from_value(args["operation"].clone())
        .map_err(|_| anyhow::anyhow!("unknown language operation"))
}

fn position(lookup: Lookup, args: &Value, text: &str) -> Result<Option<Position>> {
    if matches!(lookup, Lookup::Diagnostics | Lookup::Symbols) {
        ensure!(
            args.get("line").is_none() && args.get("column").is_none(),
            "diagnostics and symbols need no position"
        );
        return Ok(None);
    }
    let field = |field: &str| {
        args[field]
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .and_then(|n| n.checked_sub(1))
            .context("expected one-based line and UTF-16 column")
    };
    let line = field("line")?;
    let character = field("column")?;
    let row = text
        .split('\n')
        .nth(line as usize)
        .context("line is outside the document")?;
    let mut remaining = character as usize;
    for c in row.strip_suffix('\r').unwrap_or(row).chars() {
        if remaining == 0 {
            break;
        }
        remaining = remaining
            .checked_sub(c.len_utf16())
            .context("column splits a UTF-16 character")?;
    }
    ensure!(remaining == 0, "column is outside the line");
    Ok(Some(Position { line, character }))
}

impl FileTools {
    fn language_text(&self, path: &str, target: &ProjectRelativeTarget) -> Result<String> {
        ensure!(
            &self.validated_permission_target(path, false)? == target,
            "language file changed before read"
        );
        self.with_read_file(path, |file, extent| {
            ensure!(
                extent <= DOCUMENT_BYTES as u64,
                "language input exceeds 512 KiB"
            );
            let mut text = String::new();
            file.take(extent)
                .read_to_string(&mut text)
                .context("language input must be UTF-8")?;
            ensure!(
                text.len() as u64 == extent && !text.contains('\0'),
                "incomplete or binary language input"
            );
            Ok(text)
        })
    }
}

impl ToolHost {
    pub(super) async fn language_query(
        &self,
        args: Value,
        target: Option<&ProjectRelativeTarget>,
        actor: bool,
        approval: Option<&InstructionReviewSender>,
        instructions: &mut Option<String>,
        hold: Option<InvocationHold>,
    ) -> std::result::Result<ToolExecution, ToolFailure> {
        let (items, operation, evidence) = async {
            let servers = self.language.as_ref().context("language servers are off")?;
            let source = target.context("missing language file target")?.clone();
            let operation = lookup(&args)?;
            let path = string(&args, "path")?.to_owned();
            let checked = source.clone();
            let text = self
                .files
                .run_blocking(move |files| files.language_text(&path, &checked))
                .await?;
            let answer = servers
                .query(&self.files, &source, text, &args, hold)
                .await?;
            Ok::<_, anyhow::Error>((
                self.language_results(operation, &source, &args, answer.value)
                    .await?,
                operation,
                answer.evidence,
            ))
        }
        .await
        .map_err(ToolFailure::built_in)?;
        let (rows, targets) = items;
        self.review_search_targets(&targets, approval, actor, instructions)
            .await?;
        let mut report = json!({"operation":operation,"items":rows.items,"omitted":rows.omitted});
        if let Some(warning) = evidence.warning() {
            report["warning"] = json!(warning);
        }
        Ok(ToolExecution::Json(report))
    }
}

pub(super) struct Sources {
    before: Option<String>,
    after: String,
}

impl Sources {
    // Called from the mutation closure, so these are the exact checked
    // bytes. A retained receipt never repeats the observation on replay.
    pub(super) fn capture(before: Option<&[u8]>, after: &[u8]) -> Option<Self> {
        let checked = |bytes: &[u8]| {
            (bytes.len() <= DOCUMENT_BYTES && !bytes.contains(&0))
                .then(|| std::str::from_utf8(bytes).ok().map(str::to_owned))
                .flatten()
        };
        Some(Self {
            before: match before {
                Some(before) => Some(checked(before)?),
                None => None,
            },
            after: checked(after)?,
        })
    }
}

impl ToolHost {
    pub(super) async fn language_plan(
        &self,
        name: &str,
        target: Option<&ProjectRelativeTarget>,
    ) -> Option<SearchCandidateAccess> {
        let servers = self.language.as_ref()?;
        let target = target?;
        if name == "file_delete" {
            return None;
        }
        servers.select(target)?;
        // The edit's approval cannot grant authority to a second tool.
        // Automatic observations can only use already approved scopes.
        let args = json!({"operation":"diagnostics","path":target.as_str()});
        Some(
            self.authorize_search_candidate(NativeTool::Lsp, target, &args, None)
                .await
                .unwrap_or(SearchCandidateAccess::Denied),
        )
    }

    pub(super) async fn describe_edit(
        &self,
        summary: String,
        target: &ProjectRelativeTarget,
        access: SearchCandidateAccess,
        sources: Option<Sources>,
        hold: Option<InvocationHold>,
        stop: Option<&crate::ParallelReadCancellation>,
    ) -> Result<ToolExecution, ToolFailure> {
        let report = match access {
            SearchCandidateAccess::Denied => "language diagnostics denied".to_owned(),
            SearchCandidateAccess::PermissionRequired => {
                "language diagnostics need separate lsp permission".to_owned()
            }
            SearchCandidateAccess::Allowed => {
                let comparison = async {
                    let servers = self.language.as_ref().context("language servers are off")?;
                    let sources =
                        sources.context("language comparison unavailable for this receipt")?;
                    let args = json!({"operation":"diagnostics","path":target.as_str()});
                    let before = if let Some(text) = sources.before {
                        servers
                            .query(&self.files, target, text, &args, hold.clone())
                            .await?
                            .for_comparison()?
                    } else {
                        json!([])
                    };
                    let after = servers
                        .query(&self.files, target, sources.after, &args, hold)
                        .await?
                        .for_comparison()?;
                    super::project_json(results::introduced(&before, &after)?)
                };
                let stopped = async {
                    match stop {
                        Some(stop) => stop.cancelled().await,
                        None => std::future::pending().await,
                    }
                };
                tokio::select! {
                    biased;
                    () = stopped => "language diagnostics cancelled".to_owned(),
                    comparison = comparison => comparison.unwrap_or_else(|e| {
                        super::project_text(format!("language diagnostics unavailable: {e}"))
                            .unwrap_or_else(|_| "language diagnostics unavailable".into())
                    }),
                }
            }
        };
        let summary = super::project_text(summary).map_err(ToolFailure::built_in)?;
        Ok(ToolExecution::ProjectedText(format!("{summary}\n{report}")))
    }
}
