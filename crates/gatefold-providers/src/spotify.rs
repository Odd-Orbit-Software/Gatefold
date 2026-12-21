//! Spotify, direct only.
//!
//! Each owner makes a Spotify app and pastes its Client ID into Gatefold.
//! The login is OAuth with PKCE, so there is no client secret. Spotify
//! accepts plain `http` redirects only for loopback addresses, so the owner
//! pastes back the address of the page that does not load (docs/planning/
//! services.md).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{
    ArtRef, CopyValue, Credits, Field, Input, LinkStep, Linked, MediaItem, MediaKind, Playback,
    ProviderError, ProviderKind, Result, StepResult, check_status, field, random_hex,
};

pub const REDIRECT_URI: &str = "http://127.0.0.1:43117/callback";
/// `user-modify-playback-state` is for the side buttons (play, pause, next,
/// previous). Accounts that were linked before it must link again to use
/// the buttons.
const SCOPES: &str =
    "user-read-currently-playing user-read-playback-state user-modify-playback-state";
const ACCOUNTS: &str = "https://accounts.spotify.com";
const API: &str = "https://api.spotify.com/v1";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Secret {
    pub client_id: String,
    pub access_token: String,
    pub refresh_token: String,
    /// Unix seconds.
    pub expires_at: u64,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub struct Client {
    http: reqwest::Client,
    secret: Secret,
    changed: bool,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: u64,
}

impl Client {
    pub fn new(http: reqwest::Client, secret: Secret) -> Self {
        Self {
            http,
            secret,
            changed: false,
        }
    }

    pub fn take_changed_secret(&mut self) -> Option<Value> {
        std::mem::take(&mut self.changed).then(|| serde_json::to_value(&self.secret).expect("json"))
    }

    async fn refresh(&mut self) -> Result<()> {
        let res = self
            .http
            .post(format!("{ACCOUNTS}/api/token"))
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", self.secret.refresh_token.as_str()),
                ("client_id", self.secret.client_id.as_str()),
            ])
            .send()
            .await?;
        if res.status().as_u16() == 400 {
            return Err(ProviderError::Auth(
                "Spotify refused the login. Link the account again".into(),
            ));
        }
        check_status(&res, "Spotify")?;
        let t: TokenResponse = res.json().await?;
        self.secret.access_token = t.access_token;
        if let Some(r) = t.refresh_token {
            self.secret.refresh_token = r;
        }
        self.secret.expires_at = unix_now() + t.expires_in;
        self.changed = true;
        Ok(())
    }

    /// GET with the access token. Refresh the token first when it ends in
    /// less than a minute, and one time again after a 401.
    async fn get(&mut self, url: &str) -> Result<reqwest::Response> {
        if self.secret.expires_at < unix_now() + 60 {
            self.refresh().await?;
        }
        for attempt in 0..2 {
            let res = self
                .http
                .get(url)
                .bearer_auth(&self.secret.access_token)
                .send()
                .await?;
            if res.status().as_u16() == 401 && attempt == 0 {
                self.refresh().await?;
                continue;
            }
            if res.status().as_u16() == 429 {
                let retry = res
                    .headers()
                    .get(reqwest::header::RETRY_AFTER)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(30);
                let body = res.text().await.unwrap_or_default();
                return Err(ProviderError::RateLimited {
                    retry_after: Duration::from_secs(retry),
                    quota: body.contains("QUOTA_EXCEEDED"),
                });
            }
            check_status(&res, "Spotify")?;
            return Ok(res);
        }
        Err(ProviderError::Auth("Spotify refused the login".into()))
    }

    /// Play, pause, next or previous. Spotify needs Premium for this, and
    /// the login needs the `user-modify-playback-state` scope.
    pub async fn control(&mut self, c: crate::Control, paused: bool) -> crate::ControlResult {
        use crate::{Control, ControlResult};
        let (method, path) = match c {
            Control::PlayPause if paused => (reqwest::Method::PUT, "me/player/play"),
            Control::PlayPause => (reqwest::Method::PUT, "me/player/pause"),
            Control::Next => (reqwest::Method::POST, "me/player/next"),
            Control::Previous => (reqwest::Method::POST, "me/player/previous"),
        };
        if self.secret.expires_at < unix_now() + 60
            && let Err(e) = self.refresh().await
        {
            return ControlResult::Failed(e.to_string());
        }
        let res = match self
            .http
            .request(method, format!("{API}/{path}"))
            .bearer_auth(&self.secret.access_token)
            .header(reqwest::header::CONTENT_LENGTH, "0")
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => return ControlResult::Failed(ProviderError::from(e).to_string()),
        };
        match res.status().as_u16() {
            200..=299 => ControlResult::Done,
            401 | 403 => {
                ControlResult::Failed(control_refusal(&res.text().await.unwrap_or_default()).into())
            }
            404 => ControlResult::Failed("Spotify has no active player".into()),
            429 => ControlResult::Failed("Spotify asks Gatefold to wait".into()),
            s => ControlResult::Failed(format!("Spotify sent HTTP {s}")),
        }
    }

    pub async fn poll(&mut self) -> Result<Playback> {
        let res = self
            .get(&format!(
                "{API}/me/player/currently-playing?additional_types=track,episode"
            ))
            .await?;
        if res.status().as_u16() == 204 {
            return Ok(Playback::Idle);
        }
        let body: Value = res.json().await?;
        Ok(now_playing(&body))
    }

    pub async fn up_next(&mut self) -> Result<Vec<MediaItem>> {
        let res = self.get(&format!("{API}/me/player/queue")).await?;
        if res.status().as_u16() == 204 {
            return Ok(Vec::new());
        }
        let body: Value = res.json().await?;
        Ok(body
            .get("queue")
            .and_then(Value::as_array)
            .map(|q| {
                q.iter()
                    .filter_map(media_item)
                    .take(crate::UP_NEXT)
                    .collect()
            })
            .unwrap_or_default())
    }

    pub async fn art(&self, art: &ArtRef) -> Result<Vec<u8>> {
        let u = url::Url::parse(&art.0)
            .map_err(|_| ProviderError::Unexpected("bad art address".into()))?;
        if u.scheme() != "https"
            || !u
                .host_str()
                .is_some_and(|h| h.ends_with(".scdn.co") || h.ends_with(".spotifycdn.com"))
        {
            return Err(ProviderError::Unexpected(
                "the art is not on the Spotify image server".into(),
            ));
        }
        let res = self.http.get(u).send().await?;
        check_status(&res, "Spotify")?;
        Ok(res.bytes().await?.to_vec())
    }
}

