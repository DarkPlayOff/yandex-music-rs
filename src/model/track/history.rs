//! Helpers for the server-side listening history, which stores one entry per
//! play (repeats included) and only exposes their ids.

use std::collections::{HashMap, HashSet};

use super::{CleanId, Track};

/// Ids of the tracks to fetch: one per distinct base id, in first-play order.
pub fn unique_track_ids(played: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    played
        .iter()
        .filter(|id| seen.insert(id.to_base_id().to_string()))
        .cloned()
        .collect()
}

/// Puts fetched tracks back into play order. A track played once is moved out
/// of the map; repeats need a clone so every play stays in the result.
pub fn restore_play_order(page: &[String], tracks: Vec<Track>) -> Vec<Track> {
    let mut by_id: HashMap<String, Track> = tracks
        .into_iter()
        .map(|track| (track.id.to_base_id().to_string(), track))
        .collect();
    let mut seen = HashSet::new();
    let repeated: HashSet<&str> = page
        .iter()
        .map(|id| id.to_base_id())
        .filter(|base| !seen.insert(*base))
        .collect();
    page.iter()
        .filter_map(|id| {
            let base = id.to_base_id();
            if repeated.contains(base) {
                by_id.get(base).cloned()
            } else {
                by_id.remove(base)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str) -> Track {
        serde_json::from_value(serde_json::json!({ "id": id, "realId": id }))
            .expect("test track JSON must deserialize")
    }

    #[test]
    fn unique_ids_keep_first_play_order() {
        let played = vec![
            "1:10".to_string(),
            "2:20".to_string(),
            "1:10".to_string(),
            "3:30".to_string(),
        ];
        assert_eq!(unique_track_ids(&played), ["1:10", "2:20", "3:30"]);
    }

    #[test]
    fn restore_keeps_repeats_and_skips_missing() {
        let page = ["1:10".to_string(), "2:20".to_string(), "1:10".to_string()];
        let tracks = vec![track("1"), track("2")];
        let restored = restore_play_order(&page, tracks);
        let ids: Vec<_> = restored.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["1", "2", "1"]);

        assert!(restore_play_order(&["404".to_string()], Vec::new()).is_empty());
    }
}
