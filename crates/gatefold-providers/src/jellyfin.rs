//! Jellyfin, for music and video.
//!
//! Login: `POST /Users/AuthenticateByName` gives an access token. Gatefold
//! keeps the token and never the password. `GET /Sessions` gives the
//! sessions of the user, with `NowPlayingItem` and `PlayState`.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    ArtRef, Credits, Field, Input, LinkStep, Linked, MediaItem, MediaKind, Playback, ProviderError,
    ProviderKind, Result, StepResult, check_status, field, normalise_server_url, random_hex,
    ticks_ms,
};

const SERVICE: &str = "The Jellyfin server";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub url: String,
    pub user_id: String,
    pub username: String,
    pub device_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Secret {
    pub token: String,
}

fn auth_header(device_id: &str, token: Option<&str>) -> String {
    let mut h = format!(
        r#"MediaBrowser Client="Gatefold", Device="Gatefold frame", DeviceId="{device_id}", Version="{}""#,
        env!("CARGO_PKG_VERSION")
    );
    if let Some(t) = token {
        h.push_str(&format!(r#", Token="{t}""#));
    }
    h
}

pub struct Client {
    http: reqwest::Client,
    settings: Settings,
    secret: Secret,
    queue: Vec<String>,
    /// The session that plays, if it accepts remote control.
    session: Option<String>,
}

impl Client {
    pub fn new(http: reqwest::Client, settings: Settings, secret: Secret) -> Self {
        Self {
            http,
            settings,
            secret,
            queue: vec![],
            session: None,
        }
    }

    fn get(&self, path: &str) -> reqwest::RequestBuilder {
        self.http
            .get(format!("{}{path}", self.settings.url))
            .header(
                reqwest::header::AUTHORIZATION,
                auth_header(&self.settings.device_id, Some(&self.secret.token)),
            )
    }

    pub async fn poll(&mut self) -> Result<Playback> {
        let res = self
            .get("/Sessions")
            .query(&[("activeWithinSeconds", "120")])
            .send()
            .await?;
        check_status(&res, SERVICE)?;
        let sessions: Value = res.json().await?;
        let (playback, queue) =
            now_playing(&sessions, &self.settings.user_id, &self.settings.device_id);
        self.queue = queue;
        self.session = remote_session(&sessions, &self.settings.user_id, &self.settings.device_id);
        Ok(playback)
    }

    /// Send a play-state command to the session that plays.
    pub async fn control(&mut self, c: crate::Control) -> crate::ControlResult {
        use crate::{Control, ControlResult};
        let Some(session) = &self.session else {
            return ControlResult::Failed(
                "this Jellyfin player does not accept remote control".into(),
            );
        };
        let command = match c {
            Control::PlayPause => "PlayPause",
            Control::Next => "NextTrack",
            Control::Previous => "PreviousTrack",
        };
        let res = self
            .http
            .post(format!(
                "{}/Sessions/{session}/Playing/{command}",
                self.settings.url
            ))
            .header(
                reqwest::header::AUTHORIZATION,
                auth_header(&self.settings.device_id, Some(&self.secret.token)),
            )
            .header(reqwest::header::CONTENT_LENGTH, "0")
            .send()
            .await;
        match res {
            Ok(r) if r.status().is_success() => ControlResult::Done,
            Ok(r) => ControlResult::Failed(format!("Jellyfin sent HTTP {}", r.status().as_u16())),
            Err(e) => ControlResult::Failed(ProviderError::from(e).to_string()),
        }
    }

    /// Other audiobooks of this user, in random order.
    pub async fn shelf(&mut self, item: &MediaItem) -> Result<Vec<crate::ShelfBook>> {
        let limit = (crate::SHELF + 1).to_string();
        let res = self
            .get(&format!("/Users/{}/Items", self.settings.user_id))
            .query(&[
                ("IncludeItemTypes", "AudioBook"),
                ("Recursive", "true"),
                ("SortBy", "Random"),
                ("Limit", limit.as_str()),
            ])
            .send()
            .await?;
        check_status(&res, SERVICE)?;
        let list = res.json::<Value>().await?;
        Ok(list
            .get("Items")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|b| s(b, "Id").as_deref() != Some(item.id.as_str()))
            .filter_map(|b| {
                Some(crate::ShelfBook {
                    title: s(b, "Name")?,
                    author: s(b, "AlbumArtist").or_else(|| {
                        b.pointer("/Artists/0")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    }),
                })
            })
            .take(crate::SHELF)
            .collect())
    }

    pub async fn up_next(&mut self) -> Result<Vec<MediaItem>> {
        let Playback::Playing { item, .. } = self.poll().await? else {
            return Ok(Vec::new());
        };
        let Some(at) = self.queue.iter().position(|id| *id == item.id) else {
            return Ok(Vec::new());
        };
        let ids: Vec<String> = self
            .queue
            .iter()
            .skip(at + 1)
            .take(crate::UP_NEXT)
            .cloned()
            .collect();
        let mut out = Vec::new();
        for id in ids {
            let res = self
                .get(&format!("/Users/{}/Items/{id}", self.settings.user_id))
                .send()
                .await?;
            check_status(&res, SERVICE)?;
            if let Some(i) = media_item(&res.json::<Value>().await?) {
                out.push(i);
            }
        }
        Ok(out)
    }

    pub async fn art(&self, art: &ArtRef) -> Result<Vec<u8>> {
        let res = self
            .get(&art.0)
            .query(&[("maxHeight", "1600"), ("quality", "90")])
            .send()
            .await?;
        check_status(&res, SERVICE)?;
        Ok(res.bytes().await?.to_vec())
    }
}

fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// The poster of a movie, the series poster of an episode, the album cover
/// of a track.
fn art(i: &Value) -> Option<ArtRef> {
    let id = s(i, "Id")?;
    let own = i.pointer("/ImageTags/Primary").is_some();
    let path = |id: &str| ArtRef(format!("/Items/{id}/Images/Primary"));
    match s(i, "Type").as_deref() {
        Some("Episode") => match (s(i, "SeriesId"), s(i, "SeriesPrimaryImageTag")) {
            (Some(series), Some(_)) => Some(path(&series)),
            _ => own.then(|| path(&id)),
        },
        Some("Audio") => match (s(i, "AlbumId"), s(i, "AlbumPrimaryImageTag")) {
            (Some(album), Some(_)) => Some(path(&album)),
            _ => own.then(|| path(&id)),
        },
        _ => own.then(|| path(&id)),
    }
}

/// A wide picture: the frame of an episode, or the backdrop of a film. An
/// episode with no frame has the backdrop of its series.
fn wide(i: &Value) -> Option<ArtRef> {
    let id = s(i, "Id")?;
    let has = |k: &str| {
        i.get(k)
            .and_then(Value::as_array)
            .is_some_and(|a| !a.is_empty())
    };
    let backdrop = |id: &str| ArtRef(format!("/Items/{id}/Images/Backdrop"));
    match s(i, "Type").as_deref() {
        Some("Episode") if i.pointer("/ImageTags/Primary").is_some() => {
            Some(ArtRef(format!("/Items/{id}/Images/Primary")))
        }
        Some("Episode") | Some("Movie") if has("BackdropImageTags") => Some(backdrop(&id)),
        Some("Episode") if has("ParentBackdropImageTags") => {
            s(i, "ParentBackdropItemId").map(|p| backdrop(&p))
        }
        _ => None,
    }
}

pub(crate) fn media_item(i: &Value) -> Option<MediaItem> {
    let ty = s(i, "Type")?;
    let artists = i
        .get("Artists")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|a| !a.is_empty());
    let (kind, subtitle, context) = match ty.as_str() {
        "Audio" => (
            MediaKind::Track,
            artists.or_else(|| s(i, "AlbumArtist")),
            s(i, "Album"),
        ),
        "Movie" => (
            MediaKind::Movie,
            None,
            i.get("ProductionYear")
                .and_then(Value::as_u64)
                .map(|y| y.to_string()),
        ),
        "Episode" => {
            let se = match (
                i.get("ParentIndexNumber").and_then(Value::as_u64),
                i.get("IndexNumber").and_then(Value::as_u64),
            ) {
                (Some(s), Some(e)) => Some(format!("S{s} · E{e}")),
                (None, Some(e)) => Some(format!("E{e}")),
                _ => None,
            };
            (MediaKind::TvEpisode, s(i, "SeriesName"), se)
        }
        "AudioBook" => (MediaKind::Audiobook, artists, s(i, "Album")),
        "PodcastEpisode" => (MediaKind::PodcastEpisode, artists, s(i, "Album")),
        _ => (MediaKind::Other, None, None),
    };
    Some(MediaItem {
        kind,
        id: s(i, "Id")?,
        title: s(i, "Name").unwrap_or_default(),
        subtitle,
        context,
        duration_ms: ticks_ms(i.get("RunTimeTicks").and_then(Value::as_i64)),
        credits: if kind.is_video() {
            let n = |k: &str| i.get(k).and_then(Value::as_u64).map(|v| v.to_string());
            Credits {
                season: n("ParentIndexNumber").filter(|_| kind == MediaKind::TvEpisode),
                episode: n("IndexNumber").filter(|_| kind == MediaKind::TvEpisode),
                year: n("ProductionYear"),
                rating: s(i, "OfficialRating"),
                ..Default::default()
            }
        } else if kind == MediaKind::Track {
            Credits {
                album_artist: s(i, "AlbumArtist"),
                ..Default::default()
            }
        } else {
            Default::default()
        },
        art: art(i),
        wide: wide(i),
    })
}

