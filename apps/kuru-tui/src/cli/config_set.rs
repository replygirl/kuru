//! A command line request and the publication path shared with the terminal.
use super::{ConfigSnapshot, Directory, DirectoryExclusion, ProjectPreferences};
use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use kuru_core::{ChoiceTarget, ConfigChoice};
use std::sync::Arc;

mod file;
mod git;
pub(super) use git::{repository, require_untracked};

#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// Save one choice in this workspace. Use "effort --default" for the provider default.
    Set(SetChoice),
}

#[derive(Parser, Debug)]
pub struct SetChoice {
    /// The setting to save.
    #[arg(value_parser = ["mode", "model", "effort"])]
    key: String,
    /// Literal name, including "default" for an effort with that name.
    #[arg(required_unless_present = "default", conflicts_with = "default")]
    value: Option<String>,
    /// Ask for the provider's default effort instead of inheriting a lower layer.
    #[arg(long)]
    default: bool,
    /// Save in .kuru/config.toml, which may be shared by the project.
    #[arg(long, conflicts_with = "local")]
    project: bool,
    /// Save in the untracked .kuru/config.local.toml (the default).
    #[arg(long)]
    local: bool,
}

impl SetChoice {
    pub(crate) fn parse_terminal(args: &str) -> Result<Self> {
        const USAGE: &str = "Usage: /config set mode|model|effort VALUE [--local|--project] or /config set effort --default [--local|--project]";
        let words = shell_words::split(args).map_err(|_| anyhow::anyhow!(USAGE))?;
        if words.first().is_none_or(|command| command != "set") {
            bail!(USAGE);
        }
        Self::try_parse_from(words).map_err(|_| anyhow::anyhow!(USAGE))
    }

    pub(crate) fn is_local(&self) -> bool {
        !self.project
    }

    pub(crate) fn choice(&self) -> Result<ConfigChoice> {
        let value = || {
            self.value
                .as_deref()
                .context("--default is only valid for effort")
        };
        Ok(match self.key.as_str() {
            "mode" => ConfigChoice::Mode(value()?.parse()?),
            "model" => ConfigChoice::Model(value()?.to_owned()),
            "effort" => ConfigChoice::Effort(self.value.clone()),
            _ => bail!("expected mode, model or effort"),
        })
    }

    pub(crate) async fn save(
        &self,
        root: &Arc<Directory>,
        exclusion: &Arc<DirectoryExclusion>,
        snapshot: &ConfigSnapshot,
        saved: Option<&ProjectPreferences>,
    ) -> Result<String> {
        let target = if self.project {
            ChoiceTarget::Project
        } else {
            ChoiceTarget::Local
        };
        let choice = self.choice()?;
        let path = format!(".kuru/{}", target.filename());
        let workspace = root.clone();
        let boundary = exclusion.clone();
        let candidate = snapshot.clone();
        let preferences = saved.cloned().unwrap_or_default();
        let (destination, plan, repository) = tokio::task::spawn_blocking(move || -> Result<_> {
            workspace.revalidate()?;
            let file = file::Destination::capture(
                workspace.path().join(".kuru"),
                target.filename(),
                &boundary,
            )?;
            let plan = candidate.plan_choice(target, file.contents(), &choice, &preferences)?;
            let repository = if target == ChoiceTarget::Local {
                git::repository(workspace.path())?
            } else {
                None
            };
            Ok((file, plan, repository))
        })
        .await??;
        if repository.is_some() {
            require_untracked(root).await?;
        }
        let creating = destination.contents().is_none();
        let workspace = root.clone();
        let boundary = exclusion.clone();
        tokio::task::spawn_blocking(move || {
            destination.publish(&workspace, &boundary, &plan.contents)
        })
        .await
        .context("configuration publication uncertain, inspect the file before retrying")??;

        let mut report = format!("Saved {} to {path}.", self.key);
        if let Some(source) = plan.shadowed_by {
            report.push_str(&format!(" {source} takes precedence."));
        }
        if self.project && saved.is_none() {
            report.push_str(" A remembered choice may take precedence. Memory was not opened.");
        }
        if creating && let Some(repository) = repository {
            match git::exclude(root, exclusion, repository).await {
                Ok(true) => report.push_str(" Added to Git's private info/exclude."),
                Ok(false) => report.push_str(" Git already ignores this file."),
                Err(error) => report.push_str(&format!(
                    " Warning: private Git exclusion failed ({error}). The file remains in place. Check Git status before sharing."
                )),
            }
        }
        Ok(report)
    }
}
