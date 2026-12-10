//! Offline checks of the Ynison wire format; no network involved.
#![cfg(feature = "ynison")]

mod ynison {
    use yandex_music::ynison::{
        messages,
        model::{DeviceType, PlayerQueueEntityType, PutYnisonStateResponse},
        utils, YnisonError,
    };

    const DEVICE: &str = "abc123def456";

    fn state(json: &str) -> PutYnisonStateResponse {
        serde_json::from_str(json).expect("frame parses")
    }

    /// A player publishes its queue and marks itself active, so other devices
    /// can see and control it.
    #[test]
    fn player_state_request_publishes_queue() {
        let playback = messages::PlaybackSnapshot {
            paused: false,
            position_ms: 1_500,
            duration_ms: 200_000,
            volume: 0.5,
            index: 0,
            playables: vec![yandex_music::ynison::model::Playable {
                playable_id: Some("track:123".into()),
                title: Some("Track".into()),
                ..Default::default()
            }],
            capabilities: yandex_music::ynison::model::DeviceCapabilities {
                can_be_player: Some(true),
                can_be_remote_controller: Some(true),
                volume_granularity: Some(20),
            },
            interception: yandex_music::ynison::model::
                PutYnisonStateRequestActivityInterceptionType::InterceptIfNoOneActive,
        };
        let request = messages::player_state_request(
            DEVICE,
            "Music Desktop App",
            "Desktop",
            DeviceType::WebDesktop,
            &playback,
        );
        let json = serde_json::to_value(&request).unwrap();
        let full = &json["update_full_state"];

        assert_eq!(full["is_currently_active"], true);
        assert_eq!(full["device"]["capabilities"]["can_be_player"], true);
        assert_eq!(full["device"]["capabilities"]["volume_granularity"], 20);
        assert_eq!(full["device"]["info"]["type"], "WEB_DESKTOP");
        assert_eq!(
            json["activity_interception_type"],
            "INTERCEPT_IF_NO_ONE_ACTIVE"
        );
        assert_eq!(
            full["player_state"]["player_queue"]["current_playable_index"],
            0
        );
        assert_eq!(
            full["player_state"]["player_queue"]["playable_list"][0]["playable_id"],
            "track:123"
        );
        assert_eq!(full["player_state"]["status"]["paused"], false);
        assert_eq!(full["player_state"]["status"]["progress_ms"], "1500");
        assert_eq!(full["player_state"]["status"]["duration_ms"], "200000");
    }

    /// The hub answers an empty queue with playback as a 400 and drops the
    /// session, so such a frame must always say "paused".
    #[test]
    fn empty_queue_is_never_playing() {
        let playback = messages::PlaybackSnapshot {
            paused: false,
            position_ms: 0,
            duration_ms: 0,
            volume: 0.5,
            index: -1,
            playables: Vec::new(),
            capabilities: yandex_music::ynison::model::DeviceCapabilities::default(),
            interception: yandex_music::ynison::model::
                PutYnisonStateRequestActivityInterceptionType::InterceptEager,
        };
        let request = messages::player_state_request(
            DEVICE,
            "Music Desktop App",
            "Desktop",
            DeviceType::WebDesktop,
            &playback,
        );
        let json = serde_json::to_value(&request).unwrap();

        assert_eq!(
            json["update_full_state"]["player_state"]["status"]["paused"],
            true
        );
        assert_eq!(json["update_full_state"]["is_currently_active"], false);
        assert_eq!(
            json["activity_interception_type"],
            "DO_NOT_INTERCEPT_BY_DEFAULT"
        );
    }

    /// Switching the device is a dedicated request, not a state frame.
    #[test]
    fn set_active_device_request_targets_device() {
        let request = messages::set_active_device_request(Some("device-b"));
        let json = serde_json::to_value(&request).unwrap();

        assert_eq!(
            json["update_active_device"]["device_id_optional"],
            "device-b"
        );
        assert!(json.get("update_full_state").is_none() || json["update_full_state"].is_null());
        assert_eq!(
            json["activity_interception_type"],
            "DO_NOT_INTERCEPT_BY_DEFAULT"
        );
    }

