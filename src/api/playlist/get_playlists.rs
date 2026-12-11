use std::borrow::Cow;

use reqwest::Method;

use crate::{
    api::Endpoint, client::request::RequestOptions, model::playlist::Playlist, YandexMusicClient,
};

/// Request for getting user's playlists.
pub struct GetPlaylistsOptions {
    /// The ID of the user whose playlists to retrieve.
    pub user_id: u64,
    /// Specific playlist kinds to include. If empty, all playlists are returned.
    pub kinds: Vec<u32>,
    /// Whether to include mixed content in the response.
    pub mixed: bool,
    /// Whether to include tracks in the response.
    pub with_tracks: bool,
    /// Whether to include rich track information.
    pub rich_tracks: bool,
}

impl GetPlaylistsOptions {
    /// Create a new request for getting user's playlists.
    pub fn new(user_id: u64) -> Self {
        Self {
            user_id,
            kinds: Vec::new(),
            mixed: false,
            with_tracks: false,
            rich_tracks: false,
        }
    }

    /// Set specific playlist kinds to include.
    pub fn kinds<I>(mut self, kinds: I) -> Self
    where
        I: IntoIterator<Item = u32>,
    {
        self.kinds = kinds.into_iter().collect();
        self
    }

    /// Set whether to include mixed content.
    pub fn mixed(mut self, mixed: bool) -> Self {
        self.mixed = mixed;
        self
    }

    /// Set whether to include tracks in the response.
    pub fn with_tracks(mut self, with_tracks: bool) -> Self {
        self.with_tracks = with_tracks;
        self
    }

    /// Set whether to include rich track information.
    pub fn rich_tracks(mut self, rich_tracks: bool) -> Self {
        self.rich_tracks = rich_tracks;
        self
    }
}

impl Endpoint for GetPlaylistsOptions {
    type Options = ();
    const METHOD: Method = Method::GET;

    fn path(&self) -> Cow<'static, str> {
        let kinds = self
            .kinds
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",");

        format!(
            "users/{}/playlists?kinds={}&mixed={}&withTracks={}&richTracks={}",
            self.user_id, kinds, self.mixed, self.with_tracks, self.rich_tracks
        )
        .into()
    }

    fn options(&self) -> RequestOptions<Self::Options> {
        RequestOptions::default()
    }
}

impl YandexMusicClient {
    /// Retrieve a list of playlists for a specific user.
    ///
    /// ### Arguments
    /// * `options` - The request options containing user ID and query parameters.
    ///
    /// ### Returns
    /// * `Result<Vec<Playlist>, ClientError>` - A list of playlists or an error if the request fails.
    pub async fn get_playlists(
        &self,
        options: &GetPlaylistsOptions,
    ) -> Result<Vec<Playlist>, crate::ClientError> {
        self.request(options).await
    }

    /// Kinds out of `kinds` whose playlist already contains `track_id`.
    ///
    /// One request with id-only tracks; the album suffix on `track_id` is
    /// ignored, as are playlists that come back without a track list.
    ///
    /// Raw JSON on purpose: the typed [`Playlist`] untagged tracks variant
    /// fails the whole playlist if one entry is shaped differently, and a
    /// missed id would surface as a wrong checkmark in the caller.
    pub async fn get_playlists_containing_track(
        &self,
        user_id: u64,
        kinds: &[u32],
        track_id: &str,
    ) -> Result<Vec<u32>, crate::ClientError> {
        if kinds.is_empty() {
            return Ok(Vec::new());
        }
        let options = GetPlaylistsOptions::new(user_id)
            .kinds(kinds.iter().copied())
            .with_tracks(true)
            .rich_tracks(false);
        let url = format!("{}{}", crate::API_RU_PATH, options.path());
        let body: serde_json::Value = crate::client::retry::with_retry(|| {
            self.request_direct_with_url(url.clone(), &options)
        })
        .await?;
        Ok(containing_kinds(&body, track_id))
    }
}

/// Numeric id of a playlist track entry, which arrives either as
/// `{"id": 123, ...}` (id-only) or as a bare number.
fn track_entry_id(entry: &serde_json::Value) -> Option<String> {
    let id = entry.get("id").unwrap_or(entry);
    match id {
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::String(s) => Some(s.clone()),
        _ => None,
    }
}

/// Kinds of the playlists in a `/playlists?richTracks=false` response that
/// contain `track_id` (by base id). Entries without a track list are skipped,
/// not guessed.
fn containing_kinds(body: &serde_json::Value, track_id: &str) -> Vec<u32> {
    use crate::model::track::CleanId;

    let wanted = track_id.to_base_id();
    body["result"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|playlist| {
            let kind = playlist["kind"].as_u64()? as u32;
            let has_track = playlist["tracks"].as_array().is_some_and(|tracks| {
                tracks.iter().any(|track| {
                    track_entry_id(track)
                        .as_deref()
                        .is_some_and(|id| id.to_base_id() == wanted)
                })
            });
            has_track.then_some(kind)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::containing_kinds;
    use serde_json::json;

    #[test]
    fn containing_kinds_finds_playlists_by_base_track_id() {
        // Shape of `/playlists?withTracks=true&richTracks=false`: tracks are
        // id-only entries, and a playlist without tracks must not match.
        let body = json!({"result": [
            {"kind": 1000, "tracks": [{"id": 42, "timestamp": "2026-01-01T00:00:00+00:00"}]},
            {"kind": 1001, "tracks": [{"id": "7"}, {"id": "42"}]},
            {"kind": 1002, "tracks": []},
            {"kind": 1003},
            {"kind": 1004, "tracks": [{"id": 421}]},
            {"kind": 1005, "tracks": [42]},
        ]});

        assert_eq!(containing_kinds(&body, "42"), [1000, 1001, 1005]);
        assert_eq!(containing_kinds(&body, "42:2"), [1000, 1001, 1005]);
        assert!(containing_kinds(&json!({"result": []}), "42").is_empty());
        assert!(containing_kinds(&json!({"error": "unauthorized"}), "42").is_empty());
    }
}
