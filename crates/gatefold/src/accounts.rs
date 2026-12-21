//! Linked accounts: storage, polling and login flows.
//!
//! - `accounts.json` holds the accounts in priority order, with no secrets.
//! - `secrets.bin` holds the tokens and passwords, encrypted with
//!   XChaCha20-Poly1305. The key is in `key.bin` (mode 0600).
//! - Each enabled account has one polling task. The tasks write what they
//!   see into a shared map, and bump the change counter for the web UI.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use gatefold_core::select::{Activity, Candidate, select};
use gatefold_providers::{
    Client, Control, ControlResult, Input, LinkFlow, LinkStep, Linked, MediaItem, Playback,
    ProviderError, ProviderKind, ShelfBook, StepResult,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::watch;

use crate::store::write_atomic;

/// Polls when something plays, and for 20 minutes after.
const ACTIVE_POLL: Duration = Duration::from_secs(5);
const RECENT: Duration = Duration::from_secs(20 * 60);
/// Polls when idle.
const IDLE_POLL: Duration = Duration::from_secs(10);
const MAX_BACKOFF: Duration = Duration::from_secs(300);
const FLOW_LIFETIME: Duration = Duration::from_secs(30 * 60);
const MAX_FLOWS: usize = 8;
const MAX_ACCOUNTS: usize = 24;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AccountRecord {
    pub id: String,
    pub provider: ProviderKind,
    /// A name for the web UI only. The panel never shows it.
    pub label: String,
    pub enabled: bool,
    pub settings: Value,
    /// Unix seconds.
    pub added: u64,
}

/// What the polling task saw last.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Live {
    /// "starting", "idle", "playing", "paused", "error", "needs_login", "off".
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<MediaItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress_ms: Option<u64>,
    /// NEXT and THEN, where the service tells them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub up_next: Vec<MediaItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Unix seconds of the last successful poll.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_poll: Option<u64>,
    pub polls_last_hour: usize,
    #[serde(skip)]
    paused_since: Option<Instant>,
    /// When the poll that gave `progress_ms` came back.
    #[serde(skip)]
    polled_at: Option<Instant>,
    /// The item before the current item, for album mode.
    #[serde(skip)]
    previous: Option<MediaItem>,
    /// Other books from the library of the book, for the shelf layout.
    #[serde(skip)]
    shelf: Vec<ShelfBook>,
}

impl Live {
    fn starting() -> Self {
        Self {
            state: "starting",
            ..Default::default()
        }
    }
}

struct FlowEntry {
    flow: LinkFlow,
    created: Instant,
    /// Link again: replace the secret of this account.
    replace: Option<String>,
}

/// The art of one item: (item id, bytes).
type CachedArt = Vec<(String, Arc<Vec<u8>>)>;

/// How many covers Gatefold keeps for each account: the current item and
/// the queue.
const ART_KEEP: usize = 3;

pub struct Accounts {
    root: PathBuf,
    cipher: XChaCha20Poly1305,
    list: RwLock<Vec<AccountRecord>>,
    secrets: Mutex<HashMap<String, Value>>,
    live: Arc<RwLock<HashMap<String, Live>>>,
    tasks: Mutex<HashMap<String, tokio::task::JoinHandle<()>>>,
    /// Player commands (the side buttons) for the poll task of each account.
    /// The poll task owns the client, so a new Spotify token is never lost.
    controls: Mutex<HashMap<String, tokio::sync::mpsc::UnboundedSender<ControlCommand>>>,
    flows: tokio::sync::Mutex<HashMap<String, FlowEntry>>,
    holder: Mutex<Option<String>>,
    http: gatefold_providers::reqwest::Client,
    changes: Arc<watch::Sender<u64>>,
    /// The last art fetched for each account: (item id, bytes).
    art: Mutex<HashMap<String, CachedArt>>,
    /// Notified after each change that can change what the screen shows.
    playback: Arc<tokio::sync::Notify>,
}

/// A player command, with the place for its result.
struct ControlCommand {
    control: Control,
    paused: bool,
    reply: tokio::sync::oneshot::Sender<ControlResult>,
}

