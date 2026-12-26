use std::{fmt, time::Duration};

use anyhow::{Error, Result, ensure};
use kuru_core::AttemptOutcome;
use reqwest::{Response, StatusCode};
use serde_json::Value;

use crate::{
    MAX_BYTES,
    compatibility::{CompatibilityCode, ConnectorIncompatibility},
};

const DIAGNOSTIC_BYTES: usize = 8 * 1024;
/// A missing next fragment stops optional diagnostic inspection.
pub(crate) const DIAGNOSTIC_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug)]
pub(super) enum Operation {
    ResponsesCompletion,
    ResponsesCatalog,
    ChatCompletion,
    ChatCatalog,
    MessagesCompletion,
    MessagesCatalog,
    ChatgptCompletion,
    ChatgptCatalog,
    ChatgptDictation,
}

impl fmt::Display for Operation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ResponsesCompletion => "Responses completion",
            Self::ResponsesCatalog => "Responses model catalog",
            Self::ChatCompletion => "Chat completion",
            Self::ChatCatalog => "Chat model catalog",
            Self::MessagesCompletion => "Messages completion",
            Self::MessagesCatalog => "Messages model catalog",
            Self::ChatgptCompletion => "ChatGPT completion",
            Self::ChatgptCatalog => "ChatGPT model catalog",
            Self::ChatgptDictation => "ChatGPT dictation",
        })
    }
}

impl Operation {
    pub(super) const fn tracing_label(self) -> &'static str {
        match self {
            Self::ResponsesCompletion => "responses-completion",
            Self::ResponsesCatalog => "responses-catalog",
            Self::ChatCompletion => "chat-completion",
            Self::ChatCatalog => "chat-catalog",
            Self::MessagesCompletion => "messages-completion",
            Self::MessagesCatalog => "messages-catalog",
            Self::ChatgptCompletion => "chatgpt-completion",
            Self::ChatgptCatalog => "chatgpt-catalog",
            Self::ChatgptDictation => "chatgpt-dictation",
        }
    }

    const fn is_messages(self) -> bool {
        matches!(self, Self::MessagesCompletion | Self::MessagesCatalog)
    }

    /// Configured endpoints use API diagnostic wording and never suggest a subscription login.
    pub(super) const fn is_configured_api(self) -> bool {
        matches!(
            self,
            Self::ResponsesCompletion
                | Self::ResponsesCatalog
                | Self::ChatCompletion
                | Self::ChatCatalog
                | Self::MessagesCompletion
                | Self::MessagesCatalog
        )
    }
}

pub(super) fn semantic_contradiction(
    operation: Operation,
    code: CompatibilityCode,
    fallback: &'static str,
) -> Error {
    if operation.is_configured_api() {
        Error::msg(fallback)
    } else {
        Error::new(ConnectorIncompatibility::new(code))
    }
}

pub(super) fn require_semantic(
    condition: bool,
    operation: Operation,
    code: CompatibilityCode,
    fallback: &'static str,
) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(semantic_contradiction(operation, code, fallback))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TransportKind {
    Timeout,
    Connect,
    Other,
}

impl TransportKind {
    /// Classify a transport failure by its symptom only. Callers format their
    /// own message from the kind and never from the error, whose `Display`
    /// can carry a URL.
    pub(crate) fn classify(error: &reqwest::Error) -> Self {
        if error.is_timeout() {
            Self::Timeout
        } else if error.is_connect() {
            Self::Connect
        } else {
            Self::Other
        }
    }
}

#[derive(Debug)]
pub(super) struct TransportFailure {
    operation: Operation,
    kind: TransportKind,
}

impl fmt::Display for TransportFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self.kind {
            TransportKind::Timeout => "transport timed out",
            TransportKind::Connect => "transport connection failed",
            TransportKind::Other => "transport failed",
        };
        write!(formatter, "{} {kind}", self.operation)
    }
}

