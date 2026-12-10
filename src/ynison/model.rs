//! Models of the Ynison player-state protocol (proto3 JSON over WebSocket).
//!
//! The service speaks `snake_case` field names (the same as the official desktop
//! client), with `int64` values as strings; unknown fields are ignored and unknown
//! enum values map to [`Unknown`](DeviceType::Unknown) instead of failing the frame.

// TODO: trim the protocol models the builders and helpers never use (wave queue
// options, video clip info, session params). Serde ignores unknown fields, so
// removing them is safe once the public API settles.

use serde::{Deserialize, Serialize};

use super::int64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DeviceType {
    #[default]
    #[serde(rename = "UNSPECIFIED")]
    Unspecified,
    #[serde(rename = "WEB")]
    Web,
    #[serde(rename = "ANDROID")]
    Android,
    #[serde(rename = "IOS")]
    Ios,
    #[serde(rename = "SMART_SPEAKER")]
    SmartSpeaker,
    #[serde(rename = "WEB_TV")]
    WebTv,
    #[serde(rename = "ANDROID_TV")]
    AndroidTv,
    #[serde(rename = "APPLE_TV")]
    AppleTv,
    #[serde(rename = "ANDROID_WEAR")]
    AndroidWear,
    #[serde(rename = "WEB_DESKTOP")]
    WebDesktop,
    /// A value this client does not know about yet.
    #[serde(other)]
    Unknown,
}

