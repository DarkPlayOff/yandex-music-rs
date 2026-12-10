//! Read helpers over the Ynison state.

use super::model::*;

/// Returns the track the queue is currently on.
///
/// ### Arguments
/// * `state` - The state frame to read.
///
/// ### Returns
/// * `Option<&Playable>` - The current track, if any.
pub fn current_playable(state: &PutYnisonStateResponse) -> Option<&Playable> {
    let queue = state.player_state.as_ref()?.player_queue.as_ref()?;
    let index = usize::try_from(queue.current_playable_index?).ok()?;
    queue.playable_list.get(index)
}

/// Returns the device that is currently playing, if any.
///
/// ### Arguments
/// * `state` - The state frame to read.
///
/// ### Returns
/// * `Option<&Device>` - The active device, if any.
pub fn active_device(state: &PutYnisonStateResponse) -> Option<&Device> {
    let active_id = state.active_device_id_optional.as_deref()?;
    state.devices.iter().find(|device| {
        device
            .info
            .as_ref()
            .and_then(|info| info.device_id.as_deref())
            == Some(active_id)
    })
}

/// Returns indexes of `playable_list` in playback order: the shuffle order when it covers
/// the whole queue, otherwise the natural order.
///
/// ### Arguments
/// * `queue` - The queue to read.
///
/// ### Returns
/// * `Vec<i32>` - The indexes in playback order.
pub fn playback_order(queue: &PlayerQueue) -> Vec<i32> {
    let total = queue.playable_list.len();
    if let Some(shuffle) = &queue.shuffle_optional {
        if shuffle.playable_indices.len() == total {
            return shuffle
                .playable_indices
                .iter()
                .map(|index| *index as i32)
                .collect();
        }
    }
    (0..total as i32).collect()
}

/// Returns the index of the track `delta` positions away in playback order.
///
/// ### Arguments
/// * `queue` - The queue to read.
/// * `delta` - The offset in playback order.
///
/// ### Returns
/// * `Option<i32>` - The target index, or `None` at a queue boundary.
pub fn neighbour_index(queue: &PlayerQueue, delta: i32) -> Option<i32> {
    let order = playback_order(queue);
    let position = order
        .iter()
        .position(|index| Some(*index) == queue.current_playable_index)?;
    let target = position as i32 + delta;
    usize::try_from(target)
        .ok()
        .and_then(|target| order.get(target))
        .copied()
}

/// Returns the playback position now, not at the moment the state frame was built, clamped
/// to the track duration when it is known.
///
/// ### Arguments
/// * `status` - The playing status to read.
/// * `now_ms` - The current unix time in milliseconds; defaults to the system clock.
///
/// ### Returns
/// * `i64` - The position in milliseconds.
pub fn current_progress_ms(status: &PlayingStatus, now_ms: Option<i64>) -> i64 {
    let mut progress = status.progress_ms.unwrap_or(0);
    let timestamp = status
        .version
        .as_ref()
        .and_then(|version| version.timestamp_ms)
        .unwrap_or(0);

    if status.paused != Some(true) && timestamp > 0 {
        let now = now_ms.unwrap_or_else(super::messages::timestamp_ms);
        let speed = status
            .playback_speed
            .filter(|speed| *speed != 0.0)
            .unwrap_or(1.0);
        progress += ((now - timestamp).max(0) as f64 * speed) as i64;
    }

    match status.duration_ms {
        Some(duration) if duration > 0 => progress.min(duration),
        _ => progress,
    }
}
