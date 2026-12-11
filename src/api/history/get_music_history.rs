use std::borrow::Cow;

use reqwest::Method;
use serde_json::Value;

use crate::{
    api::{track::get_tracks::GetTracksOptions, Endpoint},
    client::request::RequestOptions,
    error::ClientError,
    model::track::{restore_play_order, unique_track_ids, Track},
    YandexMusicClient,
};

/// Request for the server-side music history.
///
/// The endpoint ignores paging parameters and returns the whole window it
/// keeps, so slicing by offset/limit happens client-side (see
/// [`YandexMusicClient::get_music_history_tracks`]). `fullModelsCount` is
/// required: without it the endpoint answers 400.
#[derive(Default)]
pub struct GetMusicHistoryOptions;

impl Endpoint for GetMusicHistoryOptions {
    type Options = ();
    const METHOD: Method = Method::GET;

    fn path(&self) -> Cow<'static, str> {
        "music-history?fullModelsCount=0".into()
    }

    fn options(&self) -> RequestOptions<Self::Options> {
        RequestOptions::default()
    }
}

impl YandexMusicClient {
    /// Track entity ids (`"id"` or `"id:album"`) from the listening history,
    /// one per play, repeats included, newest first.
    pub async fn get_music_history(&self) -> Result<Vec<String>, ClientError> {
        let options = GetMusicHistoryOptions;
        let url = format!("{}{}", crate::API_RU_PATH, options.path());
        let body: Value = crate::client::retry::with_retry(|| {
            self.request_direct_with_url(url.clone(), &options)
        })
        .await?;
        Ok(history_track_ids(&body))
    }

    /// Listening history as full track models, newest first, with repeats
    /// preserved. Each distinct track is fetched once.
    pub async fn get_music_history_tracks(
        &self,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<Track>, ClientError> {
        let page: Vec<String> = self
            .get_music_history()
            .await?
            .into_iter()
            .skip(offset)
            .take(limit)
            .collect();
        let unique = unique_track_ids(&page);
        if unique.is_empty() {
            return Ok(Vec::new());
        }

        let tracks = self.get_tracks(&GetTracksOptions::new(unique)).await?;
        Ok(restore_play_order(&page, tracks))
    }
}

/// Collects track ids from any nested entry of the history payload. Both the
/// current (`historyTabs[].items[].tracks[].data.itemId`) and the older
/// (`tabs[].groups[].items[].id`) shapes are walked.
fn history_track_ids(body: &Value) -> Vec<String> {
    let mut ids = Vec::new();
    for tabs_path in ["/result/historyTabs", "/result/tabs"] {
        let Some(tabs) = body.pointer(tabs_path).and_then(Value::as_array) else {
            continue;
        };
        for tab in tabs {
            let groups = tab["items"]
                .as_array()
                .into_iter()
                .flatten()
                .chain(tab["groups"].as_array().into_iter().flatten());
            for group in groups {
                let entries = group["tracks"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .chain(group["items"].as_array().into_iter().flatten());
                for entry in entries {
                    push_history_id(entry, &mut ids);
                }
            }
        }
    }
    ids
}

/// An entry carries its id as `data.itemId`, `id`, or `data.fullModel.id`.
fn push_history_id(entry: &Value, out: &mut Vec<String>) {
    let id = entry["data"]
        .get("itemId")
        .or_else(|| entry.get("id"))
        .filter(|id| id.is_object());
    if let Some(track_id) = id.and_then(|id| id.get("trackId")).and_then(Value::as_str) {
        match id.and_then(|id| id.get("albumId")).and_then(Value::as_str) {
            Some(album_id) => out.push(format!("{track_id}:{album_id}")),
            None => out.push(track_id.to_string()),
        }
        return;
    }
    if let Some(id) = entry.pointer("/data/fullModel/id").and_then(Value::as_str) {
        out.push(id.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_current_shape_in_order_and_skips_contexts() {
        let body = json!({
            "result": {
                "historyTabs": [{
                    "date": "2026-11-08",
                    "items": [{
                        "context": {"type": "album", "data": {"itemId": {"id": "1000"}}},
                        "tracks": [
                            {"type": "track", "data": {"itemId": {"trackId": "1", "albumId": "10"}}},
                            {"type": "track", "data": {"itemId": {"trackId": "2", "albumId": "20"}}},
                            {"type": "track", "data": {"fullModel": {"id": "3:30"}}}
                        ]
                    }]
                }]
            }
        });
        assert_eq!(history_track_ids(&body), ["1:10", "2:20", "3:30"]);
    }

    #[test]
    fn reads_legacy_shape() {
        let body = json!({
            "result": {
                "tabs": [{
                    "groups": [{
                        "items": [
                            {"id": {"trackId": "7", "albumId": "70"}, "timestamp": "2026-11-08T10:00:00"},
                            {"id": {"trackId": "8"}, "timestamp": "2026-11-08T09:00:00"}
                        ]
                    }]
                }]
            }
        });
        assert_eq!(history_track_ids(&body), ["7:70", "8"]);
    }

    #[test]
    fn empty_or_unexpected_payload_has_no_ids() {
        assert!(history_track_ids(&json!({})).is_empty());
        assert!(history_track_ids(&json!({"result": {"historyTabs": []}})).is_empty());
    }
}
