//! ListenBrainz: what a user plays now, from their listens.
//!
//! ListenBrainz is a bridge, as Last.fm is. A player or a scrobbler app
//! sends "playing now" to ListenBrainz, and Gatefold reads
//! `GET /1/user/{name}/playing-now`. A public profile needs no token.
//!
//! - ListenBrainz gives no pause state, no progress and no queue.
//! - The art comes from the Cover Art Archive. ListenBrainz matches the
//!   listen to a MusicBrainz release (`mbid_mapping.caa_release_mbid`).
//!   Some players also send `additional_info.release_mbid`.
//! - The limit is 30 requests in 10 seconds. Gatefold polls at most every
//!   5 seconds for each account.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    ArtRef, Field, Input, LinkStep, Linked, MediaItem, MediaKind, Playback, ProviderError,
    ProviderKind, Result, StepResult, check_status, field,
};

const API: &str = "https://api.listenbrainz.org/1";
const SERVICE: &str = "ListenBrainz";
const CAA: &str = "https://coverartarchive.org/release";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub username: String,
}

pub struct Client {
    http: reqwest::Client,
    settings: Settings,
}

impl Client {
    pub fn new(http: reqwest::Client, settings: Settings) -> Self {
        Self { http, settings }
    }

    async fn playing_now(&self) -> Result<Value> {
        let mut u = url::Url::parse(API).expect("static url");
        u.path_segments_mut().expect("base url").extend([
            "user",
            self.settings.username.as_str(),
            "playing-now",
        ]);
        let res = self.http.get(u).send().await?;
        if res.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(ProviderError::Auth(
                "ListenBrainz cannot find this user. Check the username".into(),
            ));
        }
        if res.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            let wait = res
                .headers()
                .get("x-ratelimit-reset-in")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(10);
            return Err(ProviderError::RateLimited {
                retry_after: std::time::Duration::from_secs(wait.max(1)),
                quota: false,
            });
        }
        check_status(&res, SERVICE)?;
        Ok(res.json().await?)
    }

    pub async fn poll(&mut self) -> Result<Playback> {
        Ok(now_playing(&self.playing_now().await?))
    }

    /// ListenBrainz does not know the queue.
    pub async fn up_next(&mut self) -> Result<Vec<MediaItem>> {
        Ok(Vec::new())
    }

    /// The art reference is a MusicBrainz release id. Ask for the 1200 px
    /// front cover, then the 500 px cover.
    pub async fn art(&self, art: &ArtRef) -> Result<Vec<u8>> {
        let mbid = &art.0;
        if !is_mbid(mbid) {
            return Err(ProviderError::Unexpected("bad art reference".into()));
        }
        let mut last = None;
        for size in ["front-1200", "front-500"] {
            let res = self.http.get(format!("{CAA}/{mbid}/{size}")).send().await?;
            if res.status().is_success() {
                return Ok(res.bytes().await?.to_vec());
            }
            last = Some(res.status());
            if res.status() == reqwest::StatusCode::NOT_FOUND {
                break;
            }
        }
        Err(ProviderError::Unexpected(format!(
            "the Cover Art Archive has no cover for this release (HTTP {})",
            last.map(|s| s.as_u16()).unwrap_or(0)
        )))
    }
}

