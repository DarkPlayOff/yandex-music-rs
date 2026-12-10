//! A normalised view of the current track, for callers that do not want to walk the
//! `Option` tree of the raw frames.

use super::{
    model::{Playable, PutYnisonStateResponse},
    utils, YnisonClient,
};

/// What is playing right now, ready to show in a UI.
#[derive(Debug, Clone, PartialEq)]
pub struct NowPlaying {
    /// The track the queue is currently on.
    pub track: Playable,
    /// Playback position at the moment of the call, not when the frame was built.
    pub progress_ms: i64,
    /// Whether the active device is paused.
    pub paused: bool,
    /// Title of the device that is playing, when it is known.
    pub device: Option<String>,
}

impl YnisonClient {
    /// Returns the current track with its live playback position.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `Option<NowPlaying>` - The current track, or `None` before the first frame arrives or while nothing is queued.
    pub fn now_playing(&self) -> Option<NowPlaying> {
        now_playing(self.state()?.as_ref())
    }
}

fn now_playing(state: &PutYnisonStateResponse) -> Option<NowPlaying> {
    let track = utils::current_playable(state)?.clone();
    let status = state
        .player_state
        .as_ref()
        .and_then(|player| player.status.as_ref());

    Some(NowPlaying {
        track,
        progress_ms: status
            .map(|status| utils::current_progress_ms(status, None))
            .unwrap_or(0),
        paused: status.and_then(|status| status.paused).unwrap_or(true),
        device: utils::active_device(state)
            .and_then(|device| device.info.as_ref())
            .and_then(|info| info.title.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_track_position_and_device() {
        let state: PutYnisonStateResponse = serde_json::from_str(
            r#"{
                "player_state": {
                    "status": {"progress_ms": "2500", "duration_ms": "200000", "paused": false},
                    "player_queue": {
                        "current_playable_index": 1,
                        "playable_list": [{"playable_id": "1:1"}, {"playable_id": "2:2", "title": "B"}]
                    }
                },
                "devices": [{"info": {"device_id": "d1", "title": "Phone"}}],
                "active_device_id_optional": "d1"
            }"#,
        )
        .unwrap();

        let now = now_playing(&state).unwrap();
        assert_eq!(now.track.title.as_deref(), Some("B"));
        assert!(now.progress_ms >= 2500);
        assert!(!now.paused);
        assert_eq!(now.device.as_deref(), Some("Phone"));
    }

    #[test]
    fn without_queue_or_status_nothing_plays() {
        let empty: PutYnisonStateResponse = serde_json::from_str("{}").unwrap();
        assert!(now_playing(&empty).is_none());

        let queue_only: PutYnisonStateResponse = serde_json::from_str(
            r#"{"player_state": {"player_queue": {"current_playable_index": 0, "playable_list": [{"playable_id": "1:1"}]}}}"#,
        )
        .unwrap();
        let now = now_playing(&queue_only).unwrap();
        assert_eq!(now.progress_ms, 0);
        assert!(now.paused);
        assert_eq!(now.device, None);
    }
}
