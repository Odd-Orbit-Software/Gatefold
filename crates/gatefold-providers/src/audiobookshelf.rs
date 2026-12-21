//! Audiobookshelf: audiobooks and podcasts from your own server.
//!
//! Login: server address, username and password. `POST /login` with the
//! header `x-return-tokens: true` gives an access token (about 1 hour) and a
//! refresh token (30 days, a new one at each refresh). Gatefold keeps only
//! the refresh token, encrypted, and never the password. Servers older than
//! the token change give only `user.token`, which does not end. Gatefold
//! then keeps that token.
//!
//! What plays now: `GET /api/me/listening-sessions` gives the sessions of
//! the linked user, newest first. `GET /api/session/:id` gives 404 when the
//! session is closed. A user without admin rights can use both. A player
//! sends a sync about every 10 to 15 seconds while it plays, and stops the
//! sync when it pauses. Gatefold uses the age of the last sync to see a
//! pause. It uses the `Date` header of the server for the time, so the clock
//! of the frame does not change the result.
//!
//! Audiobookshelf has no play queue, so up next is empty.
//!
//! The shelf: `GET /api/libraries/:id/items?limit=9&minified=1&sort=random`
//! gives other books from the library of the session, for the spines of
//! the Off the shelf layout. Gatefold reads the titles and the authors
//! only, one time for each book.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    ArtRef, Credits, Field, Input, LinkStep, Linked, MediaItem, MediaKind, Playback, ProviderError,
    ProviderKind, Result, SHELF, ShelfBook, StepResult, check_status, field, normalise_server_url,
};

const SERVICE: &str = "The Audiobookshelf server";

/// A sync newer than this means the player plays.
const PLAYING_WINDOW: Duration = Duration::from_secs(45);

/// An open session with no sync for this long is a player that stopped
/// without a close (for example, a phone that killed the app).
const STALE: Duration = Duration::from_secs(2 * 3600);