/// After a player command, poll again after this time. The services need a
/// moment before they show the new state.
const AFTER_CONTROL: Duration = Duration::from_millis(1200);

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn new_id() -> String {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).expect("system random source");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn valid_account_id(id: &str) -> bool {
    id.len() == 16
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn load_key(path: &Path) -> Result<[u8; 32]> {
    if let Ok(b) = fs::read(path) {
        return b
            .try_into()
            .map_err(|_| anyhow::anyhow!("{} is not a 32-byte key", path.display()));
    }
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).expect("system random source");
    write_atomic(path, &key)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(key)
}

/// The public part of an account, for the web UI.
#[derive(Serialize)]
pub struct AccountView {
    pub id: String,
    pub provider: ProviderKind,
    pub provider_name: &'static str,
    pub label: String,
    pub enabled: bool,
    pub added: u64,
    /// The server address, for self-hosted servers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    pub has_screen: bool,
    #[serde(flatten)]
    pub live: Live,
}

/// The account that has the screen, for the Now screen.
#[derive(Clone, Serialize)]
pub struct NowPlaying {
    pub account: String,
    pub label: String,
    pub provider: ProviderKind,
    pub provider_name: &'static str,
    pub paused: bool,
    pub item: MediaItem,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress_ms: Option<u64>,
    /// NEXT and THEN, where the service tells them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub up_next: Vec<MediaItem>,
    /// When the poll that gave `progress_ms` came back.
    #[serde(skip)]
    pub polled_at: Option<Instant>,
    /// The item before this item, for album mode.
    #[serde(skip)]
    pub previous: Option<MediaItem>,
    /// Other books from the library of the book, for the shelf layout.
    #[serde(skip)]
    pub shelf: Vec<ShelfBook>,
}

#[derive(Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum StepReply {
    Step {
        flow: String,
        step: LinkStep,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    Linked {
        account: String,
    },
}

impl Accounts {
    pub fn open(root: &Path, changes: Arc<watch::Sender<u64>>) -> Result<Arc<Self>> {
        let key = load_key(&root.join("key.bin"))?;
        let cipher = XChaCha20Poly1305::new((&key).into());
        let list: Vec<AccountRecord> = match fs::read(root.join("accounts.json")) {
            Ok(b) => serde_json::from_slice(&b).context("reading accounts.json")?,
            Err(_) => vec![],
        };
        let secrets: HashMap<String, Value> = match fs::read(root.join("secrets.bin")) {
            Ok(b) if b.len() > 24 => {
                let (nonce, ct) = b.split_at(24);
                let plain = cipher.decrypt(XNonce::from_slice(nonce), ct).map_err(|_| {
                    anyhow::anyhow!("secrets.bin does not match key.bin. Link the accounts again")
                })?;
                serde_json::from_slice(&plain).context("reading secrets.bin")?
            }
            _ => HashMap::new(),
        };
        let http = gatefold_providers::http_client().map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(Arc::new(Self {
            root: root.to_path_buf(),
            cipher,
            list: RwLock::new(list),
            secrets: Mutex::new(secrets),
            live: Arc::new(RwLock::new(HashMap::new())),
            tasks: Mutex::new(HashMap::new()),
            controls: Mutex::new(HashMap::new()),
            flows: tokio::sync::Mutex::new(HashMap::new()),
            holder: Mutex::new(None),
            http,
            changes,
            art: Mutex::new(HashMap::new()),
            playback: Arc::new(tokio::sync::Notify::new()),
        }))
    }

    fn save_list(&self) -> Result<()> {
        let list = self.list.read().expect("accounts lock");
        write_atomic(
            &self.root.join("accounts.json"),
            &serde_json::to_vec_pretty(&*list)?,
        )
    }

    fn save_secrets(&self) -> Result<()> {
        let plain = serde_json::to_vec(&*self.secrets.lock().expect("secrets lock"))?;
        let mut nonce = [0u8; 24];
        getrandom::fill(&mut nonce).expect("system random source");
        let ct = self
            .cipher
            .encrypt(XNonce::from_slice(&nonce), plain.as_slice())
            .map_err(|_| anyhow::anyhow!("encrypting the secrets"))?;
        let mut out = nonce.to_vec();
        out.extend_from_slice(&ct);
        write_atomic(&self.root.join("secrets.bin"), &out)
    }

    fn bump(&self) {
        self.changes.send_modify(|n| *n += 1);
        self.playback.notify_one();
    }

    /// Notified after each change that can change what the screen shows.
    pub fn playback(&self) -> Arc<tokio::sync::Notify> {
        self.playback.clone()
    }

