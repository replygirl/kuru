//! Interactive file edits and the same live choices used by pickers.
use super::{DispatchOutcome, Harness, ModelInfo, models, validate_effort};
use crate::cli::{
    SetChoice,
    session::{ChoicePins, Launcher},
};
use anyhow::Result;
use kuru_core::ConfigChoice;

pub(super) fn pin_notice(pins: &ChoicePins, text: &str) -> Option<String> {
    let key = match text.split_once(':')?.0 {
        "Mode" => "mode",
        "Model" => "model",
        "Effort" => "effort",
        _ => return None,
    };
    let source = pins.get(key)?;
    Some(format!("Next launch uses {key} from {source}."))
}

pub(super) async fn save(
    harness: &mut Harness,
    models: &[ModelInfo],
    launcher: &Launcher,
    args: &str,
) -> Result<DispatchOutcome> {
    let request = SetChoice::parse_terminal(args)?;
    let choice = request.choice()?;
    let (report, pins) = launcher.save_choice(harness, &request).await?;
    let result = select(harness, models, choice).await;
    Ok(saved(report, pins, result))
}

// A live switch can still fail after a successful publication. Always name
// the saved file so the user can reason about what a restart will do.
fn saved(report: String, pins: ChoicePins, result: Result<String>) -> DispatchOutcome {
    let switched = result.is_ok();
    let live = match result {
        Ok(selection) => format!("Live session · {selection}"),
        Err(error) => format!("Live switch failed: {error}"),
    };
    DispatchOutcome::ConfigSaved {
        report: format!("{report}\n{live}"),
        pins,
        switched,
    }
}

pub(super) async fn select(
    harness: &mut Harness,
    models: &[ModelInfo],
    choice: ConfigChoice,
) -> Result<String> {
    match choice {
        ConfigChoice::Mode(mode) => {
            harness.set_mode(mode).await?;
            let label = harness.config.modes.composition_summary(mode).map_or_else(
                || format!("Mode: {mode}"),
                |summary| format!("Mode: {mode} · {summary}"),
            );
            models::opened(harness, models, label)
        }
        ConfigChoice::Model(model) => {
            let effort = models
                .iter()
                .find(|m| m.id == model)
                .and_then(|m| harness.config.model_settings.catalog_effort(m));
            harness.set_model(&model, effort).await?;
            Ok(format!("Model: {model}"))
        }
        ConfigChoice::Effort(effort) => {
            validate_effort(models, &harness.config.model, effort.as_deref())?;
            let label = match effort.as_deref() {
                None => "default",
                Some("default") => "=default",
                Some(name) => name,
            };
            let notice = format!("Effort: {label}");
            harness.set_effort(effort).await?;
            Ok(notice)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::{Context, anyhow};
    use kuru_core::Mode;

    #[test]
    fn terminal_set_preserves_quoted_names_and_distinguishes_effort_reset() -> Result<()> {
        let set = SetChoice::parse_terminal;
        assert_eq!(
            set("set model 'new name'")?.choice()?,
            ConfigChoice::Model("new name".into())
        );
        assert_eq!(
            set("set effort default")?.choice()?,
            ConfigChoice::Effort(Some("default".into()))
        );
        assert_eq!(
            set("set effort --default")?.choice()?,
            ConfigChoice::Effort(None)
        );
        let shared = set("set --project mode ifs")?;
        assert!(!shared.is_local());
        assert_eq!(shared.choice()?, ConfigChoice::Mode(Mode::Ifs));
        assert!(set("set model --default")?.choice().is_err());
        for bad in [
            "",
            "mode ifs",
            "set provider sentinel",
            "set model 'sentinel",
            "set mode ifs --local --project",
            "set effort",
        ] {
            let error = set(bad).err().context("invalid /config accepted")?;
            assert!(error.to_string().contains("Usage: /config set"));
            assert!(!error.to_string().contains("sentinel"));
        }
        Ok(())
    }

    #[test]
    fn failed_live_switch_keeps_file_receipt_and_pauses_the_queue() {
        let pins = ChoicePins::from([("model", "config.local.toml".into())]);
        let outcome = saved(
            "Saved model to .kuru/config.local.toml.".into(),
            pins,
            Err(anyhow!("busy")),
        );
        assert!(!outcome.keeps_queue("s"));
        let DispatchOutcome::ConfigSaved { report, pins, .. } = outcome else {
            panic!("missing receipt")
        };
        assert!(report.contains("Saved model to .kuru/config.local.toml."));
        assert!(report.contains("Live switch failed: busy"));
        assert!(
            pin_notice(&pins, "Model: new")
                .unwrap()
                .contains("config.local.toml")
        );
        assert_eq!(pin_notice(&pins, "Mode: ifs"), None);
        assert_eq!(pin_notice(&pins, "Profile: label"), None);
    }
}
