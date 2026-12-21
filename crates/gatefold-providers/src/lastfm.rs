//! Last.fm: what a user plays now, from their scrobbles.
//!
//! Last.fm is a bridge. A music player (or a scrobbler app) sends "now
//! playing" to Last.fm, and Gatefold reads it with `user.getRecentTracks`.
//! Then services with no now-playing API (TIDAL, YouTube Music, Amazon
//! Music, Deezer) can show on the frame.
//!
//! - Login: the Last.fm username, and an API key. A release build can
//!   include a key (`GATEFOLD_LASTFM_API_KEY` at build time). Otherwise the
//!   owner makes a free key at last.fm/api/account/create.
//! - The first recent track has `"@attr": {"nowplaying": "true"}` while it
//!   plays. Last.fm gives no pause state, no progress and no queue.
//! - When Last.fm has no cover, its image is a placeholder star. Gatefold
//!   then shows the typeset cover.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    ArtRef, Field, Input, LinkStep, Linked, MediaItem, MediaKind, Playback, ProviderError,
    ProviderKind, Result, StepResult, field,
};

const API: &str = "https://ws.audioscrobbler.com/2.0/";
const SERVICE: &str = "Last.fm";
/// The image of the Last.fm placeholder star, in each size.
const PLACEHOLDER: &str = "2a96cbd8b46e442fc41c2b86b821562f";
/// A key that a release build includes. Empty: the owner gives a key.
const BUILT_IN_KEY: Option<&str> = option_env!("GATEFOLD_LASTFM_API_KEY");

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub username: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Secret {
    /// Empty: use the key of the build.
    #[serde(default)]
    pub api_key: String,
}

fn built_in_key() -> Option<&'static str> {
    BUILT_IN_KEY.filter(|k| !k.trim().is_empty())
}

pub struct Client {
    http: reqwest::Client,
    settings: Settings,
    secret: Secret,
}

impl Client {
    pub fn new(http: reqwest::Client, settings: Settings, secret: Secret) -> Self {
        Self {
            http,
            settings,
            secret,
        }
    }

    fn key(&self) -> Result<&str> {
        if !self.secret.api_key.is_empty() {
            return Ok(&self.secret.api_key);
        }
        built_in_key().ok_or_else(|| {
            ProviderError::Auth("this Last.fm account has no API key. Link it again".into())
        })
    }

    async fn recent(&self) -> Result<Value> {
        let res = self
            .http
            .get(API)
            .query(&[
                ("method", "user.getrecenttracks"),
                ("user", self.settings.username.as_str()),
                ("api_key", self.key()?),
                ("limit", "1"),
                ("format", "json"),
            ])
            .send()
            .await?;
        let status = res.status();
        // Last.fm sends its errors as JSON, also with HTTP 400 and 403.
        let body: Value = res.json().await.map_err(|e| {
            if status.is_server_error() {
                ProviderError::Network(format!("Last.fm has a problem (HTTP {status})"))
            } else {
                ProviderError::from(e)
            }
        })?;
        if let Some(code) = body.get("error").and_then(Value::as_i64) {
            let msg = body
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("unknown error");
            return Err(api_error(code, msg));
        }
        if !status.is_success() {
            return Err(ProviderError::Network(format!(
                "Last.fm sent HTTP {status}"
            )));
        }
        Ok(body)
    }

    pub async fn poll(&mut self) -> Result<Playback> {
        Ok(now_playing(&self.recent().await?))
    }

    /// Last.fm does not know the queue.
    pub async fn up_next(&mut self) -> Result<Vec<MediaItem>> {
        Ok(Vec::new())
    }

    pub async fn art(&self, art: &ArtRef) -> Result<Vec<u8>> {
        let u = url::Url::parse(&art.0)
            .map_err(|_| ProviderError::Unexpected("bad art address".into()))?;
        if u.scheme() != "https" || !u.host_str().is_some_and(is_lastfm_image_host) {
            return Err(ProviderError::Unexpected(
                "the art is not on the Last.fm image server".into(),
            ));
        }
        // Ask for a larger image first. If that fails, use the image that
        // Last.fm gave.
        if let Some(big) = larger(&u)
            && let Ok(res) = self.http.get(big).send().await
            && res.status().is_success()
        {
            return Ok(res.bytes().await?.to_vec());
        }
        let res = self.http.get(u).send().await?;
        crate::check_status(&res, SERVICE)?;
        Ok(res.bytes().await?.to_vec())
    }
}

fn is_lastfm_image_host(h: &str) -> bool {
    h == "lastfm.freetls.fastly.net"
        || h.ends_with(".lastfm.freetls.fastly.net")
        || h.ends_with(".last.fm")
}

/// The same image at 770 px: `/i/u/300x300/HASH.png` to `/i/u/770x0/HASH.png`.
fn larger(u: &url::Url) -> Option<url::Url> {
    let path = u.path();
    let mut parts: Vec<&str> = path.split('/').collect();
    let size = parts.iter().position(|p| {
        p.split_once('x')
            .is_some_and(|(w, h)| w.parse::<u32>().is_ok() && h.parse::<u32>().is_ok())
    })?;
    parts[size] = "770x0";
    let mut big = u.clone();
    big.set_path(&parts.join("/"));
    (big != *u).then_some(big)
}