    fn linked(&self, id: &str) -> Option<Linked> {
        let rec = self
            .list
            .read()
            .expect("accounts lock")
            .iter()
            .find(|a| a.id == id)
            .cloned()?;
        let secret = self
            .secrets
            .lock()
            .expect("secrets lock")
            .get(id)
            .cloned()?;
        Some(Linked {
            provider: rec.provider,
            label: rec.label,
            settings: rec.settings,
            secret,
        })
    }

    /// Start the polling tasks of all enabled accounts.
    pub fn start_all(self: &Arc<Self>) {
        let ids: Vec<String> = self
            .list
            .read()
            .expect("accounts lock")
            .iter()
            .filter(|a| a.enabled)
            .map(|a| a.id.clone())
            .collect();
        for id in ids {
            self.start_task(&id);
        }
    }

    fn start_task(self: &Arc<Self>, id: &str) {
        self.stop_task(id);
        let Some(linked) = self.linked(id) else {
            self.set_live(
                id,
                Live {
                    state: "needs_login",
                    error: Some("The login is missing. Link the account again.".into()),
                    ..Default::default()
                },
            );
            return;
        };
        self.set_live(id, Live::starting());
        let me = self.clone();
        let id_owned = id.to_string();
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        self.controls
            .lock()
            .expect("controls lock")
            .insert(id.to_string(), tx);
        let handle = tokio::spawn(async move { me.poll_loop(id_owned, linked, rx).await });
        self.tasks
            .lock()
            .expect("tasks lock")
            .insert(id.to_string(), handle);
    }

    /// Send a player command to the account. `paused` is the state of the
    /// last poll.
    pub async fn control(&self, id: &str, control: Control, paused: bool) -> ControlResult {
        let tx = self
            .controls
            .lock()
            .expect("controls lock")
            .get(id)
            .cloned();
        let Some(tx) = tx else {
            return ControlResult::Failed("the account does not run now".into());
        };
        let (reply, rx) = tokio::sync::oneshot::channel();
        if tx
            .send(ControlCommand {
                control,
                paused,
                reply,
            })
            .is_err()
        {
            return ControlResult::Failed("the account does not run now".into());
        }
        match tokio::time::timeout(Duration::from_secs(15), rx).await {
            Ok(Ok(r)) => r,
            _ => ControlResult::Failed("the service did not answer".into()),
        }
    }

    fn stop_task(&self, id: &str) {
        self.controls.lock().expect("controls lock").remove(id);
        if let Some(h) = self.tasks.lock().expect("tasks lock").remove(id) {
            h.abort();
        }
    }

    pub fn stop_all(&self) {
        for (_, h) in self.tasks.lock().expect("tasks lock").drain() {
            h.abort();
        }
    }

    fn set_live(&self, id: &str, live: Live) {
        let changed = {
            let mut map = self.live.write().expect("live lock");
            let old = map.get(id);
            let differs = old.is_none_or(|o| {
                o.state != live.state
                    || o.item.as_ref().map(|i| &i.id) != live.item.as_ref().map(|i| &i.id)
                    || o.error != live.error
                    || o.up_next
                        .iter()
                        .map(|i| &i.id)
                        .ne(live.up_next.iter().map(|i| &i.id))
            });
            map.insert(id.to_string(), live);
            differs
        };
        if changed {
            self.update_holder();
            self.bump();
        }
    }

