//! Pure projections of the installed command and framework definitions.
use std::ffi::OsStr;

use clap::builder::{PossibleValue, StringValueParser, TypedValueParser};
use kuru_core::{Framework, Mode};
use usage::{Spec, SpecChoices, SpecCommand, spec::cmd::SpecExample};

pub(super) const RUN_EXAMPLES: &str = "\
Examples
  kuru --provider demo run hello
  echo hello | kuru --provider demo run --json
  kuru run 'Count the items' --output-schema count.json";

pub(super) const GATEWAY_EXAMPLES: &str = "\
Examples
  kuru gateway run
  kuru gateway status
  kuru gateway list
  kuru gateway group enable telegram 12345 -67890
  kuru gateway pair 456e19f9-7c06-40dc-bdf1-f15eb18b79f0 --own";

pub(super) const SESSION_EXAMPLES: &str = "\
Examples
  kuru sessions
  kuru sessions export SESSION --format jsonl
  kuru sessions share SESSION --output conversation.html
  kuru sessions fork SESSION NODE --label Review";

pub(super) const TOOL_EXAMPLES: &str = "\
Examples
  kuru tools
  kuru mcp serve
  kuru tool file_list --args '{\"path\":\".\"}'";

// Offer built-ins for completion without reading any configuration.
// Name validation and selection use the same snapshot as typed overrides.
#[derive(Clone)]
pub(super) struct ProviderParser;

impl TypedValueParser for ProviderParser {
    type Value = String;

    fn parse_ref(
        &self,
        cmd: &clap::Command,
        arg: Option<&clap::Arg>,
        value: &OsStr,
    ) -> Result<String, clap::Error> {
        StringValueParser::new().parse_ref(cmd, arg, value)
    }

    fn possible_values(&self) -> Option<Box<dyn Iterator<Item = PossibleValue> + '_>> {
        Some(Box::new(
            kuru_core::Config::PROVIDERS
                .into_iter()
                .map(PossibleValue::new),
        ))
    }
}

// Keep parsing delegated to Mode, including whitespace and ASCII case.
// Clap asks for the descriptions only when it needs to list possible values.
#[derive(Clone)]
pub(super) struct ModeParser;

impl TypedValueParser for ModeParser {
    type Value = Mode;

    fn parse_ref(
        &self,
        cmd: &clap::Command,
        arg: Option<&clap::Arg>,
        value: &OsStr,
    ) -> Result<Mode, clap::Error> {
        StringValueParser::new()
            .try_map(|s| s.parse::<Mode>())
            .parse_ref(cmd, arg, value)
    }

    fn possible_values(&self) -> Option<Box<dyn Iterator<Item = PossibleValue> + '_>> {
        Some(Box::new(Mode::ALL.iter().filter_map(|mode| {
            let framework = match mode {
                Mode::Ifs => "Internal Family Systems",
                Mode::Polyvagal => "Polyvagal",
                Mode::Freudian => "Freudian",
                Mode::Jungian => "Jungian",
                Mode::Transactional => "Transactional Analysis allows one repair for a crossed question. Its",
                Mode::Dialogical => "Dialogical Self supports a new position on an explicit dream when two speakers quote the same proposal, such as “make it easy to hand off”, in public replies to different requests. Its",
                Mode::Authored(_) => return None,
            };
            let mut roles = Vec::new();
            for part in Framework::builtin(*mode).parts {
                if !roles.contains(&part.role) {
                    roles.push(part.role);
                }
            }
            let names = roles.join(", ").replace('_', " ");
            Some(
                PossibleValue::new(mode.as_str())
                    .help(format!("{framework} roles include {names}")),
            )
        })))
    }
}

