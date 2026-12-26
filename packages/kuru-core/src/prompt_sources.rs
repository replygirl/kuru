//! Checked, bounded prompt-source capture. Metadata discovery never reads a
//! skill body; selection reopens the same checked source before disclosure.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail, ensure};
use kuru_platform::fs::{Directory, DirectoryExclusion, NameRetention, Privacy, regular_file_info};
use serde::Deserialize;

pub(crate) const MAX_SKILLS: usize = 64;
pub(crate) const MAX_COMMANDS: usize = 64;
const MAX_CANDIDATES: usize = 256;
const MAX_METADATA_FILE: usize = 8 * 1024;
const MAX_METADATA_TOTAL: usize = 64 * 1024;
const MAX_COMMAND_FILE: usize = 64 * 1024;
const MAX_PROFILE_FILE: usize = 8 * 1024;
const MAX_PROFILES: usize = 64;
const MAX_DOCUMENT_TOTAL: usize = 256 * 1024;
const MAX_MATERIAL_FILE: usize = 256 * 1024;
pub(crate) const MAX_MATERIAL_TOTAL: usize = 1024 * 1024;
pub(crate) const MAX_MATERIAL_SOURCES: usize = 128;
const MAX_NOTICES: usize = 16;

// A captured source uses its native identities for live revalidation. Only
// the persisted claim uses volume-stable keys.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PromptBinding {
    pub directory: [u8; 24],
    pub file: [u8; 24],
}

