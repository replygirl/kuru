//! The shareable document has a deliberately smaller vocabulary than either
//! owner export. A private stage holds either the finished preview or the
//! confirmed document. No partial selection reaches stdout or the target.

use std::{collections::BTreeSet, path::PathBuf};

use kuru_core::Config;
use kuru_runtime::ShareableNotes;
use time::Date;

use super::*;
use crate::cli::Cli;

mod document;
#[cfg(test)]
mod tests;
use document::Document;

#[derive(clap::Args, Debug)]
pub struct Selection {
    /// Session ID from `kuru sessions`.
    session: String,
    /// First UTC day of conversation to include (YYYY-MM-DD).
    #[arg(long, value_parser = date)]
    from: Option<Date>,
    /// Last UTC day to include, inclusive (YYYY-MM-DD).
    #[arg(long, value_parser = date)]
    through: Option<Date>,
    /// Include one project note by part or relationship ID and sequence. Repeat to add more.
    #[arg(long, value_name = "OWNER:SEQUENCE")]
    pub(crate) note: Vec<String>,
    /// Leave out a conversation passage by its preview ID. Repeat to omit more.
    #[arg(long, value_name = "ID")]
    omit: Vec<String>,
    /// New HTML file to save after confirmation. Relative paths use the project directory.
    #[arg(long, value_name = "PATH")]
    output: PathBuf,
    /// Save the exact reviewed selection using the confirmation printed at the end of its preview.
    #[arg(long, value_name = "DIGEST")]
    confirm: Option<String>,
}

fn date(raw: &str) -> Result<Date> {
    let parsed = Date::parse(raw, &time::format_description::well_known::Iso8601::DATE)
        .context("use a UTC date in YYYY-MM-DD form")?;
    ensure!(
        parsed.to_string() == raw && raw.len() == 10,
        "use YYYY-MM-DD"
    );
    Ok(parsed)
}

fn note_id(value: &str) -> Result<(&str, i64)> {
    let (owner, seq) = value
        .rsplit_once(':')
        .context("use OWNER:SEQUENCE for a note")?;
    let sequence: i64 = seq.parse().context("use a positive note sequence")?;
    ensure!(
        !owner.is_empty() && sequence > 0 && sequence.to_string() == seq,
        "use OWNER:SEQUENCE for a note"
    );
    Ok((owner, sequence))
}

impl Selection {
    pub(crate) async fn share(
        &self,
        cli: &Cli,
        config: &Config,
        memory: &MemoryStore,
        project: &kuru_memory::project::Project,
    ) -> Result<()> {
        ensure!(
            !matches!((self.from, self.through), (Some(a), Some(b)) if a > b),
            "the first date must be no later than the last date"
        );
        let notes = self
            .note
            .iter()
            .map(|id| note_id(id))
            .collect::<Result<Vec<_>>>()?;
        let mut omitted: BTreeSet<_> = self.omit.iter().map(String::as_str).collect();
        ensure!(
            omitted.len() == self.omit.len()
                && notes.iter().collect::<BTreeSet<_>>().len() == notes.len(),
            "select each passage and note only once"
        );
        let target = OutputTarget::open(&self.output, project.workspace())?;
        let mut staged = StagedExport::new(&temporary_staging_parent()?)?;
        let mut spool = staged.create_auxiliary(OsStr::new(SPOOL_NAME))?;
        let (snapshot, reader, names) = memory
            .with_state_read_cut(async |cut| {
                ensure!(
                    cut.provenance().branch == "main",
                    "share a committed main revision only"
                );
                let (catalog, snapshot) = capture(cut, &self.session, &mut spool).await?;
                let reader = if notes.is_empty() {
                    None
                } else {
                    Some(ShareableNotes::at(memory, cut, &catalog, config, project).await?)
                };
                let names = ShareableNotes::names(memory, cut, &catalog, reader.as_deref()).await?;
                Ok((snapshot, reader, names))
            })
            .await?;

        let path = target
            .directory()
            .path()
            .join(self.output.file_name().context("missing output name")?);
        let mut document = Document::new(staged.file_mut()?, self, &path, names, cli.local_user())?;
        document.conversation(&mut spool, self, &mut omitted)?;
        drop(spool);
        if let Some(reader) = reader {
            for (owner, sequence) in notes {
                let (relationship, text) = reader.read(owner, sequence).await?;
                document.note(owner, sequence, relationship, &text)?;
            }
        }
        let digest = document.finish(self, &snapshot.revision)?;
        staged.remove_auxiliary(OsStr::new(SPOOL_NAME))?;
        if let Some(confirm) = &self.confirm {
            ensure!(
                *confirm == digest,
                "this selection differs from the confirmation. Preview it again"
            );
            staged = staged.stage_confirmed(target.directory())?;
        } else {
            self.instructions(staged.file_mut()?, cli, &digest)?;
        }
        staged.complete()?;
        ensure!(
            memory.revision().await? == snapshot.revision,
            "memory changed during selection. Preview it again"
        );
        if self.confirm.is_some() {
            staged.publish(target)
        } else {
            staged.copy_stdout()
        }
    }

    fn instructions(&self, output: &mut File, cli: &Cli, digest: &str) -> Result<()> {
        writeln!(
            output,
            "\nPreview complete. Review this selection before sharing it. No document has been saved."
        )?;
        if let Some(command) = self.command(cli) {
            writeln!(
                output,
                "To save the reviewed file, run this in the same directory\n{command} --confirm {digest}"
            )?;
        } else {
            writeln!(
                output,
                "To save, repeat the same command for --profile {} with --confirm {digest}",
                cli.local_user()
            )?;
        }
        Ok(())
    }

    // Never reflect arbitrary setting values or controls into a runnable command.
    fn command(&self, cli: &Cli) -> Option<String> {
        if !cli.config_values.is_empty() || cli.trust_workspace_once {
            return None;
        }
        fn quote(s: &str) -> Option<String> {
            if s.chars().any(document::unsafe_control)
                || cfg!(windows) && s.contains(['‘', '’', '‚', '‛'])
            {
                return None;
            }
            #[cfg(unix)]
            let escaped = s.replace('\'', "'\\''");
            #[cfg(windows)]
            let escaped = s.replace('\'', "''");
            Some(format!("'{escaped}'"))
        }
        let mut args = vec!["kuru".into()];
        for (key, value) in [
            ("-C", Some(&cli.directory)),
            ("--data-dir", cli.data_dir.as_ref()),
            ("--config", cli.config.as_ref()),
        ] {
            if let Some(path) = value {
                args.extend([key.into(), quote(path.to_str()?)?]);
            }
        }
        args.extend(["--profile".into(), cli.local_user().to_owned()]);
        if cli.recover_memory {
            args.push("--recover-memory".into());
        }
        args.extend(["sessions share".into(), quote(&self.session)?]);
        for (key, value) in [("--from", self.from), ("--through", self.through)] {
            if let Some(date) = value {
                args.push(format!("{key} {date}"));
            }
        }
        for (key, ids) in [("--omit", &self.omit), ("--note", &self.note)] {
            for id in ids {
                args.extend([key.into(), quote(id)?]);
            }
        }
        args.extend(["--output".into(), quote(self.output.to_str()?)?]);
        Some(args.join(" "))
    }
}