    async fn poll_loop(
        self: Arc<Self>,
        id: String,
        linked: Linked,
        mut controls: tokio::sync::mpsc::UnboundedReceiver<ControlCommand>,
    ) {
        let mut client = match Client::new(self.http.clone(), &linked) {
            Ok(c) => c,
            Err(e) => {
                self.set_live(
                    &id,
                    Live {
                        state: "needs_login",
                        error: Some(sentence(&e.to_string())),
                        ..Default::default()
                    },
                );
                return;
            }
        };
        let mut polls: VecDeque<Instant> = VecDeque::new();
        let mut last_active: Option<Instant> = None;
        let mut backoff = IDLE_POLL;
        let mut current_item: Option<String> = None;
        let mut up_next: Vec<MediaItem> = Vec::new();
        let mut shelf: Vec<ShelfBook> = Vec::new();
        let mut paused_since: Option<Instant> = None;
        // The last item, and the item before it (album mode). These stay
        // over a stop: the next item can continue the album.
        let mut last_item: Option<MediaItem> = None;
        let mut previous: Option<MediaItem> = None;
        loop {
            let now = Instant::now();
            polls.push_back(now);
            while polls
                .front()
                .is_some_and(|t| now.duration_since(*t) > Duration::from_secs(3600))
            {
                polls.pop_front();
            }
            let result = client.poll().await;
            if let Some(secret) = client.take_changed_secret() {
                self.secrets
                    .lock()
                    .expect("secrets lock")
                    .insert(id.clone(), secret);
                if let Err(e) = self.save_secrets() {
                    tracing::warn!("saving a new token: {e:#}");
                }
            }
            let wait = match result {
                Ok(playback) => {
                    backoff = IDLE_POLL;
                    let mut live = Live {
                        polls_last_hour: polls.len(),
                        last_poll: Some(unix_now()),
                        ..Default::default()
                    };
                    let mut wait = IDLE_POLL;
                    match playback {
                        Playback::Idle => {
                            live.state = "idle";
                            current_item = None;
                            up_next.clear();
                            shelf.clear();
                            paused_since = None;
                        }
                        Playback::Playing {
                            item,
                            progress_ms,
                            paused,
                        } => {
                            if last_item.as_ref().map(|i| &i.id) != Some(&item.id) {
                                previous = last_item.replace(item.clone());
                            }
                            if current_item.as_deref() != Some(item.id.as_str()) {
                                current_item = Some(item.id.clone());
                                up_next = match client.up_next().await {
                                    Ok(n) => n,
                                    Err(e) => {
                                        tracing::debug!("up next for {id}: {e}");
                                        Vec::new()
                                    }
                                };
                                // A failure here only gives plain spines.
                                shelf = match client.shelf(&item).await {
                                    Ok(n) => n,
                                    Err(e) => {
                                        tracing::debug!("shelf for {id}: {e}");
                                        Vec::new()
                                    }
                                };
                            }
                            if paused {
                                paused_since.get_or_insert(now);
                            } else {
                                paused_since = None;
                                last_active = Some(now);
                            }
                            // Poll again just after the item should end.
                            if let (false, Some(p), Some(d)) =
                                (paused, progress_ms, item.duration_ms)
                            {
                                let left = Duration::from_millis(d.saturating_sub(p))
                                    + Duration::from_secs(1);
                                wait = wait.min(left);
                            }
                            live.state = if paused { "paused" } else { "playing" };
                            live.progress_ms = progress_ms;
                            live.item = Some(item);
                            live.up_next = up_next.clone();
                            live.paused_since = paused_since;
                            live.polled_at = Some(Instant::now());
                            live.previous = previous.clone();
                            live.shelf = shelf.clone();
                        }
                    }
                    if last_active.is_some_and(|t| now.duration_since(t) < RECENT) {
                        wait = wait.min(ACTIVE_POLL);
                    }
                    self.set_live(&id, live);
                    wait
                }
                Err(ProviderError::Auth(msg)) => {
                    tracing::info!("account {id} needs a new login: {msg}");
                    self.set_live(
                        &id,
                        Live {
                            state: "needs_login",
                            error: Some(sentence(&msg)),
                            polls_last_hour: polls.len(),
                            ..Default::default()
                        },
                    );
                    return;
                }
                Err(ProviderError::RateLimited { retry_after, quota }) => {
                    let msg = if quota {
                        "Spotify quota reached. Gatefold waits, then tries again."
                    } else {
                        "The service asked Gatefold to wait."
                    };
                    self.set_live(
                        &id,
                        Live {
                            state: "error",
                            error: Some(msg.into()),
                            polls_last_hour: polls.len(),
                            ..Default::default()
                        },
                    );
                    retry_after.max(Duration::from_secs(5))
                }
                Err(e) => {
                    tracing::debug!("account {id}: {e}");
                    self.set_live(
                        &id,
                        Live {
                            state: "error",
                            error: Some(sentence(&e.to_string())),
                            polls_last_hour: polls.len(),
                            ..Default::default()
                        },
                    );
                    backoff = (backoff * 2).min(MAX_BACKOFF);
                    backoff
                }
            };
            // Wait for the next poll. A player command runs at once, and
            // the next poll comes soon after it.
            let mut until = tokio::time::Instant::now() + wait;
            loop {
                tokio::select! {
                    _ = tokio::time::sleep_until(until) => break,
                    Some(cmd) = controls.recv() => {
                        let r = client.control(cmd.control, cmd.paused).await;
                        if let Some(secret) = client.take_changed_secret() {
                            self.secrets
                                .lock()
                                .expect("secrets lock")
                                .insert(id.clone(), secret);
                            if let Err(e) = self.save_secrets() {
                                tracing::warn!("saving a new token: {e:#}");
                            }
                        }
                        tracing::info!(account = %id, control = ?cmd.control, result = ?r, "player command");
                        if r == ControlResult::Done {
                            until = until.min(tokio::time::Instant::now() + AFTER_CONTROL);
                        }
                        let _ = cmd.reply.send(r);
                    }
                }
            }
        }
    }

