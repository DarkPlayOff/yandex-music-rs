//! Ynison — the shared player session of a Yandex Music account.
//!
//! The protocol is proto3 JSON over two WebSockets: a redirect service that hands out
//! a host and a ticket, and the state service that streams the live player state and
//! accepts commands (pause, next track, volume). Requires the `ynison` feature.
//!
//! # Player and remote control
//!
//! A client can take both roles, and which one it claims is its own choice:
//! [`YnisonClientBuilder::capabilities`] sets `can_be_player` and
//! `can_be_remote_controller`. The official desktop client is a player only,
//! the mobile client is both.
//!
//! * A **player** publishes its own queue and status with
//!   [`messages::player_state_request`], which makes its device visible and
//!   controllable from other devices.
//! * A **remote controller** drives whichever device is active: [`pause`],
//!   [`resume`], [`next_track`], [`previous_track`], [`set_volume`],
//!   [`set_active_device`].
//!
//! There is no "play this track" request in the protocol: choosing media is a
//! separate API ([`crate::api::rotor`] and friends), the session only shares the
//! player state around.
//!
//! [`pause`]: YnisonClient::pause
//! [`resume`]: YnisonClient::resume
//! [`next_track`]: YnisonClient::next_track
//! [`previous_track`]: YnisonClient::previous_track
//! [`set_volume`]: YnisonClient::set_volume
//! [`set_active_device`]: YnisonClient::set_active_device
//!
//! ```no_run
//! # async fn run() -> Result<(), yandex_music::ynison::YnisonError> {
//! use yandex_music::ynison::YnisonClient;
//!
//! let client = YnisonClient::new("your-oauth-token");
//! client.connect().await?;
//!
//! if let Some(now) = client.now_playing() {
//!     println!("{:?} at {} ms", now.track.title, now.progress_ms);
//! }
//! client.pause().await?;
//! # Ok(())
//! # }
//! ```

mod client;
mod error;
pub mod messages;
pub mod model;
mod now_playing;
pub mod utils;

pub use client::{YnisonClient, YnisonClientBuilder};
pub use error::{ServerError, YnisonError};
pub use model::*;
pub use now_playing::NowPlaying;

/// `i64` as a proto3 JSON string, accepting a plain number on the way in.
mod int64 {
    use serde::{de, Deserialize, Deserializer, Serializer};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        String(String),
        Number(i64),
    }

    pub fn serialize<S: Serializer>(value: &Option<i64>, serializer: S) -> Result<S::Ok, S::Error> {
        match value {
            Some(value) => serializer.serialize_some(&value.to_string()),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<i64>, D::Error> {
        match Option::<Raw>::deserialize(deserializer)? {
            Some(Raw::Number(value)) => Ok(Some(value)),
            Some(Raw::String(value)) => value.parse().map(Some).map_err(de::Error::custom),
            None => Ok(None),
        }
    }
}
