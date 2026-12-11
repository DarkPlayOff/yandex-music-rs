use std::borrow::Cow;

use reqwest::Method;
use serde_json::Value;

use crate::{
    api::Endpoint, client::request::RequestOptions, error::ClientError,
    model::collection::liked_tracks::LikedTrack, YandexMusicClient,
};

/// Result of a revision-gated liked-tracks sync.
#[derive(Debug, PartialEq, Clone)]
pub enum LikedTracksSync {
    /// The server confirmed the stored revision: the section carries `info`
    /// but no `values`, so the cached snapshot stays as is.
    Unchanged { revision: Option<u64> },
    Changed {
        revision: u64,
        liked: Vec<LikedTrack>,
        disliked: Vec<LikedTrack>,
    },
}

/// Request for `collection/sync` limited to liked tracks.
pub struct SyncLikedTracksOptions {
    /// Last known revision; `None` asks for the full snapshot.
    pub revision: Option<u64>,
}

impl SyncLikedTracksOptions {
    pub fn new() -> Self {
        Self { revision: None }
    }

    pub fn revision(mut self, revision: u64) -> Self {
        self.revision = Some(revision);
        self
    }
}

impl Default for SyncLikedTracksOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl Endpoint for SyncLikedTracksOptions {
    type Options = ();
    const METHOD: Method = Method::POST;

    fn path(&self) -> Cow<'static, str> {
        "collection/sync".into()
    }

    fn options(&self) -> RequestOptions<Self::Options> {
        let option = match self.revision {
            Some(revision) => serde_json::json!({ "revision": revision }),
            None => serde_json::json!({ "allValuesRequired": true }),
        };
        RequestOptions::default().with_json_data(serde_json::json!({ "likedTracks": option }))
    }
}

impl YandexMusicClient {
    /// Revision-gated sync of liked tracks.
    ///
    /// The official client guards on the "section without `values`" shape for
    /// an unchanged revision, so it is reported as [`LikedTracksSync::Unchanged`]
    /// instead of a deserialization error.
    pub async fn sync_liked_tracks(
        &self,
        options: &SyncLikedTracksOptions,
    ) -> Result<LikedTracksSync, ClientError> {
        let body: Value = crate::client::retry::with_retry(|| self.request_direct(options)).await?;
        parse_sync(&body)
    }
}

fn parse_sync(body: &Value) -> Result<LikedTracksSync, ClientError> {
    let section = &body["result"]["values"]["likedTracks"];
    let revision = section
        .get("info")
        .and_then(|info| info["revision"].as_u64());

    // Current revision: the section is present but carries no `values`.
    let Some(values) = section.get("values") else {
        return Ok(LikedTracksSync::Unchanged { revision });
    };
    let revision = revision.ok_or_else(|| crate::error::ClientError::YandexMusicError {
        error: crate::error::YandexMusicError {
            name: "MissingRevision".to_string(),
            message: Some("likedTracks carries `values` but no info.revision".to_string()),
            status: None,
        },
    })?;

    let rows = |key: &str| -> Result<Vec<LikedTrack>, ClientError> {
        match values.get(key) {
            Some(value) => Ok(serde_json::from_value(value.clone())?),
            None => Ok(Vec::new()),
        }
    };

    Ok(LikedTracksSync::Changed {
        revision,
        liked: rows("liked")?,
        disliked: rows("disliked")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn section_without_values_is_unchanged() {
        let body = json!({"result": {"values": {"likedTracks": {"info": {"revision": 7}}}}});
        assert_eq!(
            parse_sync(&body).unwrap(),
            LikedTracksSync::Unchanged { revision: Some(7) }
        );
    }

    #[test]
    fn section_with_values_is_changed_and_ids_may_be_numbers() {
        let body = json!({"result": {"values": {"likedTracks": {
            "info": {"revision": 8},
            "values": {
                "liked": [{"trackId": 1, "albumId": 10, "timestamp": "2026-01-01T00:00:00+00:00"}],
                "disliked": [{"trackId": 2, "timestamp": "2026-01-02T00:00:00+00:00"}]
            }
        }}}});
        let LikedTracksSync::Changed {
            revision,
            liked,
            disliked,
        } = parse_sync(&body).unwrap()
        else {
            panic!("expected Changed");
        };
        assert_eq!(revision, 8);
        assert_eq!(liked[0].track_id, "1");
        assert_eq!(liked[0].album_id.as_deref(), Some("10"));
        assert_eq!(disliked[0].track_id, "2");
    }

    #[test]
    fn values_without_revision_is_an_error() {
        let body = json!({"result": {"values": {"likedTracks": {
            "info": {},
            "values": {"liked": [], "disliked": []}
        }}}});
        assert!(parse_sync(&body).is_err());
    }
}
