use std::borrow::Cow;

use reqwest::Method;
use serde::Deserialize;

use crate::{
    api::Endpoint, client::request::RequestOptions, error::ClientError, YandexMusicClient,
};

/// Request for the upload slot of a user-generated track.
///
/// `playlist_id` is `"{uid}:{kind}"` — the upload playlist whose `kind` the
/// track lands in.
pub struct GetUploadUrlOptions {
    pub uid: u64,
    pub playlist_id: String,
    /// File name; percent-encoded here.
    pub path: String,
}

impl GetUploadUrlOptions {
    /// `path` may be a plain file name or a full path — only its last segment
    /// is sent.
    pub fn new(uid: u64, playlist_id: impl Into<String>, path: impl Into<String>) -> Self {
        let path: String = path.into();
        let name = path.rsplit(['/', '\\']).next().unwrap_or(&path).to_string();
        Self {
            uid,
            playlist_id: playlist_id.into(),
            path: name,
        }
    }
}

impl Endpoint for GetUploadUrlOptions {
    type Options = ();
    const METHOD: Method = Method::POST;

    fn path(&self) -> Cow<'static, str> {
        // `byte_serialize` writes form-encoded spaces as `+`; the API expects `%20`.
        let path = url::form_urlencoded::byte_serialize(self.path.as_bytes())
            .collect::<String>()
            .replace('+', "%20");
        format!(
            "loader/upload-url?uid={}&playlist-id={}&path={}",
            self.uid, self.playlist_id, path
        )
        .into()
    }

    fn options(&self) -> RequestOptions<Self::Options> {
        RequestOptions::default()
    }
}

/// Response of the multipart upload.
#[derive(Debug, PartialEq, Clone, Deserialize)]
pub struct UgcUpload {
    /// Track id, when the server already has one.
    #[serde(
        default,
        deserialize_with = "crate::model::utils::opt_number_to_string"
    )]
    pub id: Option<String>,
    /// `"CREATED"` while the track is still being processed.
    #[serde(default)]
    pub result: Option<String>,
}

impl UgcUpload {
    /// Track id, or `"CREATED_PENDING"` while the upload is still processing.
    pub fn track_id(&self) -> Option<String> {
        self.id.clone().or_else(|| {
            (self.result.as_deref() == Some("CREATED")).then(|| "CREATED_PENDING".to_string())
        })
    }
}

impl YandexMusicClient {
    /// Asks for the URL to POST the file to. This endpoint only exists on the
    /// `.ru` host.
    pub async fn get_upload_url(
        &self,
        options: &GetUploadUrlOptions,
    ) -> Result<String, ClientError> {
        let url = format!("{}{}", crate::API_RU_PATH, options.path());
        let body: serde_json::Value =
            crate::client::retry::with_retry(|| self.request_direct_with_url(url.clone(), options))
                .await?;
        body["post-target"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| ClientError::YandexMusicError {
                error: crate::error::YandexMusicError {
                    name: "NoUploadTarget".to_string(),
                    message: Some("loader/upload-url returned no post-target".to_string()),
                    status: None,
                },
            })
    }

    /// Uploads `bytes` to the URL from [`get_upload_url`](Self::get_upload_url).
    pub async fn upload_ugc_track(
        &self,
        url: &str,
        file_name: &str,
        bytes: Vec<u8>,
    ) -> Result<UgcUpload, ClientError> {
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name(file_name.to_string())
            .mime_str("audio/mpeg")?;
        let form = reqwest::multipart::Form::new().part("file", part);

        let response = self.inner.post(url).multipart(form).send().await?;
        let status = response.status();
        if !status.is_success() {
            return Err(ClientError::YandexMusicError {
                error: crate::error::YandexMusicError {
                    name: "RequestFailed".to_string(),
                    message: Some(format!("Upload failed with status code: {status}")),
                    status: Some(status.as_u16()),
                },
            });
        }
        Ok(response.json().await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_sends_only_the_file_name() {
        let options = GetUploadUrlOptions::new(1, "1:1000", "/tmp/My Song.mp3");
        assert_eq!(
            options.path(),
            "loader/upload-url?uid=1&playlist-id=1:1000&path=My%20Song.mp3"
        );
    }

    #[test]
    fn created_upload_is_pending_without_an_id() {
        let upload: UgcUpload = serde_json::from_str(r#"{"result":"CREATED"}"#).unwrap();
        assert_eq!(upload.track_id().as_deref(), Some("CREATED_PENDING"));
    }

    #[test]
    fn numeric_id_is_accepted() {
        let upload: UgcUpload = serde_json::from_str(r#"{"id":12345}"#).unwrap();
        assert_eq!(upload.track_id().as_deref(), Some("12345"));
    }
}
