//! Music and video services.
//!
//! Each service is one module. A module gives three things:
//!
//! - a login flow ([`LinkFlow`]), as a list of steps that the web UI shows in
//!   one standard way,
//! - a client that reads the playback ([`Client::poll`]) and the next item
//!   ([`Client::up_next`]),
//! - an art fetch ([`Client::art`]). Art goes through Gatefold, because the
//!   art addresses of self-hosted servers contain credentials.
//!
//! The clients change API responses into Gatefold types only. The account
//! supervisor in the `gatefold` crate owns the poll timers, retries and the
//! storage of secrets.

use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub mod audiobookshelf;
pub mod jellyfin;
pub mod lastfm;
pub mod listenbrainz;
pub mod plex;
pub mod spotify;
pub mod subsonic;

/// The services that Gatefold can link.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    Spotify,
    /// Navidrome and other Subsonic servers.
    Subsonic,
    Jellyfin,
    Plex,
    /// Audiobooks and podcasts.
    Audiobookshelf,
    /// A bridge: the now-playing scrobble of a Last.fm user.
    Lastfm,
    /// A bridge: the playing-now listen of a ListenBrainz user.
    Listenbrainz,
}

impl ProviderKind {
    pub const ALL: [ProviderKind; 7] = [
        Self::Spotify,
        Self::Subsonic,
        Self::Jellyfin,
        Self::Plex,
        Self::Audiobookshelf,
        Self::Lastfm,
        Self::Listenbrainz,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Spotify => "Spotify",
            Self::Subsonic => "Navidrome",
            Self::Jellyfin => "Jellyfin",
            Self::Plex => "Plex",
            Self::Audiobookshelf => "Audiobookshelf",
            Self::Lastfm => "Last.fm",
            Self::Listenbrainz => "ListenBrainz",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.slug() == s)
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Spotify => "spotify",
            Self::Subsonic => "subsonic",
            Self::Jellyfin => "jellyfin",
            Self::Plex => "plex",
            Self::Audiobookshelf => "audiobookshelf",
            Self::Lastfm => "lastfm",
            Self::Listenbrainz => "listenbrainz",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Track,
    PodcastEpisode,
    Audiobook,
    Movie,
    TvEpisode,
    Other,
}

impl MediaKind {
    pub fn is_video(self) -> bool {
        matches!(self, Self::Movie | Self::TvEpisode)
    }
}

/// One item that plays. The panel shows these fields, never account names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MediaItem {
    pub kind: MediaKind,
    /// The id of the item at the service. Gatefold uses it to see a change
    /// of item.
    pub id: String,
    pub title: String,
    /// Artist, show or series.
    pub subtitle: Option<String>,
    /// Album, "S2 · E5" or the year.
    pub context: Option<String>,
    pub duration_ms: Option<u64>,
    /// More credits for the spoken-word scenes. Empty for music.
    #[serde(default, skip_serializing_if = "Credits::is_empty")]
    pub credits: Credits,
    /// Where to get the art. Only the provider can read it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub art: Option<ArtRef>,
    /// A wide picture of a film or a TV episode: the frame of the episode
    /// or the backdrop. Only the provider can read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wide: Option<ArtRef>,
}

/// The credits of an audiobook, a podcast episode, a film or a TV episode, where the service
/// gives them. Gatefold does not guess a missing value.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Credits {
    /// The reader of an audiobook.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub narrator: Option<String>,
    /// The name of the series of a book.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series: Option<String>,
    /// The position in the series, as the service writes it: "2", "2.5".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// The season of a TV episode: "2".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<String>,
    /// The number of a podcast or TV episode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episode: Option<String>,
    /// The release date of a podcast episode: YYYY-MM-DD.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,
    /// The publisher or the author of a podcast.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    /// The production year of a film or an episode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<String>,
    /// The age rating, as the server gives it: "15", "PG-13", "TV-MA".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<String>,
    /// The artist of the album of a track. For a compilation this is not
    /// the artist of the track ("Various Artists").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album_artist: Option<String>,
}

