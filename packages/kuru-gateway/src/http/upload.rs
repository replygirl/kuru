//! Reqwest's client read deadline also runs before the first response
//! header. Bound silence across the request body and reply instead.
use super::*;
use futures::{Stream, StreamExt};
use reqwest::Body;
use std::sync::Arc;
use tokio::{sync::Notify, time::timeout};

const CHUNK: usize = 32 * 1024;
const SILENCE: Duration = Duration::from_secs(35);

pub(crate) struct Upload(Arc<Notify>);

impl Upload {
    pub(crate) fn body(bytes: &[u8]) -> (Body, Self) {
        let owned: Vec<_> = bytes.chunks(CHUNK).map(<[u8]>::to_vec).collect();
        Self::stream(futures::stream::iter(owned))
    }

    fn stream(chunks: impl Stream<Item = Vec<u8>> + Send + 'static) -> (Body, Self) {
        let progress = Arc::new(Notify::new());
        let tick = progress.clone();
        let body = Body::wrap_stream(chunks.map(move |bytes| {
            if !bytes.is_empty() {
                tick.notify_one();
            }
            Ok::<_, std::io::Error>(bytes)
        }));
        (body, Self(progress))
    }

    pub(crate) async fn send(
        self,
        request: RequestBuilder,
        secure: bool,
        limit: usize,
    ) -> Result<Envelope> {
        self.transfer(request, secure, limit, SILENCE).await
    }

    async fn transfer(
        self,
        request: RequestBuilder,
        secure: bool,
        limit: usize,
        silence: Duration,
    ) -> Result<Envelope> {
        let request = request.build().map_err(|_| ConnectionIssue::Invalid)?;
        let client = builder(secure)
            .build()
            .map_err(|_| ConnectionIssue::Unavailable)?;
        let exchange = async {
            let response = client
                .execute(request)
                .await
                .map_err(|_| ConnectionIssue::Unavailable)?;
            self.0.notify_one();
            envelope(response, limit, Some(&self.0)).await
        };
        let stalled = async { while timeout(silence, self.0.notified()).await.is_ok() {} };
        tokio::select! {
            result=exchange=>result,
            ()=stalled=>Err(ConnectionIssue::Unavailable),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, body::Bytes, routing::post};

    #[tokio::test]
    async fn upload_progress_renews_the_bound_and_stalled_requests_do_not_repeat() {
        let silence = Duration::from_millis(750);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let service = Router::new()
            .route(
                "/finish",
                post(|bytes: Bytes| async move {
                    assert_eq!(bytes.len(), 10);
                    axum::Json(serde_json::json!({"ok":true}))
                }),
            )
            .route(
                "/stall",
                post(|_: Bytes| async move { std::future::pending::<()>().await }),
            )
            .route(
                "/partial",
                post(|| async {
                    let missing = futures::stream::pending::<std::io::Result<Vec<u8>>>();
                    axum::body::Body::from_stream(missing)
                }),
            );
        let server = tokio::spawn(async move { axum::serve(listener, service).await.unwrap() });
        let regular = client(false, silence).unwrap();
        let paced = futures::stream::iter(0..10u8).then(|n| async move {
            tokio::time::sleep(Duration::from_millis(125)).await;
            vec![n]
        });
        let (body, upload) = Upload::stream(paced);
        let request = regular
            .post(format!("{url}/finish"))
            .header(reqwest::header::CONTENT_LENGTH, 10)
            .body(body);
        let response = upload
            .transfer(request, false, 1024, silence)
            .await
            .unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.body["ok"], true);
        for path in ["stall", "partial", "finish"] {
            let (body, upload) = if path == "finish" {
                Upload::stream(futures::stream::pending())
            } else {
                Upload::body(b"sample")
            };
            let request = regular
                .post(format!("{url}/{path}"))
                .header(reqwest::header::CONTENT_LENGTH, 6)
                .body(body);
            let response = timeout(
                Duration::from_secs(5),
                upload.transfer(request, false, 1024, silence),
            )
            .await
            .unwrap();
            assert!(matches!(response, Err(ConnectionIssue::Unavailable)));
        }
        server.abort();
    }
}