    /// Run the selection rule and keep the holder.
    fn update_holder(&self) {
        let list = self.list.read().expect("accounts lock");
        let live = self.live.read().expect("live lock");
        let candidates: Vec<Candidate> = list
            .iter()
            .filter(|a| a.enabled)
            .map(|a| {
                let l = live.get(&a.id);
                let state = match l.map(|l| l.state) {
                    Some("playing") => Activity::Playing,
                    Some("paused") => Activity::Paused {
                        since: l.and_then(|l| l.paused_since).unwrap_or_else(Instant::now),
                        video: l
                            .and_then(|l| l.item.as_ref())
                            .is_some_and(|i| i.kind.is_video()),
                    },
                    _ => Activity::Idle,
                };
                Candidate { id: &a.id, state }
            })
            .collect();
        let mut holder = self.holder.lock().expect("holder lock");
        let new = select(&candidates, holder.as_deref(), Instant::now()).map(str::to_string);
        *holder = new;
    }

    /// Run the selection again (for the grace period) and return the account
    /// with the screen.
    pub fn now_playing(&self) -> Option<NowPlaying> {
        self.update_holder();
        let id = self.holder.lock().expect("holder lock").clone()?;
        let rec = self
            .list
            .read()
            .expect("accounts lock")
            .iter()
            .find(|a| a.id == id)
            .cloned()?;
        let live = self.live.read().expect("live lock").get(&id).cloned()?;
        Some(NowPlaying {
            account: id,
            label: rec.label,
            provider: rec.provider,
            provider_name: rec.provider.name(),
            paused: live.state == "paused",
            item: live.item?,
            progress_ms: live.progress_ms,
            up_next: live.up_next,
            polled_at: live.polled_at,
            previous: live.previous,
            shelf: live.shelf,
        })
    }

    pub fn views(&self) -> Vec<AccountView> {
        self.update_holder();
        let holder = self.holder.lock().expect("holder lock").clone();
        let live = self.live.read().expect("live lock");
        self.list
            .read()
            .expect("accounts lock")
            .iter()
            .map(|a| AccountView {
                id: a.id.clone(),
                provider: a.provider,
                provider_name: a.provider.name(),
                label: a.label.clone(),
                enabled: a.enabled,
                added: a.added,
                server: a
                    .settings
                    .get("url")
                    .or_else(|| a.settings.get("server_url"))
                    .and_then(Value::as_str)
                    .map(str::to_string),
                has_screen: holder.as_deref() == Some(a.id.as_str()),
                live: if a.enabled {
                    live.get(&a.id).cloned().unwrap_or_else(Live::starting)
                } else {
                    Live {
                        state: "off",
                        ..Default::default()
                    }
                },
            })
            .collect()
    }

    pub fn set_order(&self, ids: &[String]) -> Result<()> {
        {
            let mut list = self.list.write().expect("accounts lock");
            if ids.len() != list.len() || !list.iter().all(|a| ids.contains(&a.id)) {
                bail!("the order must name each account one time");
            }
            list.sort_by_key(|a| ids.iter().position(|i| *i == a.id));
        }
        self.save_list()?;
        self.update_holder();
        self.bump();
        Ok(())
    }

