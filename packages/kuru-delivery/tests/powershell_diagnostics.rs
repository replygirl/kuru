#![cfg(test)]
#![cfg(feature = "tooling")]

#[path = "support/launch_budget.rs"]
mod launch_budget;
#[path = "support/powershell_diagnostic.rs"]
mod powershell_diagnostic;
#[path = "support/stock_powershell.rs"]
mod stock_powershell;

#[test]
fn actual_wrapped_native_acl_error_is_decoded_without_progress_or_warning_text() {
    let output = br#"#< CLIXML
<Objs Version="1.1.0.1" xmlns="http://schemas.microsoft.com/powershell/2004/04">
<Obj S="progress"><S>Preparing modules for first use.</S></Obj>
<S S="warning">unrelated warning</S>
<S S="Error">install.ps1 : Exception calling &quot;.ctor&quot;: &quot;private _x000D__x000A_</S>
<S S="Error">ACL grants another principal access&quot;_x000D__x000A_</S>
</Objs>"#;
    assert_eq!(
        powershell_diagnostic::message(output),
        "install.ps1 : Exception calling \".ctor\": \"private ACL grants another principal access\""
    );
}

#[test]
fn error_decoding_is_single_pass_and_retains_plain_or_malformed_diagnostics() {
    assert_eq!(
        powershell_diagnostic::message(
            b"#< CLIXML\n<Objs><S S=\"Error\">_x005F_x0041_ _xD83D__xDE80_ &amp;</S></Objs>"
        ),
        "_x0041_ \u{1f680} &"
    );
    for plain in [
        "Error: private ACL grants\r\n another principal access",
        "<S S=\"Error\">literal XML _x000A_</S>",
        "#< CLIXML\nmalformed diagnostic",
    ] {
        assert_eq!(
            powershell_diagnostic::message(plain.as_bytes()),
            plain.split_whitespace().collect::<Vec<_>>().join(" ")
        );
    }
}

#[test]
fn valid_envelopes_without_errors_cannot_satisfy_a_rejection_message() {
    for envelope in [
        "#< CLIXML\n<Objs><S S=\"warning\">private ACL grants another principal access</S></Objs>",
        "#< CLIXML\n<Objs><Obj S=\"progress\"><S>private ACL grants another principal access</S></Obj></Objs>",
        "#< CLIXML\n<Objs><S S=\"Error\"></S></Objs>",
    ] {
        assert_eq!(powershell_diagnostic::message(envelope.as_bytes()), "");
    }
}

/// Standard aliases shipped by `Microsoft.PowerShell.Utility` and
/// `Microsoft.PowerShell.Management` (PowerShell's documented default alias
/// list for those two modules). Each resolves through module auto-discovery
/// exactly like its full cmdlet name, so a bare alias reached before the
/// matching `Import-Module` would stall a cold profile the same way a
/// capitalized `Verb-Noun` cmdlet would. Matched case-insensitively.
const MODULE_ALIASES: &[&str] = &[
    // Microsoft.PowerShell.Utility
    "echo", "write", "select", "sort", "where", "group", "measure", "compare", "diff", "iex", "fl",
    "ft", "fw", "fc", "oh", "gm", "gu", "gv", "sv", "nv", "rv", "clv",
    // Microsoft.PowerShell.Management
    "gc", "cat", "type", "gci", "ls", "dir", "gp", "sp", "gps", "ps", "kill", "rm", "del", "erase",
    "rd", "ri", "rmdir", "cp", "copy", "cpi", "mv", "move", "mi", "ni", "pwd", "cd", "chdir", "sl",
    "gl", "clc", "cli", "clp", "gcb", "scb", "cvpa", "gdr", "ndr", "rdr", "gtz", "stz",
];

