# yandex-music-rs [![crates badge]][crates.io] [![docs badge]][docs.rs]
[crates badge]: https://img.shields.io/crates/v/yandex-music
[crates.io]: https://crates.io/crates/yandex-music
[docs badge]: https://img.shields.io/badge/docs.rs-rustdoc-green
[docs.rs]: https://docs.rs/yandex-music

A wrapper around the [Yandex Music API](https://music.yandex.ru) in Rust. Made exclusively for educational purposes only. Not affiliated with Yandex in any way.

## Installation

```bash
cargo add yandex-music
```

The `ynison` feature adds remote control of the player state (pause, next/previous track,
volume) over the WebSocket protocol used by the web player:

```bash
cargo add yandex-music --features ynison
```

It takes part in the account's shared player session: a device can publish its own
queue and status (player) and drive whichever device is active (remote controller),
and `capabilities` picks the roles. Choosing media stays a separate API, the session
only shares player state. See `examples/ynison.rs` for a runnable CLI:

```bash
cargo run --features ynison --example ynison
```

## Usage

```rust
use yandex_music::YandexMusicClient;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
	// Replace "TOKEN" with your Yandex Music access token
	let client = YandexMusicClient::builder("TOKEN").build()?;

	// Example usage
	let status = client.get_account_status().await?;
	println!("Account status: {status:?}");

	Ok(())
}
```

> [!NOTE]
> You may also want to take a look at [yamusic](https://github.com/yamusic/yamusic).

## Acknowledgements
- https://github.com/acherkashin/yandex-music-open-api
- https://github.com/MarshalX/yandex-music-api