/// The id of the session that [`now_playing`] picks, if it accepts remote
/// control.
pub(crate) fn remote_session(sessions: &Value, user_id: &str, own_device: &str) -> Option<String> {
    let mut best: Option<(&Value, bool)> = None;
    for se in sessions.as_array().into_iter().flatten() {
        if s(se, "UserId").as_deref() != Some(user_id)
            || s(se, "DeviceId").as_deref() == Some(own_device)
            || se.get("NowPlayingItem").is_none()
        {
            continue;
        }
        let paused = se
            .pointer("/PlayState/IsPaused")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let replace = match best {
            None => true,
            Some((_, p)) => p && !paused,
        };
        if replace {
            best = Some((se, paused));
        }
    }
    let (se, _) = best?;
    se.get("SupportsRemoteControl")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        .then(|| s(se, "Id"))
        .flatten()
}

/// The session of the linked user with an item. A playing session wins over
/// a paused one. Gatefold's own session (its device id) is not a player.
pub(crate) fn now_playing(
    sessions: &Value,
    user_id: &str,
    own_device: &str,
) -> (Playback, Vec<String>) {
    let mut best: Option<(Playback, Vec<String>)> = None;
    for se in sessions.as_array().into_iter().flatten() {
        if s(se, "UserId").as_deref() != Some(user_id)
            || s(se, "DeviceId").as_deref() == Some(own_device)
        {
            continue;
        }
        let Some(item) = se.get("NowPlayingItem").and_then(media_item) else {
            continue;
        };
        let paused = se
            .pointer("/PlayState/IsPaused")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let progress_ms = ticks_ms(
            se.pointer("/PlayState/PositionTicks")
                .and_then(Value::as_i64),
        );
        let queue = se
            .get("NowPlayingQueue")
            .and_then(Value::as_array)
            .map(|q| q.iter().filter_map(|e| s(e, "Id")).collect())
            .unwrap_or_default();
        let replace = match &best {
            None => true,
            Some((Playback::Playing { paused: p, .. }, _)) => *p && !paused,
            Some(_) => true,
        };
        if replace {
            best = Some((
                Playback::Playing {
                    item,
                    progress_ms,
                    paused,
                },
                queue,
            ));
        }
    }
    best.unwrap_or((Playback::Idle, vec![]))
}