impl Credits {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// A reference to art. For self-hosted servers this is a path that needs the
/// account's credentials. For Spotify this is a public address.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtRef(pub String);

/// What an account plays now.
#[derive(Clone, Debug, PartialEq, Serialize)]
// One value at a time, for a short time: the size does not matter.
#[allow(clippy::large_enum_variant)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Playback {
    Idle,
    Playing {
        item: MediaItem,
        progress_ms: Option<u64>,
        paused: bool,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    /// A login is necessary. Polling stops until the owner links again.
    #[error("{0}")]
    Auth(String),
    #[error("rate limited")]
    RateLimited { retry_after: Duration, quota: bool },
    /// Wait, then try again.
    #[error("{0}")]
    Network(String),
    #[error("{0}")]
    Unexpected(String),
}

impl From<reqwest::Error> for ProviderError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_decode() {
            return Self::Unexpected(format!(
                "the server sent a response that Gatefold cannot read: {e}"
            ));
        }
        let mut msg = e.to_string();
        let mut src = std::error::Error::source(&e);
        while let Some(s) = src {
            msg = format!("{msg}: {s}");
            src = s.source();
        }
        Self::Network(msg)
    }
}

pub type Result<T, E = ProviderError> = std::result::Result<T, E>;

/// A command for the player of an account (a side button).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    PlayPause,
    Next,
    Previous,
}

/// The result of a [`Control`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ControlResult {
    Done,
    /// The service does not let Gatefold control its players.
    Unsupported,
    /// The command did not work. The message is for the web UI.
    Failed(String),
}

/// How many items of the queue Gatefold reads: NEXT and THEN.
pub const UP_NEXT: usize = 2;

/// How many other books Gatefold reads for the shelf.
pub const SHELF: usize = 8;

/// One other book in the library of the book that plays: the text for a
/// spine on the shelf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelfBook {
    pub title: String,
    pub author: Option<String>,
}

/// Check an HTTP status. 401 and 403 mean a new login is necessary.
pub(crate) fn check_status(res: &reqwest::Response, service: &str) -> Result<()> {
    let s = res.status();
    if s.is_success() {
        return Ok(());
    }
    match s.as_u16() {
        401 | 403 => Err(ProviderError::Auth(format!("{service} refused the login"))),
        429 => {
            let retry = res
                .headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(30);
            Err(ProviderError::RateLimited {
                retry_after: Duration::from_secs(retry),
                quota: false,
            })
        }
        500..=599 => Err(ProviderError::Network(format!(
            "{service} has a problem (HTTP {s})"
        ))),
        _ => Err(ProviderError::Unexpected(format!(
            "{service} sent HTTP {s}"
        ))),
    }
}

/// The HTTP client for all services. It uses the system certificates and the
/// ring provider (no AWS-LC to cross-compile), and it does not follow
/// redirects to other hosts.
// The ring provider has no post-quantum key exchange. That is acceptable for
// now-playing reads, and it avoids an AWS-LC cross-compile for the Pi.
#[allow(deprecated)]
pub fn http_client() -> anyhow_free::Result<reqwest::Client> {
    let mut roots = rustls::RootCertStore::empty();
    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    let tls = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|e| anyhow_free::Error(e.to_string()))?
    .with_root_certificates(roots)
    .with_no_client_auth();
    reqwest::Client::builder()
        .tls_backend_preconfigured(tls)
        // ListenBrainz asks for a contact address in the user agent. This is
        // the project page, never the owner.
        .user_agent(concat!(
            "Gatefold/",
            env!("CARGO_PKG_VERSION"),
            " ( https://github.com/Odd-Orbit-Software/Gatefold )"
        ))
        .redirect(reqwest::redirect::Policy::limited(3))
        .timeout(Duration::from_secs(15))
        .connect_timeout(Duration::from_secs(8))
        .pool_max_idle_per_host(2)
        .build()
        .map_err(|e| anyhow_free::Error(e.to_string()))
}

/// A small error type, so this crate does not need anyhow.
pub use reqwest;

pub mod anyhow_free {
    #[derive(Debug, thiserror::Error)]
    #[error("{0}")]
    pub struct Error(pub String);
    pub type Result<T> = std::result::Result<T, Error>;
}

/// A linked account: its client, ready to poll.
pub enum Client {
    Spotify(spotify::Client),
    Subsonic(subsonic::Client),
    Jellyfin(jellyfin::Client),
    Plex(plex::Client),
    Audiobookshelf(audiobookshelf::Client),
    Lastfm(lastfm::Client),
    Listenbrainz(listenbrainz::Client),
}