impl PromptBinding {
    pub fn new(directory: &Directory, file: kuru_platform::fs::FileIdentity) -> Self {
        Self {
            directory: directory.authority_key(),
            file: directory.authority_key_for(file),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct PromptSource {
    pub binding: PromptBinding,
    pub path: PathBuf,
    pub directory_identity: [u8; 24],
    pub file_identity: [u8; 24],
    pub project: bool,
    // Installed material has a logical name within the checked inventory.
    pub container: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct SkillMetadata {
    pub name: String,
    pub description: String,
    pub(crate) source: PromptSource,
    pub(crate) frontmatter: Vec<u8>,
    package: Option<std::sync::Arc<crate::extensions::Skill>>,
}

#[derive(Clone, Debug)]
pub struct PromptDocument {
    pub name: String,
    pub description: String,
    pub body: String,
    pub(crate) source: PromptSource,
    pub(crate) content: String,
}

pub type CustomCommand = PromptDocument;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum MaterialKind {
    SkillBody,
    SkillReference,
}

#[derive(Clone, Debug)]
pub(crate) struct PromptMaterial {
    pub kind: MaterialKind,
    pub name: String,
    pub source: PromptSource,
    pub content: String,
}

#[derive(Clone, Debug, Default)]
pub struct PromptCatalog {
    pub(crate) packages: BTreeMap<String, String>,
    skills: BTreeMap<String, SkillMetadata>,
    commands: BTreeMap<String, CustomCommand>,
    profiles: BTreeMap<String, PromptDocument>,
    pub(crate) modes: Vec<crate::authored::Captured>,
    notices: Vec<String>,
}

#[derive(Deserialize)]
struct Frontmatter {
    name: String,
    description: String,
}

mod packages;
pub(crate) use packages::validate_package;

impl PromptCatalog {
    pub(crate) fn discover(
        project: &Path,
        user_config_root: Option<&Path>,
        built_ins: &[&str],
        exclusion: Option<&DirectoryExclusion>,
    ) -> Result<Self> {
        let mut catalog = Self::default();
        let mut metadata_bytes = 0usize;
        let mut command_bytes = 0usize;
        let mut profile_bytes = 0usize;
        // Core has checked the user directory and its origin before discovery.
        // Capture higher-precedence project entries first so an invalid or
        // oversized lower-precedence source cannot spend the effective budget.
        for (base, project_origin) in [(Some(project), true), (user_config_root, false)] {
            let Some(base) = base else { continue };
            let skill_root = if project_origin {
                base.join(".agents/skills")
            } else {
                base.join("skills")
            };
            for name in catalog.names(&skill_root, None, exclusion)? {
                if catalog.skills.contains_key(&name) {
                    continue;
                }
                if catalog.skills.len() >= MAX_SKILLS {
                    catalog.notice("additional skills exceeded the 64-entry catalog limit");
                    continue;
                }
                let path = skill_root.join(&name).join("SKILL.md");
                let attempt = (|| -> Result<SkillMetadata> {
                    let (mut file, source) = open_checked(&path, base, project_origin, exclusion)?;
                    let frontmatter = read_frontmatter(&mut file)?;
                    let parsed = parse_frontmatter(&frontmatter, &name)?;
                    let next_total = metadata_bytes
                        .checked_add(frontmatter.len())
                        .context("metadata total overflow")?;
                    ensure!(next_total <= MAX_METADATA_TOTAL, "metadata total limit");
                    verify(&path, &file, &source, exclusion)?;
                    metadata_bytes = next_total;
                    Ok(SkillMetadata {
                        name: parsed.name,
                        description: parsed.description,
                        source,
                        frontmatter,
                        package: None,
                    })
                })();
                match attempt {
                    Ok(skill) => {
                        catalog.skills.insert(skill.name.clone(), skill);
                    }
                    Err(_) => catalog.notice("a skill was omitted (invalid source or limit)"),
                }
            }
            let root = if project_origin {
                base.join(".kuru")
            } else {
                base.to_owned()
            };
            let command_root = root.join("commands");
            for name in catalog.names(&command_root, Some(".md"), exclusion)? {
                if built_ins
                    .iter()
                    .any(|built_in| *built_in == format!("/{name}"))
                {
                    catalog.notice("a custom command was shadowed by a built-in");
                    continue;
                }
                if catalog.commands.contains_key(&name) {
                    continue;
                }
                if catalog.commands.len() >= MAX_COMMANDS {
                    catalog.notice("additional commands exceeded the 64-entry catalog limit");
                    continue;
                }
                let path = command_root.join(format!("{name}.md"));
                match read_document(
                    base,
                    &path,
                    &name,
                    project_origin,
                    exclusion,
                    MAX_DOCUMENT_TOTAL - command_bytes,
                    MAX_COMMAND_FILE,
                ) {
                    Ok(command) => {
                        command_bytes += command.content.len();
                        catalog.commands.insert(name, command);
                    }
                    Err(_) => {
                        catalog.notice("a custom command was omitted (invalid source or limit)")
                    }
                }
            }
            let mode_root = root.join("modes");
            // Budget the two roots independently. An oversized project
            // directory cannot crowd a personal framework out of the catalog.
            let mut remaining = 1024 * 1024;
            for (index, name) in catalog
                .names(&mode_root, Some(".toml"), exclusion)?
                .into_iter()
                .enumerate()
            {
                if index >= 32 {
                    catalog.notice("additional mode files exceeded the 32-file limit");
                    break;
                }
                let path = mode_root.join(format!("{name}.toml"));
                let read = || -> Result<crate::authored::Captured> {
                    let (mut file, source) = open_checked(&path, base, project_origin, exclusion)?;
                    let limit = crate::authored::MAX_MODE_BYTES.min(remaining);
                    let mut bytes = Vec::new();
                    file.by_ref()
                        .take((limit + 1) as u64)
                        .read_to_end(&mut bytes)?;
                    ensure!(
                        bytes.len() <= limit,
                        "mode file or directory byte limit exceeded"
                    );
                    verify(&path, &file, &source, exclusion)?;
                    Ok(crate::authored::Captured {
                        source,
                        bytes: bytes.into(),
                    })
                };
                match read() {
                    Ok(file) => {
                        remaining -= file.bytes.len();
                        catalog.modes.push(file);
                    }
                    Err(_) => catalog.notice(&format!(
                        "mode {name}.toml omitted (unsafe source or byte limit)"
                    )),
                }
            }
            let profile_root = root.join("profiles");
            for name in catalog.names(&profile_root, Some(".md"), exclusion)? {
                if name == crate::conversation::DEFAULT_PROFILE {
                    catalog.notice("profile default omitted (reserved name)");
                    continue;
                }
                if catalog.profiles.contains_key(&name) {
                    continue;
                }
                if catalog.profiles.len() >= MAX_PROFILES {
                    catalog.notice("additional profiles exceeded the 64-entry catalog limit");
                    continue;
                }
                let path = profile_root.join(format!("{name}.md"));
                match read_document(
                    base,
                    &path,
                    &name,
                    project_origin,
                    exclusion,
                    MAX_DOCUMENT_TOTAL - profile_bytes,
                    MAX_PROFILE_FILE,
                ) {
                    Ok(profile)
                        if profile
                            .body
                            .chars()
                            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) =>
                    {
                        catalog.notice(&format!(
                            "profile {name} omitted (control character in body)"
                        ));
                    }
                    Ok(profile) => {
                        profile_bytes += profile.content.len();
                        catalog.profiles.insert(name, profile);
                    }
                    Err(reason) => catalog.notice(&format!("profile {name} omitted ({reason})")),
                }
            }
        }
        Ok(catalog)
    }

    pub fn skills(&self) -> impl Iterator<Item = &SkillMetadata> {
        self.skills.values()
    }

    pub fn commands(&self) -> impl Iterator<Item = &CustomCommand> {
        self.commands.values()
    }

    pub fn notices(&self) -> &[String] {
        &self.notices
    }

    pub(crate) fn skill(&self, name: &str) -> Option<&SkillMetadata> {
        self.skills.get(name)
    }

    pub(crate) fn project_skills(&self) -> impl Iterator<Item = &SkillMetadata> {
        self.skills.values().filter(|entry| entry.source.project)
    }

    pub fn conversation_profiles(&self) -> crate::conversation::Profiles {
        crate::conversation::Profiles::capture(self.profiles.values())
    }

    pub(crate) fn project_profiles(&self) -> impl Iterator<Item = &PromptDocument> {
        self.profiles.values().filter(|entry| entry.source.project)
    }

    pub(crate) fn project_commands(&self) -> impl Iterator<Item = &CustomCommand> {
        self.commands.values().filter(|entry| entry.source.project)
    }

    pub(crate) fn notice(&mut self, message: &str) {
        if self.notices.len() < MAX_NOTICES {
            self.notices.push(message.to_owned());
        } else if self.notices.len() == MAX_NOTICES {
            self.notices
                .push("Additional prompt-source omissions exceeded the notice limit".into());
        }
    }

    fn names(
        &mut self,
        root: &Path,
        extension: Option<&str>,
        exclusion: Option<&DirectoryExclusion>,
    ) -> Result<Vec<String>> {
        if exclusion.is_some_and(|boundary| boundary.excludes_path(root).unwrap_or(true)) {
            self.notice("a private prompt-source directory was omitted");
            return Ok(Vec::new());
        }
        let metadata = match fs::symlink_metadata(root) {
            Ok(value) => value,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(_) => {
                self.notice("a prompt-source directory could not be inspected");
                return Ok(Vec::new());
            }
        };
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            self.notice("a prompt-source directory was not a checked directory");
            return Ok(Vec::new());
        }
        let checked = match Directory::open(root, Privacy::Inherited, NameRetention::Pinned) {
            Ok(directory) => directory,
            Err(_) => {
                self.notice("a prompt-source directory could not be checked");
                return Ok(Vec::new());
            }
        };
        if exclusion.is_some_and(|boundary| boundary.excludes_directory(&checked).unwrap_or(true)) {
            self.notice("a private prompt-source directory was omitted");
            return Ok(Vec::new());
        }
        checked
            .revalidate()
            .context("prompt-source directory changed during discovery")?;
        let entries = match fs::read_dir(root) {
            Ok(entries) => entries,
            Err(_) => {
                self.notice("a prompt-source directory could not be listed");
                return Ok(Vec::new());
            }
        };
        let mut names = BTreeSet::new();
        let mut candidates = 0usize;
        for entry in entries {
            candidates += 1;
            if candidates > MAX_CANDIDATES {
                self.notice("a prompt-source directory exceeded the candidate limit");
                return Ok(Vec::new());
            }
            let entry = match entry {
                Ok(entry) => entry,
                Err(_) => {
                    self.notice("a prompt-source entry could not be inspected");
                    continue;
                }
            };
            let Some(text) = entry.file_name().to_str().map(str::to_owned) else {
                self.notice("a non-UTF-8 prompt-source entry was omitted");
                continue;
            };
            let candidate = root.join(&text);
            if exclusion.is_some_and(|boundary| boundary.excludes_path(&candidate).unwrap_or(true))
            {
                self.notice("a private prompt-source entry was omitted");
                continue;
            }
            let name = if let Some(suffix) = extension {
                let Some(stem) = text.strip_suffix(suffix) else {
                    continue;
                };
                stem.to_owned()
            } else {
                text
            };
            if !valid_name(&name) {
                self.notice("an invalid prompt-source name was omitted");
                continue;
            }
            let file_type = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(_) => {
                    self.notice("a prompt-source entry type could not be inspected");
                    continue;
                }
            };
            if (extension.is_none() && !file_type.is_dir())
                || (extension.is_some() && !file_type.is_file())
            {
                self.notice("an unsafe prompt-source entry was omitted");
                continue;
            }
            names.insert(name);
        }
        checked
            .revalidate()
            .context("prompt-source directory changed during discovery")?;
        Ok(names.into_iter().collect())
    }
}

pub(crate) fn select_material(
    skill: &SkillMetadata,
    reference: Option<&str>,
    project: &Path,
    user_config_root: Option<&Path>,
    exclusion: Option<&DirectoryExclusion>,
) -> Result<Vec<PromptMaterial>> {
    if let Some(embedded) = &skill.package {
        // The approved body and references belong to this launch snapshot.
        let mut selected = vec![PromptMaterial {
            kind: MaterialKind::SkillBody,
            name: skill.name.clone(),
            source: skill.source.clone(),
            content: embedded.document[skill.frontmatter.len()..].to_owned(),
        }];
        if let Some(reference) = reference {
            let path = reference_path(&skill.source.path, reference)?;
            let text = embedded
                .references
                .get(reference)
                .context("unknown package reference")?;
            selected.push(PromptMaterial {
                kind: MaterialKind::SkillReference,
                name: skill.name.clone(),
                source: PromptSource {
                    path,
                    ..skill.source.clone()
                },
                content: text.to_owned(),
            });
        }
        return Ok(selected);
    }
    let base = if skill.source.project {
        project
    } else {
        user_config_root.context("user skill root is unavailable")?
    };
    let (mut file, source) =
        open_checked(&skill.source.path, base, skill.source.project, exclusion)?;
    ensure!(
        source.directory_identity == skill.source.directory_identity
            && source.file_identity == skill.source.file_identity,
        "skill source changed after catalog capture"
    );
    let frontmatter = read_frontmatter(&mut file)?;
    ensure!(
        frontmatter == skill.frontmatter,
        "skill metadata changed after catalog capture"
    );
    let mut body = Vec::new();
    file.by_ref()
        .take((MAX_MATERIAL_FILE + 1) as u64)
        .read_to_end(&mut body)?;
    ensure!(
        body.len() <= MAX_MATERIAL_FILE,
        "skill body exceeds file limit"
    );
    verify(&skill.source.path, &file, &source, exclusion)?;
    let body = String::from_utf8(body)?;
    ensure!(!body.trim().is_empty(), "selected skill has an empty body");
    let mut selected = vec![PromptMaterial {
        kind: MaterialKind::SkillBody,
        name: skill.name.clone(),
        source,
        content: body,
    }];
    if let Some(reference) = reference {
        let path = reference_path(&skill.source.path, reference)?;
        let (mut file, source) = open_checked(&path, base, skill.source.project, exclusion)?;
        let mut bytes = Vec::new();
        file.by_ref()
            .take((MAX_MATERIAL_FILE + 1) as u64)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() <= MAX_MATERIAL_FILE,
            "skill reference exceeds file limit"
        );
        verify(&path, &file, &source, exclusion)?;
        selected.push(PromptMaterial {
            kind: MaterialKind::SkillReference,
            name: skill.name.clone(),
            source,
            content: String::from_utf8(bytes)?,
        });
    }
    Ok(selected)
}

