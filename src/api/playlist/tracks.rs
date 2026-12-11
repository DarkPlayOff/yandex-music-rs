use crate::{
    api::track::get_tracks::GetTracksOptions,
    error::ClientError,
    model::{
        playlist::PlaylistTracks,
        track::{PartialTrack, Track},
    },
    YandexMusicClient,
};

/// The API's batch limit for `tracks`.
const TRACKS_CHUNK: usize = 50;

impl YandexMusicClient {
    /// Full track models for a playlist's track list.
    ///
    /// Partial lists are fetched in sequential chunks of [`TRACKS_CHUNK`],
    /// each with the shared retry policy. Best effort: a chunk that still fails
    /// after the retries is skipped so the rest of the playlist stays usable.
    pub async fn get_playlist_tracks(
        &self,
        tracks: PlaylistTracks,
    ) -> Result<Vec<Track>, ClientError> {
        match tracks {
            PlaylistTracks::Full(tracks) => Ok(tracks),
            PlaylistTracks::WithInfo(tracks) => {
                Ok(tracks.into_iter().map(|track| track.track).collect())
            }
            PlaylistTracks::Partial(partial) => Ok(self.fetch_partial_tracks(partial).await),
        }
    }

    async fn fetch_partial_tracks(&self, partial: Vec<PartialTrack>) -> Vec<Track> {
        let mut fetched = Vec::with_capacity(partial.len());
        for chunk in partial.chunks(TRACKS_CHUNK) {
            let ids: Vec<String> = chunk.iter().map(|track| track.id.clone()).collect();
            let options = GetTracksOptions::new(ids);
            if let Ok(tracks) = crate::client::retry::with_retry(|| self.get_tracks(&options)).await
            {
                fetched.extend(tracks);
            }
        }
        fetched
    }
}
