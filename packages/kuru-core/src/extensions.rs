//! A package is an immutable reviewed document. Only an explicit install
//! command reads its source. Normal configuration uses the private copy.
mod programs;
use programs::Programs;
pub(crate) use programs::validate_expectations;

use crate::{
    ThemeCatalog, authored,
    prompt_sources::{self, PromptCatalog, PromptSource},
};
use anyhow::{Context, Result, ensure};
use kuru_platform::fs::{Directory, NameRetention, Privacy, regular_file_info};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
};

pub const FILENAME: &str = "kuru-package.toml";
pub const DIRECTORY: &str = "extensions";
pub const INVENTORY: &str = "installed.json";
pub const MAX_BYTES: usize = 256 * 1024;
const MAX_INSTALLED: usize = 32;
const MAX_CONTRIBUTIONS: usize = 64;
const STORE_LIMIT: usize = 2 * 1024 * 1024;

pub const COLLECTION: &str = "kuru-collection.toml";
pub const INDEX_LIMIT: usize = 16 * 1024;

/// A collection selects one immediate child by a validated package name.
/// The index supplies neither filesystem paths nor alternate addresses.
pub fn select_member(bytes: &[u8], requested: Option<&str>) -> Result<String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Collection {
        format: String,
        packages: Vec<String>,
    }
    ensure!(
        bytes.len() <= INDEX_LIMIT,
        "package collection exceeds 16 KiB"
    );
    let index: Collection = toml::from_str(std::str::from_utf8(bytes)?)
        .map_err(|_| anyhow::anyhow!("invalid package collection"))?;
    let mut seen = BTreeSet::new();
    ensure!(
        index.format == "1.0.0"
            && (1..=MAX_INSTALLED).contains(&index.packages.len())
            && index
                .packages
                .iter()
                .all(|name| prompt_sources::valid_name(name) && seen.insert(name)),
        "expected a format 1.0.0 collection of 1 to 32 unique package names"
    );
    if let Some(name) = requested {
        ensure!(
            index.packages.iter().any(|entry| entry == name),
            "package is absent from the collection"
        );
        return Ok(name.into());
    }
    ensure!(
        index.packages.len() == 1,
        "choose one package with --select NAME from {}",
        index.packages.join(", ")
    );
    Ok(index.packages[0].clone())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Skill {
    pub document: String,
    #[serde(default)]
    pub references: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Manifest {
    format: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub skills: BTreeMap<String, Skill>,
    #[serde(default)]
    pub commands: BTreeMap<String, String>,
    #[serde(default)]
    pub themes: BTreeMap<String, String>,
    #[serde(default)]
    pub modes: BTreeMap<String, String>,
    #[serde(default)]
    hooks: BTreeMap<String, Vec<crate::HookCommand>>,
    #[serde(default)]
    mcp: BTreeMap<String, crate::McpConfig>,
}

fn version(value: &str) -> bool {
    let mut parts = value.split('.');
    (0..3).all(|_| {
        parts
            .next()
            .is_some_and(|part| part.parse::<u32>().is_ok_and(|n| n.to_string() == part))
    }) && parts.next().is_none()
}

impl Manifest {
    fn parse(text: &str) -> Result<Self> {
        ensure!(text.len() <= MAX_BYTES, "package exceeds 256 KiB");
        let value: Self = toml::from_str(text).map_err(|error| {
            let offset = error.span().map_or(0, |span| span.start);
            anyhow::anyhow!("invalid package declaration at byte {offset}")
        })?;
        ensure!(value.format == "1.0.0", "unsupported package format");
        ensure!(
            prompt_sources::valid_name(&value.name) && version(&value.version),
            "invalid package name or version"
        );
        let count = value.names().count();
        ensure!(
            (1..=MAX_CONTRIBUTIONS).contains(&count),
            "expected 1 to 64 contributions per package"
        );
        value.validate_programs()?;
        prompt_sources::validate_package(&value)?;
        for (name, text) in &value.themes {
            ThemeCatalog::validate_package(name, text)?;
        }
        for (name, text) in &value.modes {
            authored::validate_package(name, text)?;
        }
        Ok(value)
    }

    fn names(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.documents()
            .chain(
                self.hooks
                    .iter()
                    .flat_map(|(n, hooks)| hooks.iter().map(move |_| ("hook", n.as_str()))),
            )
            .chain(self.mcp.keys().map(|n| ("mcp", n.as_str())))
    }

    fn documents(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.skills
            .keys()
            .map(|n| ("skill", n.as_str()))
            .chain(self.commands.keys().map(|n| ("command", n.as_str())))
            .chain(self.themes.keys().map(|n| ("theme", n.as_str())))
            .chain(self.modes.keys().map(|n| ("mode", n.as_str())))
    }
}

/// Nothing from the manifest has authority until the user approves the
/// digest and the entire inventory is published under its native lock.
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Package {
    name: String,
    version: String,
    source: String,
    digest: String,
    enabled: bool,
    document: String,
}

fn digest(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

impl Package {
    pub fn prepare(source: String, document: String, built_ins: &[&str]) -> Result<Self> {
        ensure!(
            !source.is_empty() && source.len() <= 4096 && !source.chars().any(char::is_control),
            "invalid package source"
        );
        let manifest = Manifest::parse(&document)?;
        for name in manifest.commands.keys() {
            ensure!(
                !built_ins
                    .iter()
                    .any(|item| item.strip_prefix('/') == Some(name.as_str())),
                "package command conflicts with a built-in"
            );
        }
        Ok(Self {
            name: manifest.name,
            version: manifest.version,
            source,
            digest: digest(&document),
            enabled: true,
            document,
        })
    }

    fn checked(&self) -> Result<Manifest> {
        ensure!(
            digest(&self.document) == self.digest,
            "installed package changed. Review an update before using it"
        );
        let manifest = Manifest::parse(&self.document)?;
        ensure!(
            manifest.name == self.name && manifest.version == self.version,
            "installed package identity changed"
        );
        Ok(manifest)
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn version(&self) -> &str {
        &self.version
    }
    pub fn source(&self) -> &str {
        &self.source
    }
    pub fn digest(&self) -> &str {
        &self.digest
    }
    pub fn status(&self) -> &'static str {
        if self.checked().is_err() {
            "changed"
        } else if self.enabled {
            "enabled"
        } else {
            "disabled"
        }
    }

    pub fn contributions(&self) -> Result<Vec<String>> {
        let contents = self.checked()?;
        let mut items = contents
            .documents()
            .map(|(kind, name)| format!("{kind} {name}"))
            .collect();
        contents.describe_programs(&mut items);
        Ok(items)
    }
}

/// An inventory is replaced as one record. Reader identity is captured
/// from the opened file and never comes from serialized content.
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inventory {
    packages: Vec<Package>,
    #[serde(skip)]
    source: Option<PromptSource>,
}

impl Inventory {
    pub fn read(root: &Path) -> Result<Self> {
        let directory = root.join(DIRECTORY);
        if std::fs::symlink_metadata(&directory).is_err_and(|e| e.kind() == ErrorKind::NotFound) {
            return Ok(Self::default());
        }
        Self::read_from(&Directory::open(
            &directory,
            Privacy::OwnerOnly,
            NameRetention::Pinned,
        )?)
    }

    pub fn read_from(directory: &Directory) -> Result<Self> {
        let file = match directory.read(INVENTORY.as_ref()) {
            Ok(file) => file,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(err) => return Err(err.into()),
        };
        let info = regular_file_info(&file)?;
        ensure!(info.links == 1, "linked package inventory");
        let mut bytes = Vec::new();
        (&file)
            .take((STORE_LIMIT + 1) as u64)
            .read_to_end(&mut bytes)?;
        directory.verify(INVENTORY.as_ref(), &file)?;
        ensure!(bytes.len() <= STORE_LIMIT, "package store exceeds 2 MiB");
        let mut inventory: Self =
            serde_json::from_slice(&bytes).context("cannot read the package inventory")?;
        ensure!(
            inventory.packages.len() <= MAX_INSTALLED,
            "too many installed packages"
        );
        let mut seen = BTreeSet::new();
        for p in &inventory.packages {
            ensure!(
                prompt_sources::valid_name(&p.name)
                    && seen.insert(&p.name)
                    && version(&p.version)
                    && p.digest.len() == 64
                    && p.digest.bytes().all(|b| b.is_ascii_hexdigit())
                    && p.source.len() <= 4096
                    && !p.source.chars().any(char::is_control),
                "invalid package record"
            );
        }
        inventory.source = Some(PromptSource {
            path: directory.path().join(INVENTORY),
            binding: prompt_sources::PromptBinding::new(directory, info.identity),
            directory_identity: directory.identity().to_bytes(),
            file_identity: info.identity.to_bytes(),
            project: false,
            container: None,
        });
        Ok(inventory)
    }

    pub fn packages(&self) -> impl Iterator<Item = &Package> {
        self.packages.iter()
    }
    pub fn get(&self, name: &str) -> Result<&Package> {
        self.packages()
            .find(|p| p.name == name)
            .context("package is not installed")
    }

    pub fn install(
        &mut self,
        candidate: Package,
        approval: &str,
        previous: Option<&Package>,
    ) -> Result<()> {
        ensure!(
            candidate.digest == approval,
            "package does not match the approved SHA-256"
        );
        let incoming = candidate.checked()?;
        let current = self.packages.iter().position(|p| p.name == candidate.name);
        ensure!(
            current.map(|i| &self.packages[i]) == previous,
            "installed package changed or already exists. Check the current entry first"
        );
        let names = incoming.names().collect::<BTreeSet<_>>();
        let mut servers = incoming.mcp.len();
        for other in &self.packages {
            if other.name != candidate.name
                && other.enabled
                && let Ok(manifest) = other.checked()
            {
                servers += manifest.mcp.len();
                ensure!(
                    servers <= crate::config::MAX_MCP_SERVERS,
                    "enabled packages exceed the limit of 64 MCP servers"
                );
                ensure!(
                    !manifest.names().any(|name| names.contains(&name)),
                    "contribution overlaps installed package {}",
                    other.name
                );
            }
        }
        if let Some(index) = current {
            self.packages[index] = candidate;
        } else {
            ensure!(
                self.packages.len() < MAX_INSTALLED,
                "at most 32 packages can be installed"
            );
            self.packages.push(candidate);
            self.packages.sort_by(|a, b| a.name.cmp(&b.name));
        }
        Ok(())
    }

    pub fn disable(&mut self, name: &str) -> Result<()> {
        self.packages
            .iter_mut()
            .find(|p| p.name == name)
            .context("package is not installed")?
            .enabled = false;
        Ok(())
    }

    pub fn remove(&mut self, name: &str) -> Result<()> {
        self.get(name)?;
        self.packages.retain(|p| p.name != name);
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>> {
        let data = serde_json::to_vec(self)?;
        ensure!(data.len() <= STORE_LIMIT, "package store exceeds 2 MiB");
        Ok(data)
    }

    pub(crate) fn activate(
        self,
        prompts: &mut PromptCatalog,
        themes: &mut ThemeCatalog,
        built_ins: &[&str],
        inactive_servers: &mut BTreeSet<String>,
    ) -> Option<(PathBuf, Programs)> {
        let source = self.source?;
        let mut programs = Programs::default();
        for package in self.packages {
            match package.checked() {
                Ok(manifest) if !package.enabled => {
                    inactive_servers.extend(manifest.mcp.into_keys());
                }
                Err(_) if !package.enabled => {}
                Ok(mut manifest) => {
                    prompts.packages.insert(package.name, package.digest);
                    programs.hooks.append(&mut manifest.hooks);
                    programs.mcp.append(&mut manifest.mcp);
                    if !themes.add_package(&manifest.themes) {
                        prompts.notice("A package theme exceeded the effective catalog limits");
                    }
                    prompts.add_package(manifest, &source, built_ins);
                }
                Err(_) => prompts.notice(&format!(
                    "Package {} changed or is invalid and was left inactive. Review an update.",
                    package.name
                )),
            }
        }
        (!programs.hooks.is_empty() || !programs.mcp.is_empty()).then_some((source.path, programs))
    }
}
