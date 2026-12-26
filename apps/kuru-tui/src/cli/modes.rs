//! A mode listing reflects one captured invocation. Stored names only
//! establish that memory exists. They never supply executable policy.
use super::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn detail(config: &Config, mode: Mode, full: bool) -> Value {
    let title = config.modes.title(mode);
    let mut row = json!({
        "id": mode, "title": if title.is_empty() {mode.as_str()} else {title},
        "selected": config.mode == mode,
        "builtin": !matches!(mode,Mode::Authored(_)),
        "sources": config.modes.sources(mode),
    });
    match config.mode_profile(mode) {
        Ok(profile) => {
            row["available"] = json!(true);
            if let Some(composition) = &profile.inspection.composition {
                row["composition"] = json!({
                    "members": composition.declaration.members,
                    "governors": composition.governors,
                    "visibility": composition.declaration.visibility,
                });
            }
            row["version"] = json!(kuru_runtime::mode_version(&profile));
            row["parts"] = json!(profile.roles.authored_order());
            if full {
                row["inspection"] = json!(profile.inspection.as_ref());
            } else {
                row["defaults"] = json!(
                    profile
                        .inspection
                        .notice()
                        .map(|notice| notice.defaults)
                        .unwrap_or_default()
                );
            }
        }
        Err(error) => {
            row["available"] = json!(false);
            if let Some(partial) = config.modes.partial(mode) {
                row["partial"] = json!(true);
                row["missing_axes"] = json!(partial.missing_axes());
                if full {
                    row["declaration"] = json!(partial);
                }
            }
            row["reason"] = json!(format!("{error:#}"));
        }
    }
    row
}

async fn inventory(
    config: &Config,
    memory: Option<&MemoryStore>,
    scope: &str,
) -> Result<BTreeSet<Mode>> {
    let mut modes: BTreeSet<_> = Mode::ALL
        .into_iter()
        .chain(config.modes.authored())
        .collect();
    modes.insert(config.mode);
    if let Some(memory) = memory {
        let prefix = format!("{}/@", memory.history_scope(scope)?);
        memory
            .with_state_read_cut(async |cut| {
                let mut cursor = None;
                loop {
                    let page = cut.page(&prefix, cursor).await?;
                    for (key, _) in page.values {
                        if let Some(id) = key
                            .strip_prefix(&prefix)
                            .and_then(|id| id.strip_suffix("/membership"))
                        {
                            modes.insert(Mode::authored(id)?);
                        }
                    }
                    cursor = page.next;
                    if cursor.is_none() {
                        break;
                    }
                }
                Ok(())
            })
            .await?;
    }
    Ok(modes)
}

/// Keep a list small enough to scan. Inspecting one exact ID exposes the
/// declaration and the names and values of all defaults, as on the CLI.
pub(crate) async fn terminal(
    config: &Config,
    memory: &MemoryStore,
    scope: &str,
    target: Option<Mode>,
) -> Result<String> {
    if let Some(mode) = target {
        return Ok(serde_json::to_string_pretty(&detail(config, mode, true))?);
    }
    let mut lines = vec!["Modes · /mode ID to select · /modes ID for policy and defaults".into()];
    for mode in inventory(config, Some(memory), scope).await? {
        let selected = if mode == config.mode { "›" } else { " " };
        let title = config.modes.title(mode);
        let mut line = format!("{selected} {mode}");
        if !title.is_empty() {
            line.push_str(&format!(" · {title}"));
        }
        match config.mode_profile(mode) {
            Ok(profile) => {
                if let Some(summary) = config.modes.composition_summary(mode) {
                    line.push_str(&format!(" · {summary}"));
                }
                let defaults = profile.inspection.defaults.len();
                line.push_str(&format!(
                    " · {} parts · {defaults} defaults",
                    profile.roles.authored_order().len()
                ));
            }
            Err(error) => line.push_str(&format!(
                " · unavailable · {}",
                format!("{error:#}").escape_debug()
            )),
        }
        lines.push(line);
        lines.extend(
            config
                .modes
                .sources(mode)
                .iter()
                .map(|path| format!("  {}", path.escape_debug())),
        );
    }
    lines.extend(
        config
            .modes
            .invalid_files()
            .iter()
            .map(|(_, reason)| format!("  {}", reason.escape_debug())),
    );
    Ok(lines.join("\n"))
}