fn api_error(code: i64, msg: &str) -> ProviderError {
    match code {
        // Invalid key, suspended key.
        10 | 26 => ProviderError::Auth(
            "Last.fm refused the API key. Copy the API key again from the Last.fm API page".into(),
        ),
        // The user hides their recent listening.
        17 => ProviderError::Auth(
            "Last.fm does not show the recent tracks of this user. In the Last.fm privacy settings, show your recent listening".into(),
        ),
        29 => ProviderError::RateLimited {
            retry_after: std::time::Duration::from_secs(60),
            quota: false,
        },
        // Operation failed, service offline, temporary error.
        8 | 11 | 16 => ProviderError::Network(format!("Last.fm has a problem: {msg}")),
        6 => ProviderError::Auth("Last.fm cannot find this user. Check the username".into()),
        _ => ProviderError::Unexpected(format!("Last.fm sent an error: {msg}")),
    }
}

/// The text of a Last.fm value: `"x"` or `{"#text": "x"}`.
fn text(v: Option<&Value>) -> Option<&str> {
    let v = v?;
    v.as_str()
        .or_else(|| v.get("#text").and_then(Value::as_str))
        .or_else(|| v.get("name").and_then(Value::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// The largest image that is not the placeholder.
fn image(track: &Value) -> Option<ArtRef> {
    let list = track.get("image")?.as_array()?;
    let rank = |s: &str| match s {
        "small" => 1,
        "medium" => 2,
        "large" => 3,
        "extralarge" => 4,
        "mega" => 5,
        _ => 0,
    };
    list.iter()
        .filter_map(|i| {
            let url = text(Some(i))?;
            let size = i.get("size").and_then(Value::as_str).unwrap_or("");
            Some((rank(size), url))
        })
        .filter(|(_, url)| !url.contains(PLACEHOLDER))
        .max_by_key(|(r, _)| *r)
        .map(|(_, url)| ArtRef(url.to_string()))
}

pub(crate) fn now_playing(body: &Value) -> Playback {
    let track = match body.pointer("/recenttracks/track") {
        Some(Value::Array(a)) => a.first(),
        Some(t @ Value::Object(_)) => Some(t),
        _ => None,
    };
    let Some(track) =
        track.filter(|t| t.pointer("/@attr/nowplaying").and_then(Value::as_str) == Some("true"))
    else {
        return Playback::Idle;
    };
    let Some(title) = text(track.get("name")) else {
        return Playback::Idle;
    };
    let artist = text(track.get("artist"));
    let album = text(track.get("album"));
    let id = text(track.get("mbid"))
        .map(str::to_string)
        .unwrap_or_else(|| format!("{}|{}|{title}", artist.unwrap_or(""), album.unwrap_or("")));
    Playback::Playing {
        item: MediaItem {
            kind: MediaKind::Track,
            id,
            title: title.to_string(),
            subtitle: artist.map(str::to_string),
            context: album.map(str::to_string),
            duration_ms: None,
            credits: Default::default(),
            art: image(track),
            wide: None,
        },
        progress_ms: None,
        paused: false,
    }
}

// ---- Login ----

pub struct Flow {
    http: reqwest::Client,
}

fn form(username: Option<&str>) -> LinkStep {
    let mut user = Field::new("username", "Last.fm username", "text");
    if let Some(v) = username {
        user = user.value(v);
    }
    let mut fields = vec![user];
    let mut steps = Vec::new();
    let mut link = None;
    if built_in_key().is_none() {
        steps = vec![
            "Open the Last.fm API page and log in.".into(),
            "Type a contact email address and a name for the application, for example Gatefold. Leave the callback address empty.".into(),
            "Select Submit. Copy the API key and paste it here. Gatefold does not need the shared secret.".into(),
        ];
        link = Some((
            "https://www.last.fm/api/account/create".into(),
            "Open the Last.fm API page".into(),
        ));
        fields.push(
            Field::new("api_key", "API key", "password")
                .placeholder("32 letters and digits")
                .help("Gatefold keeps the key encrypted on the frame."),
        );
    }
    LinkStep::Form {
        title: "Link Last.fm".into(),
        intro: "Some music services, for example TIDAL and YouTube Music, do not let Gatefold read what plays. Your music app can send each track to Last.fm. Last.fm calls this scrobbling. Gatefold reads the track from Last.fm and shows it while Last.fm shows it as playing now. Turn on scrobbling in your music app before you link Last.fm.".into(),
        steps,
        copy: vec![],
        link,
        fields,
        submit: "Link Last.fm",
    }
}

impl Flow {
    pub fn start(http: reqwest::Client) -> (Self, LinkStep) {
        (Self { http }, form(None))
    }

    pub async fn step(&mut self, input: &Input) -> Result<StepResult> {
        let username = field(input, "username");
        let again = |msg: &str| Ok(StepResult::Retry(form(username), msg.to_string()));
        let Some(username) = username else {
            return again("Type your Last.fm username.");
        };
        let api_key = field(input, "api_key").unwrap_or("").to_string();
        if api_key.is_empty() && built_in_key().is_none() {
            return again("Paste the API key from the Last.fm API page.");
        }
        let looks_like_key = api_key.len() == 32 && api_key.bytes().all(|b| b.is_ascii_hexdigit());
        if !api_key.is_empty() && !looks_like_key {
            return again(
                "A Last.fm API key has 32 letters and digits. Copy the API key, not the shared secret.",
            );
        }
        let client = Client::new(
            self.http.clone(),
            Settings {
                username: username.into(),
            },
            Secret {
                api_key: api_key.clone(),
            },
        );
        match client.recent().await {
            Ok(_) => {}
            Err(ProviderError::Auth(m)) | Err(ProviderError::Unexpected(m)) => {
                return again(&format!("{}.", capitalise(&m)));
            }
            Err(ProviderError::Network(e)) => {
                return again(&crate::connect_message(API, &e));
            }
            Err(ProviderError::RateLimited { .. }) => {
                return again("Last.fm asks Gatefold to wait. Try again in a minute.");
            }
        }
        Ok(StepResult::Linked(Linked {
            provider: ProviderKind::Lastfm,
            label: format!("{username} on Last.fm"),
            settings: serde_json::to_value(Settings {
                username: username.into(),
            })
            .expect("json"),
            secret: serde_json::to_value(Secret { api_key }).expect("json"),
        }))
    }
}

pub(crate) fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn images(hash: &str) -> Value {
        json!([
            {"size": "small", "#text": format!("https://lastfm.freetls.fastly.net/i/u/34s/{hash}.png")},
            {"size": "extralarge", "#text": format!("https://lastfm.freetls.fastly.net/i/u/300x300/{hash}.png")},
            {"size": "large", "#text": format!("https://lastfm.freetls.fastly.net/i/u/174s/{hash}.png")}
        ])
    }

    #[test]
    fn reads_the_track_that_plays_now() {
        let body = json!({"recenttracks": {"track": [
            {"name": "Night Drive", "mbid": "", "artist": {"#text": "The Synthetics", "mbid": ""},
             "album": {"#text": "Coastline"}, "image": images("abc123"),
             "@attr": {"nowplaying": "true"}},
            {"name": "Older", "artist": {"#text": "X"}, "date": {"uts": "1"}}
        ], "@attr": {"user": "someone"}}});
        let Playback::Playing { item, paused, .. } = now_playing(&body) else {
            panic!()
        };
        assert_eq!(item.title, "Night Drive");
        assert_eq!(item.subtitle.as_deref(), Some("The Synthetics"));
        assert_eq!(item.context.as_deref(), Some("Coastline"));
        assert_eq!(item.id, "The Synthetics|Coastline|Night Drive");
        assert_eq!(
            item.art,
            Some(ArtRef(
                "https://lastfm.freetls.fastly.net/i/u/300x300/abc123.png".into()
            ))
        );
        assert!(!paused);
    }

    #[test]
    fn a_scrobbled_track_is_idle_and_the_star_is_no_art() {
        let body = json!({"recenttracks": {"track": [
            {"name": "Done", "artist": {"#text": "X"}, "date": {"uts": "1"}}
        ]}});
        assert_eq!(now_playing(&body), Playback::Idle);
        let body = json!({"recenttracks": {"track":
            {"name": "One", "artist": {"#text": "X"}, "album": {"#text": ""},
             "image": images(PLACEHOLDER), "@attr": {"nowplaying": "true"}}
        }});
        let Playback::Playing { item, .. } = now_playing(&body) else {
            panic!()
        };
        assert_eq!(item.art, None);
        assert_eq!(item.context, None);
        assert_eq!(
            now_playing(&json!({"recenttracks": {"track": []}})),
            Playback::Idle
        );
    }

    #[test]
    fn asks_for_a_larger_image() {
        let u = url::Url::parse("https://lastfm.freetls.fastly.net/i/u/300x300/abc.png").unwrap();
        assert_eq!(
            larger(&u).unwrap().as_str(),
            "https://lastfm.freetls.fastly.net/i/u/770x0/abc.png"
        );
        let u = url::Url::parse("https://lastfm.freetls.fastly.net/i/u/34s/abc.png").unwrap();
        assert_eq!(larger(&u), None);
        assert!(is_lastfm_image_host("lastfm.freetls.fastly.net"));
        assert!(!is_lastfm_image_host("example.com"));
    }

    #[test]
    fn maps_the_errors() {
        assert!(matches!(
            api_error(10, "Invalid API key"),
            ProviderError::Auth(_)
        ));
        assert!(matches!(api_error(17, "Login"), ProviderError::Auth(_)));
        assert!(matches!(
            api_error(29, "Rate"),
            ProviderError::RateLimited { .. }
        ));
        assert!(matches!(api_error(16, "Temp"), ProviderError::Network(_)));
    }
}