impl DeviceType {
    /// Returns the name used on the wire, so a UI can pick an icon per kind.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `&'static str` - The proto enum name.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Unspecified => "UNSPECIFIED",
            Self::Web => "WEB",
            Self::Android => "ANDROID",
            Self::Ios => "IOS",
            Self::SmartSpeaker => "SMART_SPEAKER",
            Self::WebTv => "WEB_TV",
            Self::AndroidTv => "ANDROID_TV",
            Self::AppleTv => "APPLE_TV",
            Self::AndroidWear => "ANDROID_WEAR",
            Self::WebDesktop => "WEB_DESKTOP",
            Self::Unknown => "UNKNOWN",
        }
    }

    /// Returns the numeric value used on the wire and in the `Ynison-Device-Info` header.
    ///
    /// ### Arguments
    ///
    /// ### Returns
    /// * `u32` - The proto enum value.
    pub fn as_u32(&self) -> u32 {
        match self {
            Self::Unspecified | Self::Unknown => 0,
            Self::Web => 1,
            Self::Android => 2,
            Self::Ios => 3,
            Self::SmartSpeaker => 4,
            Self::WebTv => 5,
            Self::AndroidTv => 6,
            Self::AppleTv => 7,
            Self::AndroidWear => 8,
            Self::WebDesktop => 9,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PlayablePlayableType {
    #[default]
    #[serde(rename = "UNSPECIFIED")]
    Unspecified,
    #[serde(rename = "TRACK")]
    Track,
    #[serde(rename = "LOCAL_TRACK")]
    LocalTrack,
    #[serde(rename = "INFINITE")]
    Infinite,
    #[serde(rename = "VIDEO_CLIP")]
    VideoClip,
    /// A value this client does not know about yet.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PlayerQueueEntityContext {
    #[default]
    #[serde(rename = "BASED_ON_ENTITY_BY_DEFAULT")]
    BasedOnEntityByDefault,
    #[serde(rename = "USER_TRACKS")]
    UserTracks,
    #[serde(rename = "DOWNLOADED_TRACKS")]
    DownloadedTracks,
    #[serde(rename = "SEARCH")]
    Search,
    #[serde(rename = "MUSIC_HISTORY")]
    MusicHistory,
    #[serde(rename = "MUSIC_HISTORY_SEARCH")]
    MusicHistorySearch,
    #[serde(rename = "ARTIST_MY_COLLECTION")]
    ArtistMyCollection,
    #[serde(rename = "ARTIST_FAMILIAR_FROM_WAVE")]
    ArtistFamiliarFromWave,
    /// A value this client does not know about yet.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PlayerQueueEntityType {
    #[default]
    #[serde(rename = "UNSPECIFIED")]
    Unspecified,
    #[serde(rename = "ARTIST")]
    Artist,
    #[serde(rename = "PLAYLIST")]
    Playlist,
    #[serde(rename = "ALBUM")]
    Album,
    #[serde(rename = "RADIO")]
    Radio,
    #[serde(rename = "VARIOUS")]
    Various,
    #[serde(rename = "GENERATIVE")]
    Generative,
    #[serde(rename = "FM_RADIO")]
    FmRadio,
    #[serde(rename = "VIDEO_WAVE")]
    VideoWave,
    #[serde(rename = "LOCAL_TRACKS")]
    LocalTracks,
    /// A value this client does not know about yet.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PlayerQueueInjectPlayablePlayableType {
    #[default]
    #[serde(rename = "UNSPECIFIED")]
    Unspecified,
    #[serde(rename = "ALICE_SHOT")]
    AliceShot,
    #[serde(rename = "AD")]
    Ad,
    #[serde(rename = "PREROLL")]
    Preroll,
    /// A value this client does not know about yet.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PlayerQueueQueueWaveQueueEntityOptionsWaveSourceSourceType {
    #[default]
    #[serde(rename = "ONLINE_BY_DEFAULT")]
    OnlineByDefault,
    #[serde(rename = "OFFLINE")]
    Offline,
    /// A value this client does not know about yet.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PlayerStateOptionsRepeatMode {
    #[default]
    #[serde(rename = "UNSPECIFIED")]
    Unspecified,
    #[serde(rename = "NONE")]
    None,
    #[serde(rename = "ONE")]
    One,
    #[serde(rename = "ALL")]
    All,
    /// A value this client does not know about yet.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PutYnisonStateRequestActivityInterceptionType {
    #[default]
    #[serde(rename = "DO_NOT_INTERCEPT_BY_DEFAULT")]
    DoNotInterceptByDefault,
    #[serde(rename = "INTERCEPT_IF_NO_ONE_ACTIVE")]
    InterceptIfNoOneActive,
    #[serde(rename = "INTERCEPT_EAGER")]
    InterceptEager,
    /// A value this client does not know about yet.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum VideoClipInfoRecommendationType {
    #[default]
    #[serde(rename = "UNSPECIFIED")]
    Unspecified,
    #[serde(rename = "RECOMMENDED")]
    Recommended,
    #[serde(rename = "ON_DEMAND")]
    OnDemand,
    #[serde(rename = "SEARCH")]
    Search,
    #[serde(rename = "ARTIST")]
    Artist,
    #[serde(rename = "OWN")]
    Own,
    #[serde(rename = "EDITORIAL_CHOICE")]
    EditorialChoice,
    /// A value this client does not know about yet.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Device {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub info: Option<DeviceInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<DeviceCapabilities>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<Session>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_offline: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume_info: Option<DeviceVolume>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DeviceCapabilities {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_be_player: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_be_remote_controller: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume_granularity: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DeviceInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub type_: Option<DeviceType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_version: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DeviceVolume {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<UpdateVersion>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Playable {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playable_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album_id_optional: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playable_type: Option<PlayablePlayableType>,
    #[serde(rename = "from", default, skip_serializing_if = "Option::is_none")]
    pub from_: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_url_optional: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_clip_info: Option<VideoClipInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_info: Option<TrackInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub navigation_id_optional: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playback_action_id_optional: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueue {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_type: Option<PlayerQueueEntityType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue: Option<PlayerQueueQueue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_playable_index: Option<i32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub playable_list: Vec<Playable>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<PlayerStateOptions>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<UpdateVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shuffle_optional: Option<Shuffle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_context: Option<PlayerQueueEntityContext>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_optional: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_entity_optional: Option<PlayerQueueInitialEntity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adding_options_optional: Option<PlayerQueuePlayerQueueOptions>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub navigation_id_optional: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter_optional: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playback_action_id_optional: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueInitialEntity {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_type: Option<PlayerQueueEntityType>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueInject {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playing_status: Option<PlayingStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playable: Option<PlayerQueueInjectPlayable>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<UpdateVersion>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueInjectPlayable {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playable_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playable_type: Option<PlayerQueueInjectPlayablePlayableType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueuePlayerQueueOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radio_options: Option<PlayerQueuePlayerQueueOptionsRadioOptions>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueuePlayerQueueOptionsRadioOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueQueue {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wave_queue: Option<PlayerQueueQueueWaveQueue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generative_queue: Option<PlayerQueueQueueGenerativeQueue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fm_radio_queue: Option<PlayerQueueQueueFmRadioQueue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_wave_queue: Option<PlayerQueueQueueVideoWaveQueue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_tracks_queue: Option<PlayerQueueQueueLocalTracksQueue>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueQueueFmRadioQueue {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueQueueGenerativeQueue {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueQueueLocalTracksQueue {}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueQueueVideoWaveQueue {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueQueueWaveQueue {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recommended_playable_list: Vec<Playable>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_playable_index: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_options: Option<PlayerQueueQueueWaveQueueEntityOptions>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub navigation_id_optional: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playback_action_id_optional: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueQueueWaveQueueEntityOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wave_entity_optional: Option<PlayerQueueQueueWaveQueueEntityOptionsWaveSession>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub track_sources: Vec<PlayerQueueQueueWaveQueueEntityOptionsTrackSourceWithKey>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueQueueWaveQueueEntityOptionsAlbumId {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueQueueWaveQueueEntityOptionsArtistId {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueQueueWaveQueueEntityOptionsPhonotekaSource {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist_id: Option<PlayerQueueQueueWaveQueueEntityOptionsArtistId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playlist_id: Option<PlayerQueueQueueWaveQueueEntityOptionsPlaylistId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album_id: Option<PlayerQueueQueueWaveQueueEntityOptionsAlbumId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_context: Option<PlayerQueueEntityContext>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueQueueWaveQueueEntityOptionsPlaylistId {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter_optional: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueQueueWaveQueueEntityOptionsTrackSourceWithKey {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wave_source: Option<PlayerQueueQueueWaveQueueEntityOptionsWaveSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phonoteka_source: Option<PlayerQueueQueueWaveQueueEntityOptionsPhonotekaSource>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueQueueWaveQueueEntityOptionsWaveSession {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerQueueQueueWaveQueueEntityOptionsWaveSource {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_type: Option<PlayerQueueQueueWaveQueueEntityOptionsWaveSourceSourceType>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<PlayingStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_queue: Option<PlayerQueue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_queue_inject_optional: Option<PlayerQueueInject>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerStateOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat_mode: Option<PlayerStateOptionsRepeatMode>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayingStatus {
    #[serde(default, skip_serializing_if = "Option::is_none", with = "int64")]
    pub progress_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "int64")]
    pub duration_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playback_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<UpdateVersion>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PutYnisonStateRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_full_state: Option<UpdateFullState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_active_device: Option<UpdateActiveDevice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_playing_status: Option<UpdatePlayingStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_player_state: Option<UpdatePlayerState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_volume: Option<UpdateVolume>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_player_queue_inject: Option<UpdatePlayerQueueInject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_session_params: Option<UpdateSessionParams>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_volume_info: Option<UpdateVolumeInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_state_from_eov: Option<SyncStateFromEOV>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "int64")]
    pub player_action_timestamp_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity_interception_type: Option<PutYnisonStateRequestActivityInterceptionType>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PutYnisonStateResponse {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_state: Option<PlayerState>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<Device>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_device_id_optional: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "int64")]
    pub timestamp_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rid: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Session {
    #[serde(default, skip_serializing_if = "Option::is_none", with = "int64")]
    pub id: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Shuffle {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub playable_indices: Vec<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SyncStateFromEOV {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actual_queue_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TrackInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_source_key: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch_id_optional: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdateActiveDevice {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id_optional: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdateDevice {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub info: Option<DeviceInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<DeviceCapabilities>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume_info: Option<DeviceVolume>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdateFullState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_state: Option<PlayerState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_currently_active: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<UpdateDevice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_state_from_eov_optional: Option<SyncStateFromEOV>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdatePlayerQueueInject {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_queue_inject: Option<PlayerQueueInject>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdatePlayerState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_state: Option<PlayerState>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdatePlayingStatus {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playing_status: Option<PlayingStatus>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdateSessionParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mute_events_if_passive: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdateVersion {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "int64")]
    pub version: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "int64")]
    pub timestamp_ms: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdateVolume {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdateVolumeInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume_info: Option<DeviceVolume>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VideoClipInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recommendation_type: Option<VideoClipInfoRecommendationType>,
}

/// Response of the redirect service: where to connect and with which ticket.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RedirectResponse {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redirect_ticket: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "int64")]
    pub session_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_alive_params: Option<KeepAliveParams>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KeepAliveParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_alive_time_seconds: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_alive_timeout_seconds: Option<i32>,
}
