use serde::Deserialize;

use crate::model::track::{CleanId, PartialTrack};

#[derive(Debug, Eq, PartialEq, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub uid: u64,
    pub revision: u32,
    pub tracks: Vec<PartialTrack>,
}

impl Library {
    /// Newest first; ties broken by id so repeated syncs keep one order.
    pub fn sort_tracks_newest_first(&mut self) {
        self.tracks
            .sort_by(|a, b| b.timestamp.cmp(&a.timestamp).then_with(|| a.id.cmp(&b.id)));
    }

    /// Base track ids, newest first.
    pub fn track_ids_newest_first(mut self) -> Vec<String> {
        self.sort_tracks_newest_first();
        self.tracks
            .into_iter()
            .map(|track| track.id.to_base_id().to_string())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ids_are_newest_first_and_stable_on_ties() {
        let library: Library = serde_json::from_value(json!({
            "uid": 1,
            "revision": 1,
            "tracks": [
                {"id": 3, "timestamp": "2026-01-01T00:00:00+00:00"},
                {"id": 1, "timestamp": "2026-03-01T00:00:00+00:00"},
                {"id": 2, "timestamp": "2026-01-01T00:00:00+00:00"}
            ]
        }))
        .unwrap();

        assert_eq!(library.track_ids_newest_first(), ["1", "2", "3"]);
    }
}
