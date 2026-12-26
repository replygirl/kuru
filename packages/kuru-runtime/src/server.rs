//! A2A 1.0 JSON-RPC binding for direct and addressable text work.
use std::sync::Arc;

use anyhow::{Result, ensure};
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, FromRequest, Path, Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::{Value, json};
use tokio::sync::{Mutex, OwnedMutexGuard, RwLock, oneshot};
use uuid::Uuid;

use crate::{
    CancellationToken, Harness,
    engine::ingress::{AgentMessage, AgentRole},
};

mod tasks;
mod transport;
const MAX_REQUEST_BYTES: usize = 131_072;

#[derive(Clone, Default)]
pub(crate) struct Shutdown {
    pub(crate) drain: CancellationToken,
    pub(crate) cancel: CancellationToken,
    workers: Arc<RwLock<()>>,
}

impl Shutdown {
    fn for_request(request: &Request) -> Self {
        request
            .extensions()
            .get::<Self>()
            .cloned()
            .unwrap_or_default()
    }

    // The queue position belongs to the handler. Drain or disconnect
    // withdraws it without disturbing any turn that already owns the guard.
    async fn admit(&self, harness: Arc<Mutex<Harness>>) -> Option<OwnedMutexGuard<Harness>> {
        tokio::select! {
            biased;
            () = self.drain.cancelled() => None,
            guard = harness.lock_owned() => (!self.drain.is_cancelled()).then_some(guard),
        }
    }
}

pub async fn serve(listener: tokio::net::TcpListener, app: Router) -> Result<()> {
    serve_ready(listener, app, || {}).await
}

/// Install both stages before the operator can observe readiness. Keep
/// listening for the second signal until graceful shutdown actually finishes.
pub async fn serve_ready(
    listener: tokio::net::TcpListener,
    app: Router,
    ready: impl FnOnce(),
) -> Result<()> {
    #[cfg(unix)]
    let (mut interrupt, mut terminate, mut hangup) = {
        use tokio::signal::unix::{SignalKind, signal};
        (
            signal(SignalKind::interrupt())?,
            signal(SignalKind::terminate())?,
            signal(SignalKind::hangup())?,
        )
    };
    #[cfg(windows)]
    let (mut interrupt, mut process_group) = (
        tokio::signal::windows::ctrl_c()?,
        tokio::signal::windows::ctrl_break()?,
    );

    let shutdown = Shutdown::default();
    let server = serve_connections(listener, app, shutdown.clone());
    tokio::pin!(server);
    ready();
    let signals = async {
        for stage in [shutdown.drain, shutdown.cancel] {
            #[cfg(unix)]
            tokio::select! {
                _ = interrupt.recv() => {},
                _ = terminate.recv() => {},
                _ = hangup.recv() => {},
            }
            #[cfg(windows)]
            tokio::select! {
                _ = interrupt.recv() => {},
                _ = process_group.recv() => {},
            }
            stage.cancel();
        }
    };
    tokio::select! {
        result = &mut server => result?,
        () = signals => server.await?,
    }
    Ok(())
}

async fn serve_connections(
    listener: tokio::net::TcpListener,
    app: Router,
    shutdown: Shutdown,
) -> std::io::Result<()> {
    let drain = shutdown.drain.clone();
    let listener = transport::Listener(listener, shutdown.cancel.clone());
    let result = axum::serve(listener, app.layer(Extension(shutdown.clone())))
        .with_graceful_shutdown(async move { drain.cancelled().await })
        .await;
    // A detached task can outlive its HTTP connection. Keep handling
    // the operator's second signal until every worker has settled.
    drop(shutdown.workers.write().await);
    result
}

#[derive(Clone)]
struct Service {
    harness: Arc<Mutex<Harness>>,
    tasks: Arc<tasks::Tasks>,
    base: String,
    token: String,
}

pub fn router(harness: Arc<Mutex<Harness>>, base: &str, token: &str) -> Result<Router> {
    kuru_connectors::validate_a2a_base(base)?;
    ensure!(
        token.len() >= 16,
        "A2A bearer token must contain at least 16 characters"
    );
    let tasks = {
        let initial = harness
            .try_lock()
            .map_err(|_| anyhow::anyhow!("agent service startup is busy"))?;
        Arc::new(tasks::Tasks::new(&initial))
    };
    let service = Service {
        harness,
        tasks,
        base: base.into(),
        token: token.into(),
    };
    Ok(Router::new()
        .route("/.well-known/agent-card.json", get(card))
        .route(
            "/agents/{identity}/.well-known/agent-card.json",
            get(part_card),
        )
        .route("/", post(send))
        .route("/agents/{identity}", post(send_part))
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BYTES))
        .with_state(service))
}

