use serde::{Deserialize, Serialize};
use thiserror::Error;
use zbus::{Connection, Proxy};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MediaState {
    pub player: Option<String>,
    pub players: Vec<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub artwork_uri: Option<String>,
    pub playback_status: String,
    pub duration_us: i64,
    pub position_us: i64,
    pub can_go_previous: bool,
    pub can_go_next: bool,
    pub can_play: bool,
    pub can_seek: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaCommand {
    Previous,
    Next,
    PlayPause,
    Play,
    Pause,
    Seek { offset_us: i64 },
    SetPosition { position_us: i64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaVariant {
    Card,
    Row,
    Art,
    Disc,
    Pill,
    Orbit,
    Shape,
    Capsule,
}

impl MediaVariant {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "card" => Some(Self::Card),
            "row" => Some(Self::Row),
            "art" => Some(Self::Art),
            "disc" => Some(Self::Disc),
            "pill" => Some(Self::Pill),
            "orbit" => Some(Self::Orbit),
            "shape" => Some(Self::Shape),
            "capsule" => Some(Self::Capsule),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Card => "card",
            Self::Row => "row",
            Self::Art => "art",
            Self::Disc => "disc",
            Self::Pill => "pill",
            Self::Orbit => "orbit",
            Self::Shape => "shape",
            Self::Capsule => "capsule",
        }
    }
}

#[derive(Debug, Error)]
pub enum MprisError {
    #[error("D-Bus unavailable: {0}")]
    Dbus(#[from] zbus::Error),
    #[error("no MPRIS player is available")]
    NoPlayer,
    #[error("player '{0}' is not available")]
    PlayerUnavailable(String),
    #[error("player metadata does not contain a valid MPRIS track ID")]
    MissingTrackId,
    #[error("invalid MPRIS metadata: {0}")]
    InvalidMetadata(String),
}

pub struct MprisBackend {
    connection: Connection,
    selected: Option<String>,
}

impl MprisBackend {
    pub async fn connect() -> Result<Self, MprisError> {
        Ok(Self {
            connection: Connection::session().await?,
            selected: None,
        })
    }

    pub fn select(&mut self, player: Option<String>) {
        self.selected = player;
    }

    pub async fn discover(&mut self) -> Result<Vec<String>, MprisError> {
        let proxy = Proxy::new(
            &self.connection,
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
        )
        .await?;
        let names: Vec<String> = proxy.call("ListNames", &()).await?;
        let mut players: Vec<String> = names
            .into_iter()
            .filter(|name| name.starts_with("org.mpris.MediaPlayer2."))
            .map(|name| {
                name.trim_start_matches("org.mpris.MediaPlayer2.")
                    .to_string()
            })
            .collect();
        players.sort();
        self.selected = self
            .selected
            .take()
            .filter(|selected| players.contains(selected))
            .or_else(|| players.first().cloned());
        Ok(players)
    }

    async fn player_proxy(&self, player: &str) -> Result<Proxy<'_>, MprisError> {
        let destination = format!("org.mpris.MediaPlayer2.{player}");
        Proxy::new(
            &self.connection,
            destination,
            "/org/mpris/MediaPlayer2",
            "org.mpris.MediaPlayer2.Player",
        )
        .await
        .map_err(MprisError::Dbus)
    }

    pub async fn snapshot(&mut self) -> Result<MediaState, MprisError> {
        let players = self.discover().await?;
        let Some(player) = self.selected.clone().or_else(|| players.first().cloned()) else {
            return Ok(MediaState {
                players,
                playback_status: "Stopped".into(),
                error: Some("No MPRIS player available".into()),
                ..Default::default()
            });
        };
        self.selected = Some(player.clone());
        let proxy = match self.player_proxy(&player).await {
            Ok(proxy) => proxy,
            Err(error) => {
                return Ok(MediaState {
                    player: Some(player),
                    players,
                    playback_status: "Stopped".into(),
                    error: Some(error.to_string()),
                    ..Default::default()
                });
            }
        };
        let playback_status = proxy.get_property::<String>("PlaybackStatus").await?;
        let position_us = proxy.get_property::<i64>("Position").await?;
        let metadata_value = proxy
            .get_property::<zbus::zvariant::OwnedValue>("Metadata")
            .await?;
        let metadata = zbus::zvariant::Dict::try_from(metadata_value)
            .map_err(|error| MprisError::InvalidMetadata(error.to_string()))?;

        let string_value = |key: &str| {
            metadata
                .get::<String, String>(&key.to_string())
                .ok()
                .flatten()
        };
        let title = string_value("xesam:title");
        let artist_key = "xesam:artist".to_string();
        let artist_array = metadata
            .get::<String, zbus::zvariant::Array>(&artist_key)
            .ok()
            .flatten();
        let artist = artist_array.and_then(|artists| artists.get::<String>(0).ok().flatten());
        let album = string_value("xesam:album");
        let artwork_uri = string_value("mpris:artUrl");
        let duration_us = metadata
            .get::<String, i64>(&"mpris:length".to_string())
            .ok()
            .flatten()
            .unwrap_or_default();
        Ok(MediaState {
            player: Some(player),
            players,
            title,
            artist,
            album,
            artwork_uri,
            playback_status,
            duration_us,
            position_us,
            can_go_previous: proxy.get_property::<bool>("CanGoPrevious").await?,
            can_go_next: proxy.get_property::<bool>("CanGoNext").await?,
            can_play: proxy.get_property::<bool>("CanPlay").await?,
            can_seek: proxy.get_property::<bool>("CanSeek").await?,
            error: None,
        })
    }

    pub async fn command(&self, command: MediaCommand) -> Result<(), MprisError> {
        let player = self.selected.as_ref().ok_or(MprisError::NoPlayer)?.clone();
        let proxy = self.player_proxy(&player).await?;
        match command {
            MediaCommand::Previous => {
                let _: () = proxy.call("Previous", &()).await?;
            }
            MediaCommand::Next => {
                let _: () = proxy.call("Next", &()).await?;
            }
            MediaCommand::PlayPause => {
                let _: () = proxy.call("PlayPause", &()).await?;
            }
            MediaCommand::Play => {
                let _: () = proxy.call("Play", &()).await?;
            }
            MediaCommand::Pause => {
                let _: () = proxy.call("Pause", &()).await?;
            }
            MediaCommand::Seek { offset_us } => {
                let _: () = proxy.call("Seek", &(offset_us,)).await?;
            }
            MediaCommand::SetPosition { position_us } => {
                let metadata = proxy
                    .get_property::<zbus::zvariant::OwnedValue>("Metadata")
                    .await?;
                let metadata = zbus::zvariant::Dict::try_from(metadata)
                    .map_err(|_| MprisError::MissingTrackId)?;
                let track_id = metadata
                    .get::<String, zbus::zvariant::ObjectPath>(&"mpris:trackid".to_string())
                    .ok()
                    .flatten()
                    .map(zbus::zvariant::OwnedObjectPath::from)
                    .ok_or(MprisError::MissingTrackId)?;
                let _: () = proxy.call("SetPosition", &(track_id, position_us)).await?;
            }
        }
        Ok(())
    }

    pub async fn seek_fraction(&mut self, fraction: f64) -> Result<(), MprisError> {
        let mut state = self.snapshot().await?;
        if state.duration_us <= 0 {
            return Ok(());
        }
        state.position_us = ((fraction.clamp(0.0, 1.0) * state.duration_us as f64) as i64).max(0);
        self.command(MediaCommand::SetPosition {
            position_us: state.position_us,
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_state_defaults_to_missing_player() {
        let state = MediaState::default();
        assert!(state.player.is_none());
        assert!(state.players.is_empty());
        assert_eq!(state.playback_status, "");
    }

    #[test]
    fn seek_is_bounded_by_helper_state() {
        let state = MediaState {
            duration_us: 100,
            position_us: 50,
            ..Default::default()
        };
        let position = (0.25_f64.clamp(0.0, 1.0) * state.duration_us as f64) as i64;
        assert_eq!(position, 25);
    }

    #[test]
    fn all_media_variants_round_trip() {
        for variant in [
            MediaVariant::Card,
            MediaVariant::Row,
            MediaVariant::Art,
            MediaVariant::Disc,
            MediaVariant::Pill,
            MediaVariant::Orbit,
            MediaVariant::Shape,
            MediaVariant::Capsule,
        ] {
            assert_eq!(MediaVariant::parse(variant.id()), Some(variant));
        }
    }
}