    pub fn update(
        self: &Arc<Self>,
        id: &str,
        label: Option<String>,
        enabled: Option<bool>,
    ) -> Result<bool> {
        let restart = {
            let mut list = self.list.write().expect("accounts lock");
            let Some(a) = list.iter_mut().find(|a| a.id == id) else {
                return Ok(false);
            };
            if let Some(l) = label {
                let l = l.trim();
                if l.is_empty() || l.chars().count() > 60 {
                    bail!("a name has 1 to 60 characters");
                }
                a.label = l.to_string();
            }
            let restart = enabled.is_some_and(|e| e != a.enabled);
            if let Some(e) = enabled {
                a.enabled = e;
            }
            restart.then_some(a.enabled)
        };
        self.save_list()?;
        match restart {
            Some(true) => self.start_task(id),
            Some(false) => {
                self.stop_task(id);
                self.live.write().expect("live lock").remove(id);
                self.update_holder();
            }
            None => {}
        }
        self.bump();
        Ok(true)
    }

    pub fn remove(&self, id: &str) -> Result<bool> {
        self.stop_task(id);
        let found = {
            let mut list = self.list.write().expect("accounts lock");
            let n = list.len();
            list.retain(|a| a.id != id);
            n != list.len()
        };
        if !found {
            return Ok(false);
        }
        self.secrets.lock().expect("secrets lock").remove(id);
        self.live.write().expect("live lock").remove(id);
        self.art.lock().expect("art lock").remove(id);
        self.save_list()?;
        self.save_secrets()?;
        self.update_holder();
        self.bump();
        Ok(true)
    }

    // ---- login flows ----

    pub async fn start_link(
        self: &Arc<Self>,
        kind: ProviderKind,
        replace: Option<String>,
    ) -> Result<StepReply, String> {
        if replace.is_none() && self.list.read().expect("accounts lock").len() >= MAX_ACCOUNTS {
            return Err(format!(
                "Gatefold can link {MAX_ACCOUNTS} accounts at most."
            ));
        }
        if let Some(r) = &replace {
            let same = self
                .list
                .read()
                .expect("accounts lock")
                .iter()
                .any(|a| &a.id == r && a.provider == kind);
            if !same {
                return Err("This account does not exist.".into());
            }
        }
        let (flow, step) = LinkFlow::start(self.http.clone(), kind)
            .await
            .map_err(|e| sentence(&e.to_string()))?;
        let mut flows = self.flows.lock().await;
        flows.retain(|_, f| f.created.elapsed() < FLOW_LIFETIME);
        if flows.len() >= MAX_FLOWS
            && let Some(oldest) = flows
                .iter()
                .min_by_key(|(_, f)| f.created)
                .map(|(k, _)| k.clone())
        {
            flows.remove(&oldest);
        }
        let id = new_id();
        flows.insert(
            id.clone(),
            FlowEntry {
                flow,
                created: Instant::now(),
                replace,
            },
        );
        Ok(StepReply::Step {
            flow: id,
            step,
            error: None,
        })
    }

