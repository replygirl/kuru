use super::*;
use clap::Parser;
use kuru_core::{ContentBlock, Message, PublicQuestion};
use kuru_memory::{
    PublicTurnFormat, PublicTurnKind, PublicTurnSettlement, TurnAddition, TurnAdditions,
    TurnBoundary,
};
use kuru_runtime::INTERRUPTION_ROLE;

fn selection() -> Selection {
    Selection {
        session: "review".into(),
        from: None,
        through: None,
        note: vec![],
        omit: vec![],
        output: "Sam's copy.html".into(),
        confirm: None,
    }
}

fn render(entries: &[PublicTranscriptEntry], selection: &Selection) -> Result<(String, String)> {
    render_as(entries, selection, "default")
}

fn render_as(
    entries: &[PublicTranscriptEntry],
    selection: &Selection,
    user: &str,
) -> Result<(String, String)> {
    let mut spool = tempfile::tempfile()?;
    for entry in entries.iter().rev() {
        let bytes = serde_json::to_vec(entry)?;
        spool.write_all(&bytes)?;
        spool.write_all(&u64::try_from(bytes.len())?.to_be_bytes())?;
    }
    let mut output = vec![];
    let names = [
        ("oak".to_owned(), "Oak".to_owned()),
        ("Ash".to_owned(), "Oak".to_owned()),
    ];
    let mut document = Document::new(
        &mut output,
        selection,
        &selection.output,
        names.into(),
        user,
    )?;
    document.conversation(
        &mut spool,
        selection,
        &mut selection.omit.iter().map(String::as_str).collect(),
    )?;
    let digest = document.finish(selection, "fixture-revision")?;
    Ok((digest, String::from_utf8(output)?))
}

#[test]
fn sharing_labels_later_inputs_and_replies_at_the_original_utc_turn_time() -> Result<()> {
    let mut user = Message::text("user", "Opening words");
    user.blocks.push(ContentBlock::ReasoningSummary {
        text: "PRIVATE reasoning".into(),
    });
    user.blocks.push(ContentBlock::ToolResult {
        call_id: "tool".into(),
        output: serde_json::json!("PRIVATE result"),
        is_error: false,
    });
    let interrupted = PublicTurnRecord {
        node_id: "first".into(),
        origin_session_id: "s".into(),
        turn_id: "1".into(),
        kind: PublicTurnKind::Primary,
        continuation_of_node_id: None,
        predecessor_node_id: None,
        settlement: PublicTurnSettlement::Interrupted,
        admitted_at_unix_ms: Some(0),
        channel_source: None,
        user_entry: Some(user),
        speaker_id: Some(INTERRUPTION_ROLE.into()),
        added_inputs: None,
        terminal_entries: vec![Message::text(INTERRUPTION_ROLE, "Interrupted")],
        record_format: PublicTurnFormat::Dated,
    };
    let answer = PublicTurnRecord {
        node_id: "second".into(),
        kind: PublicTurnKind::Continuation,
        continuation_of_node_id: Some("first".into()),
        predecessor_node_id: Some("first".into()),
        settlement: PublicTurnSettlement::Completed,
        admitted_at_unix_ms: None,
        user_entry: None,
        speaker_id: Some("Rowan".into()),
        terminal_entries: vec![Message::text("assistant", "Late answer")],
        record_format: PublicTurnFormat::Original,
        ..interrupted.clone()
    };
    let question = PublicQuestion {
        actor: "oak".into(),
        name: "Oak".into(),
        prompt: "A question?".into(),
    };
    let addition = |text: &str, question: Option<PublicQuestion>| TurnAddition {
        before: TurnBoundary::Speaking(1),
        text: text.into(),
        question: question.map(Box::new),
        rewritten: false,
    };
    let mut revised = PublicTurnRecord {
        node_id: "revision".into(),
        turn_id: "2".into(),
        settlement: PublicTurnSettlement::Completed,
        channel_source: Some(Box::new(kuru_memory::ChannelSource {
            channel: "telegram".into(),
            conversation: "PRIVATE-room".into(),
            scheduled: false,
        })),
        user_entry: Some(Message::text("user", "One correction")),
        terminal_entries: vec![
            Message::text(INTERRUPTION_ROLE, "Earlier interruption"),
            Message::text("assistant", "Revised answer"),
        ],
        speaker_id: Some("Ash".into()),
        ..interrupted.clone()
    };
    revised.added_inputs = Some(Box::new(TurnAdditions {
        after_terminal_entries: 1,
        entries: vec![
            addition("A detail", None),
            addition("My reply", Some(question.clone())),
            addition("", Some(question)),
        ],
    }));
    let next = PublicTurnRecord {
        node_id: "next".into(),
        turn_id: "3".into(),
        admitted_at_unix_ms: Some(86_400_000),
        user_entry: Some(Message::text("user", "Following day")),
        channel_source: Some(Box::new(kuru_memory::ChannelSource {
            channel: "telegram".into(),
            conversation: "PRIVATE-scheduled".into(),
            scheduled: true,
        })),
        ..interrupted.clone()
    };
    let other_answer = PublicTurnRecord {
        node_id: "later".into(),
        turn_id: "3".into(),
        continuation_of_node_id: Some("next".into()),
        terminal_entries: vec![Message::text("assistant", "Another late reply")],
        ..answer.clone()
    };
    let shell = PublicTurnRecord {
        kind: PublicTurnKind::ShellEvidence,
        node_id: "shell".into(),
        user_entry: Some(Message::text("user", "PRIVATE command")),
        ..answer.clone()
    };
    let entries = [
        PublicTranscriptEntry::Legacy {
            sequence: 1,
            message: Message::text("assistant", "Legacy words"),
        },
        PublicTranscriptEntry::Legacy {
            sequence: 2,
            message: Message::text("unknown-role", "PRIVATE future role"),
        },
        PublicTranscriptEntry::Turn {
            record: interrupted,
        },
        PublicTranscriptEntry::Turn { record: revised },
        PublicTranscriptEntry::Turn { record: next },
        PublicTranscriptEntry::Turn { record: shell },
        PublicTranscriptEntry::Turn { record: answer },
        PublicTranscriptEntry::Turn {
            record: other_answer,
        },
    ];
    let mut args = selection();
    let (key, preview) = render(&entries, &args)?;
    ensure!(preview.contains("Speaker unknown · Undated"));
    ensure!(!preview.contains("PRIVATE"));
    args.through = Some(date("1970-01-01")?);
    let (dated, preview) = render(&entries, &args)?;
    ensure!(
        key != dated
            && !preview.contains("Legacy words")
            && !preview.contains("Another late reply")
    );
    args.confirm = Some(dated.clone());
    let (proof, html) = render(&entries, &args)?;
    ensure!(proof == dated);
    for text in [html.as_str(), preview.as_str()] {
        ensure!(text.matches("Person via telegram").count() == 1);
        let mut rest = text;
        for word in [
            "Opening words",
            "Kuru notice",
            "Interrupted",
            "A detail",
            "Kuru · Oak · 1",
            "A question?",
            "My reply",
            "[Dismissed]",
            "Kuru · Oak · 2",
            "Rowan",
            "1970-01-01",
            "Late answer",
        ] {
            rest = rest
                .split_once(word)
                .with_context(|| format!("missing {word} in {text}"))?
                .1;
        }
        ensure!(!text.contains("PRIVATE"));
    }
    args.output = "moved.html".into();
    ensure!(render(&entries, &args)?.0 != proof);
    args.omit.push("second.1".into());
    let (_, omitted) = render(&entries, &args)?;
    ensure!(!omitted.contains("Late answer") && omitted.contains("Opening words"));
    args.from = Some(date("1970-01-02")?);
    args.through = None;
    ensure!(render(&entries, &args).is_err());
    args.omit.clear();
    let (_, later) = render(&entries, &args)?;
    ensure!(later.contains("Another late reply") && !later.contains("Late answer"));
    ensure!(later.contains("Scheduled check-in via telegram") && !later.contains("PRIVATE"));
    Ok(())
}