/// The largest image.
fn largest(images: Option<&Value>) -> Option<ArtRef> {
    images?
        .as_array()?
        .iter()
        .max_by_key(|i| i.get("width").and_then(Value::as_u64).unwrap_or(0))
        .and_then(|i| i.get("url").and_then(Value::as_str))
        .map(|u| ArtRef(u.into()))
}

pub(crate) fn media_item(i: &Value) -> Option<MediaItem> {
    let s = |p: &str| {
        i.pointer(p)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    let id = s("/id").or_else(|| s("/uri"))?;
    let duration_ms = i.get("duration_ms").and_then(Value::as_u64);
    Some(match i.get("type").and_then(Value::as_str) {
        Some("episode") => MediaItem {
            kind: MediaKind::PodcastEpisode,
            id,
            title: s("/name").unwrap_or_default(),
            subtitle: s("/show/name"),
            context: s("/show/publisher"),
            duration_ms,
            credits: Credits {
                publisher: s("/show/publisher"),
                // "2026-12-18". A date with a lower precision ("2026") is
                // not a day, so the ticket does not show it.
                published: s("/release_date").filter(|d| d.len() == 10),
                ..Default::default()
            },
            art: largest(i.get("images")).or_else(|| largest(i.pointer("/show/images"))),
            wide: None,
        },
        _ => MediaItem {
            kind: MediaKind::Track,
            id,
            title: s("/name").unwrap_or_default(),
            subtitle: i
                .get("artists")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.get("name").and_then(Value::as_str))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .filter(|a| !a.is_empty()),
            context: s("/album/name"),
            duration_ms,
            credits: Credits {
                album_artist: i
                    .pointer("/album/artists")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.get("name").and_then(Value::as_str))
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .filter(|a| !a.is_empty()),
                ..Default::default()
            },
            art: largest(i.pointer("/album/images")),
            wide: None,
        },
    })
}

pub(crate) fn now_playing(body: &Value) -> Playback {
    let Some(item) = body
        .get("item")
        .filter(|i| !i.is_null())
        .and_then(media_item)
    else {
        return Playback::Idle;
    };
    Playback::Playing {
        item,
        progress_ms: body.get("progress_ms").and_then(Value::as_u64),
        paused: !body
            .get("is_playing")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    }
}

pub struct Flow {
    http: reqwest::Client,
    client_id: String,
    verifier: String,
    state: String,
}

