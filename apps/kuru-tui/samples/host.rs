//! A small Rust host. Run with PROJECT DATA PROMPT [SESSION].
//! Only the sample's stdin is a source of human decisions.
use anyhow::{Context, Result, ensure};
use kuru::sdk::{self, Answer, Builder, Event, Session};
use std::io::{self, Write};
use tokio::io::{AsyncBufReadExt, BufReader};

fn main() -> Result<std::process::ExitCode> {
    if let Some(code) = sdk::dispatch_child()? {
        return Ok(code);
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_stack_size(8 * 1024 * 1024)
        .build()?;
    runtime.block_on(runtime.spawn(Box::pin(run())))??;
    Ok(std::process::ExitCode::SUCCESS)
}

async fn run() -> Result<()> {
    let (builder, text) = arguments()?;
    let launch = builder.prepare().await?;
    let mut input = BufReader::new(tokio::io::stdin()).lines();
    let mut session = if let Some(review) = launch.review() {
        println!("{review}\nType trust to accept this workspace once.");
        io::stdout().flush()?;
        if input.next_line().await?.as_deref() != Some("trust") {
            println!("Workspace declined");
            return Ok(());
        }
        launch.approve_once().await?
    } else {
        launch.open().await?
    };
    let result = converse(&mut session, text, &mut input).await;
    let closed = session.shutdown().await;
    result.and(closed)
}

fn arguments() -> Result<(Builder, String)> {
    let mut args = std::env::args_os().skip(1);
    let root = args
        .next()
        .context("provide PROJECT DATA PROMPT [SESSION]")?;
    let data = args.next().context("missing private data directory")?;
    let text = args
        .next()
        .and_then(|s| s.into_string().ok())
        .context("missing UTF-8 prompt")?;
    let mut builder = Builder::new(root, data)
        .profile("default")
        .review_tools()
        .review_instructions();
    if let Some(id) = args.next() {
        builder = builder.resume(id.into_string().ok().context("invalid session ID")?);
    }
    ensure!(
        args.next().is_none(),
        "provide PROJECT DATA PROMPT [SESSION]"
    );
    Ok((builder, text))
}

async fn converse(
    session: &mut Session,
    text: String,
    input: &mut tokio::io::Lines<BufReader<tokio::io::Stdin>>,
) -> Result<()> {
    println!("Session {}", session.id());
    let turn = session.submit(text)?;
    loop {
        match session.next_event().await? {
            Event::Update(event) => {
                println!("{event}");
                if event["kind"] == "terminal" {
                    return Ok(());
                }
            }
            Event::Resync { missed, snapshot } => {
                println!("Missed {missed} updates. Current session {snapshot}");
                if snapshot["turn"].is_null() {
                    return Ok(());
                }
            }
            Event::Permission(offer) => {
                ensure!(offer.turn == turn, "unexpected turn");
                println!(
                    "Tool {:?}, scope {:?}, whole tool {}, preview {:?}",
                    offer.label, offer.scope, offer.whole_tool, offer.preview
                );
                if let Some(reason) = &offer.remember_disabled_reason {
                    println!("Cannot remember this decision: {reason:?}");
                }
                println!("Type once to allow this call, cancel to stop, or anything else to deny.");
                io::stdout().flush()?;
                let answer = match input.next_line().await?.as_deref() {
                    Some("cancel") => {
                        session.cancel(turn)?;
                        continue;
                    }
                    Some("once") => Answer::AllowOnce,
                    _ => Answer::Deny,
                };
                if !session.answer(offer.request, answer) {
                    println!("Permission request already closed");
                }
            }
            Event::Instructions {
                request,
                turn: offered_turn,
                manifest,
            } => {
                ensure!(offered_turn == turn, "unexpected turn");
                println!("Instruction manifest {manifest:?}");
                println!(
                    "Type trust-instructions to trust this manifest once, cancel to stop, or anything else to reject."
                );
                io::stdout().flush()?;
                let answer = match input.next_line().await?.as_deref() {
                    Some("cancel") => {
                        session.cancel(turn)?;
                        continue;
                    }
                    Some("trust-instructions") => Answer::AllowOnce,
                    _ => Answer::Deny,
                };
                if !session.answer_instructions(request, answer) {
                    println!("Instruction request already closed");
                }
            }
            Event::PermissionClosed(id) => println!("Closed {id}"),
            _ => {}
        }
    }
}
