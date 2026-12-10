//! Drives the Yandex Music player of another device with the `ynison` feature.
//!
//! ```text
//! set YANDEX_MUSIC_TOKEN=your-oauth-token
//! cargo run --features ynison --example ynison
//! ```
//!
//! Commands: `play`, `pause`, `next`, `prev`, `vol 50`, `quit`.

use std::{
    io::{self, BufRead, Write},
    sync::Arc,
};

use yandex_music::ynison::YnisonClient;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let token = std::env::var("YANDEX_MUSIC_TOKEN")?;
    let client = Arc::new(
        YnisonClient::builder(token)
            .device_title("Rust CLI")
            .build(),
    );

    client.connect().await?;

    let mut states = client.subscribe();
    let watcher = Arc::clone(&client);
    tokio::spawn(async move {
        while states.changed().await.is_ok() {
            let Some(now) = watcher.now_playing() else {
                continue;
            };
            let title = now.track.title.as_deref().unwrap_or("unknown");
            let position = now.progress_ms / 1000;
            println!(
                "\r{}{title} [{position}s] on {}          ",
                if now.paused { "❚❚ " } else { "▶ " },
                now.device.as_deref().unwrap_or("unknown device"),
            );
        }
    });

    println!("Connected. Commands: play, pause, next, prev, vol 50, quit");
    for line in io::stdin().lock().lines() {
        let command = line?.trim().to_string();
        let result = match command.split_once(' ') {
            Some(("vol", value)) => match value.trim().parse::<f64>() {
                Ok(volume) => client.set_volume(volume / 100.0).await,
                Err(_) => {
                    println!("volume must be a percentage, e.g. `vol 50`");
                    continue;
                }
            },
            Some(_) => {
                println!("unknown command: {command}");
                continue;
            }
            None => match command.as_str() {
                "play" => client.resume().await,
                "pause" => client.pause().await,
                "next" => client.next_track().await,
                "prev" => client.previous_track().await,
                "quit" | "exit" => break,
                "" => continue,
                _ => {
                    println!("unknown command: {command}");
                    continue;
                }
            },
        };

        if let Err(error) = result {
            println!("error: {error}");
        }
        io::stdout().flush()?;
    }

    client.disconnect().await;
    Ok(())
}
