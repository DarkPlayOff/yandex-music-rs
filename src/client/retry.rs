//! Bounded retry with backoff for transient request failures.

use std::future::Future;
use std::time::Duration;

use crate::error::ClientError;

/// Total attempts, including the first one.
pub const MAX_ATTEMPTS: usize = 3;

/// Statuses worth repeating: request timeout, rate limit, server errors.
pub fn retryable_status(status: u16) -> bool {
    matches!(status, 408 | 429 | 500..=504)
}

/// Only transient failures are retryable. Repeating a 404, a rejected request
/// or a JSON parse error just adds backoff to a request that will not succeed.
pub fn is_retryable(error: &ClientError) -> bool {
    match error {
        ClientError::RequestError { error } => retryable_response_status(error.status()),
        ClientError::YandexMusicError { error } => error.status.is_some_and(retryable_status),
        _ => false,
    }
}

/// A missing status means the request never got an answer (DNS, TLS, timeout).
fn retryable_response_status(status: Option<reqwest::StatusCode>) -> bool {
    status.is_none_or(|status| retryable_status(status.as_u16()))
}

/// Runs `call` up to [`MAX_ATTEMPTS`] times, backing off 200 ms, 400 ms, ...
pub async fn with_retry<T, F, Fut>(call: F) -> Result<T, ClientError>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, ClientError>>,
{
    retry_on(call, is_retryable).await
}

/// Runs `call` up to [`MAX_ATTEMPTS`] times with the same backoff, repeating
/// while `retryable` accepts the error. Anything else is returned at once.
/// Lets callers that wrap the error in their own type share one retry policy.
pub async fn retry_on<T, E, F, Fut>(mut call: F, retryable: impl Fn(&E) -> bool) -> Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, E>>,
{
    for attempt in 0..MAX_ATTEMPTS {
        match call().await {
            Ok(value) => return Ok(value),
            Err(error) if retryable(&error) && attempt + 1 < MAX_ATTEMPTS => {
                tokio::time::sleep(backoff(attempt)).await;
            }
            Err(error) => return Err(error),
        }
    }
    unreachable!("the last attempt returns its result")
}

fn backoff(attempt: usize) -> Duration {
    Duration::from_millis(200 * (1 << attempt))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    }

    /// A refusal has no status and must be treated as transient.
    async fn refused() -> ClientError {
        let error = reqwest::Client::new()
            .get("http://127.0.0.1:1/")
            .send()
            .await
            .unwrap_err();
        ClientError::RequestError { error }
    }

    #[test]
    fn retryable_statuses_cover_timeouts_and_server_errors() {
        for status in [408, 429, 500, 502, 504] {
            assert!(retryable_status(status), "{status}");
        }
        for status in [200, 400, 401, 404, 412] {
            assert!(!retryable_status(status), "{status}");
        }
        assert!(retryable_response_status(None));
    }

    #[test]
    fn api_envelope_errors_retry_only_on_transient_statuses() {
        let envelope = |status: Option<u16>| ClientError::YandexMusicError {
            error: crate::error::YandexMusicError {
                name: "RequestFailed".to_string(),
                message: None,
                status,
            },
        };
        assert!(is_retryable(&envelope(Some(429))));
        assert!(is_retryable(&envelope(Some(503))));
        assert!(!is_retryable(&envelope(Some(401))));
        assert!(!is_retryable(&envelope(None)));
    }

    #[test]
    fn gives_up_after_max_attempts() {
        let calls = Rc::new(Cell::new(0));
        let result: Result<(), ClientError> = runtime().block_on(with_retry(|| {
            calls.set(calls.get() + 1);
            async { Err(refused().await) }
        }));
        assert!(result.is_err());
        assert_eq!(calls.get(), MAX_ATTEMPTS);
    }

    #[test]
    fn custom_policy_keeps_its_own_error() {
        let calls = Rc::new(Cell::new(0));
        let result: Result<(), String> = runtime().block_on(retry_on(
            || {
                calls.set(calls.get() + 1);
                let error = if calls.get() == 1 {
                    "again".to_string()
                } else {
                    "stop".to_string()
                };
                async { Err(error) }
            },
            |error| error == "again",
        ));
        assert_eq!(result, Err("stop".to_string()));
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn non_transient_errors_are_not_repeated() {
        let calls = Rc::new(Cell::new(0));
        let result: Result<(), ClientError> = runtime().block_on(with_retry(|| {
            calls.set(calls.get() + 1);
            async {
                Err(ClientError::JsonParseError {
                    error: serde_json::from_str::<serde_json::Value>("{").unwrap_err(),
                })
            }
        }));
        assert!(result.is_err());
        assert_eq!(calls.get(), 1);
    }
}
