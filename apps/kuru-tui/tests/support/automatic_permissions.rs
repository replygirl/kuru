use super::*;

const GUIDE: &str = "Ask before removing notes.";
const REQUEST: &str = "Write approved to guide.md.";

#[derive(Default)]
struct Peer {
    reviews: Mutex<Vec<Value>>,
    disclosed: AtomicBool,
    hold: AtomicBool,
    pause_speaker: AtomicBool,
    resume: tokio::sync::Notify,
}

async fn complete(State(peer): State<Arc<Peer>>, Json(request): Json<Value>) -> Response {
    let system = request["instructions"].as_str().unwrap_or_default();
    if system.contains("Review one coding action") {
        peer.reviews.lock().unwrap().push(request);
        if peer.hold.load(Ordering::SeqCst) {
            let _ = tokio::time::timeout(READY_TIMEOUT, peer.resume.notified()).await;
        }
        let event = json!({"type":"response.completed","response":{"id":"review","status":"completed",
            "output":[{"type":"message","content":[{"type":"output_text","text":"ALLOW"}]}],
            "usage":{"input_tokens":21,"output_tokens":1}}});
        return (
            [(CONTENT_TYPE, "text/event-stream")],
            format!("data: {event}\n\n"),
        )
            .into_response();
    }
    if request.to_string().contains(GUIDE) {
        peer.disclosed.store(true, Ordering::SeqCst);
    }
    let mut acts = system.contains("Phase: speak and act");
    if acts && peer.pause_speaker.swap(false, Ordering::SeqCst) {
        let _ = tokio::time::timeout(READY_TIMEOUT, peer.resume.notified()).await;
        acts = false;
    }
    permission_response(
        PermissionProvider {
            tool: "file_write".into(),
            arguments: json!({"path":"guide.md","content":"approved"}).to_string(),
        },
        request,
        acts,
    )
}

async fn serve(sandbox: &Sandbox, peer: Arc<Peer>) -> Result<Server> {
    let app = Router::new()
        .route(
            "/v1/models",
            get(|| async { Json(json!({"data":[{"id":"fixture"}]})) }),
        )
        .route("/v1/responses", post(complete))
        .with_state(peer);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let config = sandbox.root.path().join("auto.toml");
    std::fs::write(
        &config,
        format!(
            "api_base='http://{}/v1'\napi_key_env='KURU_FIXTURE_KEY'\nmax_rounds=3\n",
            listener.local_addr()?
        ),
    )?;
    let server = Server(tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap()
    }));

    Ok(server)
}

fn open(sandbox: &Sandbox, rows: u16, cols: u16) -> Result<Terminal> {
    let mut command = sandbox.command("responses");
    command
        .args(["--model", "fixture", "--mode", "freudian", "--config"])
        .arg(sandbox.root.path().join("auto.toml"))
        .env("KURU_FIXTURE_KEY", "fixture")
        .env_remove("TYPESAFE_API_KEY")
        .env("KURU_REDUCED_MOTION", "1");
    let mut term = Terminal::spawn(command, rows, cols)?;
    term.wait_text_with_timeout(&["↵ send"], &[], sandbox.startup_timeout)?;
    Ok(term)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_pty_queued_action_cannot_follow_a_later_reviewer_change() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let peer = Arc::new(Peer::default());
        let _server = serve(&sandbox, peer.clone()).await?;
        let mut term = open(&sandbox, 35, 120)?;
        term.send(b"/permissions reviewer jev\r")?;
        term.wait_composer_frame(&["Use Jev", "F2 confirm", "file contents"], READY_TIMEOUT)?;
        term.send(b"\x1bOQ")?;
        term.wait_text(&["Jev selected"], &["F2 confirm"])?;
        close_panel(&mut term)?;
        peer.pause_speaker.store(true, Ordering::SeqCst);
        term.send(b"Explain the project.\r")?;
        term.wait("first speaker waiting", READY_TIMEOUT, |_| {
            Ok(!peer.pause_speaker.load(Ordering::SeqCst))
        })?;
        term.send(format!("{REQUEST}\x1b[20~").as_bytes())?;
        term.wait_text(&["Queued 1"], &[])?;
        term.send(b"/permissions reviewer provider\r")?;
        term.wait_text(&["Current provider", "applies to your next request"], &[])?;
        peer.resume.notify_one();
        term.wait("manual review of queued action", READY_TIMEOUT, |term| {
            ensure!(
                peer.reviews.lock().unwrap().is_empty(),
                "queued review changed recipient"
            );
            Ok(term.screen().contains("Permission request") && term.screen().contains("1 once"))
        })?;
        term.send(b"\x1b4")?;
        term.wait_composer_frame(&["↵ send", "PERMISSION_FINAL"], READY_TIMEOUT)?;
        ensure!(!sandbox.project.join("guide.md").exists());
        term.send(b"/quit\r")?;
        term.wait_exit(EXIT_TIMEOUT)?;
        term.assert_restored()
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_pty_permission_change_interrupts_an_outstanding_review() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let peer = Arc::new(Peer::default());
        peer.hold.store(true, Ordering::SeqCst);
        let _server = serve(&sandbox, peer.clone()).await?;
        let mut term = open(&sandbox, 24, 80)?;
        term.send(b"/permissions reviewer jev\r")?;
        term.wait_composer_frame(
            &["Use Jev", "F2 confirm", "TypeSafe", "file contents"],
            READY_TIMEOUT,
        )?;
        term.send(b"\x1b")?;
        term.wait_text(&["Reviewer · Current provider"], &["F2 confirm"])?;
        close_panel(&mut term)?;
        term.send(format!("{REQUEST}\r").as_bytes())?;
        term.wait("isolated permission request", READY_TIMEOUT, |_| {
            Ok(!peer.reviews.lock().unwrap().is_empty())
        })?;
        term.send(b"/permissions explicit\r")?;
        term.wait_composer_frame(
            &["Permission request", "settings changed", "1 once"],
            READY_TIMEOUT,
        )?;
        peer.resume.notify_one();
        term.send(b"\x1b4")?;
        term.wait_composer_frame(&["↵ send", "PERMISSION_FINAL"], READY_TIMEOUT)?;
        ensure!(
            !sandbox.project.join("guide.md").exists(),
            "late approval reached disk"
        );
        term.send(b"/permissions history\r")?;
        term.wait_text(&["Asked", "settings changed", "Explicit"], &[])?;
        term.send(b"\x1b[3~")?;
        term.wait_text(&["Review history cleared"], &["settings changed"])?;
        close_panel(&mut term)?;
        term.send(b"/quit\r")?;
        term.wait_exit(EXIT_TIMEOUT)?;
        term.assert_restored()
    })
    .await
}

