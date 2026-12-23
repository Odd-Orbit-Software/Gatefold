//! The store: settings and photos on disk.
//!
//! ```text
//! <root>/
//!   config.json            settings (no secrets)
//!   photos/<id>/
//!     original             the uploaded file, unchanged
//!     meta.json            name, upload time, enabled, focus, status
//!     frame-l.gfb          landscape frame
//!     frame-p.gfb          portrait frame
//!     thumb-l.png          320 px preview of the landscape frame
//!     thumb-p.png          320 px preview of the portrait frame
//! ```
//!
//! Every write is atomic: write a temporary file, fsync it, rename it over the
//! old file, then fsync the directory. After a power failure a file is either
//! the old version or the new version, never half written.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------- settings

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Orientation {
    #[default]
    Landscape,
    Portrait,
}

impl Orientation {
    pub fn render(self) -> gatefold_render::Orientation {
        match self {
            Self::Landscape => gatefold_render::Orientation::Landscape,
            Self::Portrait => gatefold_render::Orientation::Portrait,
        }
    }

    /// The suffix of the frame and thumbnail files.
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Landscape => "l",
            Self::Portrait => "p",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum SlideshowOrder {
    #[default]
    Shuffle,
    Upload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum FitMode {
    /// Crop to the screen around the focus point.
    #[default]
    Fill,
    /// Show all of the photo, with borders.
    Fit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Speed {
    Normal,
    Medium,
    #[default]
    Fast,
}

impl Speed {
    pub fn panel(self) -> gatefold_panel::RefreshSpeed {
        match self {
            Self::Normal => gatefold_panel::RefreshSpeed::Normal,
            Self::Medium => gatefold_panel::RefreshSpeed::Medium,
            Self::Fast => gatefold_panel::RefreshSpeed::Fast,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DitherMode {
    /// Choose for each photo from its colourfulness, and from the colours
    /// that the Pimoroni method cannot show.
    #[default]
    Auto,
    Pimoroni,
    Gatefold,
}

/// Below this colourfulness, `Auto` uses the Gatefold method. Set from three
/// photos on the panel in daylight (2026-12-19): muted 26 (Gatefold better),
/// 33 and 52 (Pimoroni better). Read docs/design/render.md.
pub const AUTO_MUTED_BELOW: f32 = 30.0;
/// From this colour loss, `Auto` uses the Gatefold method also for a
/// colourful picture. The Pimoroni method makes a light pink, a magenta or a
/// cyan area flat white on a Spectra 6 panel. Read
/// `gatefold_render::dither::pimoroni_colour_loss`. The limit is from desktop
/// measurements (a pink cover gave 1.0, usual covers gave 0.0), not from the
/// panel.
pub const AUTO_LOSS_FROM: f32 = 0.15;
/// The shadow lift for the Pimoroni method. The Gatefold method keeps the
/// shadows without it.
pub const PIMORONI_SHADOW_LIFT: f32 = 0.6;

impl DitherMode {
    /// The method for a picture with this colourfulness and this colour
    /// loss of the Pimoroni method: never `Auto`.
    pub fn resolve(self, colourfulness: f32, colour_loss: f32) -> DitherMode {
        match self {
            Self::Auto if colourfulness < AUTO_MUTED_BELOW => Self::Gatefold,
            Self::Auto if colour_loss >= AUTO_LOSS_FROM => Self::Gatefold,
            Self::Auto => Self::Pimoroni,
            m => m,
        }
    }

    pub fn render(self) -> gatefold_render::Dither {
        match self {
            Self::Pimoroni | Self::Auto => gatefold_render::Dither::Pimoroni,
            Self::Gatefold => gatefold_render::Dither::FloydSteinberg,
        }
    }

    pub fn shadow_lift(self) -> f32 {
        match self {
            Self::Pimoroni | Self::Auto => PIMORONI_SHADOW_LIFT,
            Self::Gatefold => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Layout {
    #[default]
    TourBill,
    CentreLabel,
    RisoPrint,
    Standard,
    Cassette,
    Mixtape,
    TapeDeck,
}

impl Layout {
    pub const ALL: [Layout; 7] = [
        Self::TourBill,
        Self::CentreLabel,
        Self::RisoPrint,
        Self::Standard,
        Self::Cassette,
        Self::Mixtape,
        Self::TapeDeck,
    ];

    /// The layout of the render crate for this setting.
    pub fn render(self) -> gatefold_render::nowplaying::Layout {
        use gatefold_render::nowplaying::Layout as L;
        match self {
            Self::TourBill => L::TourBill,
            Self::CentreLabel => L::CentreLabel,
            Self::RisoPrint => L::RisoPrint,
            Self::Standard => L::Standard,
            Self::Cassette => L::Cassette,
            Self::Mixtape => L::Mixtape,
            Self::TapeDeck => L::TapeDeck,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SlideshowConfig {
    pub interval_minutes: u32,
    pub order: SlideshowOrder,
    pub fit: FitMode,
    /// Border colour for `fit`, as sRGB.
    pub border: [u8; 3],
}

impl Default for SlideshowConfig {
    fn default() -> Self {
        Self {
            interval_minutes: 15,
            order: SlideshowOrder::Shuffle,
            fit: FitMode::Fill,
            border: [255, 255, 255],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RefreshConfig {
    pub photos: Speed,
    /// Music.
    pub now_playing: Speed,
    /// Audiobooks and podcasts. They play for a long time, so a slow
    /// refresh with deeper colour is the default.
    pub spoken: Speed,
    /// Films and TV.
    pub video: Speed,
}

impl Default for RefreshConfig {
    fn default() -> Self {
        Self {
            photos: Speed::Normal,
            now_playing: Speed::Fast,
            spoken: Speed::Normal,
            video: Speed::Normal,
        }
    }
}

impl RefreshConfig {
    /// The speed for a now-playing scene of this kind.
    pub fn for_kind(&self, kind: gatefold_providers::MediaKind) -> Speed {
        use gatefold_providers::MediaKind as K;
        match kind {
            K::Audiobook | K::PodcastEpisode => self.spoken,
            K::Movie | K::TvEpisode => self.video,
            K::Track | K::Other => self.now_playing,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub orientation: Orientation,
    pub slideshow: SlideshowConfig,
    pub refresh: RefreshConfig,
    pub layout: Layout,
    pub dither: DitherMode,
    pub now_playing: NowPlayingConfig,
    pub quiet: QuietConfig,
    pub buttons: ButtonsConfig,
}

/// What a push of a side button does (plan §5.7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonAction {
    #[default]
    None,
    /// Play or pause the account that has the frame.
    PlayPause,
    /// The next photo. During now playing: the next track or episode.
    Next,
    /// The previous photo. During now playing: the previous track or episode.
    Previous,
    /// Draw the current picture again.
    Refresh,
    /// Quiet hours start now and stop at the next end time.
    QuietStart,
    /// Quiet hours stop now and start again at the next start time.
    QuietStop,
    /// Stop now playing for 30 minutes and show photos.
    ShowPhotos,
    /// The next now-playing layout for the scene on the frame.
    NextLayout,
    /// Change between landscape and portrait.
    Orientation,
    /// Show the web address and a QR code for the web UI.
    ShowAddress,
}

/// The action of each button. All are `none` by default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ButtonsConfig {
    pub a: ButtonAction,
    pub b: ButtonAction,
    pub c: ButtonAction,
    pub d: ButtonAction,
}

impl ButtonsConfig {
    pub fn action(&self, button: gatefold_panel::buttons::Button) -> ButtonAction {
        use gatefold_panel::buttons::Button;
        match button {
            Button::A => self.a,
            Button::B => self.b,
            Button::C => self.c,
            Button::D => self.d,
        }
    }
}

/// Quiet hours: no refreshes at night (plan §5.3). Off by default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QuietConfig {
    pub enabled: bool,
    /// The start, "HH:MM" in 24-hour time.
    pub start: String,
    /// The end, "HH:MM". An end before the start goes past midnight.
    pub end: String,
    /// Also hold now playing. Off: now playing still shows, and only the
    /// slideshow stops.
    pub now_playing: bool,
    /// An IANA time zone, for example "Europe/Dublin". Empty: the time zone
    /// of the system.
    pub time_zone: String,
}

impl Default for QuietConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            start: "23:00".into(),
            end: "07:00".into(),
            now_playing: false,
            time_zone: String::new(),
        }
    }
}

/// "HH:MM" as minutes after midnight.
pub fn clock_minutes(t: &str) -> Option<u16> {
    let (h, m) = t.split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    let (h, m): (u16, u16) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

impl QuietConfig {
    fn zone(&self) -> Result<jiff::tz::TimeZone> {
        if self.time_zone.is_empty() {
            Ok(jiff::tz::TimeZone::system())
        } else {
            jiff::tz::TimeZone::get(&self.time_zone)
                .map_err(|_| anyhow::anyhow!("unknown time zone: {}", self.time_zone))
        }
    }

    /// True if quiet hours are on at this instant.
    pub fn active_at(&self, at: jiff::Timestamp) -> bool {
        if !self.enabled {
            return false;
        }
        let (Some(start), Some(end), Ok(zone)) = (
            clock_minutes(&self.start),
            clock_minutes(&self.end),
            self.zone(),
        ) else {
            return false;
        };
        let local = zone.to_datetime(at);
        let now = local.hour() as u16 * 60 + local.minute() as u16;
        match start.cmp(&end) {
            std::cmp::Ordering::Less => (start..end).contains(&now),
            std::cmp::Ordering::Greater => now >= start || now < end,
            std::cmp::Ordering::Equal => false,
        }
    }

    /// The next time after `at` at which the local clock shows `hhmm`.
    fn next_at(&self, hhmm: &str, at: jiff::Timestamp) -> Option<jiff::Timestamp> {
        let minutes = clock_minutes(hhmm)?;
        let zone = self.zone().ok()?;
        let local = zone.to_datetime(at);
        let mut date = local.date();
        for _ in 0..3 {
            let dt = date.at((minutes / 60) as i8, (minutes % 60) as i8, 0, 0);
            if let Ok(t) = zone.to_timestamp(dt)
                && t > at
            {
                return Some(t);
            }
            date = date.tomorrow().ok()?;
        }
        None
    }

    /// The next end time of quiet hours after `at`.
    pub fn next_end(&self, at: jiff::Timestamp) -> Option<jiff::Timestamp> {
        self.next_at(&self.end, at)
    }

    /// The next start time of quiet hours after `at`.
    pub fn next_start(&self, at: jiff::Timestamp) -> Option<jiff::Timestamp> {
        self.next_at(&self.start, at)
    }

    /// The hold that quiet hours give when they are on.
    pub fn quiet_hold(&self) -> gatefold_core::Hold {
        if self.now_playing {
            gatefold_core::Hold::All
        } else {
            gatefold_core::Hold::Photos
        }
    }

    /// What the hold is at this instant.
    pub fn hold_at(&self, at: jiff::Timestamp) -> gatefold_core::Hold {
        match (self.active_at(at), self.now_playing) {
            (false, _) => gatefold_core::Hold::Off,
            (true, false) => gatefold_core::Hold::Photos,
            (true, true) => gatefold_core::Hold::All,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "NowPlayingStored")]
pub struct NowPlayingConfig {
    /// Start the refresh of the next track before the current track ends,
    /// so that the refresh completes when the next track starts.
    pub anticipate: bool,
    /// The layout for audiobooks.
    pub audiobook: AudiobookLayout,
    /// The layout for podcast episodes.
    pub podcast: PodcastLayout,
    /// The layout for films.
    pub video: VideoLayout,
    /// The layout for TV episodes.
    pub tv: VideoLayout,
    /// While an album plays from its start to its end, show the album, not
    /// each track: the panel does not refresh at each track.
    pub album_mode: bool,
    /// For TV, show the series, not each episode: the panel does not
    /// refresh at each episode.
    pub series_mode: bool,
}

impl Default for NowPlayingConfig {
    fn default() -> Self {
        Self {
            anticipate: true,
            audiobook: AudiobookLayout::default(),
            podcast: PodcastLayout::default(),
            video: VideoLayout::default(),
            tv: VideoLayout::default(),
            album_mode: false,
            series_mode: false,
        }
    }
}

impl NowPlayingConfig {
    /// The layout for a film or a TV episode.
    pub fn video_for(&self, kind: gatefold_providers::MediaKind) -> VideoLayout {
        if kind == gatefold_providers::MediaKind::TvEpisode {
            self.tv
        } else {
            self.video
        }
    }
}

/// The settings as the file or a request has them. Before 1.5.0, `video`
/// was the layout for films and for TV episodes. Thus, if `tv` is not
/// there, it has the value of `video`.
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct NowPlayingStored {
    anticipate: bool,
    audiobook: AudiobookLayout,
    podcast: PodcastLayout,
    video: VideoLayout,
    tv: Option<VideoLayout>,
    album_mode: bool,
    series_mode: bool,
}

impl Default for NowPlayingStored {
    fn default() -> Self {
        let d = NowPlayingConfig::default();
        Self {
            anticipate: d.anticipate,
            audiobook: d.audiobook,
            podcast: d.podcast,
            video: d.video,
            tv: None,
            album_mode: d.album_mode,
            series_mode: d.series_mode,
        }
    }
}

impl From<NowPlayingStored> for NowPlayingConfig {
    fn from(s: NowPlayingStored) -> Self {
        Self {
            anticipate: s.anticipate,
            audiobook: s.audiobook,
            podcast: s.podcast,
            video: s.video,
            tv: s.tv.unwrap_or(s.video),
            album_mode: s.album_mode,
            series_mode: s.series_mode,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum AudiobookLayout {
    #[default]
    Listing,
    Shelf,
    Library,
    Paperback,
    OpenBook,
    /// The music layout of this name, with the words of this kind.
    Standard,
    RisoPrint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum PodcastLayout {
    #[default]
    Ticket,
    Listing,
    OnAir,
    ArchiveTape,
    /// The music layout of this name, with the words of this kind.
    Standard,
    RisoPrint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum VideoLayout {
    #[default]
    #[serde(alias = "pick")]
    Tube,
    OneSheet,
    Rental,
    /// The music layout of this name, with the words of this kind.
    Standard,
    RisoPrint,
}

/// The layouts that a panel has for one kind of item. A small panel has
/// fewer layouts, and it shows Standard for a layout that it does not
/// have.
macro_rules! layouts_for_panel {
    ($kind:ident, [$($all:ident),+], [$($small:ident),+]) => {
        impl $kind {
            pub const ALL: &'static [$kind] = &[$($kind::$all),+];
            /// The layouts that a small panel has (7.3" and smaller).
            pub const SMALL: &'static [$kind] = &[$($kind::$small),+];

            /// The layouts that this panel has.
            pub fn for_panel(profile: &gatefold_panel::PanelProfile) -> &'static [$kind] {
                if gatefold_render::is_small(profile) {
                    Self::SMALL
                } else {
                    Self::ALL
                }
            }

            /// The layout that this panel shows for this setting.
            pub fn on(self, profile: &gatefold_panel::PanelProfile) -> $kind {
                if Self::for_panel(profile).contains(&self) {
                    self
                } else {
                    $kind::Standard
                }
            }
        }
    };
}

layouts_for_panel!(
    AudiobookLayout,
    [
        Listing, Shelf, Library, Paperback, OpenBook, Standard, RisoPrint
    ],
    [Listing, Standard]
);
layouts_for_panel!(
    PodcastLayout,
    [Ticket, Listing, OnAir, ArchiveTape, Standard, RisoPrint],
    [Ticket, Listing, Standard]
);
layouts_for_panel!(
    VideoLayout,
    [Tube, OneSheet, Rental, Standard, RisoPrint],
    [Tube, Standard]
);

/// The value after `v` in `all`, from the start after the end.
fn after<T: Copy + PartialEq>(all: &[T], v: T) -> T {
    let i = all.iter().position(|x| *x == v).unwrap_or(0);
    all[(i + 1) % all.len()]
}

impl Settings {
    /// Change to the next layout for this kind of item (a button). The
    /// layouts are those that the panel has, and the button starts from
    /// the layout that is on the panel.
    pub fn next_layout(
        &mut self,
        kind: gatefold_providers::MediaKind,
        profile: &gatefold_panel::PanelProfile,
    ) -> bool {
        use gatefold_providers::MediaKind as K;
        use gatefold_render::nowplaying::Layout as Shown;
        let np = &mut self.now_playing;
        match kind {
            K::Audiobook => {
                let all = AudiobookLayout::for_panel(profile);
                np.audiobook = after(all, np.audiobook.on(profile));
            }
            K::PodcastEpisode => {
                let all = PodcastLayout::for_panel(profile);
                np.podcast = after(all, np.podcast.on(profile));
            }
            K::Movie | K::TvEpisode => {
                let all = VideoLayout::for_panel(profile);
                if kind == K::TvEpisode {
                    np.tv = after(all, np.tv.on(profile));
                } else {
                    np.video = after(all, np.video.on(profile));
                }
            }
            K::Track | K::Other => {
                // Start from the layout that is on the panel. A small
                // panel shows Standard for a layout that it does not have.
                let all = Shown::for_panel(profile);
                let next = after(all, self.layout.render().on(profile));
                self.layout = Layout::ALL
                    .into_iter()
                    .find(|l| l.render() == next)
                    .unwrap_or_default();
            }
        }
        true
    }

    pub fn validate(&self) -> Result<()> {
        if !(2..=24 * 60).contains(&self.slideshow.interval_minutes) {
            bail!("the slideshow interval must be from 2 to 1440 minutes");
        }
        for (what, t) in [("start", &self.quiet.start), ("end", &self.quiet.end)] {
            if clock_minutes(t).is_none() {
                bail!("the quiet hours {what} must be a time as HH:MM, for example 23:00");
            }
        }
        if self.quiet.start == self.quiet.end {
            bail!("the quiet hours start and end must not be the same time");
        }
        self.quiet.zone()?;
        Ok(())
    }

    pub fn director(&self) -> gatefold_core::SlideshowSettings {
        gatefold_core::SlideshowSettings {
            interval: std::time::Duration::from_secs(self.slideshow.interval_minutes as u64 * 60),
            order: match self.slideshow.order {
                SlideshowOrder::Shuffle => gatefold_core::Order::Shuffle,
                SlideshowOrder::Upload => gatefold_core::Order::Upload,
            },
        }
    }

    /// True if a change from `self` to `new` makes the photo frames stale.
    pub fn frames_change(&self, new: &Settings) -> bool {
        self.slideshow.fit != new.slideshow.fit
            || self.slideshow.border != new.slideshow.border
            || self.dither != new.dither
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct ConfigFile {
    version: u32,
    settings: Settings,
}

// ------------------------------------------------------------------ photos

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PhotoStatus {
    Queued,
    Processing,
    Ready,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Focus {
    pub landscape: [f32; 2],
    pub portrait: [f32; 2],
}

impl Default for Focus {
    fn default() -> Self {
        Self {
            landscape: [0.5, 0.5],
            portrait: [0.5, 0.5],
        }
    }
}

impl Focus {
    pub fn get(&self, o: Orientation) -> (f32, f32) {
        let f = match o {
            Orientation::Landscape => self.landscape,
            Orientation::Portrait => self.portrait,
        };
        (f[0], f[1])
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhotoMeta {
    pub id: String,
    /// The catalogue number: 1 for the first upload, then one more for each
    /// upload. A number is never used again after a delete.
    #[serde(default)]
    pub number: u32,
    /// The uploaded file name, for the UI.
    pub name: String,
    /// Upload time, seconds since the Unix epoch.
    pub added: u64,
    pub enabled: bool,
    pub focus: Focus,
    pub status: PhotoStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The owner's choice for this photo. `None`: use the setting.
    #[serde(default)]
    pub dither: Option<DitherMode>,
    /// Measured when the photo is processed.
    #[serde(default)]
    pub colourfulness: Option<f32>,
    /// The method of the frames on disk (never `auto`).
    #[serde(default)]
    pub dither_used: Option<DitherMode>,
    /// Unix milliseconds of the last processing. The UI puts it in image
    /// URLs, so a browser can keep an image until the photo changes.
    #[serde(default)]
    pub prepared: u64,
    /// The SHA-256 of the uploaded file, in hexadecimal. `None` for a photo
    /// from before version 1.6: `find_duplicate` adds the value when it
    /// needs it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

// ------------------------------------------------------------------- store

pub struct Store {
    root: PathBuf,
    state: Mutex<State>,
}

struct State {
    settings: Settings,
    photos: BTreeMap<String, PhotoMeta>,
    /// The last catalogue number given. Kept in the `last-number` file, so
    /// that a delete does not free a number.
    last_number: u32,
}

const LAST_NUMBER_FILE: &str = "last-number";

/// The SHA-256 of a file, in hexadecimal. The function reads the file in
/// parts, so a large photo does not go into memory.
fn file_sha256(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = fs::File::open(path).with_context(|| format!("reading {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

/// Lower-case hexadecimal.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Store {
    pub fn open(root: &Path) -> Result<Self> {
        fs::create_dir_all(root.join("photos"))
            .with_context(|| format!("making {}", root.display()))?;
        let config_path = root.join("config.json");
        let settings = if config_path.exists() {
            let text = fs::read_to_string(&config_path)?;
            let file: ConfigFile = serde_json::from_str(&text)
                .with_context(|| format!("reading {}", config_path.display()))?;
            file.settings
        } else {
            Settings::default()
        };
        let mut photos = BTreeMap::new();
        for entry in fs::read_dir(root.join("photos"))? {
            let dir = entry?.path();
            let meta_path = dir.join("meta.json");
            match fs::read_to_string(&meta_path)
                .map_err(anyhow::Error::from)
                .and_then(|t| Ok(serde_json::from_str::<PhotoMeta>(&t)?))
            {
                Ok(meta) => {
                    photos.insert(meta.id.clone(), meta);
                }
                // An upload that stopped before its metadata: remove it.
                Err(_) if !meta_path.exists() => {
                    let _ = fs::remove_dir_all(&dir);
                }
                Err(e) => tracing::warn!("skipping {}: {e:#}", dir.display()),
            }
        }
        let store = Self {
            root: root.to_path_buf(),
            state: Mutex::new(State {
                settings,
                photos,
                last_number: 0,
            }),
        };
        store.number_photos()?;
        Ok(store)
    }

    /// Give a catalogue number to each photo without one, in upload order.
    fn number_photos(&self) -> Result<()> {
        let mut unnumbered: Vec<PhotoMeta> = {
            let saved = fs::read_to_string(self.root.join(LAST_NUMBER_FILE))
                .ok()
                .and_then(|t| t.trim().parse::<u32>().ok())
                .unwrap_or(0);
            let mut state = self.lock();
            let highest = state.photos.values().map(|p| p.number).max().unwrap_or(0);
            state.last_number = saved.max(highest);
            state
                .photos
                .values()
                .filter(|p| p.number == 0)
                .cloned()
                .collect()
        };
        unnumbered.sort_by(|a, b| (a.added, &a.id).cmp(&(b.added, &b.id)));
        for mut meta in unnumbered {
            meta.number = self.next_number()?;
            self.save_meta(&meta)?;
            self.lock().photos.insert(meta.id.clone(), meta);
        }
        Ok(())
    }

    fn next_number(&self) -> Result<u32> {
        let mut state = self.lock();
        let n = state.last_number + 1;
        write_atomic(
            &self.root.join(LAST_NUMBER_FILE),
            format!("{n}\n").as_bytes(),
        )?;
        state.last_number = n;
        Ok(n)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().expect("store lock")
    }

    pub fn settings(&self) -> Settings {
        self.lock().settings.clone()
    }

    /// Validate and save new settings. Returns the old settings.
    pub fn set_settings(&self, new: Settings) -> Result<Settings> {
        new.validate()?;
        let mut state = self.lock();
        let file = ConfigFile {
            version: 1,
            settings: new.clone(),
        };
        write_atomic(
            &self.root.join("config.json"),
            &serde_json::to_vec_pretty(&file)?,
        )?;
        Ok(std::mem::replace(&mut state.settings, new))
    }

    pub fn photos(&self) -> Vec<PhotoMeta> {
        let mut list: Vec<PhotoMeta> = self.lock().photos.values().cloned().collect();
        list.sort_by(|a, b| (a.added, &a.id).cmp(&(b.added, &b.id)));
        list
    }

    pub fn photo(&self, id: &str) -> Option<PhotoMeta> {
        self.lock().photos.get(id).cloned()
    }

    /// The photos that the slideshow can show, in upload order.
    pub fn showable(&self) -> Vec<String> {
        self.photos()
            .into_iter()
            .filter(|p| p.enabled && p.status == PhotoStatus::Ready)
            .map(|p| p.id)
            .collect()
    }

    pub fn photo_dir(&self, id: &str) -> PathBuf {
        self.root.join("photos").join(id)
    }

    /// Make a directory for a new upload. The photo does not exist in the
    /// store until [`Store::add_photo`].
    pub fn new_photo_dir(&self) -> Result<(String, PathBuf)> {
        let mut bytes = [0u8; 8];
        getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("random id: {e}"))?;
        let id: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let dir = self.photo_dir(&id);
        fs::create_dir(&dir)?;
        Ok((id, dir))
    }

    pub fn add_photo(&self, id: &str, name: &str, sha256: Option<String>) -> Result<PhotoMeta> {
        let meta = PhotoMeta {
            id: id.to_string(),
            number: self.next_number()?,
            name: name.to_string(),
            added: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            enabled: true,
            focus: Focus::default(),
            status: PhotoStatus::Queued,
            error: None,
            dither: None,
            colourfulness: None,
            dither_used: None,
            prepared: 0,
            sha256,
        };
        self.save_meta(&meta)?;
        self.lock().photos.insert(meta.id.clone(), meta.clone());
        Ok(meta)
    }

    /// The photo in the crate that has the same file as a new upload.
    /// `sha256` and `size` are those of the new file.
    ///
    /// A photo from before version 1.6 has no saved SHA-256. For such a
    /// photo, the function reads the file only if it has the same size as
    /// the new file, and then saves the value.
    pub fn find_duplicate(&self, sha256: &str, size: u64) -> Result<Option<PhotoMeta>> {
        let mut unknown = Vec::new();
        for meta in self.photos() {
            match &meta.sha256 {
                Some(known) if known == sha256 => return Ok(Some(meta)),
                Some(_) => {}
                None => unknown.push(meta),
            }
        }
        for meta in unknown {
            let original = self.photo_dir(&meta.id).join("original");
            if fs::metadata(&original).map(|m| m.len()).ok() != Some(size) {
                continue;
            }
            let found = file_sha256(&original)?;
            let same = found == sha256;
            let saved = self.update_photo(&meta.id, |m| m.sha256 = Some(found))?;
            if same && let Some(saved) = saved {
                return Ok(Some(saved));
            }
        }
        Ok(None)
    }

    /// Change a photo's metadata. Returns the new metadata, or `None` if the
    /// photo does not exist (for example, it was deleted during processing).
    pub fn update_photo(
        &self,
        id: &str,
        change: impl FnOnce(&mut PhotoMeta),
    ) -> Result<Option<PhotoMeta>> {
        let mut state = self.lock();
        let Some(meta) = state.photos.get_mut(id) else {
            return Ok(None);
        };
        let mut new = meta.clone();
        change(&mut new);
        self.save_meta(&new)?;
        *meta = new.clone();
        Ok(Some(new))
    }

    pub fn delete_photo(&self, id: &str) -> Result<bool> {
        let removed = self.lock().photos.remove(id).is_some();
        if removed {
            fs::remove_dir_all(self.photo_dir(id))?;
        }
        Ok(removed)
    }

    fn save_meta(&self, meta: &PhotoMeta) -> Result<()> {
        write_atomic(
            &self.photo_dir(&meta.id).join("meta.json"),
            &serde_json::to_vec_pretty(meta)?,
        )
    }
}

/// A photo id is 16 lowercase hex digits. Check ids from URLs with this
/// before they touch a path.
pub fn valid_id(id: &str) -> bool {
    id.len() == 16
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let dir = path.parent().context("path has no directory")?;
    let tmp = dir.join(format!(
        ".{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file")
    ));
    {
        let mut f = fs::File::create(&tmp).with_context(|| format!("writing {}", tmp.display()))?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path).with_context(|| format!("renaming to {}", path.display()))?;
    fs::File::open(dir)?.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {

    #[test]
    fn quiet_hours_go_past_midnight_in_the_time_zone() {
        let q = QuietConfig {
            enabled: true,
            time_zone: "Europe/Dublin".into(),
            ..QuietConfig::default()
        };
        // 23:30 and 06:59 in Dublin in winter (UTC+0) are quiet; 07:00 and
        // 12:00 are not.
        let at = |t: &str| t.parse::<jiff::Timestamp>().unwrap();
        assert!(q.active_at(at("2026-12-19T23:30:00Z")));
        assert!(q.active_at(at("2026-12-20T06:59:00Z")));
        assert!(!q.active_at(at("2026-12-20T07:00:00Z")));
        assert!(!q.active_at(at("2026-12-20T12:00:00Z")));
        // In summer Dublin is UTC+1: 22:30 UTC is 23:30 local.
        assert!(q.active_at(at("2026-07-01T22:30:00Z")));
        assert_eq!(
            q.hold_at(at("2026-12-19T23:30:00Z")),
            gatefold_core::Hold::Photos
        );
        let off = QuietConfig {
            enabled: false,
            ..q.clone()
        };
        assert!(!off.active_at(at("2026-12-19T23:30:00Z")));
    }

    #[test]
    fn auto_selects_the_method_that_can_show_the_picture() {
        use DitherMode::{Auto, Gatefold, Pimoroni};
        assert_eq!(Auto.resolve(20.0, 0.0), Gatefold);
        assert_eq!(Auto.resolve(50.0, 0.0), Pimoroni);
        // A colourful picture that the Pimoroni method makes white.
        assert_eq!(Auto.resolve(50.0, 1.0), Gatefold);
        assert_eq!(Auto.resolve(50.0, AUTO_LOSS_FROM), Gatefold);
        assert_eq!(Auto.resolve(50.0, 0.1), Pimoroni);
        // The owner's selection stays.
        assert_eq!(Pimoroni.resolve(50.0, 1.0), Pimoroni);
        assert_eq!(Gatefold.resolve(50.0, 0.0), Gatefold);
    }

    #[test]
    fn next_layout_cycles_for_each_kind() {
        use gatefold_providers::MediaKind as K;
        let mut s = Settings::default();
        let large = &gatefold_panel::PanelProfile::inky_impression_13();
        assert!(s.next_layout(K::Track, large));
        assert_eq!(s.layout, Layout::CentreLabel);
        for _ in 0..6 {
            s.next_layout(K::Track, large);
        }
        assert_eq!(s.layout, Layout::TourBill);
        s.next_layout(K::TvEpisode, large);
        assert_eq!(s.now_playing.tv, VideoLayout::OneSheet);
        // The button changes the layout of the kind that plays only.
        assert_eq!(s.now_playing.video, VideoLayout::Tube);
        s.next_layout(K::Movie, large);
        s.next_layout(K::Movie, large);
        assert_eq!(s.now_playing.video, VideoLayout::Rental);
        // Settings from before 1.5.0 have one layout for the two kinds.
        let old: NowPlayingConfig = serde_json::from_str(r#"{"video": "rental"}"#).unwrap();
        assert_eq!(
            (old.video, old.tv),
            (VideoLayout::Rental, VideoLayout::Rental)
        );
        let new: NowPlayingConfig =
            serde_json::from_str(r#"{"video": "rental", "tv": "one-sheet"}"#).unwrap();
        assert_eq!(
            (new.video, new.tv),
            (VideoLayout::Rental, VideoLayout::OneSheet)
        );
        assert!(serde_json::from_str::<NowPlayingConfig>(r#"{"films": "rental"}"#).is_err());
        // The old name of Tube still loads.
        assert_eq!(
            serde_json::from_str::<VideoLayout>("\"pick\"").unwrap(),
            VideoLayout::Tube
        );
        assert_eq!(
            serde_json::to_string(&VideoLayout::Tube).unwrap(),
            "\"tube\""
        );
        s.next_layout(K::Audiobook, large);
        s.next_layout(K::Audiobook, large);
        assert_eq!(s.now_playing.audiobook, AudiobookLayout::Library);
        for _ in 0..5 {
            s.next_layout(K::Audiobook, large);
        }
        assert_eq!(s.now_playing.audiobook, AudiobookLayout::Listing);
        // A small panel has four music layouts. It shows Standard for a
        // layout that it does not have, and the button starts from there.
        let small = &gatefold_panel::PanelProfile::inky_impression_57();
        let mut s = Settings::default();
        let mut seen = vec![s.layout];
        for _ in 0..4 {
            assert!(s.next_layout(K::Track, small));
            seen.push(s.layout);
        }
        assert_eq!(
            seen,
            [
                Layout::TourBill,
                Layout::CentreLabel,
                Layout::RisoPrint,
                Layout::Standard,
                Layout::TourBill
            ]
        );
        s.layout = Layout::Mixtape;
        assert!(s.next_layout(K::Track, small));
        assert_eq!(s.layout, Layout::TourBill);
        // It has two layouts for a film, a TV episode and an audiobook, and
        // three for a podcast. A layout that it does not have counts as
        // Standard.
        let mut s = Settings::default();
        assert!(s.next_layout(K::Movie, small));
        assert_eq!(s.now_playing.video, VideoLayout::Standard);
        assert_eq!(s.now_playing.tv, VideoLayout::Tube);
        assert!(s.next_layout(K::Movie, small));
        assert_eq!(s.now_playing.video, VideoLayout::Tube);
        s.now_playing.tv = VideoLayout::Rental;
        assert!(s.next_layout(K::TvEpisode, small));
        assert_eq!(s.now_playing.tv, VideoLayout::Tube);
        assert!(s.next_layout(K::Audiobook, small));
        assert_eq!(s.now_playing.audiobook, AudiobookLayout::Standard);
        assert!(s.next_layout(K::Audiobook, small));
        assert_eq!(s.now_playing.audiobook, AudiobookLayout::Listing);
        let mut seen = vec![s.now_playing.podcast];
        for _ in 0..3 {
            assert!(s.next_layout(K::PodcastEpisode, small));
            seen.push(s.now_playing.podcast);
        }
        assert_eq!(
            seen,
            [
                PodcastLayout::Ticket,
                PodcastLayout::Listing,
                PodcastLayout::Standard,
                PodcastLayout::Ticket
            ]
        );
        assert_eq!(PodcastLayout::OnAir.on(small), PodcastLayout::Standard);
        assert_eq!(PodcastLayout::OnAir.on(large), PodcastLayout::OnAir);
        let s = Settings::default();
        assert_eq!(
            s.buttons.action(gatefold_panel::buttons::Button::C),
            ButtonAction::None
        );
    }

    #[test]
    fn finds_the_next_start_and_end() {
        let q = QuietConfig {
            enabled: true,
            time_zone: "Europe/Dublin".into(),
            ..QuietConfig::default()
        };
        let at = |t: &str| t.parse::<jiff::Timestamp>().unwrap();
        // At 23:30 the next end is 07:00 the next morning.
        assert_eq!(
            q.next_end(at("2026-12-19T23:30:00Z")),
            Some(at("2026-12-20T07:00:00Z"))
        );
        // At 06:00 it is 07:00 the same morning. The next start is 23:00.
        assert_eq!(
            q.next_end(at("2026-12-20T06:00:00Z")),
            Some(at("2026-12-20T07:00:00Z"))
        );
        assert_eq!(
            q.next_start(at("2026-12-20T06:00:00Z")),
            Some(at("2026-12-20T23:00:00Z"))
        );
        // Summer time: 07:00 in Dublin is 06:00 UTC.
        assert_eq!(
            q.next_end(at("2026-07-01T12:00:00Z")),
            Some(at("2026-07-02T06:00:00Z"))
        );
    }

    #[test]
    fn quiet_hours_need_valid_times_and_zone() {
        let mut s = Settings::default();
        s.quiet.start = "25:00".into();
        assert!(s.validate().is_err());
        s.quiet.start = "22:00".into();
        s.quiet.time_zone = "Mars/Olympus".into();
        assert!(s.validate().is_err());
        s.quiet.time_zone = String::new();
        assert!(s.validate().is_ok());
    }

    use super::*;

    #[test]
    fn settings_round_trip_and_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let mut s = store.settings();
        assert_eq!(s.refresh.now_playing, Speed::Fast);
        assert_eq!(s.refresh.photos, Speed::Normal);
        assert_eq!(s.layout, Layout::TourBill);
        s.slideshow.interval_minutes = 5;
        s.orientation = Orientation::Portrait;
        store.set_settings(s.clone()).unwrap();
        let again = Store::open(dir.path()).unwrap();
        assert_eq!(again.settings(), s);
    }

    #[test]
    fn rejects_bad_interval() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let mut s = store.settings();
        s.slideshow.interval_minutes = 1;
        assert!(store.set_settings(s).is_err());
    }

    #[test]
    fn finds_a_file_that_is_already_in_the_crate() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let sha = |data: &[u8]| {
            use sha2::{Digest, Sha256};
            hex(&Sha256::digest(data))
        };
        // A photo with a saved SHA-256.
        let (new, new_dir) = store.new_photo_dir().unwrap();
        fs::write(new_dir.join("original"), b"new photo").unwrap();
        store
            .add_photo(&new, "new.jpg", Some(sha(b"new photo")))
            .unwrap();
        // A photo from before version 1.6: no saved SHA-256.
        let (old, old_dir) = store.new_photo_dir().unwrap();
        fs::write(old_dir.join("original"), b"old photo").unwrap();
        store.add_photo(&old, "old.jpg", None).unwrap();

        let found = store.find_duplicate(&sha(b"new photo"), 9).unwrap();
        assert_eq!(found.unwrap().id, new);
        // The same size but different bytes: not a duplicate. The check
        // saves the SHA-256 of the old photo.
        assert!(
            store
                .find_duplicate(&sha(b"abc photo"), 9)
                .unwrap()
                .is_none()
        );
        assert_eq!(store.photo(&old).unwrap().sha256, Some(sha(b"old photo")));
        let found = store.find_duplicate(&sha(b"old photo"), 9).unwrap();
        assert_eq!(found.unwrap().id, old);
        // A different size: the function does not read the old file.
        let (older, older_dir) = store.new_photo_dir().unwrap();
        fs::write(older_dir.join("original"), b"an older photo").unwrap();
        store.add_photo(&older, "older.jpg", None).unwrap();
        assert!(store.find_duplicate(&sha(b"x"), 1).unwrap().is_none());
        assert_eq!(store.photo(&older).unwrap().sha256, None);
        // After a delete, the same file is new again.
        assert!(store.delete_photo(&new).unwrap());
        assert!(
            store
                .find_duplicate(&sha(b"new photo"), 9)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn photo_lifecycle() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let (id, _) = store.new_photo_dir().unwrap();
        assert!(valid_id(&id));
        store.add_photo(&id, "beach.jpg", None).unwrap();
        assert!(store.showable().is_empty(), "queued photos do not show");
        store
            .update_photo(&id, |m| m.status = PhotoStatus::Ready)
            .unwrap();
        assert_eq!(store.showable(), std::slice::from_ref(&id));
        let reopened = Store::open(dir.path()).unwrap();
        assert_eq!(reopened.photo(&id).unwrap().name, "beach.jpg");
        assert!(reopened.delete_photo(&id).unwrap());
        assert!(!reopened.photo_dir(&id).exists());
    }

    #[test]
    fn unfinished_upload_is_removed_on_open() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let (_, photo_dir) = store.new_photo_dir().unwrap();
        drop(store);
        Store::open(dir.path()).unwrap();
        assert!(!photo_dir.exists());
    }

    #[test]
    fn catalogue_numbers_are_never_used_again() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let add = |store: &Store| {
            let (id, _) = store.new_photo_dir().unwrap();
            store.add_photo(&id, "x.jpg", None).unwrap()
        };
        assert_eq!(add(&store).number, 1);
        let second = add(&store);
        assert_eq!(second.number, 2);
        store.delete_photo(&second.id).unwrap();
        drop(store);
        let store = Store::open(dir.path()).unwrap();
        assert_eq!(add(&store).number, 3);
    }

    #[test]
    fn ids_are_checked() {
        assert!(valid_id("0123456789abcdef"));
        assert!(!valid_id("../../etc/passwd"));
        assert!(!valid_id("0123456789ABCDEF"));
    }
}