async fn card(State(service): State<Service>) -> Json<Value> {
    Json(agent_card(
        "Kuru",
        "A pool of persistent peers",
        &service.base,
    ))
}
async fn part_card(
    State(service): State<Service>,
    Path(identity): Path<String>,
    request: Request,
) -> Response {
    let Some(harness) = Shutdown::for_request(&request).admit(service.harness).await else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    // Advertise the exact configured path even when the caller used a
    // part's alias. Only the configured base can supply the public origin.
    let route = request
        .uri()
        .path()
        .trim_end_matches("/.well-known/agent-card.json");
    match harness.resolve(&identity) {
        Ok(id) => Json(agent_card(
            &id,
            "An independently addressable Kuru peer",
            &format!("{}{route}", service.base.trim_end_matches('/')),
        ))
        .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

fn agent_card(name: &str, description: &str, url: &str) -> Value {
    json!({"name":name,"description":description,"version":env!("CARGO_PKG_VERSION"),
        "supportedInterfaces":[{"url":url,"protocolBinding":"JSONRPC","protocolVersion":"1.0"}],
        "capabilities":{"streaming":true,"pushNotifications":false,"extendedAgentCard":false},
        "defaultInputModes":["text/plain"],"defaultOutputModes":["text/plain"],
        "securitySchemes":{"bearer":{"httpAuthSecurityScheme":{"scheme":"Bearer"}}},"securityRequirements":[{"schemes":{"bearer":{"list":[]}}}],
        "skills":[{"id":"conversation","name":"Conversation and workspace tasks","description":description,"tags":["chat","peers"]}]})
}

async fn send(State(service): State<Service>, request: Request) -> Response {
    dispatch(service, request, None).await
}
async fn send_part(
    State(service): State<Service>,
    Path(identity): Path<String>,
    request: Request,
) -> Response {
    dispatch(service, request, Some(identity)).await
}

async fn dispatch(service: Service, request: Request, identity: Option<String>) -> Response {
    let headers = request.headers();
    if headers.get("authorization").and_then(|h| h.to_str().ok())
        != Some(&format!("Bearer {}", service.token))
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let unsupported = headers.get("a2a-version").is_some_and(|v| v != "1.0");
    let shutdown = Shutdown::for_request(&request);
    // A slow client still submitting its request owns no turn and cannot
    // hold an otherwise idle server open through a drain.
    let request = tokio::select! {
        biased;
        () = shutdown.drain.cancelled() => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
        parsed = Json::<Value>::from_request(request, &()) => match parsed {
            Ok(Json(value)) => value,
            Err(rejection) => return rejection.into_response(),
        }
    };
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    if unsupported {
        return error(id, -32009, "unsupported A2A version; supported: 1.0");
    }
    if request["jsonrpc"] != "2.0" || !(id.is_string() || id.is_number()) {
        return error(id, -32600, "invalid JSON-RPC request");
    }
    let streaming = match request["method"].as_str() {
        Some("SendMessage") => false,
        Some("SendStreamingMessage") => true,
        Some("SubscribeToTask") => {
            return service
                .tasks
                .subscribe(id, identity.as_deref(), &request["params"])
                .await;
        }
        Some(method @ ("GetTask" | "ListTasks" | "CancelTask")) => {
            return service
                .tasks
                .call(id, identity.as_deref(), method, &request["params"])
                .await;
        }
        Some("GetExtendedAgentCard") => return error(id, -32007, "no extended agent card"),
        Some(
            "CreateTaskPushNotificationConfig"
            | "GetTaskPushNotificationConfig"
            | "ListTaskPushNotificationConfigs"
            | "DeleteTaskPushNotificationConfig",
        ) => return error(id, -32003, "push notifications unsupported"),
        _ => return error(id, -32601, "method not found"),
    };
    let message = &request["params"]["message"];
    let Ok(role) = serde_json::from_value::<AgentRole>(message["role"].clone()) else {
        return error(id, -32602, "valid role required");
    };
    let Some(message_id) = identifier(&message["messageId"]) else {
        return error(id, -32602, "valid messageId required");
    };
    let Some(parts) = message["parts"].as_array().filter(|p| !p.is_empty()) else {
        return error(id, -32602, "text parts required");
    };
    if parts.iter().any(|part| {
        ["raw", "url", "data", "file"]
            .iter()
            .any(|key| part.get(*key).is_some())
            || part.get("mediaType").is_some_and(|mime| {
                !mime.as_str().is_some_and(|value| {
                    value
                        .split(';')
                        .next()
                        .is_some_and(|name| name.trim().eq_ignore_ascii_case("text/plain"))
                })
            })
    }) {
        return error(id, -32005, "only text/plain parts are supported");
    }
    let Some(texts) = parts
        .iter()
        .map(|p| p["text"].as_str())
        .collect::<Option<Vec<_>>>()
    else {
        return error(id, -32602, "only text parts are supported");
    };
    let prompt = texts.join("\n");
    if prompt.trim().is_empty() {
        return error(id, -32602, "message cannot be empty");
    }
    if let Some(task) = message.get("taskId") {
        return service
            .tasks
            .attached(task, identity.as_deref())
            .await
            .reply(id);
    }
    let configuration = &request["params"]["configuration"];
    let immediate = match configuration.get("returnImmediately") {
        None => false,
        Some(Value::Bool(value)) => *value,
        _ => return error(id, -32602, "invalid returnImmediately"),
    };
    let history = match tasks::history_length(configuration, 2) {
        Ok(n) => n,
        Err(reason) => return reason.reply(id),
    };
    if configuration.get("pushNotificationConfig").is_some() {
        return error(id, -32003, "push notifications unsupported");
    }
    if let Some(modes) = configuration.get("acceptedOutputModes") {
        let Some(modes) = modes
            .as_array()
            .filter(|modes| modes.iter().all(Value::is_string))
        else {
            return error(id, -32602, "invalid acceptedOutputModes");
        };
        if !modes.is_empty()
            && !modes.iter().any(|mode| {
                mode.as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case("text/plain"))
            })
        {
            return error(id, -32005, "only text/plain output is supported");
        }
    }
    let context = match message.get("contextId") {
        Some(value) => match identifier(value) {
            Some(value) => value.to_owned(),
            None => return error(id, -32602, "valid contextId required"),
        },
        None => Uuid::new_v4().to_string(),
    };
    let mut incoming = AgentMessage {
        context: context.clone(),
        id: message_id.to_owned(),
        role,
        target: identity,
        prompt,
        admitted: None,
    };
    let Some(mut harness) = shutdown.admit(service.harness).await else {
        return error(id, -32603, "agent service is stopping");
    };
    // Synchronous callers cancel on disconnect. Explicitly detached tasks
    // keep the same driver and stop only on cancellation or settlement.
    let hold = shutdown.workers.clone().read_owned().await;
    let detached = immediate || streaming;
    let tasks = service.tasks.clone();
    let (mut job, mut progress) = tasks.begin(&mut incoming, &harness);
    let cancellation = job.cancellation.clone();
    let (mut reply, received) = oneshot::channel();
    tokio::spawn(async move {
        let _worker = hold;
        harness.withhold_personal_context();
        let run = harness.run_agent(&incoming, &cancellation, &tasks.store);
        tokio::pin!(run);
        let result = loop {
            tokio::select! {
                biased;
                () = reply.closed(), if !detached => cancellation.cancel(),
                () = shutdown.cancel.cancelled() => cancellation.cancel(),
                result = &mut run => break result,
                Ok(()) = progress.forward(&incoming.id) => continue,
            }
            break run.await;
        };
        tasks.finish();
        let _ = reply.send(result);
    });
    if detached && job.accepted().await {
        return service.tasks.admitted(id, job, history, streaming).await;
    }
    match received.await {
        Ok(Ok(_)) if detached => service.tasks.admitted(id, job, history, streaming).await,
        Ok(Ok(output)) => answer(id, &context, output),
        Ok(Err(reason)) => {
            let public = if crate::turn_was_cancelled(&reason) {
                "turn cancelled"
            } else if reason.is::<crate::TurnInputMismatch>() {
                "messageId belongs to a different request"
            } else if reason.is::<crate::engine::TurnPreviouslyDispatched>() {
                "turn may have reached external work"
            } else {
                "agent turn failed"
            };
            error(id, -32603, public)
        }
        Err(_) => error(id, -32603, "agent turn worker failed"),
    }
}

fn identifier(value: &Value) -> Option<&str> {
    value
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 256)
}