/// Blanks comment prose and quoted string literals, so English words like
/// `module auto-discovery` or a literal ZIP filename like `shell-support`
/// cannot themselves look like a command now that matching is
/// case-insensitive: only real code positions remain. A double-quoted
/// `$(...)` subexpression is kept as code, since PowerShell actually
/// evaluates it. Preserves length, so earlier byte offsets stay valid.
fn mask_non_code(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut masked = String::with_capacity(source.len());
    let mut quote: Option<char> = None;
    let mut expr_depth: u32 = 0;
    let mut in_comment = false;
    let mut index = 0;
    while index < chars.len() {
        let character = chars[index];
        if in_comment {
            if character == '\n' {
                in_comment = false;
                masked.push(character);
            } else {
                masked.push(' ');
            }
            index += 1;
            continue;
        }
        if let Some(q) = quote {
            if q == '"' && expr_depth == 0 && character == '$' && chars.get(index + 1) == Some(&'(')
            {
                masked.push_str("$(");
                expr_depth = 1;
                index += 2;
                continue;
            }
            if expr_depth > 0 {
                match character {
                    '(' => expr_depth += 1,
                    ')' => expr_depth -= 1,
                    _ => {}
                }
                masked.push(character);
                index += 1;
                continue;
            }
            if character == q {
                quote = None;
                masked.push(character);
            } else if character == '\n' {
                masked.push(character);
            } else {
                masked.push(' ');
            }
            index += 1;
            continue;
        }
        if character == '\'' || character == '"' {
            quote = Some(character);
            masked.push(character);
            index += 1;
            continue;
        }
        if character == '#' {
            in_comment = true;
            masked.push(' ');
            index += 1;
            continue;
        }
        masked.push(character);
        index += 1;
    }
    masked
}

/// Offsets and lowercased names of discovered command tokens in PowerShell
/// source: `Verb-Noun` cmdlets in any letter case, plus standard
/// Utility/Management module aliases. Excludes variable references (`$name`)
/// and property/method access (`.name`), which share the same word shape but
/// never trigger auto-discovery.
fn command_tokens(source: &str) -> Vec<(usize, String)> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut start = None;
    for (index, character) in source.char_indices().chain([(source.len(), ' ')]) {
        // `_` joins identifier segments (e.g. `$env:KURU_INSTALL_DIR`) into one
        // token so a `SHOUT_CASE` piece can't coincidentally read as a bare
        // alias like `dir`.
        if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
            start.get_or_insert(index);
            continue;
        }
        let Some(begin) = start.take() else { continue };
        let word = &source[begin..index];
        // `$name` (variable), `.name` (property/method) and `[name]` (type
        // literal, e.g. `-as [type]`) share this word shape but are never
        // reached through command auto-discovery.
        if matches!(
            begin.checked_sub(1).map(|i| bytes[i] as char),
            Some('$') | Some('.') | Some('[')
        ) {
            continue;
        }
        let lower = word.to_ascii_lowercase();
        let is_verb_noun = word.split_once('-').is_some_and(|(verb, noun)| {
            [verb, noun]
                .iter()
                .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphabetic()))
        });
        if is_verb_noun || MODULE_ALIASES.contains(&lower.as_str()) {
            tokens.push((begin, lower));
        }
    }
    tokens
}

/// Requires both exact PSHOME Management/Utility imports in `script` and that
/// every command outside `Microsoft.PowerShell.Core` and the script's own
/// functions is in `imported` and occurs after those imports.
fn assert_pshome_imports_precede_discovered_commands(label: &str, script: &str, imported: &[&str]) {
    let imports_end = ["Management", "Utility"]
        .map(|module| {
            let import = format!(
                "$null = Microsoft.PowerShell.Core\\Import-Module -Name ([IO.Path]::Combine($PSHOME, 'Modules\\Microsoft.PowerShell.{module}\\Microsoft.PowerShell.{module}.psd1')) -Verbose:$false -ErrorAction Stop\n"
            );
            let offset = script
                .find(&import)
                .unwrap_or_else(|| panic!("{label} must import exact PSHOME {module}"));
            offset + import.len()
        })
        .into_iter()
        .max()
        .unwrap();

    let functions: Vec<String> = script
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("function "))
        .filter_map(|rest| rest.split(|c: char| c == '(' || c.is_whitespace()).next())
        .map(str::to_ascii_lowercase)
        .collect();
    // Loaded with the engine; never reached through module auto-discovery.
    let core = ["import-module", "set-strictmode"];
    let mut discovered = 0;
    for (offset, command) in command_tokens(&mask_non_code(script)) {
        if functions.iter().any(|f| f == &command) || core.contains(&command.as_str()) {
            continue;
        }
        assert!(
            imported.contains(&command.as_str()),
            "{label} uses {command}; import its exact stock PSHOME module before first use"
        );
        assert!(
            offset >= imports_end,
            "{label} reaches {command} before its exact PSHOME module imports"
        );
        discovered += 1;
    }
    assert!(
        discovered > 0,
        "{label} command inventory found no stock commands"
    );
}