    /// Keys and values the reference client sends for the initial full state.
    #[test]
    fn full_state_request_matches_reference_json() {
        let capabilities = yandex_music::ynison::model::DeviceCapabilities {
            can_be_player: Some(true),
            can_be_remote_controller: Some(false),
            volume_granularity: Some(16),
        };
        let request = messages::full_state_request(
            DEVICE,
            "Rust SDK",
            "yandex-music",
            DeviceType::Web,
            &capabilities,
        );
        let json = serde_json::to_value(&request).unwrap();
        let full = &json["update_full_state"];
        let player = &full["player_state"];

        assert_eq!(player["player_queue"]["current_playable_index"], -1);
        assert_eq!(player["player_queue"]["entity_type"], "VARIOUS");
        assert_eq!(
            player["player_queue"]["entity_context"],
            "BASED_ON_ENTITY_BY_DEFAULT"
        );
        assert_eq!(player["player_queue"]["options"]["repeat_mode"], "NONE");
        assert_eq!(player["player_queue"]["from_optional"], "");
        assert_eq!(player["player_queue"]["version"]["device_id"], DEVICE);
        assert!(player["player_queue"]["version"]["version"].is_string());
        assert_eq!(player["status"]["paused"], true);
        assert_eq!(player["status"]["playback_speed"], 1.0);
        assert!(player["status"]["version"]["version"].is_string());
        assert_eq!(full["device"]["info"]["type"], "WEB");
        assert_eq!(full["device"]["info"]["app_name"], "yandex-music");
        assert_eq!(full["device"]["capabilities"]["can_be_player"], true);
        assert_eq!(full["device"]["capabilities"]["volume_granularity"], 16);
        assert!(full["device"]["volume_info"].is_object());

        let rid = json["rid"].as_str().unwrap();
        assert_eq!(rid.len(), 36);
        assert_eq!(rid.matches('-').count(), 4);
    }

    /// A real redirector frame, sanitized: snake_case keys, `session_id` as a string.
    #[test]
    fn redirect_response_uses_wire_snake_case() {
        let redirect: yandex_music::ynison::model::RedirectResponse =
            serde_json::from_str(include_str!("fixtures/ynison_redirect.json")).unwrap();

        assert_eq!(
            redirect.host.as_deref(),
            Some("node.ynison.music.yandex.ru")
        );
        assert!(redirect.redirect_ticket.unwrap().starts_with("jwt:1:"));
        assert!(
            redirect.session_id.is_some_and(|session_id| session_id > 0),
            "session_id must parse from a string"
        );
        let keep_alive = redirect.keep_alive_params.unwrap();
        assert_eq!(keep_alive.keep_alive_time_seconds, Some(60));
        assert_eq!(keep_alive.keep_alive_timeout_seconds, Some(30));
    }

    /// A real full state frame, sanitized: `snake_case` keys throughout.
    #[test]
    fn live_full_state_frame_parses() {
        let state = state(include_str!("fixtures/ynison_state_full.json"));

        assert_eq!(state.devices.len(), 5);
        assert!(state.devices.iter().all(|device| device
            .info
            .as_ref()
            .and_then(|info| info.device_id.as_deref())
            .is_some()));

        let status = state
            .player_state
            .as_ref()
            .unwrap()
            .status
            .as_ref()
            .unwrap();
        assert_eq!(status.progress_ms, Some(0));
        assert_eq!(status.duration_ms, Some(0));
        assert_eq!(status.paused, Some(true));
        assert_eq!(status.playback_speed, Some(1.0));
        assert_eq!(status.version.as_ref().unwrap().timestamp_ms, Some(0));

        let queue = state
            .player_state
            .as_ref()
            .unwrap()
            .player_queue
            .as_ref()
            .unwrap();
        assert_eq!(queue.entity_id.as_deref(), Some("user:onyourwave"));
        assert_eq!(queue.entity_type, Some(PlayerQueueEntityType::Radio));
        assert_eq!(queue.current_playable_index, Some(-1));
        assert!(utils::current_playable(&state).is_none());
    }

    #[test]
    fn device_id_is_deterministic_and_short() {
        let first = messages::generate_device_id("yandex-music-ynison:token");
        assert_eq!(
            first,
            messages::generate_device_id("yandex-music-ynison:token")
        );
        assert_eq!(first.len(), 12);
        assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(first, messages::generate_device_id("other"));
    }

