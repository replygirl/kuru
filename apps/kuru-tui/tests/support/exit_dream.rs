//! Hold only the consolidation requests. The finished foreground answer can
//! leave its process and the same isolated test can inspect or cancel the job.

use anyhow::Result;
use axum::{
    Json, Router,
    routing::{get, post},
};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::sync::{Notify, watch};

pub struct HeldDream {
    pub config: PathBuf,
    pub started: Arc<Notify>,
    pub release: watch::Sender<bool>,
    server: tokio::task::JoinHandle<()>,
}

impl HeldDream {
    pub async fn start(directory: &Path) -> Result<Self> {
        let started = Arc::new(Notify::new());
        let (release, released) = watch::channel(false);
        let app = Router::new()
            .route("/v1/models", get(|| async { Json(json!({"data":[{"id":"fixture"}]})) }))
            .route("/v1/responses", post({
                let started = started.clone();
                move |Json(body): Json<Value>| {
                    let started = started.clone();
                    let mut released = released.clone();
                    async move {
                        let instructions = body["instructions"].as_str().unwrap_or_default();
                        let text = if instructions.contains("Phase: dream") {
                            started.notify_one();
                            let _ = released.wait_for(|ready| *ready).await;
                            "PRIVATE_EXIT_NOTE"
                        } else if instructions.contains("Phase: speak and act") {
                            "SAVED_EXIT_ANSWER"
                        } else {
                            "PRIVATE_PEER_REPLY"
                        };
                        let event = json!({"type":"response.completed","response":{
                            "id":"held-dream","status":"completed",
                            "output":[{"type":"message","content":[{"type":"output_text","text":text}]}],
                            "usage":{"input_tokens":8,"output_tokens":8}
                        }});
                        ([("content-type","text/event-stream")], format!("data: {event}\n\n"))
                    }
                }
            }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let config = directory.join("exit-dream.toml");
        std::fs::write(
            &config,
            format!(
                "api_base='http://{}/v1'\napi_key_env='KURU_FIXTURE_KEY'\nmax_rounds=1\ndream_every=0\n",
                listener.local_addr()?
            ),
        )?;
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Ok(Self {
            config,
            started,
            release,
            server,
        })
    }
}

impl Drop for HeldDream {
    fn drop(&mut self) {
        self.release.send_replace(true);
        self.server.abort();
    }
}