#[test]
fn stock_installer_imports_pshome_modules_before_any_discovered_command() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("support/install.ps1"),
    )
    .unwrap();
    // The native bridge's C# here-string is not PowerShell command text. Drop
    // the whole `\n'@\n` closer too: left in place, its bare `'` would read
    // as an unterminated quote to the string-literal scan below and desync
    // quote tracking for the rest of the script.
    let bridge = source.find("Add-Type -TypeDefinition @'\n").unwrap() + "Add-Type".len();
    let bridge_end = bridge + source[bridge..].find("\n'@\n").unwrap() + "\n'@\n".len();
    let script = format!("{}{}", &source[..bridge], &source[bridge_end..]);
    assert_pshome_imports_precede_discovered_commands(
        "install.ps1",
        &script,
        &[
            "join-path",
            "add-type",
            "convertfrom-json",
            "convertto-json",
            "write-output",
            "write-verbose",
            "write-warning",
        ],
    );
}

#[test]
fn source_entrypoint_imports_pshome_modules_before_any_discovered_command() {
    // The checkout entrypoint runs in the caller's session; a bare first
    // stock cmdlet would enter module auto-discovery on a cold profile.
    let script = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/install.ps1"),
    )
    .unwrap();
    assert_pshome_imports_precede_discovered_commands(
        "scripts/install.ps1",
        &script,
        &["split-path", "join-path"],
    );
}

#[test]
fn test_shell_prelude_matches_the_installer_imports_and_precedes_any_discovered_command() {
    // Test-authored stock shells share the installers' exact imports, so a
    // drift in either is caught here on every host, not only on Windows.
    let prelude = stock_powershell::MODULE_PRELUDE;
    let lines: Vec<&str> = prelude.split_inclusive('\n').collect();
    assert_eq!(lines.len(), 2, "{prelude}");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for script in ["support/install.ps1", "../../scripts/install.ps1"] {
        let source = std::fs::read_to_string(root.join(script)).unwrap();
        for line in &lines {
            assert!(
                source.contains(&format!("\n{line}")),
                "{script} no longer performs the test prelude's import {line:?}"
            );
        }
    }
    let script = stock_powershell::with_module_prelude(
        "Write-Output (Microsoft.PowerShell.Utility\\Get-Date | ConvertTo-Json)\n",
    );
    assert!(script.starts_with(prelude));
    assert_pshome_imports_precede_discovered_commands(
        "test prelude",
        &script,
        &["write-output", "get-date", "convertto-json"],
    );
}

#[test]
#[should_panic(expected = "reaches write-output before its exact PSHOME module imports")]
fn discovered_command_ahead_of_the_test_shell_prelude_is_rejected() {
    let script = format!("Write-Output 'early'\n{}", stock_powershell::MODULE_PRELUDE);
    assert_pshome_imports_precede_discovered_commands("misordered", &script, &["write-output"]);
}

/// One package coverage task's manifest table.
fn coverage_task(name: &str) -> toml::Value {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest: toml::Value =
        toml::from_str(&std::fs::read_to_string(root.join("mise.toml")).unwrap()).unwrap();
    let task = manifest["tasks"][name].clone();
    assert!(
        task.get("run_windows").is_none(),
        "{name} must run the same orchestrator on every OS"
    );
    assert_eq!(
        task["dir"].as_str(),
        Some("{{config_root}}/../.."),
        "{name}"
    );
    task
}

/// The exact `run` string of one package coverage task.
fn coverage_task_run(name: &str) -> String {
    coverage_task(name)["run"].as_str().unwrap().to_owned()
}

/// The orchestrator tasks and the subcommand each runs.
const ORCHESTRATOR_TASKS: [(&str, &str); 3] = [
    ("coverage:shard", "shard"),
    ("test:partition", "shard --uninstrumented"),
    ("coverage:merge", "merge"),
];

