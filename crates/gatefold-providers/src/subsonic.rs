//! Navidrome and other Subsonic servers.
//!
//! Login: server address, username and password. Subsonic token auth sends
//! `t = md5(password + salt)` with a new salt for each request, so Gatefold
//! must keep the password (encrypted). The OpenSubsonic `apiKey` extension
//! can replace the password later.
//!
//! `getNowPlaying` lists the playback of all users on the server. Gatefold
//! keeps the entries of the linked user only. Subsonic gives no pause state.

use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    ArtRef, Credits, Field, Input, LinkStep, Linked, MediaItem, MediaKind, Playback, ProviderError,
    ProviderKind, Result, StepResult, check_status, field, normalise_server_url, random_hex,
};

const API_VERSION: &str = "1.16.1";
const SERVICE: &str = "The Navidrome server";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub url: String,
    pub username: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Secret {
    pub password: String,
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

    fn auth(&self) -> Vec<(&'static str, String)> {
        let salt = random_hex(8);
        let token = format!(
            "{:x}",
            Md5::digest(format!("{}{}", self.secret.password, salt))
        );
        vec![
            ("u", self.settings.username.clone()),
            ("t", token),
            ("s", salt),
            ("v", API_VERSION.into()),
            ("c", "gatefold".into()),
            ("f", "json".into()),
        ]
    }

    async fn call(&self, method: &str, extra: &[(&str, String)]) -> Result<Value> {
        let res = self
            .http
            .get(format!("{}/rest/{method}", self.settings.url))
            .query(&self.auth())
            .query(extra)
            .send()
            .await?;
        check_status(&res, SERVICE)?;
        let body: Value = res.json().await?;
        let r = body
            .get("subsonic-response")
            .ok_or_else(|| ProviderError::Unexpected("this is not a Subsonic server".into()))?;
        if r.get("status").and_then(Value::as_str) != Some("ok") {
            let code = r
                .pointer("/error/code")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let msg = r
                .pointer("/error/message")
                .and_then(Value::as_str)
                .unwrap_or("unknown error")
                .to_string();
            return Err(match code {
                40 | 41 | 44 => ProviderError::Auth(format!("the server refused the login: {msg}")),
                _ => ProviderError::Unexpected(format!("the server sent an error: {msg}")),
            });
        }
        Ok(r.clone())
    }

    pub async fn poll(&mut self) -> Result<Playback> {
        let r = self.call("getNowPlaying", &[]).await?;
        Ok(now_playing(&r, &self.settings.username))
    }

    pub async fn up_next(&mut self) -> Result<Vec<MediaItem>> {
        let now = self.poll().await?;
        let Playback::Playing { item, .. } = now else {
            return Ok(Vec::new());
        };
        // Only some players save their queue. Error 70 means no queue.
        let r = match self.call("getPlayQueue", &[]).await {
            Ok(r) => r,
            Err(ProviderError::Unexpected(_)) => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        Ok(next_in_queue(&r, &item.id))
    }

    pub async fn art(&self, art: &ArtRef) -> Result<Vec<u8>> {
        let res = self
            .http
            .get(format!("{}/rest/getCoverArt", self.settings.url))
            .query(&self.auth())
            .query(&[("id", art.0.as_str()), ("size", "1200")])
            .send()
            .await?;
        check_status(&res, SERVICE)?;
        let ct = res
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if ct.contains("json") || ct.contains("xml") {
            return Err(ProviderError::Unexpected(
                "the server has no art for this item".into(),
            ));
        }
        Ok(res.bytes().await?.to_vec())
    }
}

fn entries(v: Option<&Value>) -> Vec<&Value> {
    match v {
        Some(Value::Array(a)) => a.iter().collect(),
        Some(o @ Value::Object(_)) => vec![o],
        _ => vec![],
    }
}

fn item(e: &Value) -> Option<MediaItem> {
    let s = |k: &str| e.get(k).and_then(Value::as_str).map(str::to_string);
    let podcast = e.get("type").and_then(Value::as_str) == Some("podcast");
    let video = e.get("isVideo").and_then(Value::as_bool).unwrap_or(false);
    Some(MediaItem {
        kind: if podcast {
            MediaKind::PodcastEpisode
        } else if video {
            MediaKind::Other
        } else {
            MediaKind::Track
        },
        id: s("id")?,
        title: s("title").unwrap_or_default(),
        subtitle: s("displayArtist").or_else(|| s("artist")),
        context: s("album"),
        duration_ms: e.get("duration").and_then(Value::as_u64).map(|d| d * 1000),
        credits: Credits {
            // OpenSubsonic (Navidrome) gives the album artist.
            album_artist: s("displayAlbumArtist"),
            ..Default::default()
        },
        art: s("coverArt").map(ArtRef),
        wide: None,
    })
}

/// The newest entry of the linked user. An entry stays in the list for a
/// time after the player stops, so ignore entries that are older than the
/// length of the track.
pub(crate) fn now_playing(r: &Value, username: &str) -> Playback {
    let list = entries(r.pointer("/nowPlaying/entry"));
    let mine = list
        .into_iter()
        .filter(|e| {
            e.get("username")
                .and_then(Value::as_str)
                .is_some_and(|u| u.eq_ignore_ascii_case(username))
        })
        .filter(|e| {
            let ago = e.get("minutesAgo").and_then(Value::as_u64).unwrap_or(0);
            let length = e
                .get("duration")
                .and_then(Value::as_u64)
                .unwrap_or(600)
                .div_ceil(60);
            ago <= length.max(1)
        })
        .min_by_key(|e| e.get("minutesAgo").and_then(Value::as_u64).unwrap_or(0));
    match mine.and_then(item) {
        Some(item) => Playback::Playing {
            item,
            progress_ms: None,
            paused: false,
        },
        None => Playback::Idle,
    }
}

pub(crate) fn next_in_queue(r: &Value, current_id: &str) -> Vec<MediaItem> {
    let Some(q) = r.get("playQueue") else {
        return Vec::new();
    };
    if q.get("current").and_then(Value::as_str) != Some(current_id) {
        return Vec::new();
    }
    let list = entries(q.get("entry"));
    let Some(at) = list
        .iter()
        .position(|e| e.get("id").and_then(Value::as_str) == Some(current_id))
    else {
        return Vec::new();
    };
    list.iter()
        .skip(at + 1)
        .filter_map(|e| item(e))
        .take(crate::UP_NEXT)
        .collect()
}

pub struct Flow {
    http: reqwest::Client,
}

fn form(url: Option<&str>, username: Option<&str>) -> LinkStep {
    let mut u = Field::new("url", "Server address", "url").placeholder("http://music.local:4533");
    if let Some(v) = url {
        u = u.value(v);
    }
    let mut n = Field::new("username", "Username", "text");
    if let Some(v) = username {
        n = n.value(v);
    }
    LinkStep::Form {
        title: "Link a Navidrome server".into(),
        intro: "Gatefold shows what this user plays on the server. Other Subsonic servers, for example Gonic, also work.".into(),
        steps: vec![],
        copy: vec![],
        link: None,
        fields: vec![
            u,
            n,
            Field::new("password", "Password", "password")
                .help("Gatefold keeps the password encrypted on the frame. Subsonic logins need it for each request."),
        ],
        submit: "Link the server",
    }
}

impl Flow {
    pub fn start(http: reqwest::Client) -> (Self, LinkStep) {
        (Self { http }, form(None, None))
    }

    pub async fn step(&mut self, input: &Input) -> Result<StepResult> {
        let raw_url = field(input, "url").unwrap_or("");
        let username = field(input, "username");
        let again = |msg: &str| {
            Ok(StepResult::Retry(
                form(Some(raw_url), username),
                msg.to_string(),
            ))
        };
        let url = match normalise_server_url(raw_url) {
            Ok(u) => u,
            Err(e) => return again(&e),
        };
        let (Some(username), Some(password)) =
            (username, input.get("password").filter(|p| !p.is_empty()))
        else {
            return again("Type the username and the password.");
        };
        let client = Client::new(
            self.http.clone(),
            Settings {
                url: url.clone(),
                username: username.into(),
            },
            Secret {
                password: password.clone(),
            },
        );
        match client.call("ping", &[]).await {
            Ok(_) => {}
            Err(ProviderError::Auth(_)) => {
                return again("The server refused this username or password.");
            }
            Err(ProviderError::Network(e)) => {
                return again(&crate::connect_message(&url, &e));
            }
            Err(e) => return again(&format!("{e}.")),
        }
        let host = url::Url::parse(&url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_default();
        Ok(StepResult::Linked(Linked {
            provider: ProviderKind::Subsonic,
            label: format!("{username} on {host}"),
            settings: serde_json::to_value(Settings {
                url,
                username: username.into(),
            })
            .expect("json"),
            secret: serde_json::to_value(Secret {
                password: password.clone(),
            })
            .expect("json"),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keeps_only_the_linked_user() {
        let r = json!({"nowPlaying": {"entry": [
            {"id": "a", "title": "Other", "username": "sam", "minutesAgo": 0, "duration": 200},
            {"id": "b", "title": "Mine", "artist": "Band", "album": "LP", "coverArt": "al-1",
             "username": "Alex", "minutesAgo": 1, "duration": 240}
        ]}});
        let Playback::Playing { item, paused, .. } = now_playing(&r, "alex") else {
            panic!()
        };
        assert_eq!(item.title, "Mine");
        assert_eq!(item.subtitle.as_deref(), Some("Band"));
        assert_eq!(item.art, Some(ArtRef("al-1".into())));
        assert_eq!(item.duration_ms, Some(240_000));
        assert!(!paused);
    }

    #[test]
    fn old_entries_are_idle() {
        let r = json!({"nowPlaying": {"entry": {"id": "b", "username": "alex", "minutesAgo": 9, "duration": 180}}});
        assert_eq!(now_playing(&r, "alex"), Playback::Idle);
        assert_eq!(
            now_playing(&json!({"nowPlaying": {}}), "alex"),
            Playback::Idle
        );
    }

    #[test]
    fn up_next_needs_the_current_item_in_the_queue() {
        let r = json!({"playQueue": {"current": "2", "entry": [{"id": "1"}, {"id": "2"}, {"id": "3", "title": "Next"}, {"id": "4", "title": "Then"}, {"id": "5", "title": "Later"}]}});
        let n = next_in_queue(&r, "2");
        assert_eq!(
            n.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(),
            ["Next", "Then"]
        );
        assert!(next_in_queue(&r, "1").is_empty());
    }
}
