//! Live Ynison checks against the real service; skipped when `YANDEX_MUSIC_TOKEN` is unset.
//!
//! Only connection life-cycle and authentication are exercised here, never playback
//! commands: a test must not pause or skip whatever the account is playing right now.
#![cfg(feature = "ynison")]

mod ynison_live {
    use std::time::Duration;

    use yandex_music::ynison::{YnisonClient, YnisonError};

    fn token() -> Option<String> {
        dotenv::dotenv().ok();
        std::env::var("YANDEX_MUSIC_TOKEN")
            .ok()
            .filter(|token| !token.trim().is_empty())
    }

    #[tokio::test]
    async fn connect_and_disconnect_test() {
        let Some(token) = token() else {
            eprintln!("skipped: YANDEX_MUSIC_TOKEN is not set");
            return;
        };

        // A fixed device id keeps parallel runs from displacing each other.
        let client = YnisonClient::builder(token)
            .device_id("ynison-live-connect")
            .device_title("ynison live test")
            .build();

        client.connect().await.unwrap();
        assert!(client.state().is_some(), "no state frame after connect");
        assert!(client.is_running());

        client.disconnect().await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(!client.is_running());
        assert!(client.last_error().is_none());
    }

    #[tokio::test]
    async fn second_connect_is_rejected_test() {
        let Some(token) = token() else {
            eprintln!("skipped: YANDEX_MUSIC_TOKEN is not set");
            return;
        };

        let client = YnisonClient::builder(token)
            .device_id("ynison-live-double")
            .build();

        client.connect().await.unwrap();
        let result = client.connect().await;
        client.disconnect().await;

        assert!(
            matches!(result, Err(YnisonError::AlreadyConnected)),
            "unexpected: {result:?}"
        );
    }

    #[tokio::test]
    async fn partial_frame_keeps_player_state_test() {
        let Some(token) = token() else {
            eprintln!("skipped: YANDEX_MUSIC_TOKEN is not set");
            return;
        };

        let a = YnisonClient::builder(token.clone())
            .device_id("ynison-live-partial-a")
            .device_title("partial a")
            .build();
        a.connect().await.unwrap();
        assert!(a.state().unwrap().player_state.is_some());
        let mut frames = a.subscribe();

        // Another device connecting makes the hub broadcast a frame that may
        // carry only `devices`; the merged state must keep the player state.
        let b = YnisonClient::builder(token)
            .device_id("ynison-live-partial-b")
            .device_title("partial b")
            .build();
        b.connect().await.unwrap();

        let merged = tokio::time::timeout(Duration::from_secs(15), async {
            loop {
                frames.changed().await.unwrap();
                let Some(state) = frames.borrow().clone() else {
                    continue;
                };
                let b_online = state.devices.iter().any(|device| {
                    device
                        .info
                        .as_ref()
                        .and_then(|info| info.device_id.as_deref())
                        == Some("ynison-live-partial-b")
                        && device.is_offline == Some(false)
                });
                if b_online {
                    break state;
                }
            }
        })
        .await
        .expect("no frame listing the second device");

        a.disconnect().await;
        b.disconnect().await;

        assert!(
            merged.player_state.is_some(),
            "a devices-only frame dropped the player state"
        );
    }

    #[tokio::test]
    #[ignore = "hits the real Ynison service; needs network"]
    async fn invalid_token_is_unauthorized_test() {
        let client = YnisonClient::builder("invalid-token")
            .device_id("ynison-live-invalid")
            .build();

        let result = client.connect_with_timeout(Duration::from_secs(15)).await;
        let error = result.unwrap_err();

        assert!(
            matches!(error, YnisonError::Unauthorized),
            "unexpected: {error:?}"
        );
        assert!(error.is_terminal());
    }
}