    #[test]
    fn response_frame_round_trips() {
        let state = state(
            r#"{
                "player_state": {
                    "status": {
                        "progress_ms": "1500",
                        "duration_ms": "200000",
                        "paused": true,
                        "playback_speed": 1.0,
                        "version": {"device_id": "d1", "version": "7", "timestamp_ms": "1700000000000"}
                    },
                    "player_queue": {
                        "current_playable_index": 1,
                        "playable_list": [
                            {"playable_id": "1:1", "title": "A"},
                            {"playable_id": "2:2", "title": "B"},
                            {"playable_id": "3:3", "title": "C"}
                        ],
                        "shuffle_optional": {"playable_indices": [2, 0, 1]}
                    }
                },
                "devices": [{"info": {"device_id": "d1", "title": "Phone", "type": "ANDROID"}}],
                "active_device_id_optional": "d1",
                "timestamp_ms": "1700000000123",
                "rid": "frame",
                "unknownFutureField": {"ignored": true}
            }"#,
        );

        let status = state
            .player_state
            .as_ref()
            .unwrap()
            .status
            .as_ref()
            .unwrap();
        assert_eq!(status.progress_ms, Some(1500));
        assert_eq!(
            status.version.as_ref().unwrap().timestamp_ms,
            Some(1_700_000_000_000)
        );
        assert_eq!(state.timestamp_ms, Some(1_700_000_000_123));

        assert_eq!(
            utils::current_playable(&state).unwrap().title.as_deref(),
            Some("B")
        );
        assert_eq!(
            utils::active_device(&state)
                .unwrap()
                .info
                .as_ref()
                .unwrap()
                .title
                .as_deref(),
            Some("Phone")
        );

        let queue = state
            .player_state
            .as_ref()
            .unwrap()
            .player_queue
            .as_ref()
            .unwrap();
        assert_eq!(utils::playback_order(queue), vec![2, 0, 1]);
        assert_eq!(utils::neighbour_index(queue, -1), Some(0));
        assert_eq!(utils::neighbour_index(queue, 1), None);