#[test]
fn coverage_tasks_run_the_rust_orchestrator_without_shell_metacharacters() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for (task, command) in ORCHESTRATOR_TASKS {
        let run = coverage_task_run(task);
        assert_eq!(
            run,
            format!(
                "cargo run -p kuru-delivery --features tooling --locked --bin kuru-delivery -- coverage {command}"
            )
        );
        // The same inline command runs under sh and Windows cmd.exe unchanged.
        assert!(
            !run.chars()
                .any(|character| "&|<>^%\"'`$();\\!*?[]{}~#\n".contains(character)),
            "{task} run string has shell metacharacters: {run}"
        );
    }
    let bundle = [
        toml::Value::from("//packages/kuru-connectors:setup:test-server"),
        toml::Value::from("//packages/kuru-connectors:speech:prepare"),
        toml::Value::from("//packages/kuru-memory:bundle:prepare"),
        toml::Value::from("//packages/kuru-memory:bundle:test-fixtures"),
    ];
    // Instrumented partitions use their own instrumented supervisor.
    let shard = coverage_task("coverage:shard");
    assert_eq!(
        shard["env"]["KURU_TEST_SUPERVISOR_PREPARED"].as_bool(),
        Some(false),
        "coverage:shard must use the instrumented supervisor"
    );
    assert_eq!(shard["depends"].as_array().unwrap(), &bundle);
    assert_eq!(
        shard["tools"]["aqua:taiki-e/cargo-llvm-cov"].as_str(),
        Some("0.9.1")
    );
    // Uninstrumented partitions use the prepared snapshot, as kuru-memory:test.
    let partition = coverage_task("test:partition");
    assert_eq!(
        partition["env"]["KURU_TEST_SUPERVISOR_PREPARED"].as_str(),
        Some("1")
    );
    assert_eq!(partition["env"]["RUST_TEST_THREADS"].as_str(), Some("2"));
    assert_eq!(partition["depends"].as_array().unwrap(), &bundle);
    assert!(
        partition["tools"]
            .get("aqua:taiki-e/cargo-llvm-cov")
            .is_none()
    );
    // The merge reads uploaded evidence only: no bundle, tool or supervisor.
    let merge = coverage_task("coverage:merge");
    for key in ["depends", "tools", "env"] {
        assert!(merge.get(key).is_none(), "coverage:merge declares {key}");
    }
    assert!(
        !root.join("support/windows-coverage.ps1").exists(),
        "the PowerShell shard runner is retired"
    );
    let manifest = std::fs::read_to_string(root.join("mise.toml")).unwrap();
    assert!(!manifest.contains("coverage:windows:"), "{manifest}");
    assert!(!manifest.contains("coverage:collect"), "{manifest}");
    assert!(manifest.contains("[tasks.\"coverage:workspace\"]"));
}