/// Refresh the access token when it is older than this. The server gives
/// 1 hour.
const ACCESS_LIFETIME: Duration = Duration::from_secs(50 * 60);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub url: String,
    pub username: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Secret {
    /// Servers with the token change. A new one comes at each refresh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    /// Older servers: a token that does not end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}

pub struct Client {
    http: reqwest::Client,
    settings: Settings,
    secret: Secret,
    access: Option<(String, Instant)>,
    changed: bool,
    /// The number and the date of the last podcast episode: (episode id,
    /// number, date). One more request for each new episode only.
    episode: Option<(String, Option<String>, Option<String>)>,
    /// The library of the last session.
    library: Option<String>,
}

impl Client {
    pub fn new(http: reqwest::Client, settings: Settings, secret: Secret) -> Self {
        Self {
            http,
            settings,
            secret,
            access: None,
            changed: false,
            episode: None,
            library: None,
        }
    }

    pub fn take_changed_secret(&mut self) -> Option<Value> {
        std::mem::take(&mut self.changed).then(|| serde_json::to_value(&self.secret).expect("json"))
    }

    async fn refresh(&mut self) -> Result<String> {
        let Some(refresh) = self.secret.refresh_token.clone() else {
            return Err(ProviderError::Auth(
                "Audiobookshelf refused the login. Link the account again".into(),
            ));
        };
        let res = self
            .http
            .post(format!("{}/auth/refresh", self.settings.url))
            .header("x-refresh-token", refresh)
            .send()
            .await?;
        if matches!(res.status().as_u16(), 400 | 401 | 403) {
            return Err(ProviderError::Auth(
                "Audiobookshelf refused the login. Link the account again".into(),
            ));
        }
        check_status(&res, SERVICE)?;
        let body: Value = res.json().await?;
        let access = body
            .pointer("/user/accessToken")
            .and_then(Value::as_str)
            .ok_or_else(|| ProviderError::Unexpected("the refresh gave no access token".into()))?
            .to_string();
        if let Some(r) = body.pointer("/user/refreshToken").and_then(Value::as_str) {
            self.secret.refresh_token = Some(r.to_string());
            self.changed = true;
        }
        self.access = Some((access.clone(), Instant::now()));
        Ok(access)
    }

    async fn token(&mut self, renew: bool) -> Result<String> {
        if let Some(t) = &self.secret.token {
            return Ok(t.clone());
        }
        match &self.access {
            Some((t, at)) if !renew && at.elapsed() < ACCESS_LIFETIME => Ok(t.clone()),
            _ => self.refresh().await,
        }
    }

    /// GET with the token. A 401 causes one refresh and one more try.
    /// Returns the response and the time of the server.
    async fn get(&mut self, path: &str) -> Result<Option<(Value, Option<i64>)>> {
        for attempt in 0..2 {
            let token = self.token(attempt > 0).await?;
            let res = self
                .http
                .get(format!("{}{path}", self.settings.url))
                .bearer_auth(token)
                .send()
                .await?;
            if res.status().as_u16() == 401 && attempt == 0 && self.secret.token.is_none() {
                continue;
            }
            if res.status().as_u16() == 404 {
                return Ok(None);
            }
            check_status(&res, SERVICE)?;
            let date = res
                .headers()
                .get(reqwest::header::DATE)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| httpdate::parse_http_date(v).ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64);
            return Ok(Some((res.json().await?, date)));
        }
        Err(ProviderError::Auth(
            "Audiobookshelf refused the login".into(),
        ))
    }

    pub async fn poll(&mut self) -> Result<Playback> {
        let Some((list, date)) = self
            .get("/api/me/listening-sessions?itemsPerPage=1")
            .await?
        else {
            return Err(ProviderError::Unexpected(
                "this server has no listening sessions. Is it Audiobookshelf?".into(),
            ));
        };
        let Some(id) = list
            .pointer("/sessions/0/id")
            .and_then(Value::as_str)
            .map(str::to_string)
        else {
            return Ok(Playback::Idle);
        };
        // The list has closed sessions too. 404 here: the session is closed.
        let Some((session, date2)) = self.get(&format!("/api/session/{id}")).await? else {
            return Ok(Playback::Idle);
        };
        self.library = text(&session, "/libraryId");
        let now = date2.or(date).unwrap_or_else(unix_ms);
        let mut playback = now_playing(&session, now);
        if let Playback::Playing { item, .. } = &mut playback
            && item.kind == MediaKind::PodcastEpisode
            && let (Some(lib), Some(ep)) = (
                text(&session, "/libraryItemId"),
                text(&session, "/episodeId"),
            )
        {
            if self.episode.as_ref().is_none_or(|(id, ..)| *id != ep) {
                // A failure here only loses the number and the date.
                let found = match self.get(&format!("/api/items/{lib}")).await {
                    Ok(Some((v, _))) => episode_facts(&v, &ep),
                    _ => (None, None),
                };
                self.episode = Some((ep.clone(), found.0, found.1));
            }
            if let Some((_, number, published)) = &self.episode {
                item.credits.episode = number.clone();
                item.credits.published = published.clone();
            }
        }
        Ok(playback)
    }

    pub async fn up_next(&mut self) -> Result<Vec<MediaItem>> {
        Ok(Vec::new())
    }

    /// Other books from the library of the last session, in random order.
    pub async fn shelf(&mut self, item: &MediaItem) -> Result<Vec<ShelfBook>> {
        let Some(lib) = self.library.clone() else {
            return Ok(Vec::new());
        };
        let path = format!(
            "/api/libraries/{lib}/items?limit={}&minified=1&sort=random",
            SHELF + 1
        );
        let Some((list, _)) = self.get(&path).await? else {
            return Ok(Vec::new());
        };
        Ok(shelf_books(&list, &item.id))
    }

    /// Covers need no login on Audiobookshelf.
    pub async fn art(&self, art: &ArtRef) -> Result<Vec<u8>> {
        let res = self
            .http
            .get(format!(
                "{}/api/items/{}/cover?width=1200&format=jpeg",
                self.settings.url, art.0
            ))
            .send()
            .await?;
        check_status(&res, SERVICE)?;
        Ok(res.bytes().await?.to_vec())
    }
}

fn unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// The number and the release date (YYYY-MM-DD) of one episode, from a
/// podcast library item.
fn episode_facts(item: &Value, episode: &str) -> (Option<String>, Option<String>) {
    let Some(e) = item
        .pointer("/media/episodes")
        .and_then(Value::as_array)
        .and_then(|a| {
            a.iter()
                .find(|e| text(e, "/id").as_deref() == Some(episode))
        })
    else {
        return (None, None);
    };
    let number = text(e, "/episode").or_else(|| {
        e.get("episode")
            .and_then(Value::as_u64)
            .map(|n| n.to_string())
    });
    let date = e
        .get("publishedAt")
        .and_then(Value::as_i64)
        .filter(|ms| *ms > 0)
        .map(|ms| ymd(ms.div_euclid(86_400_000)));
    (number, date)
}

/// Days since 1970-01-01 as YYYY-MM-DD (the civil calendar, UTC).
/// The books of a library list, without the book `not`.
fn shelf_books(list: &Value, not: &str) -> Vec<ShelfBook> {
    list.pointer("/results")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|b| text(b, "/id").as_deref() != Some(not))
        .filter_map(|b| {
            Some(ShelfBook {
                title: text(b, "/media/metadata/title")?,
                author: text(b, "/media/metadata/authorName"),
            })
        })
        .take(SHELF)
        .collect()
}

