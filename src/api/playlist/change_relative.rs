use std::borrow::Cow;

use reqwest::Method;

use crate::{
    api::Endpoint,
    client::request::{RequestBody, RequestOptions},
    error::ClientError,
    model::playlist::{modify::Diff, Playlist},
    YandexMusicClient,
};

/// Outcome of a revision-gated playlist edit.
#[derive(Debug, PartialEq, Clone)]
pub enum PlaylistChange {
    /// The diff was applied. The server's updated playlist, when it returns one.
    Applied(Option<Playlist>),
    /// HTTP 412: the revision is stale and nothing was applied.
    Stale,
}

/// Applies a `change-relative` diff at a known revision.
///
/// Unlike [`modify_playlist`](YandexMusicClient::modify_playlist) this reports
/// the stale-revision case instead of turning it into an error, because callers
/// need to refetch and retry once.
pub struct ChangeRelativeOptions {
    pub user_id: u64,
    pub kind: u32,
    pub diff: Diff,
    pub revision: u32,
}

impl ChangeRelativeOptions {
    pub fn new(user_id: u64, kind: u32, diff: Diff, revision: u32) -> Self {
        Self {
            user_id,
            kind,
            diff,
            revision,
        }
    }
}

impl Endpoint for ChangeRelativeOptions {
    type Options = [(&'static str, String); 2];
    const METHOD: Method = Method::POST;

    fn path(&self) -> Cow<'static, str> {
        format!(
            "users/{}/playlists/{}/change-relative",
            self.user_id, self.kind
        )
        .into()
    }

    fn options(&self) -> RequestOptions<Self::Options> {
        RequestOptions::default().with_form_data([
            ("diff", serde_json::json!({ "diff": self.diff }).to_string()),
            ("revision", self.revision.to_string()),
        ])
    }
}

impl YandexMusicClient {
    /// Applies a playlist diff; [`PlaylistChange::Stale`] means the revision
    /// was rejected with HTTP 412.
    pub async fn change_relative(
        &self,
        options: &ChangeRelativeOptions,
    ) -> Result<PlaylistChange, ClientError> {
        let url = format!("{}{}", crate::API_PATH, options.path());
        let request_options = options.options();

        let mut request = self.inner.request(Method::POST, url);
        if let Some(headers) = request_options.headers {
            request = request.headers(headers);
        }
        if let RequestBody::Form(form) = request_options.body {
            request = request.form(&form);
        }

        let response = request.send().await?;
        match response.status().as_u16() {
            412 => Ok(PlaylistChange::Stale),
            status if (200..300).contains(&status) => {
                let body = response.text().await?;
                Ok(PlaylistChange::Applied(parse_playlist(&body)))
            }
            _ => Err(parse_error(response).await),
        }
    }
}

/// Reads the server's error envelope when there is one, like [`send_request`].
async fn parse_error(response: reqwest::Response) -> ClientError {
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    let value = serde_json::from_str::<serde_json::Value>(&body).ok();
    if let Some(error) = value.as_ref().and_then(|value| value.get("error")) {
        return crate::error::YandexMusicError::from(error.clone()).into();
    }
    ClientError::YandexMusicError {
        error: crate::error::YandexMusicError {
            name: "RequestFailed".to_string(),
            message: Some(format!("Request failed with status code: {status}")),
            status: Some(status.as_u16()),
        },
    }
}

/// The edit responses are not always envelope-shaped; anything that does not
/// parse as a playlist is reported as "no playlist".
fn parse_playlist(body: &str) -> Option<Playlist> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    let candidate = value.get("result").unwrap_or(&value);
    serde_json::from_value(candidate.clone()).ok()
}