fn client_id_step() -> LinkStep {
    LinkStep::Form {
        title: "Link Spotify".into(),
        intro: "Spotify lets each person make a small app for their own account. Gatefold uses your app, so you need a Spotify Premium account. One app works for up to six people in your home.".into(),
        steps: vec![
            "Open the Spotify developer dashboard and log in. Select Create app.".into(),
            "Type a name, for example Gatefold, and a short description.".into(),
            "Copy the redirect address below into Redirect URIs, then select Add.".into(),
            "Under the APIs, select Web API. Accept the terms, then select Save.".into(),
            "Open the settings of the app. Copy the Client ID and paste it here.".into(),
        ],
        copy: vec![CopyValue { label: "Redirect URI", value: REDIRECT_URI.into() }],
        link: Some(("https://developer.spotify.com/dashboard".into(), "Open the developer dashboard".into())),
        fields: vec![Field::new("client_id", "Client ID", "text").placeholder("32 letters and digits")],
        submit: "Continue",
    }
}

fn paste_step(authorize: String) -> LinkStep {
    LinkStep::Form {
        title: "Allow Gatefold to see what plays".into(),
        intro: "Gatefold asks only to read what plays now and what plays next.".into(),
        steps: vec![
            "Select Open Spotify, then select Agree.".into(),
            "Spotify then opens a page that does not load. This is correct.".into(),
            "Copy the full address of that page from the address bar and paste it here.".into(),
        ],
        copy: vec![],
        link: Some((authorize, "Open Spotify".into())),
        fields: vec![
            Field::new("address", "Address of the page", "url")
                .placeholder("http://127.0.0.1:43117/callback?code=…"),
        ],
        submit: "Link Spotify",
    }
}

impl Flow {
    pub fn start(http: reqwest::Client) -> (Self, LinkStep) {
        (
            Self {
                http,
                client_id: String::new(),
                verifier: String::new(),
                state: String::new(),
            },
            client_id_step(),
        )
    }

    fn authorize_url(&self) -> String {
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(self.verifier.as_bytes()));
        let mut u = url::Url::parse(&format!("{ACCOUNTS}/authorize")).expect("url");
        u.query_pairs_mut()
            .append_pair("client_id", &self.client_id)
            .append_pair("response_type", "code")
            .append_pair("redirect_uri", REDIRECT_URI)
            .append_pair("code_challenge_method", "S256")
            .append_pair("code_challenge", &challenge)
            .append_pair("scope", SCOPES)
            .append_pair("state", &self.state);
        u.into()
    }

    pub async fn step(&mut self, input: &Input) -> Result<StepResult> {
        if self.client_id.is_empty() || field(input, "client_id").is_some() {
            let Some(id) = field(input, "client_id") else {
                return Ok(StepResult::Retry(
                    client_id_step(),
                    "Paste the Client ID of your Spotify app.".into(),
                ));
            };
            if id.len() != 32 || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Ok(StepResult::Retry(client_id_step(), "A Client ID has 32 letters and digits. Copy it again from the settings of the app.".into()));
            }
            self.client_id = id.to_string();
            // 64 hex characters: a PKCE verifier must have 43 to 128.
            self.verifier = random_hex(32);
            self.state = random_hex(12);
            return Ok(StepResult::Next(paste_step(self.authorize_url())));
        }
        let again = |m: &str| {
            Ok(StepResult::Retry(
                paste_step(self.authorize_url()),
                m.to_string(),
            ))
        };
        let Some(address) = field(input, "address") else {
            return again("Paste the address of the page.");
        };
        let Ok(u) = url::Url::parse(address) else {
            return again("This is not the address of the page. Copy it again.");
        };
        let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
        if let Some(e) = q.get("error") {
            return again(&format!(
                "Spotify did not allow access ({e}). Select Open Spotify again, then select Agree."
            ));
        }
        if q.get("state") != Some(&self.state) {
            return again("This address is from an older try. Select Open Spotify again.");
        }
        let Some(code) = q.get("code") else {
            return again("The address has no code. Copy the full address.");
        };
        let res = self
            .http
            .post(format!("{ACCOUNTS}/api/token"))
            .form(&[
                ("grant_type", "authorization_code"),
                ("code", code.as_str()),
                ("redirect_uri", REDIRECT_URI),
                ("client_id", self.client_id.as_str()),
                ("code_verifier", self.verifier.as_str()),
            ])
            .send()
            .await?;
        if res.status().as_u16() == 400 {
            let body = res.text().await.unwrap_or_default();
            tracing::info!("spotify token exchange refused: {body}");
            return again(
                "Spotify refused the code. Codes work one time and for a short time only. Select Open Spotify again.",
            );
        }
        check_status(&res, "Spotify")?;
        let t: TokenResponse = res.json().await?;
        let secret = Secret {
            client_id: self.client_id.clone(),
            access_token: t.access_token,
            refresh_token: t.refresh_token.unwrap_or_default(),
            expires_at: unix_now() + t.expires_in,
        };
        let me: Value = self
            .http
            .get(format!("{API}/me"))
            .bearer_auth(&secret.access_token)
            .send()
            .await?
            .json()
            .await
            .unwrap_or_default();
        let who = me
            .get("display_name")
            .and_then(Value::as_str)
            .or_else(|| me.get("id").and_then(Value::as_str))
            .unwrap_or("Spotify user");
        Ok(StepResult::Linked(Linked {
            provider: ProviderKind::Spotify,
            label: who.to_string(),
            settings: serde_json::json!({ "client_id": self.client_id }),
            secret: serde_json::to_value(secret).expect("json"),
        }))
    }
}

