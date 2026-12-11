//! Yandex OAuth device flow (`oauth.yandex.ru`).
//!
//! The caller supplies its own OAuth client credentials; this module only
//! performs the two HTTP calls and parses their responses.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::ClientError;

const DEVICE_CODE_URL: &str = "https://oauth.yandex.ru/device/code";
const TOKEN_URL: &str = "https://oauth.yandex.ru/token";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// The code the user has to confirm on the verification URL.
#[derive(Debug, PartialEq, Clone, Deserialize)]
pub struct DeviceCode {
    pub user_code: String,
    pub device_code: String,
    pub verification_url: String,
    /// Poll interval in seconds; the API defaults it to 5.
    #[serde(deserialize_with = "crate::model::utils::opt_string_to_u32", default)]
    pub interval: Option<u32>,
}

impl DeviceCode {
    /// Poll interval in seconds, falling back to the API default of 5.
    pub fn interval_secs(&self) -> u32 {
        self.interval.unwrap_or(5)
    }
}

/// One poll of the token endpoint.
///
/// While the user has not confirmed the code yet, every field is `None`
/// (`authorization_pending` is normal, not an error).
#[derive(Debug, PartialEq, Clone, Default)]
pub struct DeviceToken {
    pub access_token: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

#[derive(Serialize)]
struct DeviceCodeRequest<'a> {
    client_id: &'a str,
}

#[derive(Serialize)]
struct TokenRequest<'a> {
    grant_type: &'static str,
    client_id: &'a str,
    client_secret: &'a str,
    code: &'a str,
}

fn client() -> Result<reqwest::Client, ClientError> {
    Ok(reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()?)
}

/// Starts the device flow.
pub async fn request_device_code(client_id: &str) -> Result<DeviceCode, ClientError> {
    let response = client()?
        .post(DEVICE_CODE_URL)
        .form(&DeviceCodeRequest { client_id })
        .send()
        .await?;
    let success = response.status().is_success();
    let body = response.text().await?;
    parse_device_code(success, &body)
}

/// Polls the token endpoint for a confirmed device code.
pub async fn poll_device_token(
    client_id: &str,
    client_secret: &str,
    device_code: &str,
) -> Result<DeviceToken, ClientError> {
    let response = client()?
        .post(TOKEN_URL)
        .form(&TokenRequest {
            grant_type: "device_code",
            client_id,
            client_secret,
            code: device_code,
        })
        .send()
        .await?;
    let success = response.status().is_success();
    let body = response.text().await?;
    parse_token(success, &body)
}

fn parse_device_code(success: bool, body: &str) -> Result<DeviceCode, ClientError> {
    if !success {
        return Err(http_error("device code", body));
    }
    Ok(serde_json::from_str(body)?)
}

fn parse_token(success: bool, body: &str) -> Result<DeviceToken, ClientError> {
    let response: TokenResponse = serde_json::from_str(body)?;

    if success || response.error.as_deref() == Some("authorization_pending") {
        return Ok(DeviceToken {
            access_token: response.access_token,
            error: None,
            error_description: None,
        });
    }

    Ok(DeviceToken {
        access_token: None,
        error: response.error,
        error_description: response.error_description,
    })
}

fn http_error(request: &str, body: &str) -> ClientError {
    ClientError::YandexMusicError {
        error: crate::error::YandexMusicError {
            name: "RequestFailed".to_string(),
            message: Some(format!("HTTP {request}: {body}")),
            status: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_code_parses() {
        let code = parse_device_code(
            true,
            r#"{"user_code":"ABCD","device_code":"dc","verification_url":"https://ya.ru/device","interval":5}"#,
        )
        .unwrap();
        assert_eq!(code.user_code, "ABCD");
        assert_eq!(code.device_code, "dc");
        assert_eq!(code.interval_secs(), 5);
    }

    #[test]
    fn device_code_interval_defaults_to_five() {
        let code = parse_device_code(
            true,
            r#"{"user_code":"ABCD","device_code":"dc","verification_url":"https://ya.ru/device"}"#,
        )
        .unwrap();
        assert_eq!(code.interval_secs(), 5);
    }

    #[test]
    fn token_received() {
        assert_eq!(
            parse_token(true, r#"{"access_token":"secret"}"#).unwrap(),
            DeviceToken {
                access_token: Some("secret".to_string()),
                ..DeviceToken::default()
            }
        );
    }

    #[test]
    fn token_pending_is_not_an_error() {
        assert_eq!(
            parse_token(false, r#"{"error":"authorization_pending"}"#).unwrap(),
            DeviceToken::default()
        );
    }

    #[test]
    fn token_rejected_keeps_error_and_description() {
        assert_eq!(
            parse_token(
                false,
                r#"{"error":"invalid_grant","error_description":"Code expired"}"#,
            )
            .unwrap(),
            DeviceToken {
                access_token: None,
                error: Some("invalid_grant".to_string()),
                error_description: Some("Code expired".to_string()),
            }
        );
    }
}
