//! Part selection stays within the existing model and effort pickers.
use super::*;
use kuru_core::{ActorUsage, ModelPreference};
use kuru_runtime::PartModel;

pub(super) const CLEAR: &str = "Clear saved choice";

/// Reserve one escape for provider values that look like command syntax.
/// The picker passes these values through the same parser as typed input.
pub(super) fn escaped(value: &str) -> String {
    if value.starts_with(['@', '=']) || value == "clear" {
        format!("={value}")
    } else {
        value.to_owned()
    }
}

pub(super) fn literal(value: &str) -> &str {
    value
        .strip_prefix('=')
        .filter(|v| matches!(*v, "clear" | "default") || v.starts_with(['@', '=']))
        .unwrap_or(value)
}

/// Command-line names with spaces may be quoted. Picker submissions use
/// the stable ID even if membership changes while the picker is open.
fn parse(args: &str) -> Result<(&str, &str)> {
    let rest = args.strip_prefix('@').context("expected @part")?;
    let (name, value) = if let Some(quoted) = rest.strip_prefix('"') {
        let (name, rest) = quoted
            .split_once('"')
            .context("missing closing quote for part name")?;
        ensure!(
            rest.is_empty() || rest.starts_with(' '),
            "expected a space after the part name"
        );
        (name, rest)
    } else {
        rest.split_once(' ').unwrap_or((rest, ""))
    };
    ensure!(!name.is_empty(), "use @Name or @ID for one part");
    Ok((name, value.trim()))
}

/// Show the same relationship labels as public replies. Keep its exact
/// ID separately for picker submissions and ledger joins.
fn display_parts(harness: &Harness) -> Result<Vec<PartModel>> {
    let mut parts = harness.part_models()?;
    if !harness.topology.relationships.is_empty() {
        let by_id = harness
            .topology
            .relationships
            .iter()
            .map(|r| (r.id.as_str(), r))
            .collect::<BTreeMap<_, _>>();
        let names = harness
            .topology
            .parts
            .iter()
            .filter(|p| p.active)
            .map(|p| (p.id.as_str(), &p.name))
            .collect::<BTreeMap<_, _>>();
        for part in &mut parts {
            if let Some(relation) = by_id.get(part.id.as_str()) {
                let members = relation
                    .members
                    .iter()
                    .filter_map(|id| names.get(id.as_str()).copied().cloned())
                    .collect::<Vec<_>>();
                part.name = relationship_label(&relation.kind.to_string(), &members);
            }
        }
    }
    Ok(parts)
}

impl View {
    pub(super) fn picker_model(&self) -> &str {
        self.model_target
            .as_ref()
            .map_or(&self.model, |part| &part.choice.model)
    }

    pub(super) fn picker_effort(&self) -> &str {
        self.model_target.as_ref().map_or(&self.effort, |part| {
            part.choice.effort.as_deref().unwrap_or("default")
        })
    }

    pub(super) fn pick_for_part(
        &mut self,
        harness: &Harness,
        request: commands::CommandRequest<'_>,
    ) -> Result<bool> {
        let picker = match request.id {
            CommandId::Model => Picker::Models,
            CommandId::Effort => Picker::Efforts,
            _ => return Ok(false),
        };
        if !request.args.starts_with('@')
            || request.args == "@"
            || harness.config.provider != "codex"
        {
            return Ok(false);
        }
        let (name, value) = parse(request.args)?;
        if !value.is_empty() {
            return Ok(false);
        }
        let mut part = harness.part_model(name)?;
        if part.origin == kuru_core::ModelOrigin::Assigned {
            return Ok(false);
        }
        if self
            .relationships
            .iter()
            .any(|relation| relation.id == part.id)
        {
            part.name = transcript_label(&self.parts, &self.relationships, &part.id);
        }
        self.open_picker_for(picker, Some(part));
        Ok(true)
    }

    pub(super) fn show_report(&mut self, text: String) {
        self.transcript.push(("kuru".into(), text));
        self.show_scene = false;
        self.scroll = 0;
        self.transcript_navigation.reset();
        // Start at the totals even if the detailed rows fill several pages.
        if let Some(last) = self.transcript.items.last() {
            self.transcript_navigation.position =
                transcript::Position::Reading(transcript::Anchor {
                    item: last.id.clone(),
                    row: 0,
                });
            self.reading_report = true;
        }
    }
}

pub(super) fn opened(
    harness: &Harness,
    models: &[ModelInfo],
    mut notice: String,
) -> Result<String> {
    for warning in harness.model_notices(models)? {
        notice.push('\n');
        notice.push_str(&warning);
    }
    Ok(notice)
}

fn binding(harness: &Harness, part: &PartModel) -> String {
    let mut text = part.description();
    if !harness.config.part_models.is_empty() {
        text.push_str(&format!(" · provider {}", part.provider));
    }
    text
}