        // Progress advances from the frame timestamp while playing, and is capped by duration.
        let mut playing = status.clone();
        playing.paused = Some(false);
        assert_eq!(
            utils::current_progress_ms(&playing, Some(1_700_000_002_500)),
            4000
        );
        assert_eq!(
            utils::current_progress_ms(&playing, Some(1_800_000_000_000)),
            200_000
        );
    }

    #[test]
    fn unknown_enum_value_does_not_break_the_frame() {
        let state = state(r#"{"devices": [{"info": {"type": "VACUUM"}}]}"#);
        let device = &state.devices[0];
        assert_eq!(
            device.info.as_ref().unwrap().type_,
            Some(DeviceType::Unknown)
        );
    }

    #[test]
    fn pause_request_recomputes_progress() {
        let status = yandex_music::ynison::model::PlayingStatus {
            progress_ms: Some(1500),
            duration_ms: Some(200_000),
            paused: Some(false),
            playback_speed: Some(1.0),
            version: Some(yandex_music::ynison::model::UpdateVersion {
                device_id: Some("d1".into()),
                version: Some(3),
                timestamp_ms: Some(1_700_000_000_000),
            }),
        };

        let request = messages::set_paused_request(DEVICE, &status, true);
        let json = serde_json::to_value(&request).unwrap();
        let playing = &json["update_playing_status"]["playing_status"];

        assert_eq!(playing["paused"], true);
        assert!(
            playing["progress_ms"]
                .as_str()
                .unwrap()
                .parse::<i64>()
                .unwrap()
                >= 1500
        );
        assert_eq!(playing["playback_speed"], 1.0);
        assert_eq!(playing["version"]["device_id"], DEVICE);
        assert!(json["player_action_timestamp_ms"].is_string());
    }

    /// Fractional playback speed scales progress instead of being truncated to
    /// the integer part (1.5x used to advance at 1x, 0.5x froze).
    #[test]
    fn progress_scales_with_playback_speed() {
        let status = |speed: f64| yandex_music::ynison::model::PlayingStatus {
            progress_ms: Some(1000),
            duration_ms: Some(200_000),
            paused: Some(false),
            playback_speed: Some(speed),
            version: Some(yandex_music::ynison::model::UpdateVersion {
                device_id: Some("d1".into()),
                version: Some(1),
                timestamp_ms: Some(1_000_000),
            }),
        };

        // 2000 ms elapsed: 1000 + 2000 * speed.
        assert_eq!(
            utils::current_progress_ms(&status(1.5), Some(1_002_000)),
            4000
        );
        assert_eq!(
            utils::current_progress_ms(&status(0.5), Some(1_002_000)),
            2000
        );
    }

    /// A position past the track end is clamped, like `current_progress_ms`, so
    /// the hub does not end the session.
    #[test]
    fn snapshot_progress_is_clamped() {
        let playback = messages::PlaybackSnapshot {
            position_ms: 500_000,
            duration_ms: 200_000,
            index: 0,
            playables: vec![yandex_music::ynison::model::Playable {
                playable_id: Some("track:1".into()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let request = messages::player_state_request(
            DEVICE,
            "Music Desktop App",
            "Desktop",
            DeviceType::WebDesktop,
            &playback,
        );
        let json = serde_json::to_value(&request).unwrap();
        let position = json["update_full_state"]["player_state"]["status"]["progress_ms"]
            .as_str()
            .unwrap();
        assert_eq!(position, "200000");
    }

    #[test]
    fn track_change_respects_shuffle_and_bounds() {
        let state = state(
            r#"{
                "player_state": {
                    "status": {"paused": false, "playback_speed": 1.0},
                    "player_queue": {
                        "current_playable_index": 0,
                        "playable_list": [{"playable_id": "1"}, {"playable_id": "2"}, {"playable_id": "3"}],
                        "shuffle_optional": {"playable_indices": [2, 0, 1]}
                    }
                }
            }"#,
        );
        let player_state = state.player_state.unwrap();

        let next = messages::change_track_request(DEVICE, &player_state, 1).unwrap();
        let queue = &serde_json::to_value(&next).unwrap()["update_player_state"]["player_state"]
            ["player_queue"];
        assert_eq!(queue["current_playable_index"], 1);

        let previous = messages::change_track_request(DEVICE, &player_state, -1).unwrap();
        let queue = &serde_json::to_value(&previous).unwrap()["update_player_state"]
            ["player_state"]["player_queue"];
        assert_eq!(queue["current_playable_index"], 2);

        let mut at_last = player_state.clone();
        at_last
            .player_queue
            .as_mut()
            .unwrap()
            .current_playable_index = Some(1);
        assert!(matches!(
            messages::change_track_request(DEVICE, &at_last, 1),
            Err(YnisonError::QueueBoundary)
        ));
    }

    #[test]
    fn volume_is_clamped() {
        let request = messages::set_volume_request(DEVICE, "phone", 1.7);
        let json = serde_json::to_value(&request).unwrap();
        let info = &json["update_volume_info"];
        assert_eq!(info["device_id"], "phone");
        assert_eq!(info["volume_info"]["volume"], 1.0);
    }

    /// An index outside the queue is treated like an empty queue, and the
    /// snapshot volume is clamped like `set_volume_request` does.
    #[test]
    fn snapshot_rejects_bad_index_and_volume() {
        let playback = messages::PlaybackSnapshot {
            paused: false,
            volume: 1.7,
            index: 5,
            playables: vec![yandex_music::ynison::model::Playable {
                playable_id: Some("track:1".into()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let request = messages::player_state_request(
            DEVICE,
            "Music Desktop App",
            "Desktop",
            DeviceType::WebDesktop,
            &playback,
        );
        let json = serde_json::to_value(&request).unwrap();
        let state = &json["update_full_state"];

        assert_eq!(state["player_state"]["status"]["paused"], true);
        assert_eq!(
            state["player_state"]["player_queue"]["current_playable_index"],
            -1
        );
        assert_eq!(state["device"]["volume_info"]["volume"], 1.0);
    }

    /// A `go-away` from the server means "do not come back".
    #[test]
    fn go_away_error_is_terminal() {
        let error = YnisonError::Server {
            error: yandex_music::ynison::ServerError {
                go_away_seconds: Some(60),
                ..Default::default()
            },
        };

        assert!(error.is_terminal());
    }

    #[tokio::test]
    async fn commands_need_a_connection() {
        let client = yandex_music::ynison::YnisonClient::new("token");

        // No frame yet, so there is nothing to control and nothing to send to.
        assert!(client.now_playing().is_none());
        assert!(matches!(client.pause().await, Err(YnisonError::NoState)));
        assert!(matches!(
            client.set_volume(0.5).await,
            Err(YnisonError::NoState)
        ));
        assert!(matches!(
            client.set_volume_on("phone", 0.5).await,
            Err(YnisonError::NotConnected)
        ));
        assert!(!client.is_running());
        assert!(client.subscribe_errors().borrow().is_none());
    }
}