/// The stored form of a linked account. `settings` is not secret and the web
/// UI can show it. `secret` goes into the encrypted store only.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Linked {
    pub provider: ProviderKind,
    /// A name for the web UI, for example "Navidrome · alex". The panel never
    /// shows it.
    pub label: String,
    pub settings: serde_json::Value,
    pub secret: serde_json::Value,
}

impl Client {
    pub fn new(http: reqwest::Client, linked: &Linked) -> Result<Self> {
        let bad = |e: serde_json::Error| {
            ProviderError::Unexpected(format!("the stored account is not valid: {e}"))
        };
        Ok(match linked.provider {
            ProviderKind::Spotify => Self::Spotify(spotify::Client::new(
                http,
                serde_json::from_value(linked.secret.clone()).map_err(bad)?,
            )),
            ProviderKind::Subsonic => Self::Subsonic(subsonic::Client::new(
                http,
                serde_json::from_value(linked.settings.clone()).map_err(bad)?,
                serde_json::from_value(linked.secret.clone()).map_err(bad)?,
            )),
            ProviderKind::Jellyfin => Self::Jellyfin(jellyfin::Client::new(
                http,
                serde_json::from_value(linked.settings.clone()).map_err(bad)?,
                serde_json::from_value(linked.secret.clone()).map_err(bad)?,
            )),
            ProviderKind::Plex => Self::Plex(plex::Client::new(
                http,
                serde_json::from_value(linked.settings.clone()).map_err(bad)?,
                serde_json::from_value(linked.secret.clone()).map_err(bad)?,
            )),
            ProviderKind::Audiobookshelf => Self::Audiobookshelf(audiobookshelf::Client::new(
                http,
                serde_json::from_value(linked.settings.clone()).map_err(bad)?,
                serde_json::from_value(linked.secret.clone()).map_err(bad)?,
            )),
            ProviderKind::Lastfm => Self::Lastfm(lastfm::Client::new(
                http,
                serde_json::from_value(linked.settings.clone()).map_err(bad)?,
                serde_json::from_value(linked.secret.clone()).map_err(bad)?,
            )),
            ProviderKind::Listenbrainz => Self::Listenbrainz(listenbrainz::Client::new(
                http,
                serde_json::from_value(linked.settings.clone()).map_err(bad)?,
            )),
        })
    }

    pub async fn poll(&mut self) -> Result<Playback> {
        match self {
            Self::Spotify(c) => c.poll().await,
            Self::Subsonic(c) => c.poll().await,
            Self::Jellyfin(c) => c.poll().await,
            Self::Plex(c) => c.poll().await,
            Self::Audiobookshelf(c) => c.poll().await,
            Self::Lastfm(c) => c.poll().await,
            Self::Listenbrainz(c) => c.poll().await,
        }
    }

    /// The next items (at most [`UP_NEXT`]), if the service knows them. Call
    /// this only when the item changes.
    pub async fn up_next(&mut self) -> Result<Vec<MediaItem>> {
        match self {
            Self::Spotify(c) => c.up_next().await,
            Self::Subsonic(c) => c.up_next().await,
            Self::Jellyfin(c) => c.up_next().await,
            Self::Plex(c) => c.up_next().await,
            Self::Audiobookshelf(c) => c.up_next().await,
            Self::Lastfm(c) => c.up_next().await,
            Self::Listenbrainz(c) => c.up_next().await,
        }
    }

    /// Other books from the library of this book (at most [`SHELF`]), in
    /// random order, without the book itself. Empty if the service has no
    /// such list. Call this only when the book changes.
    pub async fn shelf(&mut self, item: &MediaItem) -> Result<Vec<ShelfBook>> {
        if item.kind != MediaKind::Audiobook {
            return Ok(Vec::new());
        }
        match self {
            Self::Jellyfin(c) => c.shelf(item).await,
            Self::Audiobookshelf(c) => c.shelf(item).await,
            _ => Ok(Vec::new()),
        }
    }

    /// Fetch art bytes (JPEG or PNG) for the panel and the web UI.
    pub async fn art(&self, art: &ArtRef) -> Result<Vec<u8>> {
        match self {
            Self::Spotify(c) => c.art(art).await,
            Self::Subsonic(c) => c.art(art).await,
            Self::Jellyfin(c) => c.art(art).await,
            Self::Plex(c) => c.art(art).await,
            Self::Audiobookshelf(c) => c.art(art).await,
            Self::Lastfm(c) => c.art(art).await,
            Self::Listenbrainz(c) => c.art(art).await,
        }
    }