    pub async fn step_link(
        self: &Arc<Self>,
        flow_id: &str,
        input: &Input,
    ) -> Result<StepReply, String> {
        let mut flows = self.flows.lock().await;
        let Some(entry) = flows
            .get_mut(flow_id)
            .filter(|f| f.created.elapsed() < FLOW_LIFETIME)
        else {
            return Err("This login is too old. Start again.".into());
        };
        let service = entry.flow.kind().name();
        let result = entry.flow.step(input).await;
        let result = match result {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!("{service} login stopped: {e}");
                flows.remove(flow_id);
                return Err(sentence(&e.to_string()));
            }
        };
        match result {
            StepResult::Next(step) => Ok(StepReply::Step {
                flow: flow_id.into(),
                step,
                error: None,
            }),
            StepResult::Retry(step, msg) => {
                // The messages never hold what the owner typed.
                tracing::info!("{service} login step refused: {msg}");
                Ok(StepReply::Step {
                    flow: flow_id.into(),
                    step,
                    error: Some(msg),
                })
            }
            StepResult::Linked(linked) => {
                let entry = flows.remove(flow_id).expect("flow");
                drop(flows);
                let id = self
                    .add_linked(linked, entry.replace)
                    .map_err(|e| format!("{e:#}"))?;
                Ok(StepReply::Linked { account: id })
            }
        }
    }

    pub async fn cancel_link(&self, flow_id: &str) {
        self.flows.lock().await.remove(flow_id);
    }

    fn add_linked(self: &Arc<Self>, linked: Linked, replace: Option<String>) -> Result<String> {
        let id = match replace {
            Some(id) => {
                let mut list = self.list.write().expect("accounts lock");
                let a = list
                    .iter_mut()
                    .find(|a| a.id == id)
                    .context("the account is gone")?;
                a.settings = linked.settings;
                a.enabled = true;
                id
            }
            None => {
                let id = new_id();
                self.list
                    .write()
                    .expect("accounts lock")
                    .push(AccountRecord {
                        id: id.clone(),
                        provider: linked.provider,
                        label: linked.label,
                        enabled: true,
                        settings: linked.settings,
                        added: unix_now(),
                    });
                id
            }
        };
        self.secrets
            .lock()
            .expect("secrets lock")
            .insert(id.clone(), linked.secret);
        self.save_secrets()?;
        self.save_list()?;
        self.start_task(&id);
        self.bump();
        Ok(id)
    }

    /// The art of the item that an account plays now.
    pub async fn art(&self, id: &str) -> Result<Option<Arc<Vec<u8>>>> {
        let item = self
            .live
            .read()
            .expect("live lock")
            .get(id)
            .and_then(|l| l.item.clone());
        match item {
            Some(item) => self.art_for(id, &item).await,
            None => Ok(None),
        }
    }

    /// The wide picture of a film or an episode. If the item has none, or
    /// the server does not give it, the result is the poster.
    pub async fn wide_art_for(&self, id: &str, item: &MediaItem) -> Result<Option<Arc<Vec<u8>>>> {
        if let Some(wide) = &item.wide {
            let as_wide = MediaItem {
                id: format!("{}\u{1f}wide", item.id),
                art: Some(wide.clone()),
                ..item.clone()
            };
            match self.art_for(id, &as_wide).await {
                Ok(Some(bytes)) => return Ok(Some(bytes)),
                Ok(None) => {}
                Err(e) => tracing::warn!("cannot get the wide picture: {e:#}"),
            }
        }
        self.art_for(id, item).await
    }

    /// The art of an item of this account (the current item or a queued
    /// item). Gatefold keeps the art of the last few items.
    pub async fn art_for(&self, id: &str, item: &MediaItem) -> Result<Option<Arc<Vec<u8>>>> {
        let Some(art) = item.art.clone() else {
            return Ok(None);
        };
        if let Some(list) = self.art.lock().expect("art lock").get(id)
            && let Some((_, bytes)) = list.iter().find(|(i, _)| *i == item.id)
        {
            return Ok(Some(bytes.clone()));
        }
        let Some(linked) = self.linked(id) else {
            return Ok(None);
        };
        let client = Client::new(self.http.clone(), &linked).map_err(|e| anyhow::anyhow!("{e}"))?;
        let bytes = Arc::new(client.art(&art).await.map_err(|e| anyhow::anyhow!("{e}"))?);
        let mut cache = self.art.lock().expect("art lock");
        let list = cache.entry(id.to_string()).or_default();
        list.retain(|(i, _)| *i != item.id);
        list.push((item.id.clone(), bytes.clone()));
        if list.len() > ART_KEEP {
            list.remove(0);
        }
        Ok(Some(bytes))
    }
}

/// Start with a capital letter and end with a full stop.
fn sentence(s: &str) -> String {
    let s = s.trim().trim_end_matches('.');
    let mut c = s.chars();
    match c.next() {
        Some(f) => format!("{}{}.", f.to_uppercase(), c.as_str()),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn secrets_are_encrypted_and_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let changes = Arc::new(watch::channel(0).0);
        let a = Accounts::open(dir.path(), changes.clone()).unwrap();
        let linked = Linked {
            provider: ProviderKind::Subsonic,
            label: "alex on music.lan".into(),
            settings: serde_json::json!({"url": "http://127.0.0.1:9", "username": "alex"}),
            secret: serde_json::json!({"password": "hunter2-secret"}),
        };
        let id = a.add_linked(linked, None).unwrap();
        a.stop_all();
        let raw = fs::read(dir.path().join("secrets.bin")).unwrap();
        assert!(!raw.windows(7).any(|w| w == b"hunter2"));
        let json = fs::read_to_string(dir.path().join("accounts.json")).unwrap();
        assert!(!json.contains("hunter2"));
        drop(a);
        let b = Accounts::open(dir.path(), changes).unwrap();
        assert_eq!(b.linked(&id).unwrap().secret["password"], "hunter2-secret");
        assert!(b.set_order(&["nope".into()]).is_err());
        assert!(b.remove(&id).unwrap());
        assert!(b.views().is_empty());
    }
}
