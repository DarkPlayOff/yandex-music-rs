use std::borrow::Cow;

use reqwest::Method;

use crate::{
    api::{utils::create_sign, Endpoint},
    client::request::RequestOptions,
    model::info::lyrics::{LyricsFormat, TrackLyrics},
    YandexMusicClient, API_PATH,
};

/// Request for retrieving lyrics for a track.
pub struct GetLyricsOptions {
    /// The ID of the track to get lyrics for.
    pub track_id: String,
    /// The desired format for the lyrics.
    pub format: LyricsFormat,
}

impl GetLyricsOptions {
    /// Create a new request to get lyrics for a track.
    pub fn new(track_id: impl Into<String>, format: LyricsFormat) -> Self {
        let track_id = track_id.into();

        Self { track_id, format }
    }
}

impl Endpoint for GetLyricsOptions {
    type Options = [(&'static str, String); 3];
    const METHOD: Method = Method::GET;

    fn path(&self) -> Cow<'static, str> {
        format!("tracks/{}/lyrics", self.track_id).into()
    }

    fn options(&self) -> RequestOptions<Self::Options> {
        RequestOptions::default()
    }
}

impl YandexMusicClient {
    /// Retrieve lyrics for a specific track.
    ///
    /// ### Arguments
    /// * `options` - The request options containing track ID and lyrics format.
    ///
    /// ### Returns
    /// * `Result<TrackLyrics, ClientError>` - The track lyrics or an error if the request fails.
    pub async fn get_lyrics(
        &self,
        options: &GetLyricsOptions,
    ) -> Result<TrackLyrics, crate::ClientError> {
        let (timestamp, sign) = create_sign(options.track_id.as_str());
        let url = format!(
            "{}tracks/{}/lyrics?format={}&timeStamp={}&sign={}",
            API_PATH, options.track_id, options.format, timestamp, sign
        );

        self.request_with_url::<TrackLyrics, _>(url, options).await
    }

    /// Fetch the lyrics and download their text.
    ///
    /// `Ok(None)` only when the API has no lyrics for the track. A failed
    /// request or download is an error, so a network or auth problem is not
    /// mistaken for a track without lyrics.
    pub async fn get_lyrics_text(
        &self,
        options: &GetLyricsOptions,
    ) -> Result<Option<String>, crate::ClientError> {
        let lyrics = match self.get_lyrics(options).await {
            Ok(lyrics) => lyrics,
            Err(error) if is_not_found(&error) => return Ok(None),
            Err(error) => return Err(error),
        };
        if lyrics.download_url.is_empty() {
            return Ok(None);
        }
        let text = self
            .inner
            .get(lyrics.download_url)
            .send()
            .await?
            .text()
            .await?;
        Ok(Some(text))
    }
}

/// The API's "no lyrics for this track" answer: a 404, or a `NotFound` error,
/// which also arrives inside a successful response without a status.
fn is_not_found(error: &crate::ClientError) -> bool {
    let crate::ClientError::YandexMusicError { error } = error else {
        return false;
    };
    error.status == Some(404)
        || ["notfound", "not_found"]
            .iter()
            .any(|name| error.name.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ClientError;

    fn api_error(name: &str, status: Option<u16>) -> ClientError {
        ClientError::YandexMusicError {
            error: crate::error::YandexMusicError {
                name: name.to_string(),
                message: None,
                status,
            },
        }
    }

    #[tokio::test]
    async fn only_not_found_means_no_lyrics() {
        assert!(is_not_found(&api_error("NotFound", Some(404))));
        assert!(is_not_found(&api_error("NotFound", None)));
        assert!(is_not_found(&api_error("NOT_FOUND", Some(400))));
        // A 404 counts whatever the error is named.
        assert!(is_not_found(&api_error("RequestFailed", Some(404))));
        assert!(!is_not_found(&api_error("Unauthorized", Some(401))));
        assert!(!is_not_found(&api_error("RequestFailed", Some(503))));
        let transport = reqwest::Client::new()
            .get("http://127.0.0.1:1/")
            .send()
            .await
            .unwrap_err();
        assert!(!is_not_found(&ClientError::RequestError {
            error: transport
        }));
    }
}