fn answer(id: Value, context: &str, output: crate::TurnOutput) -> Response {
    Json(json!({"jsonrpc":"2.0","id":id,"result":{"message":{
        "messageId":Uuid::new_v4().to_string(),"contextId":context,"role":"ROLE_AGENT","parts":[{"text":output.text}],"metadata":{"speaker":output.speaker}
    }}}))
    .into_response()
}

fn error(id: Value, code: i64, message: &str) -> Response {
    Json(json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})).into_response()
}

#[cfg(test)]
#[tokio::test]
async fn a2a_second_stop_releases_a_stalled_response_without_client_disconnect() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::TcpSocket,
        };

        // A bounded ListTasks-sized response exceeds both TCP windows. Keep the
        // client open after reading only the status line, even during shutdown.
        let listener = TcpSocket::new_v4()?;
        listener.set_send_buffer_size(4096)?;
        listener.bind("127.0.0.1:0".parse()?)?;
        let address = listener.local_addr()?;
        let app = Router::new().route("/", get(|| async { vec![b'x'; 2 * 1024 * 1024] }));
        let shutdown = Shutdown::default();
        let server = tokio::spawn(serve_connections(
            listener.listen(1)?,
            app,
            shutdown.clone(),
        ));
        let socket = TcpSocket::new_v4()?;
        socket.set_recv_buffer_size(4096)?;
        tokio::time::timeout(std::time::Duration::from_secs(10), async {
            let mut client = socket.connect(address).await?;
            client
                .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
                .await?;
            let mut prefix = [0; 12];
            client.read_exact(&mut prefix).await?;
            assert_eq!(&prefix, b"HTTP/1.1 200");
            shutdown.drain.cancel();
            shutdown.cancel.cancel();
            server.await??;
            drop(client);
            Ok(())
        })
        .await?
    })
    .await
}