/// A MusicBrainz id: 36 characters, lowercase hex in 8-4-4-4-12 groups.
fn is_mbid(s: &str) -> bool {
    let groups: Vec<&str> = s.split('-').collect();
    groups.len() == 5
        && groups.iter().map(|g| g.len()).eq([8, 4, 4, 4, 12])
        && groups
            .iter()
            .all(|g| g.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn text<'a>(v: &'a Value, path: &str) -> Option<&'a str> {
    v.pointer(path)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

pub(crate) fn now_playing(body: &Value) -> Playback {
    let Some(meta) = body
        .pointer("/payload/listens/0/track_metadata")
        .filter(|_| {
            body.pointer("/payload/playing_now")
                .and_then(Value::as_bool)
                != Some(false)
        })
    else {
        return Playback::Idle;
    };
    let Some(title) = text(meta, "/track_name") else {
        return Playback::Idle;
    };
    let artist = text(meta, "/artist_name");
    let album = text(meta, "/release_name");
    let art = text(meta, "/mbid_mapping/caa_release_mbid")
        .or_else(|| text(meta, "/additional_info/release_mbid"))
        .map(|m| m.to_ascii_lowercase())
        .filter(|m| is_mbid(m))
        .map(ArtRef);
    let duration_ms = meta
        .pointer("/additional_info/duration_ms")
        .and_then(Value::as_u64)
        .or_else(|| {
            meta.pointer("/additional_info/duration")
                .and_then(Value::as_u64)
                .map(|s| s * 1000)
        });
    let id = text(meta, "/mbid_mapping/recording_mbid")
        .or_else(|| text(meta, "/additional_info/recording_mbid"))
        .map(str::to_string)
        .unwrap_or_else(|| format!("{}|{}|{title}", artist.unwrap_or(""), album.unwrap_or("")));
    Playback::Playing {
        item: MediaItem {
            kind: MediaKind::Track,
            id,
            title: title.to_string(),
            subtitle: artist.map(str::to_string),
            context: album.map(str::to_string),
            duration_ms,
            credits: Default::default(),
            art,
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
    let mut user = Field::new("username", "ListenBrainz username", "text");
    if let Some(v) = username {
        user = user.value(v);
    }
    LinkStep::Form {
        title: "Link ListenBrainz".into(),
        intro: "Some music services, for example TIDAL and YouTube Music, do not let Gatefold read what plays. Your music app can send each track to ListenBrainz. Gatefold reads the track from ListenBrainz and shows it while ListenBrainz shows it as playing now. Turn on ListenBrainz in your music app before you link ListenBrainz.".into(),
        steps: vec![],
        copy: vec![],
        link: None,
        fields: vec![user.help("ListenBrainz shows your tracks to all users. Gatefold needs only your username, not a password or a token.")],
        submit: "Link ListenBrainz",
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
            return again("Type your ListenBrainz username.");
        };
        let settings = Settings {
            username: username.into(),
        };
        let client = Client::new(self.http.clone(), settings.clone());
        match client.playing_now().await {
            Ok(_) => {}
            Err(ProviderError::Network(e)) => return again(&crate::connect_message(API, &e)),
            Err(ProviderError::RateLimited { .. }) => {
                return again("ListenBrainz asks Gatefold to wait. Try again in a minute.");
            }
            Err(ProviderError::Auth(m)) | Err(ProviderError::Unexpected(m)) => {
                return again(&format!("{}.", crate::lastfm::capitalise(&m)));
            }
        }
        Ok(StepResult::Linked(Linked {
            provider: ProviderKind::Listenbrainz,
            label: format!("{username} on ListenBrainz"),
            settings: serde_json::to_value(settings).expect("json"),
            secret: serde_json::json!({}),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_the_listen_that_plays_now() {
        let body = json!({"payload": {"count": 1, "playing_now": true, "user_id": "someone", "listens": [
            {"playing_now": true, "track_metadata": {
                "artist_name": "The Synthetics", "track_name": "Night Drive", "release_name": "Coastline",
                "additional_info": {"duration_ms": 222000, "music_service": "tidal.com",
                    "release_mbid": "BF9E91EA-8029-4A04-A26A-224E00A83266"},
                "mbid_mapping": {"recording_mbid": "98255a8c-017a-4bc7-8dd6-1fa36124572b",
                    "caa_id": 123, "caa_release_mbid": "76df3287-6cda-33eb-8e9a-044b5e15ffdd"}
            }}
        ]}});
        let Playback::Playing { item, paused, .. } = now_playing(&body) else {
            panic!()
        };
        assert_eq!(item.title, "Night Drive");
        assert_eq!(item.subtitle.as_deref(), Some("The Synthetics"));
        assert_eq!(item.context.as_deref(), Some("Coastline"));
        assert_eq!(item.duration_ms, Some(222_000));
        assert_eq!(item.id, "98255a8c-017a-4bc7-8dd6-1fa36124572b");
        // The matched release has the art, so it comes first.
        assert_eq!(
            item.art,
            Some(ArtRef("76df3287-6cda-33eb-8e9a-044b5e15ffdd".into()))
        );
        assert!(!paused);
    }

    #[test]
    fn uses_the_release_of_the_player_and_the_duration_in_seconds() {
        let body = json!({"payload": {"playing_now": true, "listens": [{"track_metadata": {
            "artist_name": "X", "track_name": "Y",
            "additional_info": {"duration": 200, "release_mbid": "BF9E91EA-8029-4A04-A26A-224E00A83266"}
        }}]}});
        let Playback::Playing { item, .. } = now_playing(&body) else {
            panic!()
        };
        assert_eq!(item.duration_ms, Some(200_000));
        assert_eq!(
            item.art,
            Some(ArtRef("bf9e91ea-8029-4a04-a26a-224e00a83266".into()))
        );
        assert_eq!(item.id, "X||Y");
    }

    #[test]
    fn nothing_plays() {
        let body =
            json!({"payload": {"count": 0, "listens": [], "playing_now": true, "user_id": "rob"}});
        assert_eq!(now_playing(&body), Playback::Idle);
        assert!(is_mbid("76df3287-6cda-33eb-8e9a-044b5e15ffdd"));
        assert!(!is_mbid("../../etc/passwd"));
    }
}
