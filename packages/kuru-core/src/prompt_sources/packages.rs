//! Add reviewed package documents after project and personal entries.
//! The logical paths distinguish documents inside the same private file.
use super::*;
use crate::extensions::{Manifest, Skill};
use std::{fmt, io::Cursor, sync::Arc};

impl fmt::Debug for Skill {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PackagedSkill").finish_non_exhaustive()
    }
}

fn header(name: &str, document: &str) -> Result<(Vec<u8>, Frontmatter)> {
    let bytes = read_frontmatter(&mut Cursor::new(document.as_bytes()))?;
    let parsed = parse_frontmatter(&bytes, name)?;
    ensure!(
        !document[bytes.len()..].trim().is_empty(),
        "empty package prompt"
    );
    Ok((bytes, parsed))
}

pub(crate) fn validate_package(manifest: &Manifest) -> Result<()> {
    for (name, skill) in &manifest.skills {
        header(name, &skill.document).context("invalid package skill")?;
        ensure!(
            skill.document.len() <= MAX_MATERIAL_FILE
                && skill.references.len() < MAX_MATERIAL_SOURCES,
            "package skill exceeds limits"
        );
        for (reference, body) in &skill.references {
            reference_path(Path::new("SKILL.md"), reference)?;
            ensure!(
                reference.len() <= 256
                    && !body.trim().is_empty()
                    && body.len() <= MAX_MATERIAL_FILE,
                "invalid skill reference"
            );
        }
    }
    for (name, document) in &manifest.commands {
        ensure!(
            document.len() <= MAX_COMMAND_FILE,
            "package command exceeds 64 KiB"
        );
        header(name, document).context("invalid package command")?;
    }
    Ok(())
}

impl PromptCatalog {
    pub(crate) fn add_package(
        &mut self,
        manifest: Manifest,
        inventory: &PromptSource,
        built_ins: &[&str],
    ) {
        let source = |relative: String| PromptSource {
            path: inventory.path.join(&manifest.name).join(relative),
            container: Some(inventory.path.clone()),
            ..inventory.clone()
        };
        let mut metadata: usize = self
            .skills
            .values()
            .map(|entry| entry.frontmatter.len())
            .sum();
        for (name, skill) in manifest.skills {
            if self.skills.contains_key(&name) {
                continue;
            }
            let Ok((frontmatter, parsed)) = header(&name, &skill.document) else {
                continue;
            };
            if self.skills.len() >= MAX_SKILLS || metadata + frontmatter.len() > MAX_METADATA_TOTAL
            {
                self.notice("A package skill exceeded the effective catalog limits");
                continue;
            }
            metadata += frontmatter.len();
            self.skills.insert(
                name.clone(),
                SkillMetadata {
                    source: source(format!("skills/{name}/SKILL.md")),
                    name,
                    description: parsed.description,
                    frontmatter,
                    package: Some(Arc::new(skill)),
                },
            );
        }

        let mut bytes: usize = self
            .commands
            .values()
            .map(|entry| entry.content.len())
            .sum();
        for (name, content) in manifest.commands {
            if built_ins
                .iter()
                .any(|cmd| cmd.strip_prefix('/') == Some(name.as_str()))
            {
                self.notice("a package command was shadowed by a built-in");
                continue;
            }
            if self.commands.contains_key(&name) {
                continue;
            }
            if self.commands.len() >= MAX_COMMANDS || bytes + content.len() > MAX_DOCUMENT_TOTAL {
                self.notice("A package command exceeded the effective catalog limits");
                continue;
            }
            let Ok((frontmatter, parsed)) = header(&name, &content) else {
                continue;
            };
            bytes += content.len();
            self.commands.insert(
                name.clone(),
                PromptDocument {
                    source: source(format!("commands/{name}.md")),
                    name,
                    description: parsed.description,
                    body: content[frontmatter.len()..].to_owned(),
                    content,
                },
            );
        }

        let mut personal = self.modes.iter().filter(|m| !m.source.project).count();
        let mut bytes: usize = self
            .modes
            .iter()
            .filter(|m| !m.source.project)
            .map(|m| m.bytes.len())
            .sum();
        for (name, text) in manifest.modes {
            if personal >= 32 || bytes + text.len() > 1024 * 1024 {
                self.notice("A package mode exceeded the effective catalog limits");
                continue;
            }
            bytes += text.len();
            personal += 1;
            self.modes.push(crate::authored::Captured {
                source: source(format!("modes/{name}.toml")),
                bytes: text.into_bytes().into(),
            });
        }
    }
}