pub(super) async fn change(
    harness: &mut Harness,
    models: &[ModelInfo],
    command: CommandId,
    args: &str,
) -> Result<DispatchOutcome> {
    if args == "@" {
        let mixed = !harness.config.part_models.is_empty();
        let mut lines = vec![if mixed {
            "Current choices · part · model / effort (source) · provider".to_owned()
        } else {
            "Codex choices · part · model / effort (source)".to_owned()
        }];
        lines.extend(
            display_parts(harness)?
                .iter()
                .map(|part| binding(harness, part)),
        );
        lines.push(if mixed {
            "Edit part_models in configuration. Per-part commands save Codex choices only. Use /parts for IDs.".into()
        } else {
            "Choose with /model @Name or /effort @Name. Use /parts for IDs.".into()
        });
        return Ok(DispatchOutcome::Report {
            text: lines.join("\n"),
            usage: None,
        });
    }
    let (identity, value) = parse(args)?;
    let part = harness.part_model(identity)?;
    if harness.config.provider != "codex"
        || part.origin == kuru_core::ModelOrigin::Assigned && value != "clear"
    {
        let description = binding(harness, &part);
        ensure!(
            value.is_empty(),
            "{description}. Per-part commands save Codex choices only. Edit part_models in configuration."
        );
        return Ok(DispatchOutcome::Command(format!(
            "{description}. Edit part_models in configuration."
        )));
    }
    let selection = if value == "clear" {
        None
    } else {
        let default = value == "default";
        let value = literal(value);
        ensure!(!value.is_empty(), "expected a model or effort");
        let choice = if command == CommandId::Model {
            ModelPreference {
                model: value.into(),
                effort: models
                    .iter()
                    .find(|m| m.id == value)
                    .and_then(|m| harness.config.model_settings.catalog_effort(m)),
            }
        } else {
            ModelPreference {
                model: part.choice.model,
                effort: (!default).then(|| value.into()),
            }
        };
        choice.validate_effort(models)?;
        Some(choice)
    };
    let action = if selection.is_some() {
        "Saved"
    } else {
        "Cleared"
    };
    let effective = harness.set_part_model(&part.id, selection).await?;
    Ok(DispatchOutcome::Command(format!(
        "{action} · {}",
        binding(harness, &effective)
    )))
}

fn provider_time(usage: &ActorUsage) -> String {
    let Some(us) = usage.known_provider_us else {
        return "unknown".to_owned();
    };
    let duration = Duration::from_micros(us);
    let label = if us < 1_000 {
        format!("{us} µs")
    } else if us < 1_000_000 {
        format!("{} ms", duration.as_millis())
    } else {
        format!("{:.2} s", duration.as_secs_f64())
    };
    if usage.provider_time_complete {
        label
    } else {
        format!("{label} known (incomplete)")
    }
}

fn row(lines: &mut Vec<String>, name: &str, usage: Option<&ActorUsage>) {
    let Some(usage) = usage else {
        lines.push(format!("{name} · no recorded calls"));
        return;
    };
    let totals = &usage.totals;
    lines.push(name.to_owned());
    let mut timing = format!(
        "{} · provider time {}",
        counted(totals.invocation_count, "call"),
        provider_time(usage)
    );
    if usage.known_provider_us.is_some()
        && (!usage.provider_time_complete || usage.provider_attempts != totals.invocation_count)
    {
        timing.push_str(&format!(
            " · {} recorded",
            counted(usage.provider_attempts, "attempt")
        ));
    }
    if let Some((route, details)) = usage.providers.first_key_value()
        && usage.providers.len() == 1
        && details.rejections == 0
        && details.unconfirmed == 0
    {
        timing.push_str(&format!(" · {route}"));
        lines.push(timing);
    } else {
        lines.push(timing);
        for (route, details) in &usage.providers {
            let mut summary = format!(
                "{route} · {} answered · {} · {}",
                details.answered,
                counted(details.attempts, "attempt"),
                counted(details.rejections, "rejection"),
            );
            if details.unconfirmed > 0 {
                summary.push_str(&format!(" · {} unconfirmed", details.unconfirmed));
            }
            if details.incomplete {
                summary.push_str(" · incomplete");
            }
            lines.push(summary);
        }
    }
    let known = &totals.known_usage;
    let complete = totals.component_complete;
    lines.push(format!(
        "{} · {}",
        component("Input", known.input_tokens, complete.input_tokens),
        component("Output", known.output_tokens, complete.output_tokens)
    ));
    lines.push(format!(
        "{} · {}",
        component(
            "Cached",
            known.cached_input_tokens,
            complete.cached_input_tokens
        ),
        component(
            "Reasoning",
            known.reasoning_output_tokens,
            complete.reasoning_output_tokens
        )
    ));
    if known.cache_write_input_tokens.is_some() {
        lines.push(component(
            "Cache writes",
            known.cache_write_input_tokens,
            complete.cache_write_input_tokens,
        ));
    }
    for (label, amount) in [
        ("API-standard", &totals.api_standard),
        ("API-equivalent", &totals.api_equivalent),
    ]
    .into_iter()
    .chain(provider_estimates(totals))
    {
        if amount.known_usd.is_some() || amount.incomplete {
            lines.push(money(label, amount));
        }
    }
}

pub(super) async fn report(harness: &Harness) -> Result<DispatchOutcome> {
    let mut usage = harness.usage_breakdown().await?;
    let heading = match harness.config.deliberation_tier() {
        Some(pair) => format!(
            "By part · Draft tier · {} / {} on project rows · time sums attempts",
            pair.model,
            pair.effort.as_deref().unwrap_or("default")
        ),
        None => "By part · current choices · provider time sums attempts".to_owned(),
    };
    let mut lines = vec![format_session_usage(&usage.session), heading];
    for part in display_parts(harness)? {
        row(
            &mut lines,
            &binding(harness, &part),
            usage.actors.remove(&part.id).as_ref(),
        );
    }
    for (id, actor) in usage.actors {
        row(
            &mut lines,
            &format!("Archived {id} · current choice unavailable"),
            Some(&actor),
        );
    }
    Ok(DispatchOutcome::Report {
        text: lines.join("\n"),
        usage: Some(Box::new(usage.session)),
    })
}