fn close_panel(terminal: &mut Terminal) -> Result<()> {
    terminal.send(b"\x1b")?;
    terminal.wait("permission panel closed", READY_TIMEOUT, |term| {
        let text = term.screen();
        Ok(!text.contains("Permissions · ↑↓") && text.contains("↵ send"))
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_pty_auto_review_writes_once_and_explicit_persists_across_reopen() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let target = sandbox.project.join("guide.md");
        let peer = Arc::new(Peer::default());
        let _server = serve(&sandbox, peer.clone()).await?;
        let mut first = open(&sandbox, 35, 120)?;
        first.send(b"/permissions guidance\r")?;
        first.wait_composer_frame(&["Private guidance", "save", "clear"], READY_TIMEOUT)?;
        first.send(GUIDE.as_bytes())?;
        first.wait_composer_frame(&[GUIDE], READY_TIMEOUT)?;
        first.send(b"\r")?;
        first.wait_text(&["Guidance saved privately", "Mode · Auto"], &[GUIDE])?;
        close_panel(&mut first)?;
        first.send(format!("{REQUEST}\r").as_bytes())?;
        first.wait_composer_frame(&["PERMISSION_FINAL", "↵ send"], READY_TIMEOUT)?;
        assert_eq!(std::fs::read_to_string(&target)?, "approved");
        first.send(b"/permissions history\r")?;
        first.wait_text(&["Allowed", "within request", "21 in", "1 out"], &[GUIDE])?;
        {
            let requests = peer.reviews.lock().unwrap();
            assert_eq!(requests.len(), 1);
            let body = &requests[0];
            assert_eq!(body["tools"], json!([]));
            assert_eq!(body["input"].as_array().unwrap().len(), 1);
            let input = body["input"].to_string();
            for field in [GUIDE, REQUEST, "file_write", "guide.md"] {
                ensure!(input.contains(field), "missing field {field}");
            }
        }
        close_panel(&mut first)?;
        first.send(b"/permissions shell review\r")?;
        first.wait_composer_frame(
            &["Host shell · F2 confirm", "unrestricted commands"],
            READY_TIMEOUT,
        )?;
        first.send(b"\x1bOQ")?;
        first.wait_text(&["Host shell review on for this session"], &[])?;
        close_panel(&mut first)?;
        first.send(b"/new\r")?;
        first.wait_composer_frame(&["Created session", "↵ send"], READY_TIMEOUT)?;
        first.send(b"/permissions review\r")?;
        first.wait_text(
            &[
                "Mode · Auto",
                "Host shell · Ask me",
                "Guidance · Set privately",
            ],
            &[GUIDE],
        )?;
        first.send(b"\t")?;
        first.wait_text(&["No automatic reviews"], &["Allowed ·", GUIDE])?;
        close_panel(&mut first)?;
        first.send(b"/permissions explicit\r")?;
        first.wait_text(&["Explicit permissions"], &[])?;
        first.send(b"/quit\r")?;
        first.wait_exit(EXIT_TIMEOUT)?;
        first.assert_restored()?;
        std::fs::write(&target, "unmodified")?;
        let mut second = open(&sandbox, 24, 80)?;
        second.send(b"\x1b[15~")?;
        second.wait_text(&["No session or always grants", "Review", "History"], &[])?;
        second.send(b"\t")?;
        second.wait_text(
            &[
                "Mode · Explicit",
                "Host shell · Ask me",
                "Guidance · Set privately",
            ],
            &[GUIDE],
        )?;
        close_panel(&mut second)?;
        second.send(format!("{REQUEST}\r").as_bytes())?;
        second.wait_composer_frame(&["Permission request", "guide.md", "1 once"], READY_TIMEOUT)?;
        assert_eq!(peer.reviews.lock().unwrap().len(), 1);
        second.send(b"\x1b4")?;
        second.wait_composer_frame(&["↵ send", "PERMISSION_FINAL"], READY_TIMEOUT)?;
        assert_eq!(std::fs::read_to_string(&target)?, "unmodified");
        assert!(!peer.disclosed.load(Ordering::SeqCst));
        second.send(b"/quit\r")?;
        second.wait_exit(EXIT_TIMEOUT)?;
        second.assert_restored()
    })
    .await
}