/// Every launch bound in the delivery fixtures takes its recorded derivation
/// (`support/launch_budget.rs`) instead of a flat literal.
///
/// The wrapper waits in this file take the time left before the coverage
/// job's inner test deadline: their mise, `cmd.exe` and PowerShell 7 startup
/// has no product or vendor budget, and that deadline is the one the coverage
/// orchestrator enforces on this process. The siblings name their own
/// sources, the previous updater's handoff series matches the updater's wait
/// sites, and every workflow job limit still places that deadline through
/// `coverage::shard_deadline`.
#[test]
fn launch_bounds_take_their_recorded_derivations() {
    let package = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let compact = |text: &str| -> String { text.split_whitespace().collect() };
    // Split so this test's own needles are not counted as call sites.
    let call = ["bounded_", "output("].concat();
    let budgeted = format!("{call}&mutchild,{},", "launch_budget::until_job_deadline()");
    let scanner = format!("command::{call}&mutcommand,bound,64*1024)");
    let orchestrator = ["orchestrator_", "without_inputs(task,"].concat();
    let source = compact(include_str!("powershell_diagnostics.rs"));
    assert_eq!(
        source.matches(&call).count(),
        2,
        "the wrapper waits changed; give each new one its derivation"
    );
    assert_eq!(
        source.matches(&budgeted).count(),
        2,
        "a wrapper wait no longer waits until the job deadline"
    );
    assert_eq!(
        source.matches(&orchestrator).count(),
        2,
        "the orchestrator launch callers changed"
    );

    let include = "#[path=\"support/launch_budget.rs\"]modlaunch_budget;";
    for (file, derivations) in [
        (
            "tests/bootstrap_windows.rs",
            &[
                (include, 1),
                ("output(command,launch_budget::until_job_deadline())", 1),
                (
                    "tokio::time::timeout(launch_budget::until_job_deadline(),",
                    1,
                ),
            ][..],
        ),
        (
            "tests/support/previous_updater.rs",
            &[(
                "pubconstDEADLINE:Duration=super::launch_budget::update_handoff();",
                1,
            )][..],
        ),
        // The remaining delivery fixture launches: each waits for its event
        // until the job deadline, or the update handoff, and its former flat
        // literal (or finite keep-alive) is gone.
        (
            "tests/bootstrap_install.rs",
            &[
                (include, 1),
                ("launch_budget::until_job_deadline()", 6),
                ("Duration::from_secs(30)", 0),
                ("/bin/sleep60", 0),
            ][..],
        ),
        (
            "tests/advisory.rs",
            &[
                (include, 1),
                ("launch_budget::until_job_deadline()", 8),
                ("launch_budget::CHILD_START_ALLOWANCE", 2),
                ("Duration::from_secs(30)", 0),
                ("Duration::from_millis(250)", 0),
                ("Duration::from_secs(60)", 0),
            ][..],
        ),
        (
            "tests/support/fixture_git.rs",
            &[
                (
                    "pubfnbound()->Duration{super::launch_budget::until_job_deadline()}",
                    1,
                ),
                ("from_secs(10)", 0),
            ][..],
        ),
        (
            "tests/fixtures/delivery.rs",
            &[
                (
                    "#[path=\"../support/launch_budget.rs\"]modlaunch_budget;",
                    1,
                ),
                ("hold_until_released()?;", 4),
                (
                    "letbound=launch_budget::checked_job_deadline().map_err(io::Error::other)?;",
                    1,
                ),
                (scanner.as_str(), 1),
                ("from_secs(60)", 0),
            ][..],
        ),
        (
            "src/lib.rs",
            &[(
                "externcrateselfaskuru_delivery;#[cfg(all(test,feature=\"tooling\"))]#[path=\"../tests/support/launch_budget.rs\"]modlaunch_budget;",
                1,
            )][..],
        ),
        (
            "tests/bundle_prepare.rs",
            &[
                (include, 1),
                (
                    "kuru_delivery::command::output(command,launch_budget::until_job_deadline())",
                    1,
                ),
                ("from_secs(15)", 0),
            ][..],
        ),
        (
            "tests/release_notes.rs",
            &[
                (include, 1),
                (
                    "fntest_timeout()->Duration{launch_budget::until_job_deadline()}",
                    1,
                ),
                // One shared Communiqué fixture and two release CLI launches.
                ("tokio::time::timeout(", 3),
                ("tokio::time::timeout(test_timeout(),", 3),
                ("from_secs(30)", 0),
            ][..],
        ),
        ("tests/release_workflow.rs", &[(include, 1)][..]),
        (
            "tests/support/repository_environment.rs",
            &[
                (
                    "tokio::time::timeout(super::launch_budget::until_job_deadline(),command.output())",
                    1,
                ),
                ("from_secs(60)", 0),
            ][..],
        ),
        (
            "tests/windows_update.rs",
            &[
                (include, 1),
                ("constTIMEOUT:Duration=launch_budget::update_handoff();", 1),
                ("from_secs(30)", 0),
            ][..],
        ),
        (
            "tests/previous_release_update.rs",
            &[
                (include, 1),
                (
                    "command::output(&mutgenerator,previous_updater::DEADLINE)",
                    1,
                ),
            ][..],
        ),
        (
            "tests/support/mise_acceptance.rs",
            &[
                ("#[path=\"launch_budget.rs\"]modlaunch_budget;", 1),
                (
                    "launch_budget::mise_stalled_request()+kuru_memory::test_support::fixture_deadline(1,0)",
                    1,
                ),
            ][..],
        ),
    ] {
        let text = compact(&std::fs::read_to_string(package.join(file)).unwrap());
        for (derivation, count) in derivations {
            assert_eq!(
                text.matches(derivation).count(),
                *count,
                "{file} no longer takes its bound from {derivation}"
            );
        }
    }

    // Every use of the handoff budgets in the updater is either a wait in the
    // parent's handoff series or one of the uses named here, each present
    // exactly once, so a new wait, or a series that omits one, fails.
    let channel = std::fs::read_to_string(package.join("src/update_channel.rs")).unwrap();
    let production = channel.split_once("#[cfg(test)]").unwrap().0;
    let updater = compact(&format!(
        "{}\n{production}",
        std::fs::read_to_string(package.join("src/update.rs")).unwrap()
    ));
    let other_uses = [
        "usecrate::update_budget::STARTUP;",
        "usecrate::update_budget::{CLEANUP,PUBLICATION,STARTUP};",
        // The helper's own frame receive, connect, acknowledged close and
        // wait for the parent's exit.
        "tokio::time::timeout(STARTUP,async{letfirst",
        "pipe::connect(&start.pipe.context(\"missinghelperchannel\")?,STARTUP)",
        "pipe.close(STARTUP).await.context(\"closeacknowledgedupdatechannel\")",
        "wait_process_handle(&parent_handle,CLEANUP)",
        // The native diagnostic fixture's helper exit.
        "letexit=child.wait(STARTUP+CLEANUP).await;",
    ];
    let sites: Vec<&str> = launch_budget::UPDATE_HANDOFF_WAITS
        .iter()
        .map(|(site, _)| *site)
        .chain(other_uses)
        .collect();
    for site in &sites {
        assert_eq!(
            updater.matches(site).count(),
            1,
            "the updater's wait {site} changed; re-derive the handoff series"
        );
    }
    for budget in ["STARTUP", "PUBLICATION", "CLEANUP"] {
        assert_eq!(
            updater.matches(budget).count(),
            sites
                .iter()
                .map(|site| site.matches(budget).count())
                .sum::<usize>(),
            "the updater uses {budget} outside the named sites; re-derive the handoff series"
        );
    }

    // No launch bound in this package's tests is a bare three-minute literal.
    let literal = ["from_secs(", "180)"].concat();
    let mut pending = vec![package.join("tests")];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let text = compact(&std::fs::read_to_string(&path).unwrap());
                assert!(
                    !text.contains(&literal),
                    "{} bounds a wait by an underived literal",
                    path.display()
                );
            }
        }
    }

    // mise's cited settings are the installed release's, and the fixture's
    // isolated environment overrides none of them.
    assert_eq!(
        launch_budget::MISE_VERSION,
        kuru_delivery::published_windows::WORKFLOW_MISE_VERSION
    );
    let isolation = std::fs::read_to_string(package.join("src/mise_isolation.rs")).unwrap();
    assert!(!isolation.contains("MISE_HTTP_"), "{isolation}");

    for minutes in launch_budget::workflow_job_minutes() {
        let deadline = kuru_delivery::coverage::shard_deadline(1_000, minutes).unwrap();
        assert_eq!(
            launch_budget::remaining_at((1_000, minutes), 1_000),
            Ok(std::time::Duration::from_secs(deadline - 1_000))
        );
        let passed = launch_budget::remaining_at((1_000, minutes), deadline).unwrap_err();
        assert!(passed.contains(&deadline.to_string()), "{passed}");
    }
    assert!(!launch_budget::until_job_deadline().is_zero());
}