// The Usage manual renderer omits choice metadata and after-help. Adapt
// only its input, leaving the shell protocol and the parser unchanged.
pub(super) fn manual_spec(mut spec: Spec) -> Spec {
    fn describe(help: &mut Option<String>, choices: Option<&SpecChoices>) {
        let Some(choices) = choices else { return };
        let text = help.get_or_insert_default();
        if !text.ends_with('.') {
            text.push('.');
        }
        text.push_str(" Choose from ");
        text.push_str(&choices.choices.join(", "));
        text.push('.');
        for choice in &choices.details {
            if let Some(detail) = &choice.help {
                text.push_str(&format!(" {} — {detail}.", choice.value));
            }
        }
    }

    fn enrich(cmd: &mut SpecCommand) {
        for arg in &mut cmd.args {
            describe(&mut arg.help, arg.choices.as_ref());
        }
        for flag in &mut cmd.flags {
            let choices = flag.arg.as_ref().and_then(|a| a.choices.as_ref());
            describe(&mut flag.help, choices);
        }
        if let Some(after) = cmd.after_help_long.as_deref().or(cmd.after_help.as_deref()) {
            cmd.examples
                .push(SpecExample::new(after.trim_start_matches("Examples\n")));
        }
        for sub in cmd.subcommands.values_mut() {
            // The root already documents global options.
            sub.flags.retain(|flag| !flag.global);
            enrich(sub);
        }
    }

    // Clap generates a second copy of the tree under `help`. Keep the
    // command itself but document each nested command only once.
    if let Some(help) = spec.cmd.subcommands.get_mut("help") {
        help.subcommands.clear();
    }
    enrich(&mut spec.cmd);
    spec
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Cli;
    use clap::{Arg, Command, CommandFactory, Parser};
    use std::collections::BTreeSet;

    fn audit(cmd: &Command) -> Result<(), String> {
        let name = cmd.get_name();
        let useful = |help: Option<&clap::builder::StyledStr>| {
            help.is_some_and(|h| h.to_string().split_whitespace().count() >= 2)
        };
        if !useful(cmd.get_about()) {
            return Err(format!("missing description for {name}"));
        }
        for arg in cmd.get_arguments().filter(|a| !a.is_hide_set()) {
            let id = arg.get_id().as_str();
            if !useful(arg.get_help()) {
                return Err(format!("missing description for {name} {id}"));
            }
            if matches!(
                id,
                "provider" | "mode" | "output_format" | "format" | "shell" | "shell_profile"
            ) {
                let values = arg.get_possible_values();
                let names: BTreeSet<_> = values.iter().map(|v| v.get_name()).collect();
                if names.is_empty() || names.len() != values.len() {
                    return Err(format!("missing or duplicate choices for {name} {id}"));
                }
            }
        }
        for sub in cmd.get_subcommands().filter(|s| !s.is_hide_set()) {
            audit(sub)?;
        }
        Ok(())
    }

    #[test]
    fn command_tree_catches_undocumented_commands_arguments_and_choices() {
        let mut cli = Cli::command();
        cli.build();
        audit(&cli).unwrap();
        let demo = Command::new("fixture").about("Check metadata");
        for mutation in [
            demo.clone().subcommand(Command::new("forgotten")),
            demo.clone().arg(Arg::new("unknown")),
            demo.clone().arg(Arg::new("input").help("input")),
            demo.arg(Arg::new("provider").help("Select an inference route")),
        ] {
            assert!(audit(&mutation).is_err());
        }
    }

    fn matches_roles(mode: Mode, label: &str) -> bool {
        let Some((_, list)) = label.split_once(" roles include ") else {
            return false;
        };
        let roles: BTreeSet<_> = Framework::builtin(mode)
            .parts
            .into_iter()
            .map(|part| part.role.replace('_', " "))
            .collect();
        list.split(", ").count() == roles.len() && list.split(", ").all(|role| roles.contains(role))
    }

    #[test]
    fn mode_choices_have_exact_roles_and_retain_original_spelling_rules() {
        let choices: Vec<_> = ModeParser.possible_values().unwrap().collect();
        assert_eq!(choices.len(), Mode::ALL.len());
        for (mode, choice) in Mode::ALL.into_iter().zip(choices) {
            assert_eq!(choice.get_name(), mode.to_string());
            let description = choice.get_help().unwrap().to_string();
            assert!(matches_roles(mode, &description));
            if mode == Mode::Dialogical {
                assert!(description.contains("two speakers quote the same proposal"));
                assert!(description.contains("“make it easy to hand off”"));
            }
            assert!(!matches_roles(mode, &format!("{description}, invented")));
            let spelling = format!(" {} ", mode.as_str().to_uppercase());
            let parsed = Cli::try_parse_from([
                "kuru",
                "--mode",
                &spelling,
                "--model",
                "provider/future",
                "--effort",
                "future",
            ])
            .unwrap();
            assert_eq!(parsed.mode, Some(mode));
            assert_eq!(parsed.model.as_deref(), Some("provider/future"));
            assert_eq!(parsed.effort.as_deref(), Some("future"));
        }
    }

    #[test]
    fn every_installed_example_parses() {
        let cmd = Cli::command();
        for name in ["run", "sessions", "memory", "tool", "gateway"] {
            let help = cmd
                .find_subcommand(name)
                .unwrap()
                .get_after_long_help()
                .unwrap()
                .to_string();
            let mut count = 0;
            for example in help.lines().filter_map(|line| {
                let (_, invocation) = line.split_once("kuru ")?;
                Some(invocation.split("  ").next().unwrap())
            }) {
                let words = shell_words::split(example)
                    .unwrap_or_else(|error| panic!("invalid example {example}: {error}"));
                let args =
                    std::iter::once("kuru").chain(words.iter().map(|arg| match arg.as_str() {
                        "SEQUENCE" => "42",
                        other => other,
                    }));
                if let Err(error) = Cli::try_parse_from(args) {
                    assert_eq!(
                        error.kind(),
                        clap::error::ErrorKind::DisplayHelp,
                        "{example}: {error}"
                    );
                }
                count += 1;
            }
            assert!(count > 0, "{name} needs an example");
        }
    }
}