fn ymd(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn text(v: &Value, ptr: &str) -> Option<String> {
    v.pointer(ptr)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// An open session as Playback. `now` is the time of the server, in ms.
fn now_playing(s: &Value, now: i64) -> Playback {
    let updated = s.get("updatedAt").and_then(Value::as_i64).unwrap_or(0);
    let age = Duration::from_millis(now.saturating_sub(updated).max(0) as u64);
    if age > STALE {
        return Playback::Idle;
    }
    let Some(item_id) = text(s, "/libraryItemId") else {
        return Playback::Idle;
    };
    let episode = text(s, "/episodeId");
    let podcast = s.get("mediaType").and_then(Value::as_str) == Some("podcast");
    let title = text(s, "/displayTitle").unwrap_or_else(|| "Untitled".into());
    let mut credits = Credits::default();
    let (subtitle, context) = if podcast {
        credits.publisher = text(s, "/mediaMetadata/author");
        (
            text(s, "/mediaMetadata/title").or_else(|| text(s, "/displayAuthor")),
            None,
        )
    } else {
        credits.narrator = s
            .pointer("/mediaMetadata/narrators")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|n| !n.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|n| !n.is_empty())
            .or_else(|| text(s, "/mediaMetadata/narratorName"));
        credits.series = text(s, "/mediaMetadata/series/0/name");
        credits.part = text(s, "/mediaMetadata/series/0/sequence");
        let series = s
            .pointer("/mediaMetadata/series/0")
            .and_then(|x| {
                let name = text(x, "/name")?;
                Some(match text(x, "/sequence") {
                    Some(n) => format!("{name} #{n}"),
                    None => name,
                })
            })
            .or_else(|| text(s, "/mediaMetadata/seriesName"));
        (text(s, "/displayAuthor"), series)
    };
    let secs = |k: &str| s.get(k).and_then(Value::as_f64).filter(|v| *v >= 0.0);
    let duration_ms = secs("duration").map(|d| (d * 1000.0) as u64);
    let paused = age > PLAYING_WINDOW;
    // The position at the last sync, plus the time since, while it plays.
    let progress_ms = secs("currentTime").map(|c| {
        let p = (c * 1000.0) as u64 + if paused { 0 } else { age.as_millis() as u64 };
        duration_ms.map_or(p, |d| p.min(d))
    });
    Playback::Playing {
        item: MediaItem {
            kind: if podcast {
                MediaKind::PodcastEpisode
            } else {
                MediaKind::Audiobook
            },
            id: match &episode {
                Some(e) => format!("{item_id}/{e}"),
                None => item_id.clone(),
            },
            title,
            subtitle,
            context,
            duration_ms,
            credits,
            art: s
                .get("coverPath")
                .and_then(Value::as_str)
                .filter(|p| !p.is_empty())
                .map(|_| ArtRef(item_id)),
            wide: None,
        },
        progress_ms,
        paused,
    }
}

// ---- Login ----

pub struct Flow {
    http: reqwest::Client,
}

fn form(url: Option<&str>, username: Option<&str>) -> LinkStep {
    let mut u = Field::new("url", "Server address", "url").placeholder("http://books.local:13378");
    if let Some(v) = url {
        u = u.value(v);
    }
    let mut n = Field::new("username", "Username", "text");
    if let Some(v) = username {
        n = n.value(v);
    }
    LinkStep::Form {
        title: "Link an Audiobookshelf server".into(),
        intro: "Gatefold shows the audiobook or the podcast that this user plays. The user does not need admin rights.".into(),
        steps: vec![],
        copy: vec![],
        link: None,
        fields: vec![
            u,
            n,
            Field::new("password", "Password", "password")
                .help("Gatefold uses the password one time to log in. It keeps a token, not the password."),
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
        let res = match self
            .http
            .post(format!("{url}/login"))
            .header("x-return-tokens", "true")
            .json(&serde_json::json!({ "username": username, "password": password }))
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                let ProviderError::Network(e) = ProviderError::from(e) else {
                    return again("The server sent a response that Gatefold cannot read.");
                };
                return again(&crate::connect_message(&url, &e));
            }
        };
        match res.status().as_u16() {
            200 => {}
            401 => return again("The server refused this username or password."),
            429 => {
                return again(
                    "The server refused more logins for some minutes. Wait, then try again.",
                );
            }
            404 => return again("This address is not an Audiobookshelf server."),
            s => return again(&format!("The server sent HTTP {s}.")),
        }
        let body: Value = match res.json().await {
            Ok(b) => b,
            Err(_) => return again("This address is not an Audiobookshelf server."),
        };
        let secret = Secret {
            refresh_token: text(&body, "/user/refreshToken"),
            token: None,
        };
        let secret = if secret.refresh_token.is_some() {
            secret
        } else if let Some(t) = text(&body, "/user/token") {
            Secret {
                refresh_token: None,
                token: Some(t),
            }
        } else {
            return again("The server gave no token. Is this an Audiobookshelf server?");
        };
        let host = url::Url::parse(&url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_default();
        Ok(StepResult::Linked(Linked {
            provider: ProviderKind::Audiobookshelf,
            label: format!("{username} on {host}"),
            settings: serde_json::to_value(Settings {
                url,
                username: username.into(),
            })
            .expect("json"),
            secret: serde_json::to_value(secret).expect("json"),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn book(updated: i64) -> Value {
        json!({
            "id": "s1", "libraryItemId": "li1", "episodeId": null, "mediaType": "book",
            "displayTitle": "The Lighthouse Keeper", "displayAuthor": "Ada Quill",
            "duration": 36000.5, "currentTime": 100.0, "updatedAt": updated,
            "coverPath": "/audiobooks/x/cover.jpg",
            "mediaMetadata": {"title": "The Lighthouse Keeper",
                "narrators": ["Tomás Reyes", " "],
                "series": [{"id": "x", "name": "Harbour Tales", "sequence": "2"}]}
        })
    }

    #[test]
    fn a_recent_sync_plays_and_an_old_sync_is_a_pause() {
        let t = 1_800_000_000_000;
        let Playback::Playing {
            item,
            progress_ms,
            paused,
        } = now_playing(&book(t), t + 10_000)
        else {
            panic!()
        };
        assert!(!paused);
        assert_eq!(item.kind, MediaKind::Audiobook);
        assert_eq!(item.id, "li1");
        assert_eq!(item.subtitle.as_deref(), Some("Ada Quill"));
        assert_eq!(item.context.as_deref(), Some("Harbour Tales #2"));
        assert_eq!(item.credits.narrator.as_deref(), Some("Tomás Reyes"));
        assert_eq!(item.credits.series.as_deref(), Some("Harbour Tales"));
        assert_eq!(item.credits.part.as_deref(), Some("2"));
        assert_eq!(item.art, Some(ArtRef("li1".into())));
        assert_eq!(progress_ms, Some(110_000));
        let Playback::Playing {
            paused,
            progress_ms,
            ..
        } = now_playing(&book(t), t + 120_000)
        else {
            panic!()
        };
        assert!(paused);
        assert_eq!(progress_ms, Some(100_000));
        assert_eq!(now_playing(&book(t), t + 3 * 3600 * 1000), Playback::Idle);
    }

    #[test]
    fn the_shelf_has_the_other_books_only() {
        let list = json!({"results": [
            {"id": "li1", "media": {"metadata": {"title": "The Lighthouse Keeper"}}},
            {"id": "li2", "media": {"metadata": {"title": "Salt Road", "authorName": "N. Okoro"}}},
            {"id": "li3", "media": {"metadata": {"title": "Quiet Water"}}},
            {"id": "li4", "media": {"metadata": {}}},
        ]});
        let books = shelf_books(&list, "li1");
        assert_eq!(books.len(), 2);
        assert_eq!(books[0].title, "Salt Road");
        assert_eq!(books[0].author.as_deref(), Some("N. Okoro"));
        assert_eq!(books[1].author, None);
    }

    #[test]
    fn an_episode_shows_the_podcast_name() {
        let s = json!({
            "libraryItemId": "pod1", "episodeId": "ep9", "mediaType": "podcast",
            "displayTitle": "Episode 9: Fog", "displayAuthor": "Coast Radio",
            "duration": 1800, "currentTime": 60, "updatedAt": 1000,
            "coverPath": "", "mediaMetadata": {"title": "Shipping Forecasts"}
        });
        let Playback::Playing { item, .. } = now_playing(&s, 2000) else {
            panic!()
        };
        assert_eq!(item.kind, MediaKind::PodcastEpisode);
        assert_eq!(item.id, "pod1/ep9");
        assert_eq!(item.title, "Episode 9: Fog");
        assert_eq!(item.subtitle.as_deref(), Some("Shipping Forecasts"));
        assert_eq!(item.art, None);
    }

    #[test]
    fn the_episode_number_and_date_come_from_the_item() {
        let item = json!({"media": {"episodes": [
            {"id": "ep8", "episode": "8", "publishedAt": 1},
            {"id": "ep9", "episode": "9", "publishedAt": 1_797_552_000_000_i64}
        ]}});
        assert_eq!(
            episode_facts(&item, "ep9"),
            (Some("9".into()), Some("2026-12-18".into()))
        );
        assert_eq!(episode_facts(&item, "nope"), (None, None));
        assert_eq!(ymd(0), "1970-01-01");
        assert_eq!(ymd(11_016), "2000-02-29");
    }
}
