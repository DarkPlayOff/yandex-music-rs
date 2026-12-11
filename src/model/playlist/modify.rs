use serde::Serialize;

use crate::model::track::TrackShort;

/// A `change-relative` diff: one operation plus the tracks it addresses.
#[derive(Debug, PartialEq, Clone, Serialize)]
pub struct Diff {
    #[serde(flatten)]
    pub op: DiffOp,
    /// Skipped when empty: `delete` addresses tracks by position and must not
    /// carry a list.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tracks: Vec<TrackShort>,
}

impl Diff {
    pub fn new(op: DiffOp, tracks: Vec<TrackShort>) -> Self {
        Self { op, tracks }
    }

    /// Inserts `tracks` at `at`.
    pub fn insert(at: usize, tracks: Vec<TrackShort>) -> Self {
        Self::new(DiffOp::Insert { at }, tracks)
    }

    /// Inserts a single track at `at`.
    pub fn insert_one(at: usize, track_id: impl Into<String>) -> Self {
        Self::insert(at, vec![TrackShort::from_id(track_id)])
    }

    /// Removes the single track at `from`.
    pub fn delete(from: usize) -> Self {
        Self::new(DiffOp::Delete { from, to: from + 1 }, Vec::new())
    }

    /// Removes the half-open range `from..to`.
    pub fn delete_range(from: usize, to: usize) -> Self {
        Self::new(DiffOp::Delete { from, to }, Vec::new())
    }
}

#[derive(Debug, PartialEq, Clone, Serialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum DiffOp {
    Insert { at: usize },
    Delete { from: usize, to: usize },
}

impl DiffOp {
    pub fn insert(at: usize) -> Self {
        Self::Insert { at }
    }

    pub fn delete(from: usize, to: usize) -> Self {
        Self::Delete { from, to }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_serializes_without_album_id() {
        let diff = Diff::insert_one(0, "123");
        assert_eq!(
            serde_json::to_value(&diff).unwrap(),
            serde_json::json!({"op": "insert", "at": 0, "tracks": [{"id": "123"}]})
        );
    }

    #[test]
    fn insert_keeps_album_id_when_known() {
        let diff = Diff::insert(1, vec![TrackShort::new("123", Some("456".to_string()))]);
        assert_eq!(
            serde_json::to_value(&diff).unwrap(),
            serde_json::json!({"op": "insert", "at": 1, "tracks": [{"id": "123", "albumId": "456"}]})
        );
    }

    #[test]
    fn delete_carries_no_tracks() {
        assert_eq!(
            serde_json::to_value(Diff::delete(3)).unwrap(),
            serde_json::json!({"op": "delete", "from": 3, "to": 4})
        );
    }
}
