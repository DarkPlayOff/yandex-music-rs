//! Request builders for the Ynison state service.
//!
//! Every command is a full [`PutYnisonStateRequest`] carrying one update; the builders
//! clone the current state, change only what the command needs and bump the version.

use std::{
    collections::hash_map::RandomState,
    hash::{BuildHasher, Hasher},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use sha2::{Digest, Sha256};

use super::{model::*, utils, YnisonError};

/// Device title other clients see unless one is given.
pub const DEFAULT_DEVICE_TITLE: &str = "Rust SDK";
/// Application name reported together with the device title.
pub const DEFAULT_APP_NAME: &str = "yandex-music";

/// Returns the current unix time in milliseconds.
///
/// ### Arguments
///
/// ### Returns
/// * `i64` - Unix time in milliseconds, or `0` if the clock is before the epoch.
pub fn timestamp_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// A mostly random `u64`: process-local hasher keys plus a counter and the clock.
fn random_u64() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
    hasher.write_i64(timestamp_ms());
    hasher.finish()
}

/// Returns a UUID4-shaped request id.
///
/// ### Arguments
///
/// ### Returns
/// * `String` - The request id.
pub fn request_id() -> String {
    use std::fmt::Write;

    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&random_u64().to_be_bytes());
    bytes[8..].copy_from_slice(&random_u64().to_be_bytes());
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;

    // 36 chars: 32 hex digits plus four dashes, written in one pass.
    let mut id = String::with_capacity(36);
    for (i, byte) in bytes.iter().enumerate() {
        if i == 4 || i == 6 || i == 8 || i == 10 {
            id.push('-');
        }
        let _ = write!(id, "{byte:02x}");
    }
    id
}

