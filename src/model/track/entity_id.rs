//! Track identifiers as they travel through the API.
//!
//! A track id may be either a base id (`"123"`) or an entity id combining the
//! track and its album (`"123:456"`). The album part is what the backend keys
//! album-specific versions by, so likes must be sent as the full entity id
//! while caches and storage usually key by the base id.

/// Strips the `:album` suffix from a track id.
pub trait CleanId {
    /// The track id without the album suffix.
    fn to_base_id(&self) -> &str;
}

impl CleanId for str {
    fn to_base_id(&self) -> &str {
        self.split(':').next().unwrap_or(self)
    }
}

impl CleanId for String {
    fn to_base_id(&self) -> &str {
        self.split(':').next().unwrap_or(self)
    }
}

/// Builds the `track-ids` entity id for like/unlike requests.
///
/// Mirrors the web client (`toggleTrackLike`: `albumId ? "id:albumId" : id`).
/// An id that already carries an album is returned unchanged.
pub fn like_entity_id(track_id: &str, album_id: Option<&str>) -> String {
    if track_id.contains(':') {
        return track_id.to_string();
    }
    match album_id.map(str::trim).filter(|album| !album.is_empty()) {
        Some(album) => format!("{}:{}", track_id.to_base_id(), album),
        None => track_id.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_id_drops_album_suffix() {
        assert_eq!("123".to_base_id(), "123");
        assert_eq!("123:456".to_base_id(), "123");
        assert_eq!("".to_base_id(), "");
    }

    #[test]
    fn like_entity_id_appends_album_when_missing() {
        assert_eq!(like_entity_id("123", Some("456")), "123:456");
    }

    #[test]
    fn like_entity_id_keeps_bare_id_without_album() {
        assert_eq!(like_entity_id("123", None), "123");
        assert_eq!(like_entity_id("123", Some("")), "123");
        assert_eq!(like_entity_id("123", Some("   ")), "123");
    }

    #[test]
    fn like_entity_id_never_double_appends_suffix() {
        assert_eq!(like_entity_id("123:456", Some("456")), "123:456");
        assert_eq!(like_entity_id("123:456", Some("789")), "123:456");
        assert_eq!(like_entity_id("123:456", None), "123:456");
    }
}