impl std::error::Error for TransportFailure {}

pub(super) fn transport(operation: Operation, error: reqwest::Error) -> Error {
    // A connection classification records only the transport symptom. It says
    // nothing about dispatch and must never make a request safe to replay.
    Error::new(TransportFailure {
        operation,
        kind: TransportKind::classify(&error),
    })
}

#[derive(Debug)]
pub(super) struct StreamCutOff(pub &'static str);

impl fmt::Display for StreamCutOff {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

pub(super) fn stream_outcome<T>(result: &Result<T>) -> AttemptOutcome {
    match result {
        Ok(_) => AttemptOutcome::Accepted,
        Err(error)
            if error.is::<TransportFailure>()
                || error.is::<crate::ProviderSilence>()
                || error.is::<StreamCutOff>() =>
        {
            AttemptOutcome::Unconfirmed
        }
        Err(_) => AttemptOutcome::Failed,
    }
}

pub(super) async fn successful(response: Response, operation: Operation) -> Result<Response> {
    if response.status().is_success() {
        Ok(response)
    } else {
        Err(failed(response, operation).await)
    }
}

/// An explicit refusal of this request, before a response stream was accepted.
#[derive(Debug)]
pub(super) struct RequestRejected(String);

impl fmt::Display for RequestRejected {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for RequestRejected {}

/// Some compatible inference servers implement no discovery operation.
#[derive(Debug)]
pub(super) struct CatalogUnavailable;

impl fmt::Display for CatalogUnavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("model listing is unavailable")
    }
}

impl std::error::Error for CatalogUnavailable {}

pub(super) struct Rejected {
    pub error: Error,
    pub outcome: AttemptOutcome,
}

pub(super) async fn rejected(
    mut response: Response,
    operation: Operation,
    progress: impl FnMut() + Send,
) -> Rejected {
    let status = response.status();
    let body = diagnostic_body(&mut response, operation, progress).await;
    let retryable = if operation.is_messages() {
        // HTTP 500 can also report a timeout after processing began.
        // An absent or unreadable error cannot distinguish the two.
        let kind = body
            .as_ref()
            .and_then(|b| b.pointer("/error/type"))
            .and_then(Value::as_str);
        let inconclusive = match (status.as_u16(), kind) {
            (504, _) | (_, Some("timeout_error")) => Some("timed out during processing"),
            (500, kind) if kind != Some("api_error") => Some("has an unconfirmed outcome"),
            _ => None,
        };
        if let Some(reason) = inconclusive {
            return Rejected {
                outcome: AttemptOutcome::Unconfirmed,
                error: Error::msg(format!("{operation} {reason} (HTTP {})", status.as_u16())),
            };
        }
        matches!(status.as_u16(), 429 | 500 | 503 | 529)
            && body.as_ref().is_some_and(|b| b["error"].is_object())
            && !spend_limit(body.as_ref())
            && response
                .headers()
                .get_all("x-should-retry")
                .iter()
                .all(|value| value != "false")
    } else {
        matches!(status.as_u16(), 429 | 500 | 503)
            && (!operation.is_configured_api() || !is_responses_quota(body.as_ref()))
    };
    let outcome = if !retryable {
        AttemptOutcome::Rejected
    } else if status == StatusCode::TOO_MANY_REQUESTS {
        AttemptOutcome::RateLimited
    } else {
        AttemptOutcome::Unavailable
    };
    let error = if matches!(operation, Operation::ChatCatalog)
        && matches!(status.as_u16(), 404 | 405 | 501)
    {
        Error::new(CatalogUnavailable)
    } else if matches!(
        operation,
        Operation::ResponsesCompletion | Operation::ChatgptCompletion
    ) && matches!(status.as_u16(), 400 | 422)
        && body.as_ref().is_some_and(encrypted_refusal)
    {
        Error::new(super::continuity::Refused)
    } else {
        let message = status_message(operation, status, body.as_ref());
        match status {
            StatusCode::BAD_REQUEST
            | StatusCode::FORBIDDEN
            | StatusCode::NOT_FOUND
            | StatusCode::UNPROCESSABLE_ENTITY => Error::new(RequestRejected(message)),
            _ => Error::msg(message),
        }
    };
    Rejected { error, outcome }
}

/// A definite protocol rejection only. Neither prose nor a truncated,
/// ambiguous or already productive response authorizes another dispatch.
pub(super) fn encrypted_refusal(envelope: &Value) -> bool {
    let code = match (envelope.pointer("/error/code"), envelope.get("code")) {
        (Some(code), None) | (None, Some(code)) => code,
        _ => return false,
    };
    code == "invalid_encrypted_content"
        && envelope.get("response").is_none()
        && envelope
            .get("status")
            .is_none_or(|status| status == "failed")
        && before_output(envelope)
}

pub(super) fn before_output(envelope: &Value) -> bool {
    (envelope["output"].is_null() || envelope["output"].as_array().is_some_and(Vec::is_empty))
        && envelope["usage"].is_null()
}

pub(super) async fn json(response: Response, operation: Operation) -> Result<Value> {
    let mut response = successful(response, operation).await?;
    bounded_json(
        &mut response,
        operation,
        MAX_BYTES,
        crate::IO_TIMEOUT,
        || {},
    )
    .await
}

pub(super) async fn transcript(mut response: Response) -> Result<String> {
    #[derive(serde::Deserialize)]
    struct Transcript {
        text: String,
        #[serde(default)]
        error: Option<Value>,
    }
    let transcript: Transcript = bounded_json(
        &mut response,
        Operation::ChatgptDictation,
        64 * 1024,
        crate::IO_TIMEOUT,
        || {},
    )
    .await?;
    ensure!(transcript.error.is_none(), "transcription failed");
    let line = transcript
        .text
        .replace("\r\n", " ")
        .replace(['\r', '\n', '\t'], " ");
    ensure!(!line.chars().any(char::is_control), "invalid transcript");
    Ok(line)
}

async fn bounded_json<T: serde::de::DeserializeOwned>(
    response: &mut Response,
    operation: Operation,
    limit: usize,
    idle: Duration,
    mut progress: impl FnMut() + Send,
) -> Result<T> {
    ensure!(
        response.content_length().unwrap_or(0) <= limit as u64,
        "{operation} response exceeds size limit"
    );
    let mut bytes = Vec::new();
    let mut deadline = tokio::time::Instant::now() + idle;
    while let Some(chunk) = tokio::time::timeout_at(deadline, response.chunk())
        .await
        .map_err(|_| TransportFailure {
            operation,
            kind: TransportKind::Timeout,
        })?
        .map_err(|error| transport(operation, error))?
    {
        if chunk.is_empty() {
            continue;
        }
        ensure!(
            chunk.len() <= limit - bytes.len(),
            "{operation} response exceeds size limit"
        );
        bytes.extend_from_slice(&chunk);
        deadline = tokio::time::Instant::now() + idle;
        progress();
        #[cfg(test)]
        super::subscription_tests::observed_fragment(bytes.len());
    }
    serde_json::from_slice(&bytes).map_err(|_| protocol(operation))
}

pub(super) fn envelope(value: &Value, operation: Operation) -> Result<()> {
    ensure!(
        value.get("error").is_none_or(Value::is_null),
        "{}",
        protocol(operation)
    );
    ensure!(
        value["status"]
            .as_str()
            .is_none_or(|status| status == "completed"),
        "{}",
        protocol(operation)
    );
    Ok(())
}

pub(super) fn protocol(operation: Operation) -> Error {
    Error::msg(format!("{operation} returned a provider error response"))
}

pub(super) fn invalid_endpoint() -> Error {
    Error::msg("Responses provider API endpoint is invalid")
}

pub(super) fn client() -> Error {
    Error::msg("Provider HTTP client initialization failed")
}

pub(super) fn stream_failed(operation: Operation) -> Error {
    Error::msg(format!("{operation} stream failed before completion"))
}

pub(super) fn stream_protocol(operation: Operation) -> Error {
    Error::msg(format!(
        "{operation} stream contained invalid protocol data"
    ))
}

pub(super) fn function_arguments(operation: Operation) -> Error {
    Error::msg(format!("{operation} contained invalid function arguments"))
}

/// Classify a terminal stream failure by its bounded vendor code. Quota, usage
/// and overload wording follows the route: the API-key Responses route never
/// points the user at a ChatGPT subscription, and the ChatGPT route keeps its
/// subscription wording.
pub(super) fn stream_event(operation: Operation, event: &Value) -> Error {
    let api = operation.is_configured_api();
    let message = match event
        .pointer("/response/error/code")
        .or_else(|| event.pointer("/error/code"))
        .and_then(Value::as_str)
    {
        Some("context_length_exceeded") => {
            format!("{operation} exceeded the model context limit")
        }
        Some("insufficient_quota") if api => {
            format!("{operation} is blocked by an API quota or billing limit")
        }
        Some("insufficient_quota") => {
            format!("{operation} is blocked by a subscription quota limit")
        }
        Some("usage_not_included") if api => {
            format!("{operation} usage is not included in the API account's plan or billing")
        }
        Some("usage_not_included") => "ChatGPT subscription does not include this usage".into(),
        Some("cyber_policy" | "misalignment_policy_violation" | "bio_policy") => {
            format!("{operation} was blocked by policy")
        }
        Some("invalid_prompt") => format!("{operation} request was rejected"),
        Some("server_is_overloaded") if api => {
            format!("{operation} service is overloaded")
        }
        Some("server_is_overloaded") => "ChatGPT service is overloaded".into(),
        Some("rate_limit_exceeded") => format!("{operation} is rate limited"),
        _ => return stream_failed(operation),
    };
    Error::msg(message)
}

fn spend_limit(body: Option<&Value>) -> bool {
    body.and_then(|body| body.pointer("/error/details/error_code"))
        .and_then(Value::as_str)
        == Some("enforced_spend_limit_reached")
}

fn status_message(operation: Operation, status: StatusCode, body: Option<&Value>) -> String {
    let code = body
        .and_then(|body| body.pointer("/error/code"))
        .and_then(Value::as_str);
    let status = status.as_u16();
    let api = operation.is_configured_api();
    if api && matches!(status, 400 | 403 | 404) && code == Some("model_not_found") {
        return format!(
            "{operation} selected model is unavailable or access is denied (HTTP {status})"
        );
    }
    if operation.is_messages() && (status == 402 || spend_limit(body)) {
        return format!("{operation} is blocked by a billing or spending limit (HTTP {status})");
    }
    if api && !operation.is_messages() && status == 429 && is_responses_quota(body) {
        return format!("{operation} is blocked by an API quota or billing limit (HTTP 429)");
    }
    match status {
        400 | 422 => format!("{operation} request was rejected (HTTP {status})"),
        401 => format!("{operation} authentication was rejected (HTTP 401)"),
        403 => format!("{operation} access was denied (HTTP 403)"),
        404 => format!("{operation} resource was not found (HTTP 404)"),
        429 => format!("{operation} is rate limited (HTTP 429)"),
        529 if operation.is_messages() => format!("{operation} is overloaded (HTTP 529)"),
        500..=599 => format!("{operation} service failed (HTTP {status})"),
        _ => format!("{operation} failed (HTTP {status})"),
    }
}

async fn failed(mut response: Response, operation: Operation) -> Error {
    let status = response.status();
    let body = diagnostic_body(&mut response, operation, || {}).await;
    Error::msg(status_message(operation, status, body.as_ref()))
}

fn is_responses_quota(body: Option<&Value>) -> bool {
    let code = body
        .and_then(|body| body.pointer("/error/code"))
        .and_then(Value::as_str);
    let kind = body
        .and_then(|body| body.pointer("/error/type"))
        .and_then(Value::as_str);
    [kind, code].into_iter().any(|entry| {
        matches!(
            entry,
            Some(
                "insufficient_quota"
                    | "billing_hard_limit_reached"
                    | "billing_not_active"
                    | "credit_balance_exhausted"
                    | "organization_usage_limit_exceeded"
                    | "organization_spend_limit_exceeded"
                    | "project_spend_limit_exceeded"
            )
        )
    })
}

async fn diagnostic_body(
    response: &mut Response,
    operation: Operation,
    progress: impl FnMut() + Send,
) -> Option<Value> {
    bounded_json(
        response,
        operation,
        DIAGNOSTIC_BYTES,
        DIAGNOSTIC_TIMEOUT,
        progress,
    )
    .await
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn messages_respects_the_do_not_retry_header_on_an_overload() {
        for (operation, expected) in [
            (Operation::MessagesCompletion, AttemptOutcome::Rejected),
            (Operation::MessagesCatalog, AttemptOutcome::Rejected),
            (Operation::ResponsesCompletion, AttemptOutcome::Unavailable),
        ] {
            let response = axum::http::Response::builder()
                .status(503)
                .header("x-should-retry", "false")
                .body(r#"{"error":{"type":"overloaded_error","message":"private reply"}}"#)
                .unwrap();
            let denial = rejected(Response::from(response), operation, || {}).await;
            assert_eq!(denial.outcome, expected);
            assert!(!denial.error.to_string().contains("private reply"));
        }
    }

    #[tokio::test]
    async fn a_messages_500_requires_an_explicit_service_error_to_replay() {
        for (body, expected) in [
            (
                r#"{"error":{"type":"api_error"}}"#,
                AttemptOutcome::Unavailable,
            ),
            (
                r#"{"error":{"type":"timeout_error"}}"#,
                AttemptOutcome::Unconfirmed,
            ),
            (
                r#"{"error":{"type":"private reply"}}"#,
                AttemptOutcome::Unconfirmed,
            ),
            (
                r#"{"error":{"type":"api_error"#,
                AttemptOutcome::Unconfirmed,
            ),
        ] {
            let response = axum::http::Response::builder()
                .status(500)
                .body(body)
                .unwrap();
            let denial = rejected(
                Response::from(response),
                Operation::MessagesCompletion,
                || {},
            )
            .await;
            assert_eq!(denial.outcome, expected);
            assert!(!denial.error.to_string().contains("private reply"));
        }
    }

    #[test]
    fn api_body_mappings_do_not_cross_into_native_statuses() {
        let body = json!({"error":{"code":"model_not_found","type":"insufficient_quota"}});
        assert!(
            status_message(
                Operation::ResponsesCompletion,
                StatusCode::FORBIDDEN,
                Some(&body)
            )
            .contains("selected model")
        );
        assert!(
            status_message(
                Operation::ResponsesCompletion,
                StatusCode::TOO_MANY_REQUESTS,
                Some(&body)
            )
            .contains("quota or billing")
        );
        assert_eq!(
            status_message(
                Operation::ChatgptCompletion,
                StatusCode::FORBIDDEN,
                Some(&body)
            ),
            "ChatGPT completion access was denied (HTTP 403)"
        );
        assert_eq!(
            status_message(
                Operation::ChatgptCompletion,
                StatusCode::TOO_MANY_REQUESTS,
                Some(&body)
            ),
            "ChatGPT completion is rate limited (HTTP 429)"
        );
    }

    fn stream_code(operation: Operation, code: &str) -> String {
        stream_event(
            operation,
            &json!({"type":"response.failed","response":{"error":{"code":code,"message":"stream-secret"}}}),
        )
        .to_string()
    }

    #[test]
    fn stream_messages_name_the_route_that_failed() {
        let table = [
            (
                "context_length_exceeded",
                "Responses completion exceeded the model context limit",
                "ChatGPT completion exceeded the model context limit",
            ),
            (
                "insufficient_quota",
                "Responses completion is blocked by an API quota or billing limit",
                "ChatGPT completion is blocked by a subscription quota limit",
            ),
            (
                "usage_not_included",
                "Responses completion usage is not included in the API account's plan or billing",
                "ChatGPT subscription does not include this usage",
            ),
            (
                "cyber_policy",
                "Responses completion was blocked by policy",
                "ChatGPT completion was blocked by policy",
            ),
            (
                "misalignment_policy_violation",
                "Responses completion was blocked by policy",
                "ChatGPT completion was blocked by policy",
            ),
            (
                "bio_policy",
                "Responses completion was blocked by policy",
                "ChatGPT completion was blocked by policy",
            ),
            (
                "invalid_prompt",
                "Responses completion request was rejected",
                "ChatGPT completion request was rejected",
            ),
            (
                "server_is_overloaded",
                "Responses completion service is overloaded",
                "ChatGPT service is overloaded",
            ),
            (
                "rate_limit_exceeded",
                "Responses completion is rate limited",
                "ChatGPT completion is rate limited",
            ),
            (
                "future-unknown-code",
                "Responses completion stream failed before completion",
                "ChatGPT completion stream failed before completion",
            ),
        ];
        for (code, responses, chatgpt) in table {
            let api = stream_code(Operation::ResponsesCompletion, code);
            let subscription = stream_code(Operation::ChatgptCompletion, code);
            assert_eq!(api, responses, "{code}");
            assert_eq!(subscription, chatgpt, "{code}");
            assert!(
                !api.contains("ChatGPT") && !api.contains("subscription"),
                "{api}"
            );
            assert!(
                !subscription.contains("API") && !subscription.contains("billing"),
                "{subscription}"
            );
            assert!(!api.contains("stream-secret") && !subscription.contains("stream-secret"));
        }
        let top_level = stream_event(
            Operation::ResponsesCompletion,
            &json!({"type":"error","error":{"code":"insufficient_quota"}}),
        );
        assert_eq!(
            top_level.to_string(),
            "Responses completion is blocked by an API quota or billing limit"
        );
        assert_eq!(
            stream_failed(Operation::ResponsesCompletion).to_string(),
            "Responses completion stream failed before completion"
        );
        assert_eq!(
            stream_failed(Operation::ChatgptCompletion).to_string(),
            "ChatGPT completion stream failed before completion"
        );
        assert_eq!(
            stream_protocol(Operation::ResponsesCompletion).to_string(),
            "Responses completion stream contained invalid protocol data"
        );
        assert_eq!(
            stream_protocol(Operation::ChatgptCompletion).to_string(),
            "ChatGPT completion stream contained invalid protocol data"
        );
    }

    #[test]
    fn provider_transport_reuses_the_shared_classifier_wording() {
        assert!(Operation::ResponsesCompletion.is_configured_api());
        assert!(Operation::ResponsesCatalog.is_configured_api());
        assert!(!Operation::ChatgptCompletion.is_configured_api());
        assert!(!Operation::ChatgptCatalog.is_configured_api());
        for (kind, expected) in [
            (
                TransportKind::Timeout,
                "Responses completion transport timed out",
            ),
            (
                TransportKind::Connect,
                "Responses completion transport connection failed",
            ),
            (
                TransportKind::Other,
                "Responses completion transport failed",
            ),
        ] {
            let failure = TransportFailure {
                operation: Operation::ResponsesCompletion,
                kind,
            };
            assert_eq!(failure.to_string(), expected);
        }
    }
}