pub(crate) fn revalidate_material(
    source: &PromptSource,
    project: &Path,
    user: Option<&Path>,
    exclusion: Option<&DirectoryExclusion>,
) -> Result<()> {
    // Packaged text is digest-checked and captured at launch. Any
    // package update replaces the entire inventory, including unrelated
    // entries. No path in that replacement supplies selected content.
    if source.container.is_some() {
        return Ok(());
    }
    let base = if source.project {
        project
    } else {
        user.context("user skill root is unavailable")?
    };
    let path = &source.path;
    let (file, current) = open_checked(path, base, source.project, exclusion)?;
    ensure!(
        current.directory_identity == source.directory_identity
            && current.file_identity == source.file_identity,
        "selected prompt source changed after capture"
    );
    verify(path, &file, &current, exclusion)?;
    Ok(())
}

fn reference_path(skill_file: &Path, reference: &str) -> Result<PathBuf> {
    let mut parts = reference.split('/');
    ensure!(
        parts.next() == Some("references"),
        "reference must be under references/"
    );
    let name = parts.next().context("reference name is missing")?;
    ensure!(
        parts.next().is_none(),
        "nested reference paths are unsupported"
    );
    ensure!(valid_reference_name(name), "invalid reference name");
    Ok(skill_file
        .parent()
        .context("skill has no directory")?
        .join(reference))
}