/// Launch the orchestrator's delivery binary exactly as a coverage task does,
/// with every coverage input removed, and return its combined diagnostics.
async fn orchestrator_without_inputs(task: &str, through_cmd: bool) -> (bool, String) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let run = coverage_task_run(task);
    // Cargo's own `run` prefix builds this same binary; a test cannot invoke
    // Cargo under the outer test build lock, so it launches the built binary
    // with the task's exact arguments after `--`.
    let (_, arguments) = run.split_once(" -- ").unwrap();
    let binary = env!("CARGO_BIN_EXE_kuru-delivery");
    let mut child = if through_cmd {
        let mut child = kuru_delivery::command::rooted(&root, "cmd.exe");
        child.args(["/d", "/s", "/c", &format!("{binary} {arguments}")]);
        child
    } else {
        let mut child = kuru_delivery::command::rooted(&root, binary);
        child.args(arguments.split(' '));
        child
    };
    for (variable, _) in std::env::vars_os() {
        if variable.to_string_lossy().starts_with("KURU_COVERAGE_") {
            child.env_remove(&variable);
        }
    }
    let output = kuru_delivery::command::bounded_output(
        &mut child,
        launch_budget::until_job_deadline(),
        16 * 1024,
    )
    .await
    .unwrap();
    (
        output.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    )
}

