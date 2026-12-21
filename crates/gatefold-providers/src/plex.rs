//! Plex, for music and video.
//!
//! Login without a redirect: Gatefold asks plex.tv for a PIN, the owner types
//! it at plex.tv/link, and Gatefold polls the PIN until it has a token. Then
//! the owner selects a server and a connection. `GET /status/sessions` lists
//! the sessions on the server. This possibly needs the token of the server
//! owner, so Gatefold notes in the label when the account does not own the
//! server.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    ArtRef, Choice, Credits, Input, LinkStep, Linked, MediaItem, MediaKind, Playback,
    ProviderError, ProviderKind, Result, StepResult, check_status, random_hex,
};

const PLEX_TV: &str = "https://plex.tv";
const SERVICE: &str = "The Plex server";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub server_url: String,
    pub server_name: String,
    pub client_id: String,
    pub user_id: String,
    pub username: String,
    pub owned: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Secret {
    /// The access token for the server.
    pub token: String,
}

fn headers(
    rb: reqwest::RequestBuilder,
    client_id: &str,
    token: Option<&str>,
) -> reqwest::RequestBuilder {
    let rb = rb
        .header(reqwest::header::ACCEPT, "application/json")
        .header("X-Plex-Product", "Gatefold")
        .header("X-Plex-Version", env!("CARGO_PKG_VERSION"))
        .header("X-Plex-Device-Name", "Gatefold frame")
        .header("X-Plex-Client-Identifier", client_id);
    match token {
        Some(t) => rb.header("X-Plex-Token", t),
        None => rb,
    }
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

    fn get(&self, path: &str) -> reqwest::RequestBuilder {
        headers(
            self.http.get(format!("{}{path}", self.settings.server_url)),
            &self.settings.client_id,
            Some(&self.secret.token),
        )
    }

    pub async fn poll(&mut self) -> Result<Playback> {
        let res = self.get("/status/sessions").send().await?;
        check_status(&res, SERVICE)?;
        let body: Value = res.json().await?;
        Ok(now_playing(&body, &self.settings))
    }

    pub async fn up_next(&mut self) -> Result<Vec<MediaItem>> {
        // Play queues depend on the client. Not supported yet.
        Ok(Vec::new())
    }

    pub async fn art(&self, art: &ArtRef) -> Result<Vec<u8>> {
        let res = self
            .get("/photo/:/transcode")
            .query(&[
                ("width", "1200"),
                ("height", "1600"),
                ("minSize", "1"),
                ("upscale", "1"),
                ("url", &art.0),
            ])
            .send()
            .await?;
        check_status(&res, SERVICE)?;
        Ok(res.bytes().await?.to_vec())
    }
}