pub(super) async fn report(
    config: &Config,
    memory: Option<&MemoryStore>,
    scope: &str,
    target: Option<Mode>,
) -> Result<Value> {
    if let Some(mode) = target {
        return Ok(detail(config, mode, true));
    }
    let modes = inventory(config, memory, scope).await?;
    let rows = modes
        .into_iter()
        .map(|mode| detail(config, mode, false))
        .collect::<Vec<_>>();
    let invalid = config
        .modes
        .invalid_files()
        .iter()
        .map(|(source, reason)| json!({"source":source,"reason":reason}))
        .collect::<Vec<_>>();
    Ok(json!({"modes":rows, "invalid_files":invalid}))
}

/// Before raw mode, offer an explicit fresh session or a clean exit. An
/// existing session always keeps its saved identity until it can be reopened.
pub(super) async fn choose(config: &mut Config, error: &anyhow::Error) -> Result<bool> {
    choose_with(config, error, || {
        let mut input = String::new();
        std::io::BufRead::read_line(&mut io::stdin().lock().take(128), &mut input)?;
        Ok(input)
    })
    .await
}

async fn choose_with(
    config: &mut Config,
    error: &anyhow::Error,
    read: impl FnOnce() -> io::Result<String> + Send + 'static,
) -> Result<bool> {
    let choices = config
        .modes
        .available()
        .filter(|&mode| config.mode_profile(mode).is_ok())
        .collect::<Vec<_>>();
    let explanation = format!("{error:#}").escape_debug().to_string();
    eprintln!("{explanation}\nRepair the file and reopen, or choose a mode for a new session.");
    for mode in &choices {
        let title = config.modes.title(*mode);
        if title.is_empty() {
            eprintln!("  {mode}");
        } else {
            eprintln!("  {mode}  {title}");
        }
    }
    eprint!("Mode ID (blank to exit) › ");
    io::stderr().flush()?;
    // Project memory can already be attached. Its tasks and the cleanup of
    // this launch must keep running while the person decides.
    let input = tokio::task::spawn_blocking(read)
        .await
        .context("read mode choice")??;
    if input.trim().is_empty() {
        return Ok(false);
    }
    let mode: Mode = input
        .trim()
        .parse()
        .context("open a new session with --mode ID or repair the file")?;
    ensure!(
        choices.contains(&mode),
        "choose one of the available mode IDs"
    );
    config.mode = mode;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One thread runs the prompt and the memory tasks beside it. The answer
    /// arrives only after such a task ran, so a blocked thread never sees it.
    #[tokio::test]
    async fn waiting_for_a_mode_choice_leaves_other_tasks_running() -> Result<()> {
        kuru_memory::test_support::closing(async {
            for (typed, accepted) in [("freudian\n", true), ("\n", false)] {
                let (answer, typing) = std::sync::mpsc::channel();
                let beside = tokio::spawn(async move {
                    tokio::task::yield_now().await;
                    answer.send(typed.to_owned())
                });
                let mut config = Config::default();
                let missing = anyhow::anyhow!("mode file is unavailable");
                let chosen = choose_with(&mut config, &missing, move || {
                    typing
                        .recv_timeout(std::time::Duration::from_secs(20))
                        .map_err(|_| io::Error::other("the prompt stopped other tasks"))
                })
                .await?;
                assert_eq!(chosen, accepted);
                assert_eq!(config.mode == Mode::Freudian, accepted);
                beside.await??;
            }
            Ok(())
        })
        .await
    }
}