/// The input diagnostic each orchestrator task reports with no inputs.
const MISSING_INPUTS: [(&str, &str); 3] = [
    (
        "coverage:shard",
        "coverage shard requires KURU_COVERAGE_TARGET, KURU_COVERAGE_SOURCE, \
         KURU_COVERAGE_ATTEMPT, KURU_COVERAGE_OS, KURU_COVERAGE_PARTITION, \
         KURU_COVERAGE_PARTITIONS, KURU_COVERAGE_OUTPUT, KURU_COVERAGE_DIAGNOSTICS, \
         KURU_COVERAGE_JOB_STARTED, KURU_COVERAGE_JOB_MINUTES",
    ),
    (
        "test:partition",
        "coverage shard requires KURU_COVERAGE_TARGET, KURU_COVERAGE_SOURCE, \
         KURU_COVERAGE_ATTEMPT, KURU_COVERAGE_OS, KURU_COVERAGE_PARTITION, \
         KURU_COVERAGE_PARTITIONS, KURU_COVERAGE_PACKAGES, KURU_COVERAGE_OUTPUT, \
         KURU_COVERAGE_DIAGNOSTICS, KURU_COVERAGE_JOB_STARTED, KURU_COVERAGE_JOB_MINUTES",
    ),
    (
        "coverage:merge",
        "coverage merge requires KURU_COVERAGE_SOURCE, KURU_COVERAGE_ATTEMPT, \
         KURU_COVERAGE_OS, KURU_COVERAGE_MODE, KURU_COVERAGE_PARTITIONS, \
         KURU_COVERAGE_INPUTS, KURU_COVERAGE_REPORT",
    ),
];

#[tokio::test]
async fn coverage_orchestrator_refuses_missing_inputs_before_any_effect() {
    for (task, expected) in MISSING_INPUTS {
        let (success, diagnostic) = orchestrator_without_inputs(task, false).await;
        assert!(!success, "{task}");
        assert!(
            diagnostic.contains(expected),
            "{task} did not reach input validation: {diagnostic}"
        );
    }
}

#[cfg(windows)]
#[tokio::test]
async fn cmd_mise_launches_published_windows_task_wrapper_before_cargo() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut child = kuru_delivery::command::rooted(&root, "mise");
    child.args(["run", "//packages/kuru-delivery:verify:published-windows"]);
    child.env("MISE_TASK_RUN_AUTO_INSTALL", "false");
    child.env("MISE_WINDOWS_DEFAULT_INLINE_SHELL_ARGS", "cmd.exe /d /s /c");
    for variable in [
        "RELEASE_VERSION",
        "RELEASE_SHA",
        "RELEASE_RUN_URL",
        "KURU_PUBLISHED_WINDOWS_RECEIPT",
    ] {
        child.env_remove(variable);
    }
    let output = kuru_delivery::command::bounded_output(
        &mut child,
        launch_budget::until_job_deadline(),
        16 * 1024,
    )
    .await
    .unwrap();
    assert!(!output.status.success());
    let diagnostic = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        diagnostic.contains("Published Windows verification requires"),
        "task did not reach wrapper validation: {diagnostic}"
    );
    assert!(
        !diagnostic.contains("is not recognized as an internal or external command"),
        "task executed its PowerShell body through cmd: {diagnostic}"
    );
}

#[cfg(windows)]
#[tokio::test]
async fn cmd_launches_the_exact_coverage_tasks_and_reaches_input_validation() {
    for (task, expected) in MISSING_INPUTS {
        let (success, diagnostic) = orchestrator_without_inputs(task, true).await;
        assert!(!success);
        assert!(
            diagnostic.contains(expected),
            "{task} did not reach orchestrator validation through cmd: {diagnostic}"
        );
        assert!(!diagnostic.contains("was unexpected at this time"));
        assert!(!diagnostic.contains("is not recognized as an internal or external command"));
    }
}
