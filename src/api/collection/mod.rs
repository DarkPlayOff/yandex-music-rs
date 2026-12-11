pub mod get_liked_albums;
pub mod get_liked_artists;
pub mod sync;
pub mod sync_liked_tracks;

use serde::de::DeserializeOwned;
use serde_json::Value;

/// Parses Yandex "likes" responses. The payload may arrive as a top-level
/// array, `result: [..]`, `result: { <plural>: [..] }`, `result: { likes: [..] }`
/// or `result: { library: { <plural>: [..] } }`. Each entry may be the object
/// itself or wrapped as `{ timestamp, <singular>: { .. } }`.
///
/// Entries that fail to deserialize are skipped: a shape change on one entry
/// must not hide the rest of the list.
pub(crate) fn extract_liked<T: DeserializeOwned>(
    body: &Value,
    plural_key: &str,
    singular_key: &str,
) -> Vec<T> {
    let Some(items) = liked_items(body, plural_key) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let value = item.get(singular_key).unwrap_or(item);
            serde_json::from_value::<T>(value.clone()).ok()
        })
        .collect()
}

fn liked_items<'a>(body: &'a Value, plural_key: &str) -> Option<&'a Vec<Value>> {
    let result = &body["result"];
    body.as_array()
        .or_else(|| result.as_array())
        .or_else(|| result[plural_key].as_array())
        .or_else(|| result["likes"].as_array())
        .or_else(|| result["library"][plural_key].as_array())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{album::Album, artist::Artist};
    use serde_json::json;

    #[test]
    fn extracts_wrapped_albums_from_top_level_array() {
        let body = json!([{
            "timestamp": "2026-05-26T00:00:00+00:00",
            "album": { "id": 10, "title": "Album title" }
        }]);
        let albums: Vec<Album> = extract_liked(&body, "albums", "album");
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].id, Some(10));
        assert_eq!(albums[0].title.as_deref(), Some("Album title"));
    }

    #[test]
    fn extracts_direct_artists_from_top_level_array() {
        let body = json!([{ "id": "20", "name": "Artist name" }]);
        let artists: Vec<Artist> = extract_liked(&body, "artists", "artist");
        assert_eq!(artists.len(), 1);
        assert_eq!(artists[0].id.as_deref(), Some("20"));
        assert_eq!(artists[0].name.as_deref(), Some("Artist name"));
    }

    #[test]
    fn extracts_direct_albums_from_library_shape() {
        let body =
            json!({"result": {"library": {"albums": [{"id": 30, "title": "Library album"}]}}});
        let albums: Vec<Album> = extract_liked(&body, "albums", "album");
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].id, Some(30));
    }

    #[test]
    fn skips_entries_that_do_not_parse_and_keeps_the_rest() {
        let body = json!({"result": {"albums": [{"id": 1, "title": "ok"}, {"id": "not-a-number", "title": 7}]}});
        let albums: Vec<Album> = extract_liked(&body, "albums", "album");
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].id, Some(1));
    }
}
