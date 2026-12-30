//! The current MPRIS player and its basic transport controls.

use std::collections::HashMap;
use std::path::PathBuf;

use zbus::zvariant::OwnedValue;

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PATH: &str = "/org/mpris/MediaPlayer2";
const INTERFACE: &str = "org.mpris.MediaPlayer2.Player";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Previous,
    PlayPause,
    Next,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    pub service: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub art_path: Option<String>,
    pub playing: bool,
    pub can_previous: bool,
    pub can_toggle: bool,
    pub can_next: bool,
}

async fn player_state(connection: &zbus::Connection, service: &str) -> zbus::Result<Option<State>> {
    let proxy = zbus::Proxy::new(connection, service, PATH, INTERFACE).await?;
    let status: String = proxy.get_property("PlaybackStatus").await?;
    if status != "Playing" && status != "Paused" {
        return Ok(None);
    }

    let metadata: HashMap<String, OwnedValue> = proxy.get_property("Metadata").await?;
    let title = metadata_string(&metadata, "xesam:title");
    let artist = metadata_strings(&metadata, "xesam:artist").map(|artists| artists.join(", "));
    let album = metadata_string(&metadata, "xesam:album");
    let art_path = metadata_string(&metadata, "mpris:artUrl").and_then(|uri| art_path(&uri));
    let can_play = capability(&proxy, "CanPlay").await;
    let can_pause = capability(&proxy, "CanPause").await;
    let can_previous = capability(&proxy, "CanGoPrevious").await;
    let can_next = capability(&proxy, "CanGoNext").await;

    Ok(Some(State {
        service: service.to_owned(),
        title,
        artist,
        album,
        art_path,
        playing: status == "Playing",
        can_previous,
        can_toggle: if status == "Playing" {
            can_pause
        } else {
            can_play
        },
        can_next,
    }))
}

async fn capability(proxy: &zbus::Proxy<'_>, property: &str) -> bool {
    match proxy.get_property(property).await {
        Ok(value) => value,
        Err(error) => {
            tracing::debug!(property, %error, "could not read MPRIS capability");
            false
        }
    }
}

fn metadata_string(metadata: &HashMap<String, OwnedValue>, key: &str) -> Option<String> {
    String::try_from(metadata.get(key)?.try_clone().ok()?).ok()
}

fn metadata_strings(metadata: &HashMap<String, OwnedValue>, key: &str) -> Option<Vec<String>> {
    Vec::<String>::try_from(metadata.get(key)?.try_clone().ok()?).ok()
}

fn art_path(uri: &str) -> Option<String> {
    let path = if let Some(path) = uri.strip_prefix("file://") {
        let path = path
            .strip_prefix("localhost/")
            .map_or_else(|| path.to_owned(), |path| format!("/{path}"));
        PathBuf::from(percent_decode(&path)?)
    } else {
        PathBuf::from(uri)
    };
    (path.is_absolute() && path.is_file()).then(|| path.to_string_lossy().into_owned())
}

fn percent_decode(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

pub async fn current(connection: &zbus::Connection) -> zbus::Result<Option<State>> {
    let bus = zbus::fdo::DBusProxy::new(connection).await?;
    let names = bus.list_names().await?;
    let mut paused = None;

    for name in names {
        let service = name.to_string();
        if !service.starts_with(PREFIX) {
            continue;
        }
        match player_state(connection, &service).await {
            Ok(Some(state)) if state.playing => return Ok(Some(state)),
            Ok(Some(state)) => {
                paused.get_or_insert(state);
            }
            Ok(None) => continue,
            Err(error) => {
                tracing::debug!(%service, %error, "could not read MPRIS player");
            }
        };
    }
    Ok(paused)
}

pub async fn control(service: String, command: Command) -> Result<(), String> {
    let connection = zbus::Connection::session()
        .await
        .map_err(|error| error.to_string())?;
    let proxy = zbus::Proxy::new(&connection, service.as_str(), PATH, INTERFACE)
        .await
        .map_err(|error| error.to_string())?;
    let method = match command {
        Command::Previous => "Previous",
        Command::PlayPause => "PlayPause",
        Command::Next => "Next",
    };
    proxy
        .call_method(method, &())
        .await
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_artwork_file_urls() {
        assert_eq!(
            percent_decode("/music/album%20cover.png").as_deref(),
            Some("/music/album cover.png")
        );
        assert_eq!(percent_decode("/music/%GG.png"), None);
    }
}