    /// Send a command to the player that plays now. `paused` is the state of
    /// the last poll, for services that have no play-pause toggle.
    pub async fn control(&mut self, c: Control, paused: bool) -> ControlResult {
        match self {
            Self::Spotify(cl) => cl.control(c, paused).await,
            Self::Jellyfin(cl) => cl.control(c).await,
            _ => ControlResult::Unsupported,
        }
    }

    /// The secret, when the client changed it (a new Spotify token). The
    /// caller stores it, then the client clears the flag.
    pub fn take_changed_secret(&mut self) -> Option<serde_json::Value> {
        match self {
            Self::Spotify(c) => c.take_changed_secret(),
            Self::Audiobookshelf(c) => c.take_changed_secret(),
            _ => None,
        }
    }

    /// The service needs a fast poll after the expected end of the item.
    pub fn quota_limited(&self) -> bool {
        matches!(self, Self::Spotify(_))
    }
}

// ---- Login flows ----

/// One field of a form step.
#[derive(Clone, Debug, Serialize)]
pub struct Field {
    pub name: &'static str,
    pub label: &'static str,
    /// "text", "url", "password".
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

impl Field {
    pub fn new(name: &'static str, label: &'static str, kind: &'static str) -> Self {
        Self {
            name,
            label,
            kind,
            placeholder: None,
            help: None,
            value: None,
        }
    }
    pub fn placeholder(mut self, p: &'static str) -> Self {
        self.placeholder = Some(p);
        self
    }
    pub fn help(mut self, h: impl Into<String>) -> Self {
        self.help = Some(h.into());
        self
    }
    pub fn value(mut self, v: impl Into<String>) -> Self {
        self.value = Some(v.into());
        self
    }
}

/// A value the owner copies into another site, for example the Spotify
/// redirect address.
#[derive(Clone, Debug, Serialize)]
pub struct CopyValue {
    pub label: &'static str,
    pub value: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// One step of a login, as the web UI shows it.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LinkStep {
    /// Fields to fill in. `steps` are numbered instructions above the form.
    Form {
        title: String,
        intro: String,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        steps: Vec<String>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        copy: Vec<CopyValue>,
        #[serde(skip_serializing_if = "Option::is_none")]
        link: Option<(String, String)>,
        fields: Vec<Field>,
        submit: &'static str,
    },
    /// Show a code that the owner types on another site. The UI sends an
    /// empty step every few seconds until the step changes.
    ShowCode {
        title: String,
        intro: String,
        code: String,
        url: String,
        poll_seconds: u32,
    },
    /// Select one option.
    Choose {
        title: String,
        intro: String,
        options: Vec<Choice>,
    },
}

/// The result of one step: show the next step, or the account is linked.
pub enum StepResult {
    Next(LinkStep),
    /// The step had a problem that the owner can correct. Show the same step
    /// again with the message.
    Retry(LinkStep, String),
    Linked(Linked),
}

/// A login in progress. Gatefold keeps it on the server. The state (PKCE
/// verifier, PIN id, typed passwords) never goes back to the browser.
pub enum LinkFlow {
    Spotify(spotify::Flow),
    Subsonic(subsonic::Flow),
    Jellyfin(jellyfin::Flow),
    Plex(plex::Flow),
    Audiobookshelf(audiobookshelf::Flow),
    Lastfm(lastfm::Flow),
    Listenbrainz(listenbrainz::Flow),
}

pub type Input = std::collections::HashMap<String, String>;

impl LinkFlow {
    /// Start a login. Returns the flow and its first step.
    pub async fn start(http: reqwest::Client, kind: ProviderKind) -> Result<(Self, LinkStep)> {
        Ok(match kind {
            ProviderKind::Spotify => {
                let (f, s) = spotify::Flow::start(http);
                (Self::Spotify(f), s)
            }
            ProviderKind::Subsonic => {
                let (f, s) = subsonic::Flow::start(http);
                (Self::Subsonic(f), s)
            }
            ProviderKind::Jellyfin => {
                let (f, s) = jellyfin::Flow::start(http);
                (Self::Jellyfin(f), s)
            }
            ProviderKind::Plex => {
                let (f, s) = plex::Flow::start(http).await?;
                (Self::Plex(f), s)
            }
            ProviderKind::Audiobookshelf => {
                let (f, s) = audiobookshelf::Flow::start(http);
                (Self::Audiobookshelf(f), s)
            }
            ProviderKind::Lastfm => {
                let (f, s) = lastfm::Flow::start(http);
                (Self::Lastfm(f), s)
            }
            ProviderKind::Listenbrainz => {
                let (f, s) = listenbrainz::Flow::start(http);
                (Self::Listenbrainz(f), s)
            }
        })
    }

