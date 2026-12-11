use chrono::{DateTime, Utc};
use serde::Deserialize;

use crate::model::collection::CollectionInfo;

#[derive(Debug, PartialEq, Clone, Deserialize)]
#[serde(rename_all = "camelCase", from = "LikedTracksRaw")]
pub struct LikedTracksCollection {
    pub info: CollectionInfo,
    pub liked: Vec<LikedTrack>,
    pub disliked: Vec<LikedTrack>,
}

#[derive(Debug, PartialEq, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LikedTrack {
    #[serde(deserialize_with = "crate::model::utils::number_to_string")]
    pub track_id: String,
    #[serde(default)]
    #[serde(deserialize_with = "crate::model::utils::opt_number_to_string")]
    pub album_id: Option<String>,
    pub timestamp: DateTime<Utc>,
}

#[derive(Deserialize)]
struct LikedTracksRaw {
    info: CollectionInfo,
    values: LikedValues,
}

#[derive(Deserialize)]
struct LikedValues {
    liked: Vec<LikedTrack>,
    disliked: Vec<LikedTrack>,
}

impl From<LikedTracksRaw> for LikedTracksCollection {
    fn from(raw: LikedTracksRaw) -> Self {
        Self {
            info: raw.info,
            liked: raw.values.liked,
            disliked: raw.values.disliked,
        }
    }
}