/// Why Spotify refused a player command, from its error body.
fn control_refusal(body: &str) -> &'static str {
    let b = body.to_ascii_lowercase();
    if b.contains("premium") {
        "Spotify lets apps control the player only with Premium"
    } else if b.contains("scope") || b.contains("permission") {
        "link Spotify again in Services to let the buttons control it"
    } else {
        "Spotify refused the command"
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_the_reason_for_a_refused_command() {
        use super::control_refusal as why;
        assert!(why(r#"{"error":{"status":403,"message":"Player command failed: Premium required","reason":"PREMIUM_REQUIRED"}}"#).contains("Premium"));
        assert!(
            why(r#"{"error":{"status":403,"message":"Insufficient client scope"}}"#)
                .contains("link Spotify again")
        );
        assert_eq!(why(""), "Spotify refused the command");
    }

    use super::*;
    use serde_json::json;

    #[test]
    fn reads_a_track_and_its_largest_image() {
        let body = json!({"is_playing": true, "progress_ms": 1000, "item": {
            "type": "track", "id": "t1", "name": "Song", "duration_ms": 180000,
            "artists": [{"name": "A"}, {"name": "B"}],
            "album": {"name": "LP", "images": [
                {"url": "https://i.scdn.co/image/small", "width": 64},
                {"url": "https://i.scdn.co/image/big", "width": 640}]}}});
        let Playback::Playing {
            item,
            paused,
            progress_ms,
        } = now_playing(&body)
        else {
            panic!()
        };
        assert!(!paused);
        assert_eq!(progress_ms, Some(1000));
        assert_eq!(item.subtitle.as_deref(), Some("A, B"));
        assert_eq!(item.art, Some(ArtRef("https://i.scdn.co/image/big".into())));
    }

    #[test]
    fn paused_and_empty_items() {
        let body = json!({"is_playing": false, "item": {"type": "episode", "id": "e", "name": "Ep", "show": {"name": "Pod"}}});
        let Playback::Playing { item, paused, .. } = now_playing(&body) else {
            panic!()
        };
        assert!(paused);
        assert_eq!(item.kind, MediaKind::PodcastEpisode);
        assert_eq!(
            now_playing(&json!({"is_playing": true, "item": null})),
            Playback::Idle
        );
    }

    #[tokio::test]
    async fn the_flow_checks_the_client_id_and_the_state() {
        let http = crate::http_client().unwrap();
        let (mut f, _) = Flow::start(http);
        let mut input = Input::new();
        input.insert("client_id".into(), "short".into());
        assert!(matches!(
            f.step(&input).await.unwrap(),
            StepResult::Retry(..)
        ));
        input.insert(
            "client_id".into(),
            "0123456789abcdef0123456789abcdef".into(),
        );
        let StepResult::Next(LinkStep::Form {
            link: Some((url, _)),
            ..
        }) = f.step(&input).await.unwrap()
        else {
            panic!()
        };
        assert!(url.contains("code_challenge_method=S256"));
        assert!(url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A43117%2Fcallback"));
        let mut paste = Input::new();
        paste.insert(
            "address".into(),
            "http://127.0.0.1:43117/callback?code=abc&state=wrong".into(),
        );
        let StepResult::Retry(_, msg) = f.step(&paste).await.unwrap() else {
            panic!()
        };
        assert!(msg.contains("older try"));
    }
}