    pub async fn step(&mut self, input: &Input) -> Result<StepResult> {
        match self {
            Self::Spotify(f) => f.step(input).await,
            Self::Subsonic(f) => f.step(input).await,
            Self::Jellyfin(f) => f.step(input).await,
            Self::Plex(f) => f.step(input).await,
            Self::Audiobookshelf(f) => f.step(input).await,
            Self::Lastfm(f) => f.step(input).await,
            Self::Listenbrainz(f) => f.step(input).await,
        }
    }

    pub fn kind(&self) -> ProviderKind {
        match self {
            Self::Spotify(_) => ProviderKind::Spotify,
            Self::Subsonic(_) => ProviderKind::Subsonic,
            Self::Jellyfin(_) => ProviderKind::Jellyfin,
            Self::Plex(_) => ProviderKind::Plex,
            Self::Audiobookshelf(_) => ProviderKind::Audiobookshelf,
            Self::Lastfm(_) => ProviderKind::Lastfm,
            Self::Listenbrainz(_) => ProviderKind::Listenbrainz,
        }
    }
}

/// Read a field, trimmed. Empty means absent.
pub(crate) fn field<'a>(input: &'a Input, name: &str) -> Option<&'a str> {
    input.get(name).map(|s| s.trim()).filter(|s| !s.is_empty())
}

/// Clean a server address that the owner typed: add `http://` when it has no
/// scheme, and remove a trailing slash.
pub fn normalise_server_url(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("Type the address of the server.".into());
    }
    let with_scheme = if raw.contains("://") {
        raw.to_string()
    } else {
        format!("http://{raw}")
    };
    let u =
        url::Url::parse(&with_scheme).map_err(|_| "This is not a server address.".to_string())?;
    if !matches!(u.scheme(), "http" | "https") || u.host_str().is_none() {
        return Err("Use an http or https address.".into());
    }
    Ok(u.as_str().trim_end_matches('/').to_string())
}

/// The message for a login step that cannot connect to a server.
/// A name that does not resolve gets its own message, because the
/// usual cause is the network of the frame, not the server.
pub(crate) fn connect_message(url: &str, err: &str) -> String {
    let host = url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| url.to_string());
    let lower = err.to_ascii_lowercase();
    if lower.contains("dns error") || lower.contains("failed to lookup address") {
        return format!(
            "The frame cannot find {host}. The DNS server of the frame has no address for this name. \
             Some routers remove an answer that points to a local address. \
             Add the name to the DNS of your router, or set a different DNS server on the frame."
        );
    }
    if lower.contains("certificate") {
        return format!("The frame does not trust the certificate of {host}: {err}");
    }
    format!("Gatefold cannot connect to {host}: {err}")
}

/// Random bytes as lowercase hex.
pub(crate) fn random_hex(bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    getrandom::fill(&mut b).expect("system random source");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Ticks (100 ns) to milliseconds, for Jellyfin.
pub(crate) fn ticks_ms(t: Option<i64>) -> Option<u64> {
    t.filter(|t| *t > 0).map(|t| (t / 10_000) as u64)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_name_that_does_not_resolve_gets_a_clear_message() {
        let m = super::connect_message(
            "https://navidrome.example.org",
            "error sending request: client error (Connect): dns error: failed to lookup address information: Name or service not known",
        );
        assert!(
            m.starts_with("The frame cannot find navidrome.example.org."),
            "{m}"
        );
        let m = super::connect_message("http://10.0.0.2:4533", "connection refused");
        assert_eq!(m, "Gatefold cannot connect to 10.0.0.2: connection refused");
    }

    use super::*;

    #[test]
    fn server_urls_are_cleaned() {
        assert_eq!(
            normalise_server_url("music.lan:4533/").unwrap(),
            "http://music.lan:4533"
        );
        assert_eq!(
            normalise_server_url(" https://jf.example.org/jellyfin/ ").unwrap(),
            "https://jf.example.org/jellyfin"
        );
        assert!(normalise_server_url("ftp://x").is_err());
        assert!(normalise_server_url("").is_err());
    }
}
