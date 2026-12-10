use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
use base64::Engine;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use std::{fmt::Display, time::SystemTime};

pub const SIGN_KEY: &str = "p93jhgh689SBReK6ghtw62";

pub fn create_sign(track_id: &str) -> (u64, String) {
    let timestamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let mut mac = Hmac::<Sha256>::new_from_slice(SIGN_KEY.as_bytes()).unwrap();
    let data = format!("{track_id}{timestamp}");
    mac.update(data.as_bytes());
    let hmac = mac.finalize();
    let sign = url_encode(STANDARD.encode(hmac.into_bytes()));

    (timestamp, sign)
}

pub fn create_file_info_sign(
    track_id: &str,
    quality: &str,
    codec: &str,
    transport: &str,
) -> (String, String) {
    let timestamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        .to_string();

    let sign_str = format!("{}{}{}{}{}", timestamp, track_id, quality, codec, transport);

    let mut mac = Hmac::<Sha256>::new_from_slice(SIGN_KEY.as_bytes()).unwrap();
    mac.update(sign_str.as_bytes());
    let sign = STANDARD_NO_PAD.encode(mac.finalize().into_bytes());

    (timestamp, sign)
}

pub fn create_file_info_batch_sign(
    track_ids: &str,
    quality: &str,
    codec: &str,
    transport: &str,
) -> (String, String) {
    let timestamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        .to_string();

    let sign_str = format!(
        "{}{}{}{}{}",
        timestamp, track_ids, quality, codec, transport
    );

    let mut mac = Hmac::<Sha256>::new_from_slice(SIGN_KEY.as_bytes()).unwrap();
    mac.update(sign_str.as_bytes());
    let sign = STANDARD_NO_PAD.encode(mac.finalize().into_bytes());

    (timestamp, sign)
}

pub(crate) fn url_encode(input: String) -> String {
    let mut output = String::with_capacity(input.len() * 3);
    const HEX: &[u8; 16] = b"0123456789ABCDEF";

    for b in input.into_bytes() {
        match b {
            b'-' | b'_' | b'.' | b'~' | b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => {
                output.push(b as char)
            }
            _ => {
                output.push('%');
                output.push(HEX[(b >> 4) as usize] as char);
                output.push(HEX[(b & 0x0F) as usize] as char);
            }
        }
    }

    output
}

pub(crate) trait JoinDisplay {
    fn delimited(&self, delimiter: &str) -> String;
    fn concatenated(&self) -> String;
}

impl<T: Display> JoinDisplay for [T] {
    fn delimited(&self, delimiter: &str) -> String {
        use std::fmt::Write;

        let mut result = String::new();
        for (i, item) in self.iter().enumerate() {
            if i != 0 {
                result.push_str(delimiter);
            }
            let _ = write!(result, "{item}");
        }
        result
    }

    fn concatenated(&self) -> String {
        use std::fmt::Write;

        let mut result = String::new();
        for item in self.iter() {
            let _ = write!(result, "{item}");
        }
        result
    }
}

impl<T: Display> JoinDisplay for Vec<T> {
    fn delimited(&self, delimiter: &str) -> String {
        self.as_slice().delimited(delimiter)
    }

    fn concatenated(&self) -> String {
        self.as_slice().concatenated()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joined_lists_match_join_semantics() {
        let items = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        assert_eq!(items.delimited(","), "a,b,c");
        assert_eq!(items.concatenated(), "abc");
    }

    /// The sign used to drop the base64 padding; `STANDARD_NO_PAD` gives the same
    /// 43 characters without building and truncating a padded string.
    #[test]
    fn file_info_sign_is_unpadded_base64() {
        let (_, sign) = create_file_info_sign("1", "lossless", "flacmp3", "raw");
        assert_eq!(sign.len(), 43);
        assert!(!sign.contains('='));
    }
}