fn valid_reference_name(name: &str) -> bool {
    name.ends_with(".md")
        && !name.starts_with('.')
        && !name.contains(['\\', ':'])
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

pub(crate) fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--")
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn open_checked(
    path: &Path,
    base: &Path,
    project: bool,
    exclusion: Option<&DirectoryExclusion>,
) -> Result<(File, PromptSource)> {
    ensure!(
        !exclusion.is_some_and(|boundary| boundary.excludes_path(path).unwrap_or(true)),
        "prompt source is in private Kuru state"
    );
    let guard = Directory::open(base, Privacy::Inherited, NameRetention::Pinned)
        .context("prompt source root is unavailable")?;
    let parent = path.parent().context("prompt source lacks parent")?;
    let directory = Directory::open(parent, Privacy::Inherited, NameRetention::Pinned)
        .context("prompt source parent is unsafe")?;
    ensure!(
        directory.is_within(&guard)?,
        "prompt source escapes its root"
    );
    if let Some(boundary) = exclusion {
        ensure!(
            !boundary.excludes_directory(&directory)?,
            "prompt source is in private Kuru state"
        );
        directory.revalidate()?;
    }
    let name = path.file_name().context("prompt source lacks name")?;
    let file = directory
        .read(name)
        .context("prompt source is unavailable")?;
    let info = regular_file_info(&file)?;
    ensure!(info.links == 1, "linked prompt sources are unsupported");
    directory.verify(name, &file)?;
    Ok((
        file,
        PromptSource {
            path: path.to_owned(),
            binding: PromptBinding::new(&directory, info.identity),
            directory_identity: directory.identity().to_bytes(),
            file_identity: info.identity.to_bytes(),
            project,
            container: None,
        },
    ))
}

fn verify(
    path: &Path,
    file: &File,
    source: &PromptSource,
    exclusion: Option<&DirectoryExclusion>,
) -> Result<()> {
    let parent = path.parent().context("prompt source lacks parent")?;
    let directory = Directory::open(parent, Privacy::Inherited, NameRetention::Pinned)?;
    if let Some(boundary) = exclusion {
        ensure!(
            !boundary.excludes_path(path)? && !boundary.excludes_directory(&directory)?,
            "prompt source entered private Kuru state"
        );
        directory.revalidate()?;
    }
    ensure!(
        directory.identity().to_bytes() == source.directory_identity,
        "prompt source directory changed during read"
    );
    directory.verify(path.file_name().context("prompt source lacks name")?, file)?;
    ensure!(
        regular_file_info(file)?.identity.to_bytes() == source.file_identity,
        "prompt source changed during read"
    );
    Ok(())
}

fn read_document(
    base: &Path,
    path: &Path,
    name: &str,
    project: bool,
    exclusion: Option<&DirectoryExclusion>,
    remaining: usize,
    file_limit: usize,
) -> Result<PromptDocument> {
    let (mut file, source) =
        open_checked(path, base, project, exclusion).context("unavailable or unsafe source")?;
    let frontmatter = read_frontmatter(&mut file).context("invalid or oversized frontmatter")?;
    let parsed = parse_frontmatter(&frontmatter, name).context("invalid name or description")?;
    let offset = frontmatter.len();
    let mut bytes = frontmatter;
    file.by_ref()
        .take((file_limit + 1 - offset) as u64)
        .read_to_end(&mut bytes)
        .context("source read failed")?;
    ensure!(bytes.len() <= file_limit, "file exceeds {file_limit} bytes");
    ensure!(bytes.len() <= remaining, "catalog exceeds 256 KiB");
    verify(path, &file, &source, exclusion).context("source changed while reading")?;
    let content = String::from_utf8(bytes).context("body is not UTF-8")?;
    let body = content[offset..].to_owned();
    ensure!(!body.trim().is_empty(), "empty body");
    Ok(PromptDocument {
        name: parsed.name,
        description: parsed.description,
        body,
        source,
        content,
    })
}

fn read_frontmatter(file: &mut (impl Read + Seek)) -> Result<Vec<u8>> {
    file.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::new();
    let mut lines = 0usize;
    let mut line = Vec::new();
    while bytes.len() < MAX_METADATA_FILE {
        let mut one = [0u8; 1];
        ensure!(
            file.read(&mut one)? == 1,
            "missing YAML frontmatter closing fence"
        );
        bytes.push(one[0]);
        line.push(one[0]);
        if one[0] == b'\n' {
            lines += 1;
            let trimmed = line.strip_suffix(b"\n").unwrap_or(&line);
            let trimmed = trimmed.strip_suffix(b"\r").unwrap_or(trimmed);
            ensure!(
                lines != 1 || trimmed == b"---",
                "missing YAML frontmatter opening fence"
            );
            if lines > 1 && trimmed == b"---" {
                return Ok(bytes);
            }
            line.clear();
        }
    }
    bail!("skill frontmatter exceeds 8 KiB")
}

fn parse_frontmatter(bytes: &[u8], expected_name: &str) -> Result<Frontmatter> {
    let text = std::str::from_utf8(bytes)?;
    let body = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))
        .context("invalid YAML opening fence")?;
    let body = body
        .strip_suffix("---\n")
        .or_else(|| body.strip_suffix("---\r\n"))
        .context("invalid YAML closing fence")?;
    let parsed: Frontmatter = serde_yaml_ng::from_str(body).context("invalid YAML frontmatter")?;
    ensure!(
        parsed.name == expected_name && valid_name(&parsed.name),
        "invalid source name"
    );
    ensure!(
        !parsed.description.trim().is_empty()
            && parsed.description.chars().count() <= 1024
            && !parsed.description.chars().any(char::is_control),
        "invalid source description"
    );
    Ok(parsed)
}
