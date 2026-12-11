use std::borrow::Cow;

use chrono::{SecondsFormat, Utc};
use reqwest::Method;
use serde_json::Value;

use crate::{
    api::Endpoint, client::request::RequestOptions, error::ClientError, YandexMusicClient,
};

/// `POST /plays` identity: the desktop app's unversioned client id, unlike the
/// versioned one used for every other request.
const PLAYS_CLIENT_ID: &str = "YandexMusicDesktopApp";

/// Report for the server-side playback history.
///
/// The endpoint wants no `x-yandex-music-device` header (it answers 400 with
/// one), the unversioned [`PLAYS_CLIENT_ID`], and an ISO-8601 `clientNow`.
pub struct SendPlaysOptions {
    /// Play events, already shaped like the official client's payload.
    pub plays: Vec<Value>,
    /// Overrides `clientNow`; defaults to the current UTC time.
    pub client_now: Option<String>,
}

impl SendPlaysOptions {
    pub fn new(plays: Vec<Value>) -> Self {
        Self {
            plays,
            client_now: None,
        }
    }

    pub fn client_now(mut self, client_now: impl Into<String>) -> Self {
        self.client_now = Some(client_now.into());
        self
    }
}

impl Endpoint for SendPlaysOptions {
    type Options = ();
    const METHOD: Method = Method::POST;

    fn path(&self) -> Cow<'static, str> {
        let now = self
            .client_now
            .clone()
            .unwrap_or_else(|| Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true));
        format!("plays?clientNow={now}").into()
    }

    fn options(&self) -> RequestOptions<Self::Options> {
        let mut headers = reqwest::header::HeaderMap::with_capacity(1);
        if let Ok(value) = reqwest::header::HeaderValue::from_str(PLAYS_CLIENT_ID) {
            headers.insert("X-Yandex-Music-Client", value);
        }
        RequestOptions::default()
            .with_headers(headers)
            .with_json_data(serde_json::json!({ "plays": self.plays }))
    }
}

impl YandexMusicClient {
    /// Sends play reports. A `200` with a non-`ok` result means the server
    /// silently did not record them; the body is returned so callers can
    /// check `body["result"]`.
    pub async fn send_plays(&self, options: &SendPlaysOptions) -> Result<Value, ClientError> {
        let url = format!("{}{}", crate::API_RU_PATH, options.path());
        crate::client::retry::with_retry(|| self.request_direct_with_url(url.clone(), options))
            .await
    }
}