pub struct Flow {
    http: reqwest::Client,
    device_id: String,
}

fn form(url: Option<&str>, username: Option<&str>) -> LinkStep {
    let mut u =
        Field::new("url", "Server address", "url").placeholder("http://jellyfin.local:8096");
    if let Some(v) = url {
        u = u.value(v);
    }
    let mut n = Field::new("username", "Username", "text");
    if let Some(v) = username {
        n = n.value(v);
    }
    LinkStep::Form {
        title: "Link a Jellyfin server".into(),
        intro: "Gatefold shows the music, films and TV that this user plays.".into(),
        steps: vec![],
        copy: vec![],
        link: None,
        fields: vec![
            u,
            n,
            Field::new("password", "Password", "password")
                .help("Gatefold uses the password one time to get an access token. It does not keep the password."),
        ],
        submit: "Link the server",
    }
}

impl Flow {
    pub fn start(http: reqwest::Client) -> (Self, LinkStep) {
        (
            Self {
                http,
                device_id: format!("gatefold-{}", random_hex(8)),
            },
            form(None, None),
        )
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
        let Some(username) = username else {
            return again("Type the username.");
        };
        let password = input.get("password").cloned().unwrap_or_default();
        let res = match self
            .http
            .post(format!("{url}/Users/AuthenticateByName"))
            .header(
                reqwest::header::AUTHORIZATION,
                auth_header(&self.device_id, None),
            )
            .json(&json!({"Username": username, "Pw": password}))
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                return again(&crate::connect_message(
                    &url,
                    &ProviderError::from(e).to_string(),
                ));
            }
        };
        match check_status(&res, SERVICE) {
            Ok(()) => {}
            Err(ProviderError::Auth(_)) => {
                return again("The server refused this username or password.");
            }
            Err(e) => return again(&format!("{e}. Check the server address.")),
        }
        let body: Value = match res.json().await {
            Ok(b) => b,
            Err(_) => return again("This address is not a Jellyfin server."),
        };
        let (Some(token), Some(user_id)) = (
            s(&body, "AccessToken"),
            body.pointer("/User/Id").and_then(Value::as_str),
        ) else {
            return again("This address is not a Jellyfin server.");
        };
        let name = body
            .pointer("/User/Name")
            .and_then(Value::as_str)
            .unwrap_or(username)
            .to_string();
        let host = url::Url::parse(&url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_default();
        Ok(StepResult::Linked(Linked {
            provider: ProviderKind::Jellyfin,
            label: format!("{name} on {host}"),
            settings: serde_json::to_value(Settings {
                url,
                user_id: user_id.into(),
                username: name,
                device_id: self.device_id.clone(),
            })
            .expect("json"),
            secret: serde_json::to_value(Secret { token }).expect("json"),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_only_a_session_that_accepts_remote_control() {
        let item = json!({"Id": "t", "Type": "Audio", "Name": "Song"});
        let sessions = json!([
            {"Id": "s-paused", "UserId": "u", "DeviceId": "phone", "SupportsRemoteControl": true,
             "PlayState": {"IsPaused": true}, "NowPlayingItem": item},
            {"Id": "s-playing", "UserId": "u", "DeviceId": "tv", "SupportsRemoteControl": true,
             "PlayState": {"IsPaused": false}, "NowPlayingItem": item},
            {"Id": "s-me", "UserId": "u", "DeviceId": "me", "SupportsRemoteControl": true,
             "NowPlayingItem": item},
        ]);
        assert_eq!(
            remote_session(&sessions, "u", "me").as_deref(),
            Some("s-playing")
        );
        let web = json!([{"Id": "s-web", "UserId": "u", "DeviceId": "web",
            "SupportsRemoteControl": false, "NowPlayingItem": item}]);
        assert_eq!(remote_session(&web, "u", "me"), None);
    }

    #[test]
    fn finds_the_users_session_and_the_series_poster() {
        let sessions = json!([
            {"UserId": "other", "NowPlayingItem": {"Id": "x", "Type": "Movie", "Name": "Not mine"}},
            {"UserId": "u1", "DeviceId": "tv",
             "PlayState": {"IsPaused": true, "PositionTicks": 600_000_000},
             "NowPlayingItem": {"Id": "ep", "Type": "Episode", "Name": "Pilot", "SeriesName": "Show",
               "SeriesId": "ser", "SeriesPrimaryImageTag": "t", "ParentIndexNumber": 1, "IndexNumber": 2,
               "ProductionYear": 2023, "OfficialRating": "12",
               "RunTimeTicks": 30_000_000_000i64}}
        ]);
        let (
            Playback::Playing {
                item,
                paused,
                progress_ms,
            },
            _,
        ) = now_playing(&sessions, "u1", "me")
        else {
            panic!()
        };
        assert!(paused);
        assert_eq!(progress_ms, Some(60_000));
        assert_eq!(item.kind, MediaKind::TvEpisode);
        assert_eq!(item.subtitle.as_deref(), Some("Show"));
        assert_eq!(item.context.as_deref(), Some("S1 · E2"));
        assert_eq!(item.art, Some(ArtRef("/Items/ser/Images/Primary".into())));
        // The item has no frame and no backdrop of its own.
        assert_eq!(item.wide, None);
        let with = |extra: Value| {
            let mut v = json!({"Id": "ep", "Type": "Episode", "Name": "E", "SeriesId": "ser"});
            v.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            media_item(&v).unwrap().wide
        };
        assert_eq!(
            with(json!({"ImageTags": {"Primary": "t"}})),
            Some(ArtRef("/Items/ep/Images/Primary".into()))
        );
        assert_eq!(
            with(json!({"ParentBackdropItemId": "ser", "ParentBackdropImageTags": ["b"]})),
            Some(ArtRef("/Items/ser/Images/Backdrop".into()))
        );
        assert_eq!(item.duration_ms, Some(3_000_000));
        assert_eq!(item.credits.season.as_deref(), Some("1"));
        assert_eq!(item.credits.episode.as_deref(), Some("2"));
        assert_eq!(item.credits.year.as_deref(), Some("2023"));
        assert_eq!(item.credits.rating.as_deref(), Some("12"));
    }

    #[test]
    fn a_playing_session_wins_over_a_paused_one() {
        let sessions = json!([
            {"UserId": "u", "PlayState": {"IsPaused": true}, "NowPlayingItem": {"Id": "1", "Type": "Audio", "Name": "Paused"}},
            {"UserId": "u", "PlayState": {"IsPaused": false}, "NowPlayingItem": {"Id": "2", "Type": "Audio", "Name": "Plays",
              "Artists": ["A", "B"], "Album": "LP", "AlbumId": "al", "AlbumPrimaryImageTag": "t"},
             "NowPlayingQueue": [{"Id": "2"}, {"Id": "3"}]},
            {"UserId": "u", "DeviceId": "me", "NowPlayingItem": {"Id": "9", "Type": "Audio"}}
        ]);
        let (Playback::Playing { item, paused, .. }, queue) = now_playing(&sessions, "u", "me")
        else {
            panic!()
        };
        assert!(!paused);
        assert_eq!(item.title, "Plays");
        assert_eq!(item.subtitle.as_deref(), Some("A, B"));
        assert_eq!(item.art, Some(ArtRef("/Items/al/Images/Primary".into())));
        assert_eq!(queue, ["2", "3"]);
    }
}