#[test]
fn only_the_reviewed_local_user_can_confirm_even_identical_documents() -> Result<()> {
    let entries = [PublicTranscriptEntry::Legacy {
        sequence: 1,
        message: Message::text("user", "A passage"),
    }];
    let robin = render_as(&entries, &selection(), "robin")?;
    let ash = render_as(&entries, &selection(), "ash")?;
    ensure!(robin.1 == ash.1 && robin.0 != ash.0);
    ensure!(!robin.1.contains("robin"));
    Ok(())
}

#[test]
fn review_command_quotes_names_and_excludes_controls_and_setting_values() -> Result<()> {
    let mut cli = Cli::try_parse_from([
        "kuru",
        "-C",
        "a b",
        "--config",
        "config file.toml",
        "--data-dir",
        "a;b",
        "--profile",
        "robin",
        "--recover-memory",
    ])?;
    let mut args = selection();
    args.note.push("reader:3".into());
    args.omit.push("record.1".into());
    let command = args.command(&cli).unwrap();
    ensure!(command.contains("--profile robin"));
    #[cfg(unix)]
    {
        let parsed = Cli::try_parse_from(shell_words::split(&command)?)?;
        ensure!(
            parsed.config == cli.config
                && parsed.data_dir == cli.data_dir
                && parsed.profile == cli.profile
                && parsed.recover_memory
        );
        let Some(crate::cli::Command::Sessions {
            command: Some(crate::cli::SessionCommand::Share(selection)),
            ..
        }) = parsed.command
        else {
            anyhow::bail!("command did not select share")
        };
        ensure!(
            selection.omit == args.omit
                && selection.note == args.note
                && selection.output == args.output
        );
    }
    #[cfg(windows)]
    ensure!(command.contains("'Sam''s copy.html'"));
    cli.config_values.push("sentinel".into());
    ensure!(args.command(&cli).is_none());
    cli.config_values.clear();
    args.output = "line\nbreak".into();
    ensure!(args.command(&cli).is_none());
    args.omit.clear();
    args.note.clear();
    let entries = [PublicTranscriptEntry::Legacy {
        sequence: 7,
        message: Message::text("user", "text\r\n\u{1b}[2J\u{202e}<iframe>&"),
    }];
    let (_, preview) = render(&entries, &args)?;
    ensure!(!preview.contains(['\r', '\u{1b}', '\u{202e}']));
    args.confirm = Some(String::new());
    let (_, html) = render(&entries, &args)?;
    ensure!(html.contains("text\n�[2J�&lt;iframe&gt;&amp;"));
    ensure!(date("2024-02-29").is_ok() && date("2024-2-29").is_err());
    ensure!(note_id("owner:0").is_err() && note_id("owner:01").is_err());
    Ok(())
}
