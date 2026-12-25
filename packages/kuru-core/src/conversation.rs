//! Conversation instructions are independent of peers, grants and mode policy.

pub const DEFAULT_PROFILE: &str = "default";
pub const DEFAULT_REGISTER: &str = "Complete the user's practical task.";

use std::{collections::BTreeMap, sync::Arc};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::prompt_sources::PromptDocument;

pub fn valid_name(name: &str) -> bool {
    crate::prompt_sources::valid_name(name)
}

/// A saved choice binds reviewed instructions. Text stays in the checked
/// catalog and can only become active through a named selection.
#[derive(Debug, Clone, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileChoice {
    name: String,
    digest: [u8; 32],
}

impl ProfileChoice {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            valid_name(&self.name) && self.name != DEFAULT_PROFILE,
            "invalid conversation profile name"
        );
        Ok(())
    }
}

#[derive(Clone, Default)]
pub struct Profiles(Arc<BTreeMap<String, Definition>>);

struct Definition {
    description: String,
    register: String,
    digest: [u8; 32],
}

impl Profiles {
    pub(crate) fn capture<'a>(documents: impl Iterator<Item = &'a PromptDocument>) -> Self {
        Self(Arc::new(
            documents
                .map(|document| {
                    let register = document.body.trim().to_owned();
                    let mut digest = Sha256::new();
                    digest.update(b"kuru.conversation.profile.v1\0");
                    digest.update([u8::from(document.source.project)]);
                    digest.update(register.as_bytes());
                    (
                        document.name.clone(),
                        Definition {
                            description: document.description.clone(),
                            register,
                            digest: digest.finalize().into(),
                        },
                    )
                })
                .collect(),
        ))
    }

    pub fn list(&self) -> impl Iterator<Item = (&str, &str)> {
        std::iter::once((DEFAULT_PROFILE, "Kuru's ordinary conversation")).chain(
            self.0
                .iter()
                .map(|(name, entry)| (name.as_str(), entry.description.as_str())),
        )
    }

    pub fn select(&self, name: &str) -> Result<Option<ProfileChoice>> {
        if name == DEFAULT_PROFILE {
            return Ok(None);
        }
        let entry = self
            .0
            .get(name)
            .context("unknown conversation profile, use /profile to list choices")?;
        Ok(Some(ProfileChoice {
            name: name.to_owned(),
            digest: entry.digest,
        }))
    }

    pub fn instructions(&self, choice: Option<&ProfileChoice>) -> Result<&str> {
        let Some(choice) = choice else {
            return Ok(DEFAULT_REGISTER);
        };
        self.0
            .get(choice.name())
            .filter(|entry| entry.digest == choice.digest)
            .map(|entry| entry.register.as_str())
            .context(
                "saved profile changed or is unavailable, choose /profile NAME or /profile default",
            )
    }
}

/// Session exercises require a person's opt-in. An internal shared
/// procedure can use the same cursor only with exact matter references.
/// No provider response is interpreted as a control instruction.
#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Exercise {
    pub name: String,
    pub scope: Scope,
    pub max_turns: u8,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Session,
    Shared,
}

#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub name: String,
    pub instruction: String,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub repeat: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Condition>,
}

fn one() -> u8 {
    1
}
fn is_one(value: &u8) -> bool {
    *value == 1
}

#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub after_turns: u8,
    pub otherwise: OnMiss,
}

#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum OnMiss {
    Skip {},
    Return { step: String },
}

pub const MAX_TURNS: u8 = 64;

pub(crate) fn validate_exercises(exercises: &[Exercise]) -> Result<()> {
    validate_programs(exercises, Scope::Session)
}

pub(crate) fn validate_programs(exercises: &[Exercise], scope: Scope) -> Result<()> {
    use std::collections::BTreeSet;
    ensure!(exercises.len() <= 16, "at most 16 exercises");
    let mut names = BTreeSet::new();
    let mut total = 0;
    for exercise in exercises {
        ensure!(exercise.scope == scope, "invalid program scope");
        ensure!(
            valid_name(&exercise.name) && exercise.name != "exit" && names.insert(&exercise.name),
            "expected distinct exercise names other than exit"
        );
        ensure!(
            (1..=MAX_TURNS).contains(&exercise.max_turns),
            "exercise turn limit must be 1–64"
        );
        ensure!(
            (1..=32).contains(&exercise.steps.len()),
            "exercise must have 1–32 steps"
        );
        let mut labels = BTreeSet::new();
        for (index, step) in exercise.steps.iter().enumerate() {
            ensure!(
                valid_name(&step.name) && labels.insert(&step.name),
                "expected distinct step names"
            );
            ensure!(
                (1..=MAX_TURNS).contains(&step.repeat),
                "step repeat must be 1–64"
            );
            ensure!(
                !step.instruction.trim().is_empty()
                    && step.instruction.len() <= 2048
                    && !step
                        .instruction
                        .chars()
                        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')),
                "step instruction must be printable and at most 2048 bytes"
            );
            total += step.instruction.len();
            ensure!(total <= 64 * 1024, "exercise instructions exceed 64 KiB");
            if let Some(condition) = &step.when {
                ensure!(
                    index > 0 && (1..=MAX_TURNS).contains(&condition.after_turns),
                    "the first step must be unconditional and later conditions must require 1–64 turns"
                );
                if let OnMiss::Return { step } = &condition.otherwise {
                    ensure!(
                        exercise.steps[..index]
                            .iter()
                            .any(|earlier| earlier.name == *step && earlier.when.is_none()),
                        "a return must name an earlier unconditional step"
                    );
                }
            }
        }
    }
    Ok(())
}
