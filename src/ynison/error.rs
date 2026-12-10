use std::{error::Error, fmt::Display};

/// An error of the Ynison WebSocket protocol.
#[derive(Debug, Clone)]
pub enum YnisonError {
    /// The WebSocket connection failed, closed or delivered a broken frame.
    Transport { error: String },
    /// A frame did not match the expected proto3 JSON shape.
    Protocol { error: String },
    /// The token was rejected (HTTP 401/403, gRPC UNAUTHENTICATED/PERMISSION_DENIED).
    Unauthorized,
    /// Another client connected with the same device id and displaced this one.
    DeviceDisplaced,
    /// The server rejected a request; see [`ServerError`] for its details.
    Server { error: ServerError },
    /// The redirect service did not answer in time.
    Timeout,
    /// No active connection: [`super::YnisonClient::connect`] was not called or has ended.
    NotConnected,
    /// The client is already connected.
    AlreadyConnected,
    /// No state frame has arrived yet.
    NoState,
    /// No device is playing, so there is nothing to control.
    NoActiveDevice,
    /// The queue has no track in that direction.
    QueueBoundary,
}

impl YnisonError {
    /// Whether reconnecting after this error is pointless.
    ///
    /// A rejected request is not a rejected client: the loop reconnects and
    /// re-syncs, so one bad frame does not brick the session for the whole run.
    /// A `go-away` from the server is final: it asked this client to stop
    /// reconnecting.
    pub fn is_terminal(&self) -> bool {
        match self {
            Self::Unauthorized | Self::DeviceDisplaced => true,
            Self::Server { error } => error.go_away_seconds.is_some_and(|seconds| seconds > 0),
            _ => false,
        }
    }
}

/// An error frame sent by the Ynison server.
#[derive(Debug, Clone, Default)]
pub struct ServerError {
    pub message: String,
    pub grpc_code: Option<i32>,
    pub http_code: Option<i32>,
    /// `ynison-error-code` from the error details.
    pub error_code: Option<String>,
    /// Reconnect schedule the server wants this client to follow, in milliseconds.
    pub backoff_ms: Vec<u64>,
    /// Set when the server asks the client not to come back.
    pub go_away_seconds: Option<i64>,
}

impl ServerError {
    /// Classifies an `error` object of a server frame.
    pub(crate) fn from_json(payload: &serde_json::Value) -> Self {
        let object = |key: &str| {
            payload
                .get(key)
                .and_then(|value| value.as_object())
                .filter(|value| !value.is_empty())
        };
        let details = object("details").or_else(|| object("extra_headers"));

        let number = |key: &str| {
            payload
                .get(key)
                .and_then(|value| match value {
                    serde_json::Value::Number(number) => number.as_i64(),
                    serde_json::Value::String(text) => text.parse().ok(),
                    _ => None,
                })
                .map(|value| value as i32)
        };
        let detail = |key: &str| {
            details
                .and_then(|details| details.get(key))
                .and_then(|value| value.as_str())
        };

        Self {
            message: payload
                .get("message")
                .and_then(|value| value.as_str())
                .unwrap_or("Unknown Ynison error")
                .to_string(),
            grpc_code: number("grpc_code"),
            http_code: number("http_code"),
            error_code: detail("ynison-error-code").map(str::to_string),
            backoff_ms: detail("ynison-backoff-millis")
                .map(|value| {
                    value
                        .split(':')
                        .filter_map(|part| part.parse().ok())
                        .collect()
                })
                .unwrap_or_default(),
            go_away_seconds: detail("ynison-go-away-for-seconds").and_then(|v| v.parse().ok()),
        }
    }

    /// Builds the most specific error for this frame.
    pub(crate) fn into_error(self) -> YnisonError {
        const GRPC_PERMISSION_DENIED: i32 = 7;
        const GRPC_UNAUTHENTICATED: i32 = 16;
        const DEVICE_DISPLACED: &str = "400090001";

        if matches!(
            self.grpc_code,
            Some(GRPC_UNAUTHENTICATED | GRPC_PERMISSION_DENIED)
        ) || matches!(self.http_code, Some(401 | 403))
        {
            return YnisonError::Unauthorized;
        }
        if self.error_code.as_deref() == Some(DEVICE_DISPLACED) {
            return YnisonError::DeviceDisplaced;
        }
        YnisonError::Server { error: self }
    }
}

impl Error for YnisonError {}

impl Display for YnisonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Transport { error } | Self::Protocol { error } => f.write_str(error),
            Self::Unauthorized => f.write_str("Ynison rejected the token"),
            Self::DeviceDisplaced => f.write_str("another client took over this device id"),
            Self::Timeout => f.write_str("Ynison did not answer in time"),
            Self::NotConnected => f.write_str("no active Ynison connection"),
            Self::AlreadyConnected => f.write_str("already connected to Ynison"),
            Self::NoState => f.write_str("no state received from Ynison yet"),
            Self::NoActiveDevice => f.write_str("no active device to control"),
            Self::QueueBoundary => f.write_str("no track in that direction"),
            Self::Server { error } => match error.http_code.or(error.grpc_code) {
                Some(code) => write!(f, "Ynison server error {code}: {}", error.message),
                None => write!(f, "Ynison server error: {}", error.message),
            },
        }
    }
}

impl From<serde_json::Error> for YnisonError {
    fn from(error: serde_json::Error) -> Self {
        Self::Protocol {
            error: error.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ServerError;

    /// The server may put its instructions in `extra_headers` and leave `details` empty.
    #[test]
    fn empty_details_fall_back_to_extra_headers() {
        let payload = serde_json::json!({
            "message": "go away",
            "details": {},
            "extra_headers": {"ynison-go-away-for-seconds": "5"}
        });

        assert_eq!(ServerError::from_json(&payload).go_away_seconds, Some(5));
    }
}
