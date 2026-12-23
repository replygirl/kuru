//! One user-requested draft edit. No prompt or command dispatch enters here.

use super::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers, TerminalEvent, View, composer};
use kuru_platform::fs::Directory;
use std::{
    env,
    ffi::{OsStr, OsString},
    io::{self, Read, Write},
    path::Path,
    process::ExitStatus,
};

#[cfg(test)]
mod tests;

const DRAFT: &str = "draft.txt";
const PRIVATE: &str = "Editor needs a private draft file";
const INVALID: &str = "Editor left an invalid or unsafe draft";
const LIMIT: &str = "Editor save exceeds the 128 KiB draft limit";
type Edit<T> = Result<T, &'static str>;

pub(super) fn requested(event: &TerminalEvent) -> bool {
    matches!(
        event,
        TerminalEvent::Key(KeyEvent {
            code: KeyCode::Char('o'),
            modifiers: KeyModifiers::CONTROL,
            kind: KeyEventKind::Press,
            ..
        })
    )
}

impl View {
    pub(super) fn editor_ready(&self) -> bool {
        !self.busy
            && self.instruction_prompt.is_none()
            && self.permission_prompt.is_none()
            && self.permission_rows.is_none()
            && self.picker.is_none()
            && self.saved_input.is_none()
            && self.recall.is_none()
            && self.transcript_search.is_none()
            && !self.transcript_navigation.selection.keyboard
            && self.mentions.is_none()
            && self.palette().is_none()
    }

    pub(super) fn finish_editor(&mut self, result: Edit<(&'static str, String)>) {
        match result {
            Err(reason) => self.notify(format!("{reason} · draft kept")),
            Ok((label, text)) if text == self.input => {
                self.notify(format!("{label} · draft unchanged"));
            }
            Ok((_, text)) if !self.queue.fits(text.len()) => self.notify(LIMIT),
            Ok((label, text)) => {
                let original = (
                    std::mem::replace(&mut self.input, text),
                    self.cursor,
                    std::mem::take(&mut self.paste_chips),
                );
                self.remember_draft(original);
                self.cursor = self.input.len();
                self.command_completion = None;
                self.mentions = None;
                self.notify(format!("{label} · draft updated"));
            }
        }
    }
}

struct Editor {
    label: &'static str,
    program: OsString,
    arguments: Vec<OsString>,
}

impl Editor {
    fn selected() -> Edit<Self> {
        for label in ["VISUAL", "EDITOR"] {
            if let Some(command) = env::var_os(label).filter(|s| !s.is_empty()) {
                return Self::parse(label, &command);
            }
        }
        #[cfg(windows)]
        let (label, program) = ("Notepad", OsString::from("notepad.exe"));
        #[cfg(unix)]
        let (label, program) = match resolve(OsStr::new("nano")) {
            Ok(path) => ("nano", path.into_os_string()),
            Err(_) => ("vi", OsString::from("vi")),
        };
        Ok(Self {
            label,
            program,
            arguments: vec![],
        })
    }

    fn parse(label: &'static str, command: &OsStr) -> Edit<Self> {
        const INVALID_COMMAND: &str = "Invalid VISUAL or EDITOR command";
        #[cfg(unix)]
        let words = shell_words::split(command.to_str().ok_or(INVALID_COMMAND)?)
            .map_err(|_| INVALID_COMMAND)?
            .into_iter()
            .map(OsString::from);
        #[cfg(windows)]
        let words = kuru_platform::windows::attached::split_command(command)
            .map_err(|_| INVALID_COMMAND)?
            .into_iter();
        let mut words = words;
        let program = words
            .next()
            .filter(|s| !s.is_empty())
            .ok_or(INVALID_COMMAND)?;
        if !Path::new(&program).is_absolute() && Path::new(&program).components().count() != 1 {
            return Err("Use an absolute editor path or program name");
        }
        Ok(Self {
            label,
            program,
            arguments: words.collect(),
        })
    }

    #[cfg(unix)]
    fn launch(&self, directory: &Path) -> io::Result<ExitStatus> {
        let mut command = std::process::Command::new(resolve(&self.program)?);
        command
            .current_dir(directory)
            .args(&self.arguments)
            .arg(DRAFT);
        kuru_platform::unix::run_attached(command)
    }

    #[cfg(windows)]
    fn launch(&self, directory: &Path) -> io::Result<ExitStatus> {
        use kuru_platform::windows::{attached, process};
        let mut args = self.arguments.clone();
        args.push(DRAFT.into());
        let mut spec =
            process::configured_command(&self.program, &args, directory, env::vars_os().collect())?;
        if spec
            .executable
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("powershell.exe"))
        {
            spec.environment
                .retain(|(key, _)| !key.eq_ignore_ascii_case("PSModulePath"));
        }
        tokio::runtime::Handle::current().block_on(attached::run_attached(spec))
    }
}

#[cfg(unix)]
fn resolve(program: &OsStr) -> io::Result<std::path::PathBuf> {
    use nix::unistd::{AccessFlags, access};
    if Path::new(program).is_absolute() {
        return Ok(program.into());
    }
    // Never search the project through an empty or relative PATH entry.
    env::split_paths(&env::var_os("PATH").unwrap_or_else(|| "/usr/bin:/bin".into()))
        .filter(|directory| directory.is_absolute())
        .map(|directory| directory.join(program))
        .find(|path| path.is_file() && access(path, AccessFlags::X_OK).is_ok())
        .ok_or_else(|| io::ErrorKind::NotFound.into())
}

pub(super) fn edit(data: &Directory, draft: &str) -> Edit<(&'static str, String)> {
    let editor = Editor::selected()?;
    let text = staged(data, draft, |path| {
        writeln!(
            io::stdout(),
            "Opening {} · save and exit to return",
            editor.label
        )
        .map_err(|_| "Could not show editor choice")?;
        let status = editor
            .launch(path)
            .map_err(|_| "Editor launch or handoff failed")?;
        if !status.success() {
            return Err("Editor failed or interrupted");
        }
        Ok(())
    })?;
    Ok((editor.label, text))
}

fn staged(data: &Directory, draft: &str, edit: impl FnOnce(&Path) -> Edit<()>) -> Edit<String> {
    let name = format!("draft-{}", uuid::Uuid::new_v4());
    let stage = data
        .create_private_directory(name.as_ref())
        .map_err(|_| PRIVATE)?;
    let result = (|| {
        let name = OsStr::new(DRAFT);
        let mut file = stage.create_new(name).map_err(|_| PRIVATE)?;
        file.write_all(draft.as_bytes()).map_err(|_| PRIVATE)?;
        stage.verify(name, &file).map_err(|_| PRIVATE)?;
        drop(file);
        edit(stage.path())?;

        // A save may replace the original by rename. Check the new object
        // independently and verify its identity again after the bounded read.
        let file = stage.read(name).map_err(|_| INVALID)?;
        let mut bytes = Vec::new();
        (&file)
            .take(composer::DRAFT_BYTE_LIMIT as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| INVALID)?;
        stage.verify(name, &file).map_err(|_| INVALID)?;
        if bytes.len() > composer::DRAFT_BYTE_LIMIT {
            return Err(LIMIT);
        }
        let text = String::from_utf8(bytes).map_err(|_| INVALID)?;
        if text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n'))
        {
            return Err(INVALID);
        }
        Ok(text)
    })();
    stage
        .remove_tree()
        .map_err(|_| "Private draft cleanup unconfirmed")?;
    result
}
