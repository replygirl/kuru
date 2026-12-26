use super::*;
use crate::{Config, prompt_sources::PromptSource};
use serde::Serialize;
use std::{fmt, sync::Arc};

#[derive(Clone)]
pub(crate) struct Captured {
    pub(crate) source: PromptSource,
    pub(crate) bytes: Arc<[u8]>,
}

impl fmt::Debug for Captured {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Captured")
            .field("source", &self.source)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Catalog(Arc<Entries>);

#[derive(Debug, Default, PartialEq, Eq)]
struct Entries {
    modes: BTreeMap<Mode, Entry>,
    invalid: Vec<(String, String)>,
    files: Vec<ModeFile>,
}

/// The exact bytes a definition was read from, by display path.
#[derive(Clone, PartialEq, Eq)]
struct ModeFile {
    path: String,
    bytes: Arc<[u8]>,
}

impl fmt::Debug for ModeFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModeFile")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

/// Reviewed mode files for another process of the same invocation. The
/// receiver resolves these bytes and never opens the paths, so an edit made
/// after review cannot change its instructions.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Handoff {
    files: Vec<(String, String)>,
    generation: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
struct Entry {
    sources: Vec<String>,
    definition: Result<Definition, String>,
}

impl fmt::Debug for Definition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Definition")
            .field("mode", &self.profile.mode)
            .field("title", &self.title)
            .finish_non_exhaustive()
    }
}

impl PartialEq for Definition {
    fn eq(&self, other: &Self) -> bool {
        self.title == other.title && self.profile.inspection == other.profile.inspection
    }
}
impl Eq for Definition {}

impl Catalog {
    pub(crate) fn resolve(files: &[Captured], limit: usize) -> Self {
        let files = files
            .iter()
            .map(|file| ModeFile {
                path: file.source.path.display().to_string(),
                bytes: file.bytes.clone(),
            })
            .collect();
        Self::read(files, limit)
    }

    /// Carry every file, since one definition can conflict with another.
    /// Only UTF-8 can define a mode or claim its identity.
    pub fn handoff(&self, selected: Mode) -> Handoff {
        let files = self.0.files.iter().filter_map(|file| {
            let text = std::str::from_utf8(&file.bytes).ok()?;
            Some((file.path.clone(), text.to_owned()))
        });
        Handoff {
            files: files.collect(),
            generation: self.generation(selected).map(str::to_owned),
        }
    }

    /// Resolve the same bytes again and require the definition the sender ran.
    pub fn receive(handoff: Handoff, selected: Mode, limit: usize) -> Result<Self> {
        let files = handoff
            .files
            .into_iter()
            .map(|(path, text)| ModeFile {
                path,
                bytes: text.into_bytes().into(),
            })
            .collect();
        let catalog = Self::read(files, limit);
        ensure!(
            catalog.generation(selected) == handoff.generation.as_deref(),
            "{selected} [file.generation] the mode definition changed during handoff"
        );
        Ok(catalog)
    }

    fn read(files: Vec<ModeFile>, limit: usize) -> Self {
        #[derive(Deserialize)]
        struct Identifier {
            id: String,
        }
        let mut result = Entries::default();
        for file in &files {
            let path = file.path.clone();
            let definition = Definition::parse(&path, &file.bytes, limit);
            let mode = match &definition {
                Ok(active) => active.profile.mode,
                Err(error) => {
                    // Even an unusable definition can claim a known ID. It
                    // must not silently expose a second definition instead.
                    let Some(mode) = std::str::from_utf8(&file.bytes)
                        .ok()
                        .and_then(|source| toml::from_str::<Identifier>(source).ok())
                        .and_then(|header| Mode::authored(&header.id).ok())
                    else {
                        result.invalid.push((path, error.to_string()));
                        continue;
                    };
                    mode
                }
            };
            let definition = definition.map_err(|error| error.to_string());
            let entry = result.modes.entry(mode).or_insert_with(|| Entry {
                sources: Vec::new(),
                definition: definition.clone(),
            });
            entry.sources.push(path);
            if entry.definition != definition
                || (entry.definition.is_err() && entry.sources.len() > 1)
            {
                entry.definition = Err(format!(
                    "{mode} [file.conflict] conflicting definitions in {}",
                    entry.sources.join(", ")
                ));
            }
        }
        result.files = files;
        Self(Arc::new(result))
    }

    pub fn available(&self) -> impl Iterator<Item = Mode> + '_ {
        Mode::ALL.into_iter().chain(
            self.0
                .modes
                .iter()
                .filter_map(|(&mode, entry)| entry.definition.is_ok().then_some(mode)),
        )
    }

    pub fn authored(&self) -> impl Iterator<Item = Mode> + '_ {
        self.0.modes.keys().copied()
    }

    pub fn invalid_files(&self) -> &[(String, String)] {
        &self.0.invalid
    }

    pub fn sources(&self, mode: Mode) -> &[String] {
        self.0.modes.get(&mode).map_or(&[], |entry| &entry.sources)
    }

    /// Generation of the effective policy and authored roster, independent of file location.
    pub fn generation(&self, mode: Mode) -> Option<&str> {
        let entry = self.0.modes.get(&mode)?;
        Some(entry.definition.as_ref().ok()?.generation.as_str())
    }

    pub fn title(&self, mode: Mode) -> &str {
        self.0
            .modes
            .get(&mode)
            .and_then(|entry| entry.definition.as_ref().ok())
            .map_or("", |file| &file.title)
    }

    pub fn profile(&self, mode: Mode) -> Result<ModeProfile> {
        if !matches!(mode, Mode::Authored(_)) {
            return Ok(ModeProfile::builtin(mode));
        }
        let entry = self.0.modes.get(&mode).with_context(|| {
            format!("{mode} [file.missing] mode file is unavailable. Restore its file or choose another mode.")
        })?;
        entry
            .definition
            .as_ref()
            .map(|definition| definition.profile.clone())
            .map_err(|reason| anyhow::anyhow!("{reason}"))
    }
}

impl Config {
    pub fn mode_profile(&self, mode: Mode) -> Result<ModeProfile> {
        let profile = self.modes.profile(mode)?;
        profile.validate(self.max_parts)?;
        Ok(profile)
    }
}