fn s(v: &Value, k: &str) -> Option<String> {
    match v.get(k) {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

pub(crate) fn media_item(m: &Value) -> Option<MediaItem> {
    let ty = s(m, "type")?;
    let (kind, subtitle, context, art) = match ty.as_str() {
        "track" => (
            MediaKind::Track,
            s(m, "originalTitle").or_else(|| s(m, "grandparentTitle")),
            s(m, "parentTitle"),
            s(m, "parentThumb").or_else(|| s(m, "thumb")),
        ),
        "movie" => (MediaKind::Movie, None, s(m, "year"), s(m, "thumb")),
        "episode" => {
            let se = match (s(m, "parentIndex"), s(m, "index")) {
                (Some(a), Some(b)) => Some(format!("S{a} · E{b}")),
                _ => None,
            };
            (
                MediaKind::TvEpisode,
                s(m, "grandparentTitle"),
                se,
                s(m, "grandparentThumb").or_else(|| s(m, "thumb")),
            )
        }
        _ => (MediaKind::Other, None, None, s(m, "thumb")),
    };
    Some(MediaItem {
        kind,
        id: s(m, "ratingKey")?,
        title: s(m, "title").unwrap_or_default(),
        subtitle,
        context,
        duration_ms: m.get("duration").and_then(Value::as_u64),
        credits: if kind.is_video() {
            let tv = kind == MediaKind::TvEpisode;
            Credits {
                season: s(m, "parentIndex").filter(|_| tv),
                episode: s(m, "index").filter(|_| tv),
                year: s(m, "year"),
                rating: s(m, "contentRating"),
                ..Default::default()
            }
        } else if kind == MediaKind::Track {
            Credits {
                album_artist: s(m, "grandparentTitle"),
                ..Default::default()
            }
        } else {
            Default::default()
        },
        art: art.map(ArtRef),
        // The frame of an episode, or the backdrop.
        wide: match ty.as_str() {
            "episode" => s(m, "thumb").or_else(|| s(m, "grandparentArt")),
            "movie" => s(m, "art"),
            _ => None,
        }
        .map(ArtRef),
    })
}

fn is_mine(m: &Value, st: &Settings) -> bool {
    let Some(u) = m.get("User") else { return false };
    let title = s(u, "title").unwrap_or_default();
    let id = s(u, "id").unwrap_or_default();
    title.eq_ignore_ascii_case(&st.username) || id == st.user_id || (st.owned && id == "1")
}

pub(crate) fn now_playing(body: &Value, st: &Settings) -> Playback {
    let mut best: Option<Playback> = None;
    for m in body
        .pointer("/MediaContainer/Metadata")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if !is_mine(m, st) {
            continue;
        }
        let Some(item) = media_item(m) else { continue };
        let paused = m.pointer("/Player/state").and_then(Value::as_str) == Some("paused");
        let progress_ms = m.get("viewOffset").and_then(Value::as_u64);
        let replace = match &best {
            None => true,
            Some(Playback::Playing { paused: p, .. }) => *p && !paused,
            Some(Playback::Idle) => true,
        };
        if replace {
            best = Some(Playback::Playing {
                item,
                progress_ms,
                paused,
            });
        }
    }
    best.unwrap_or(Playback::Idle)
}

struct Connection {
    server_name: String,
    uri: String,
    token: String,
    owned: bool,
}

pub struct Flow {
    http: reqwest::Client,
    client_id: String,
    pin_id: u64,
    code: String,
    user: Option<(String, String)>,
    connections: Vec<Connection>,
}

fn code_step(code: &str) -> LinkStep {
    LinkStep::ShowCode {
        title: "Link Plex".into(),
        intro: "Open plex.tv/link on a phone or a computer, log in to Plex, and type this code."
            .into(),
        code: code.into(),
        url: "https://plex.tv/link".into(),
        poll_seconds: 3,
    }
}

impl Flow {
    pub async fn start(http: reqwest::Client) -> Result<(Self, LinkStep)> {
        let client_id = format!("gatefold-{}", random_hex(8));
        let res = headers(
            http.post(format!("{PLEX_TV}/api/v2/pins")),
            &client_id,
            None,
        )
        .send()
        .await?;
        check_status(&res, "plex.tv")?;
        let pin: Value = res.json().await?;
        let pin_id = pin
            .get("id")
            .and_then(Value::as_u64)
            .ok_or_else(|| ProviderError::Unexpected("plex.tv sent no PIN".into()))?;
        let code = s(&pin, "code")
            .ok_or_else(|| ProviderError::Unexpected("plex.tv sent no PIN".into()))?;
        let step = code_step(&code);
        Ok((
            Self {
                http,
                client_id,
                pin_id,
                code,
                user: None,
                connections: vec![],
            },
            step,
        ))
    }

    fn choose(&self) -> LinkStep {
        LinkStep::Choose {
            title: "Select the server".into(),
            intro: "Gatefold reads the playback from this server. A local address is faster."
                .into(),
            options: self
                .connections
                .iter()
                .enumerate()
                .map(|(i, c)| Choice {
                    value: i.to_string(),
                    label: c.server_name.clone(),
                    detail: Some(c.uri.clone()),
                })
                .collect(),
        }
    }

    pub async fn step(&mut self, input: &Input) -> Result<StepResult> {
        if self.user.is_none() {
            return self.wait_for_pin().await;
        }
        let Some(choice) = input
            .get("choice")
            .and_then(|c| c.parse::<usize>().ok())
            .filter(|i| *i < self.connections.len())
        else {
            return Ok(StepResult::Retry(self.choose(), "Select a server.".into()));
        };
        let c = &self.connections[choice];
        let res = headers(
            self.http.get(format!("{}/identity", c.uri)),
            &self.client_id,
            Some(&c.token),
        )
        .send()
        .await;
        if let Err(e) = res
            .map_err(ProviderError::from)
            .and_then(|r| check_status(&r, SERVICE))
        {
            return Ok(StepResult::Retry(
                self.choose(),
                format!("Gatefold cannot connect to this address: {e}. Try another address."),
            ));
        }
        let (user_id, username) = self.user.clone().expect("user");
        let label = if c.owned {
            format!("{username} on {}", c.server_name)
        } else {
            format!("{username} on {} (shared)", c.server_name)
        };
        Ok(StepResult::Linked(Linked {
            provider: ProviderKind::Plex,
            label,
            settings: serde_json::to_value(Settings {
                server_url: c.uri.clone(),
                server_name: c.server_name.clone(),
                client_id: self.client_id.clone(),
                user_id,
                username,
                owned: c.owned,
            })
            .expect("json"),
            secret: serde_json::to_value(Secret {
                token: c.token.clone(),
            })
            .expect("json"),
        }))
    }

    async fn wait_for_pin(&mut self) -> Result<StepResult> {
        let res = headers(
            self.http
                .get(format!("{PLEX_TV}/api/v2/pins/{}", self.pin_id)),
            &self.client_id,
            None,
        )
        .send()
        .await?;
        if res.status().as_u16() == 404 {
            return Err(ProviderError::Auth("the code expired. Start again".into()));
        }
        check_status(&res, "plex.tv")?;
        let pin: Value = res.json().await?;
        let Some(token) = s(&pin, "authToken") else {
            return Ok(StepResult::Next(code_step(&self.code)));
        };

        let res = headers(
            self.http.get(format!("{PLEX_TV}/api/v2/user")),
            &self.client_id,
            Some(&token),
        )
        .send()
        .await?;
        check_status(&res, "plex.tv")?;
        let user: Value = res.json().await?;
        let username = s(&user, "username")
            .or_else(|| s(&user, "title"))
            .unwrap_or_default();
        let user_id = s(&user, "id").unwrap_or_default();

        let res = headers(
            self.http.get(format!("{PLEX_TV}/api/v2/resources")),
            &self.client_id,
            Some(&token),
        )
        .query(&[("includeHttps", "1"), ("includeRelay", "0")])
        .send()
        .await?;
        check_status(&res, "plex.tv")?;
        let resources: Value = res.json().await?;
        self.connections = connections(&resources, &token);
        if self.connections.is_empty() {
            return Err(ProviderError::Unexpected(
                "this Plex account has no servers".into(),
            ));
        }
        self.user = Some((user_id, username));
        Ok(StepResult::Next(self.choose()))
    }
}

fn connections(resources: &Value, account_token: &str) -> Vec<Connection> {
    let mut out = vec![];
    for r in resources.as_array().into_iter().flatten() {
        if !s(r, "provides")
            .unwrap_or_default()
            .split(',')
            .any(|p| p == "server")
        {
            continue;
        }
        let name = s(r, "name").unwrap_or_else(|| "Plex server".into());
        let token = s(r, "accessToken").unwrap_or_else(|| account_token.to_string());
        let owned = r.get("owned").and_then(Value::as_bool).unwrap_or(false);
        let mut conns: Vec<&Value> = r
            .get("connections")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .collect();
        conns.retain(|c| !c.get("relay").and_then(Value::as_bool).unwrap_or(false));
        conns.sort_by_key(|c| !c.get("local").and_then(Value::as_bool).unwrap_or(false));
        for c in conns {
            if let Some(uri) = s(c, "uri") {
                out.push(Connection {
                    server_name: name.clone(),
                    uri: uri.trim_end_matches('/').into(),
                    token: token.clone(),
                    owned,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn st() -> Settings {
        Settings {
            server_url: "http://x".into(),
            server_name: "Den".into(),
            client_id: "c".into(),
            user_id: "777".into(),
            username: "alex".into(),
            owned: true,
        }
    }

    #[test]
    fn finds_the_owners_track_and_its_album_art() {
        let body = json!({"MediaContainer": {"Metadata": [
            {"type": "movie", "ratingKey": 5, "title": "Not mine", "User": {"id": "9", "title": "sam"}, "Player": {"state": "playing"}},
            {"type": "track", "ratingKey": "12", "title": "Song", "grandparentTitle": "Band", "parentTitle": "LP",
             "parentThumb": "/library/metadata/11/thumb/1", "duration": 200000, "viewOffset": 5000,
             "User": {"id": "1", "title": "Alex"}, "Player": {"state": "paused"}}
        ]}});
        let Playback::Playing {
            item,
            paused,
            progress_ms,
        } = now_playing(&body, &st())
        else {
            panic!()
        };
        assert!(paused);
        assert_eq!(progress_ms, Some(5000));
        assert_eq!(item.id, "12");
        assert_eq!(item.subtitle.as_deref(), Some("Band"));
        assert_eq!(
            item.art,
            Some(ArtRef("/library/metadata/11/thumb/1".into()))
        );
    }

    #[test]
    fn local_connections_come_first_and_relays_are_skipped() {
        let res = json!([
            {"name": "Den", "provides": "server", "owned": true, "accessToken": "srv", "connections": [
                {"uri": "https://1-2-3-4.abc.plex.direct:32400", "local": false},
                {"uri": "https://relay", "local": false, "relay": true},
                {"uri": "https://192-168-1-5.abc.plex.direct:32400", "local": true}
            ]},
            {"name": "Phone", "provides": "player", "connections": [{"uri": "http://p"}]}
        ]);
        let c = connections(&res, "acct");
        assert_eq!(c.len(), 2);
        assert!(c[0].uri.contains("192-168"));
        assert_eq!(c[0].token, "srv");
    }
}
