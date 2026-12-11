pub mod create_session;
pub mod get_all_stations;
pub mod get_session_tracks;
pub mod get_station;
pub mod get_station_account_status;
pub mod get_station_tracks;
pub mod get_stations_dashboard;
pub mod send_station_feedback;

/// Header the official clients send on rotor session requests to ask for
/// fewer AI-generated tracks ("Меньше ИИ-музыки").
pub(crate) fn ai_content_reduction_headers(enabled: bool) -> Option<reqwest::header::HeaderMap> {
    if !enabled {
        return None;
    }
    let mut headers = reqwest::header::HeaderMap::with_capacity(1);
    headers.insert(
        "X-Yandex-Music-AI-Content-Rate",
        reqwest::header::HeaderValue::from_static("reduced"),
    );
    Some(headers)
}