/// Returns a deterministic device id derived from the token, so restarts do not pile up
/// new devices in the Ynison session.
///
/// ### Arguments
/// * `seed` - The value to derive the id from.
///
/// ### Returns
/// * `String` - The device id.
pub fn generate_device_id(seed: &str) -> String {
    let digest = Sha256::digest(seed.as_bytes());
    digest[..6]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn new_version(device_id: &str) -> UpdateVersion {
    UpdateVersion {
        device_id: Some(device_id.to_string()),
        version: Some((random_u64() % 1_000_000_000_000_000_000) as i64),
        timestamp_ms: Some(timestamp_ms()),
    }
}

fn wrap(mut request: PutYnisonStateRequest) -> PutYnisonStateRequest {
    request.rid = Some(request_id());
    request.player_action_timestamp_ms = Some(timestamp_ms());
    request.activity_interception_type =
        Some(PutYnisonStateRequestActivityInterceptionType::DoNotInterceptByDefault);
    request
}

/// Registers this device in the session before its first state frame.
///
/// ### Arguments
/// * `device_id` - The identifier of this client.
/// * `title` - The device title other clients see.
/// * `app_name` - The application name reported with the device.
/// * `device_type` - The kind of device this client pretends to be.
/// * `capabilities` - The roles this device takes.
///
/// ### Returns
/// * `PutYnisonStateRequest` - The full state request.
pub fn full_state_request(
    device_id: &str,
    title: &str,
    app_name: &str,
    device_type: DeviceType,
    capabilities: &DeviceCapabilities,
) -> PutYnisonStateRequest {
    PutYnisonStateRequest {
        update_full_state: Some(UpdateFullState {
            player_state: Some(PlayerState {
                status: Some(PlayingStatus {
                    paused: Some(true),
                    playback_speed: Some(1.0),
                    version: Some(new_version(device_id)),
                    ..Default::default()
                }),
                player_queue: Some(PlayerQueue {
                    current_playable_index: Some(-1),
                    options: Some(PlayerStateOptions {
                        repeat_mode: Some(PlayerStateOptionsRepeatMode::None),
                    }),
                    version: Some(new_version(device_id)),
                    entity_id: Some(String::new()),
                    entity_type: Some(PlayerQueueEntityType::Various),
                    entity_context: Some(PlayerQueueEntityContext::BasedOnEntityByDefault),
                    from_optional: Some(String::new()),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            device: Some(UpdateDevice {
                capabilities: Some(capabilities.clone()),
                info: Some(DeviceInfo {
                    device_id: Some(device_id.to_string()),
                    type_: Some(device_type),
                    title: Some(title.to_string()),
                    app_name: Some(app_name.to_string()),
                    ..Default::default()
                }),
                volume_info: Some(DeviceVolume::default()),
                ..Default::default()
            }),
            is_currently_active: Some(false),
            ..Default::default()
        }),
        rid: Some(request_id()),
        player_action_timestamp_ms: Some(0),
        ..Default::default()
    }
}

/// What a device is playing and which roles it takes, as it publishes itself
/// to the session.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaybackSnapshot {
    /// `true` while the device is paused.
    pub paused: bool,
    /// Position at the moment of the snapshot.
    pub position_ms: i64,
    /// Length of the current track, `0` when unknown.
    pub duration_ms: i64,
    /// Volume in `[0.0, 1.0]`.
    pub volume: f64,
    /// Index of the current track in `playables`, `-1` when nothing is queued.
    pub index: i32,
    /// The queue, current track included.
    pub playables: Vec<Playable>,
    /// Roles this device takes. A player-only client must not claim
    /// `can_be_remote_controller`.
    pub capabilities: DeviceCapabilities,
    /// Whether this frame takes the activity from other devices.
    pub interception: PutYnisonStateRequestActivityInterceptionType,
}

/// Publishes this device as a player: its queue, status and volume.
///
/// ### Arguments
/// * `device_id` - The identifier of this client.
/// * `title` - The device title other clients see.
/// * `app_name` - The application name reported with the device.
/// * `device_type` - The kind of device this client pretends to be.
/// * `playback` - The queue and status to publish.
///
/// ### Returns
/// * `PutYnisonStateRequest` - The full state request.
pub fn player_state_request(
    device_id: &str,
    title: &str,
    app_name: &str,
    device_type: DeviceType,
    playback: &PlaybackSnapshot,
) -> PutYnisonStateRequest {
    // The hub rejects a frame that claims playback with nothing queued
    // ("Player is not paused, but queue is probably empty") and kills the
    // session, so an empty queue always means paused.
    let has_queue = (0..playback.playables.len() as i32).contains(&playback.index);
    let paused = playback.paused || !has_queue;
    // The hub ends the session when a player reports progress past the track
    // end, so clamp the reported position like `utils::current_progress_ms`.
    let position_ms = if playback.duration_ms > 0 {
        playback.position_ms.clamp(0, playback.duration_ms)
    } else {
        playback.position_ms.max(0)
    };

    let mut request = wrap(PutYnisonStateRequest {
        update_full_state: Some(UpdateFullState {
            player_state: Some(PlayerState {
                status: Some(PlayingStatus {
                    progress_ms: Some(position_ms),
                    duration_ms: Some(playback.duration_ms),
                    paused: Some(paused),
                    playback_speed: Some(1.0),
                    version: Some(new_version(device_id)),
                }),
                player_queue: Some(PlayerQueue {
                    current_playable_index: Some(if has_queue { playback.index } else { -1 }),
                    playable_list: playback.playables.clone(),
                    options: Some(PlayerStateOptions {
                        repeat_mode: Some(PlayerStateOptionsRepeatMode::None),
                    }),
                    version: Some(new_version(device_id)),
                    entity_id: Some(String::new()),
                    entity_type: Some(PlayerQueueEntityType::Various),
                    entity_context: Some(PlayerQueueEntityContext::BasedOnEntityByDefault),
                    from_optional: Some(String::new()),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            is_currently_active: Some(!paused),
            device: Some(UpdateDevice {
                capabilities: Some(playback.capabilities.clone()),
                info: Some(DeviceInfo {
                    device_id: Some(device_id.to_string()),
                    type_: Some(device_type),
                    title: Some(title.to_string()),
                    app_name: Some(app_name.to_string()),
                    ..Default::default()
                }),
                volume_info: Some(DeviceVolume {
                    volume: Some(playback.volume.clamp(0.0, 1.0)),
                    version: Some(new_version(device_id)),
                }),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    });

    // The hub only makes a device active if it asks for it; otherwise another
    // device already playing keeps the activity. An empty queue never takes it.
    if has_queue
        && playback.interception
            != PutYnisonStateRequestActivityInterceptionType::DoNotInterceptByDefault
    {
        request.activity_interception_type = Some(playback.interception);
    }
    request
}

/// Switches playback to another device of the session.
///
/// ### Arguments
/// * `device_id` - The device that should play; `None` releases the activity.
///
/// ### Returns
/// * `PutYnisonStateRequest` - The request changing the active device.
pub fn set_active_device_request(device_id: Option<&str>) -> PutYnisonStateRequest {
    wrap(PutYnisonStateRequest {
        update_active_device: Some(UpdateActiveDevice {
            device_id_optional: device_id.map(str::to_string),
        }),
        ..Default::default()
    })
}

/// Pauses or resumes playback on the active device.
///
/// ### Arguments
/// * `device_id` - The identifier of this client.
/// * `status` - The current playing status.
/// * `paused` - Whether playback should be paused.
///
/// ### Returns
/// * `PutYnisonStateRequest` - The request updating the playing status.
pub fn set_paused_request(
    device_id: &str,
    status: &PlayingStatus,
    paused: bool,
) -> PutYnisonStateRequest {
    let speed = status.playback_speed.filter(|speed| *speed != 0.0);
    wrap(PutYnisonStateRequest {
        update_playing_status: Some(UpdatePlayingStatus {
            playing_status: Some(PlayingStatus {
                progress_ms: Some(utils::current_progress_ms(status, None)),
                duration_ms: status.duration_ms,
                paused: Some(paused),
                playback_speed: speed.or(Some(1.0)),
                version: Some(new_version(device_id)),
            }),
        }),
        ..Default::default()
    })
}

/// Moves the queue by `delta` positions in playback order (shuffle aware).
///
/// ### Arguments
/// * `device_id` - The identifier of this client.
/// * `state` - The current player state.
/// * `delta` - The offset in playback order.
///
/// ### Returns
/// * `Result<PutYnisonStateRequest, YnisonError>` - The request updating the queue, or an error if there is no track in that direction.
pub fn change_track_request(
    device_id: &str,
    state: &PlayerState,
    delta: i32,
) -> Result<PutYnisonStateRequest, YnisonError> {
    let queue = state.player_queue.as_ref().ok_or(YnisonError::NoState)?;
    let index = utils::neighbour_index(queue, delta).ok_or(YnisonError::QueueBoundary)?;
    let status = state.status.as_ref();

    let mut queue = queue.clone();
    queue.current_playable_index = Some(index);
    queue.version = Some(new_version(device_id));

    Ok(wrap(PutYnisonStateRequest {
        update_player_state: Some(UpdatePlayerState {
            player_state: Some(PlayerState {
                status: Some(PlayingStatus {
                    progress_ms: Some(0),
                    duration_ms: Some(0),
                    paused: status.and_then(|status| status.paused),
                    playback_speed: status
                        .and_then(|status| status.playback_speed)
                        .filter(|speed| *speed != 0.0)
                        .or(Some(1.0)),
                    version: Some(new_version(device_id)),
                }),
                player_queue: Some(queue),
                ..Default::default()
            }),
        }),
        ..Default::default()
    }))
}

/// Sets the volume of a device.
///
/// ### Arguments
/// * `device_id` - The identifier of this client.
/// * `target_device_id` - The device to control.
/// * `volume` - The volume, clamped to `[0.0, 1.0]`.
///
/// ### Returns
/// * `PutYnisonStateRequest` - The request updating the volume.
pub fn set_volume_request(
    device_id: &str,
    target_device_id: &str,
    volume: f64,
) -> PutYnisonStateRequest {
    wrap(PutYnisonStateRequest {
        update_volume_info: Some(UpdateVolumeInfo {
            device_id: Some(target_device_id.to_string()),
            volume_info: Some(DeviceVolume {
                volume: Some(volume.clamp(0.0, 1.0)),
                version: Some(new_version(device_id)),
            }),
        }),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The id is built in one pass; keep the 8-4-4-4-12 UUID shape and its version.
    #[test]
    fn request_id_keeps_uuid_shape() {
        let id = request_id();
        assert_eq!(id.len(), 36);
        let dashes: Vec<usize> = id.match_indices('-').map(|(i, _)| i).collect();
        assert_eq!(dashes, vec![8, 13, 18, 23]);
        assert_eq!(id.as_bytes()[14], b'4');
        assert!(id.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit()));
        assert_ne!(request_id(), id);
    }
}
