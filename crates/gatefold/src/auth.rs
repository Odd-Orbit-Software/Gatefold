//! The owner password and the login sessions of the web UI.
//!
//! - The password hash (Argon2id) is in `auth.json`.
//! - A session is a random token in an `HttpOnly`, `SameSite=Strict` cookie.
//!   Gatefold keeps only the SHA-256 hash of each token, in `sessions.json`.
//! - Before the owner sets a password, Gatefold writes a six-digit setup code
//!   to its log. The first password needs this code, so that another person
//!   on the network cannot set it first.
//! - An API token is for a script. The script sends it in an
//!   `Authorization: Bearer` header. Gatefold keeps only the SHA-256 hash of
//!   each token, in `tokens.json`. A token can use the JSON API, but it
//!   cannot change the password or the tokens.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::store::write_atomic;

pub const COOKIE: &str = "gatefold_session";
/// A session ends after this much time without use.
pub const SESSION_IDLE: Duration = Duration::from_secs(180 * 24 * 3600);
/// Gatefold writes `last_used` at most once in this time, to save SD card
/// writes.
const TOUCH_EVERY: u64 = 24 * 3600;
const MAX_SESSIONS: usize = 20;
pub const MAX_TOKENS: usize = 20;
const MAX_TOKEN_NAME: usize = 60;
/// The start of each API token, so that a secret scanner can find one.
pub const TOKEN_PREFIX: &str = "gft_";
pub const MIN_PASSWORD: usize = 8;
const MAX_PASSWORD: usize = 256;
/// After this many wrong passwords in a row, each new try must wait
/// [`LOCKOUT`] after the last wrong one.
const FREE_FAILURES: u32 = 5;
const LOCKOUT: Duration = Duration::from_secs(10);

#[derive(Serialize, Deserialize)]
struct AuthFile {
    version: u32,
    password: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct Session {
    created: u64,
    last_used: u64,
}

/// An API token, without its secret.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ApiToken {
    pub id: String,
    pub name: String,
    /// Unix seconds.
    pub created: u64,
    /// Unix seconds of the last request, to the day. `None`: never used.
    pub last_used: Option<u64>,
}

#[derive(Clone, Serialize, Deserialize)]
struct StoredToken {
    #[serde(flatten)]
    token: ApiToken,
    /// SHA-256 of the secret, in hex.
    hash: String,
}

pub struct Auth {
    root: PathBuf,
    state: Mutex<State>,
}

struct State {
    password: Option<String>,
    setup_code: Option<String>,
    /// SHA-256 of the token, in hex, to the session.
    sessions: HashMap<String, Session>,
    tokens: Vec<StoredToken>,
    failures: u32,
    last_failure: Option<Instant>,
}

#[derive(Debug, PartialEq)]
pub enum AuthError {
    /// Wrong password or setup code.
    Denied,
    /// Too many wrong tries. Wait this long.
    Wait(Duration),
    /// The request is not correct, for example a short password.
    Invalid(String),
    /// A password is set already.
    AlreadySet,
}

impl Auth {
    pub fn open(root: &Path) -> Result<Self> {
        let password = match std::fs::read_to_string(root.join("auth.json")) {
            Ok(text) => Some(
                serde_json::from_str::<AuthFile>(&text)
                    .context("reading auth.json")?
                    .password,
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e).context("reading auth.json"),
        };
        let sessions = match std::fs::read_to_string(root.join("sessions.json")) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => HashMap::new(),
        };
        let tokens = match std::fs::read_to_string(root.join("tokens.json")) {
            Ok(text) => serde_json::from_str(&text).context("reading tokens.json")?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e).context("reading tokens.json"),
        };
        let setup_code = password.is_none().then(|| {
            let mut b = [0u8; 4];
            getrandom::fill(&mut b).expect("reading random bytes");
            format!("{:06}", u32::from_le_bytes(b) % 1_000_000)
        });
        Ok(Self {
            root: root.to_path_buf(),
            state: Mutex::new(State {
                password,
                setup_code,
                sessions,
                tokens,
                failures: 0,
                last_failure: None,
            }),
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().expect("auth lock")
    }

    pub fn password_set(&self) -> bool {
        self.lock().password.is_some()
    }

    /// The code for the first password, while no password is set.
    pub fn setup_code(&self) -> Option<String> {
        self.lock().setup_code.clone()
    }

    /// Set the first password. Returns a new session token.
    pub fn setup(&self, code: &str, password: &str) -> Result<String, AuthError> {
        check_password(password)?;
        self.throttle()?;
        {
            let state = self.lock();
            if state.password.is_some() {
                return Err(AuthError::AlreadySet);
            }
            if state.setup_code.as_deref() != Some(code.trim()) {
                drop(state);
                self.fail();
                return Err(AuthError::Denied);
            }
        }
        let hash = hash_password(password);
        let mut state = self.lock();
        if state.password.is_some() {
            return Err(AuthError::AlreadySet);
        }
        self.save_password(&hash)
            .map_err(|e| AuthError::Invalid(format!("{e:#}")))?;
        state.password = Some(hash);
        state.setup_code = None;
        state.failures = 0;
        drop(state);
        Ok(self.new_session())
    }

    /// Check the password. Returns a new session token.
    pub fn login(&self, password: &str) -> Result<String, AuthError> {
        self.throttle()?;
        let Some(hash) = self.lock().password.clone() else {
            return Err(AuthError::Denied);
        };
        if verify(&hash, password) {
            self.lock().failures = 0;
            Ok(self.new_session())
        } else {
            self.fail();
            Err(AuthError::Denied)
        }
    }

    /// Change the password and end every other session. Returns a new token
    /// for this session.
    pub fn change_password(&self, current: &str, new: &str) -> Result<String, AuthError> {
        check_password(new)?;
        self.throttle()?;
        let hash = self.lock().password.clone().ok_or(AuthError::Denied)?;
        if !verify(&hash, current) {
            self.fail();
            return Err(AuthError::Denied);
        }
        let new_hash = hash_password(new);
        self.save_password(&new_hash)
            .map_err(|e| AuthError::Invalid(format!("{e:#}")))?;
        let mut state = self.lock();
        state.password = Some(new_hash);
        state.sessions.clear();
        drop(state);
        Ok(self.new_session())
    }

    /// True if the token belongs to a session that is not too old.
    pub fn check(&self, token: &str) -> bool {
        let key = token_hash(token);
        let now = unix_now();
        let mut state = self.lock();
        let Some(session) = state.sessions.get_mut(&key) else {
            return false;
        };
        if now.saturating_sub(session.last_used) > SESSION_IDLE.as_secs() {
            state.sessions.remove(&key);
            self.save_sessions(&state);
            return false;
        }
        if now.saturating_sub(session.last_used) > TOUCH_EVERY {
            session.last_used = now;
            self.save_sessions(&state);
        }
        true
    }

    pub fn logout(&self, token: &str) {
        let mut state = self.lock();
        if state.sessions.remove(&token_hash(token)).is_some() {
            self.save_sessions(&state);
        }
    }

    /// The API tokens, oldest first.
    pub fn tokens(&self) -> Vec<ApiToken> {
        self.lock().tokens.iter().map(|t| t.token.clone()).collect()
    }

    /// Make an API token. Returns it with its secret. Gatefold cannot show
    /// the secret again.
    pub fn create_token(&self, name: &str) -> Result<(ApiToken, String), AuthError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > MAX_TOKEN_NAME {
            return Err(AuthError::Invalid(format!(
                "give the token a name of 1 to {MAX_TOKEN_NAME} characters"
            )));
        }
        let mut state = self.lock();
        if state.tokens.len() >= MAX_TOKENS {
            return Err(AuthError::Invalid(format!(
                "there are {MAX_TOKENS} tokens. Revoke a token first"
            )));
        }
        let mut b = [0u8; 32];
        getrandom::fill(&mut b).expect("reading random bytes");
        let secret = format!("{TOKEN_PREFIX}{}", hex(&b));
        let mut id = [0u8; 6];
        getrandom::fill(&mut id).expect("reading random bytes");
        let token = ApiToken {
            id: hex(&id),
            name: name.to_string(),
            created: unix_now(),
            last_used: None,
        };
        state.tokens.push(StoredToken {
            token: token.clone(),
            hash: token_hash(&secret),
        });
        self.save_tokens(&state)
            .map_err(|e| AuthError::Invalid(format!("{e:#}")))?;
        Ok((token, secret))
    }

    /// Remove a token. Returns false if there is no token with this id.
    pub fn revoke_token(&self, id: &str) -> Result<bool> {
        let mut state = self.lock();
        let before = state.tokens.len();
        state.tokens.retain(|t| t.token.id != id);
        if state.tokens.len() == before {
            return Ok(false);
        }
        self.save_tokens(&state)?;
        Ok(true)
    }

    /// True if the secret belongs to an API token.
    pub fn check_token(&self, secret: &str) -> bool {
        let key = token_hash(secret);
        let now = unix_now();
        let mut state = self.lock();
        let Some(t) = state.tokens.iter_mut().find(|t| t.hash == key) else {
            return false;
        };
        if t.token
            .last_used
            .is_none_or(|u| now.saturating_sub(u) > TOUCH_EVERY)
        {
            t.token.last_used = Some(now);
            if let Err(e) = self.save_tokens(&state) {
                tracing::warn!("cannot save the tokens: {e:#}");
            }
        }
        true
    }

    fn save_tokens(&self, state: &State) -> Result<()> {
        write_atomic(
            &self.root.join("tokens.json"),
            &serde_json::to_vec_pretty(&state.tokens)?,
        )
    }

    fn new_session(&self) -> String {
        let mut b = [0u8; 32];
        getrandom::fill(&mut b).expect("reading random bytes");
        let token = hex(&b);
        let now = unix_now();
        let mut state = self.lock();
        if state.sessions.len() >= MAX_SESSIONS
            && let Some(oldest) = state
                .sessions
                .iter()
                .min_by_key(|(_, s)| s.last_used)
                .map(|(k, _)| k.clone())
        {
            state.sessions.remove(&oldest);
        }
        state.sessions.insert(
            token_hash(&token),
            Session {
                created: now,
                last_used: now,
            },
        );
        self.save_sessions(&state);
        token
    }

    fn throttle(&self) -> Result<(), AuthError> {
        let state = self.lock();
        if state.failures >= FREE_FAILURES
            && let Some(last) = state.last_failure
        {
            let waited = last.elapsed();
            if waited < LOCKOUT {
                return Err(AuthError::Wait(LOCKOUT - waited));
            }
        }
        Ok(())
    }

    fn fail(&self) {
        let mut state = self.lock();
        state.failures += 1;
        state.last_failure = Some(Instant::now());
    }

    fn save_password(&self, hash: &str) -> Result<()> {
        let file = AuthFile {
            version: 1,
            password: hash.to_string(),
        };
        write_atomic(
            &self.root.join("auth.json"),
            serde_json::to_string_pretty(&file)?.as_bytes(),
        )
    }

    fn save_sessions(&self, state: &State) {
        let result = serde_json::to_vec(&state.sessions)
            .map_err(anyhow::Error::from)
            .and_then(|bytes| write_atomic(&self.root.join("sessions.json"), &bytes));
        if let Err(e) = result {
            tracing::warn!("cannot save the sessions: {e:#}");
        }
    }
}

fn check_password(password: &str) -> Result<(), AuthError> {
    let n = password.chars().count();
    if n < MIN_PASSWORD {
        return Err(AuthError::Invalid(format!(
            "use a password with {MIN_PASSWORD} or more characters"
        )));
    }
    if password.len() > MAX_PASSWORD {
        return Err(AuthError::Invalid(format!(
            "use a password with {MAX_PASSWORD} or fewer characters"
        )));
    }
    Ok(())
}

fn hash_password(password: &str) -> String {
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).expect("reading random bytes");
    let salt = SaltString::encode_b64(&salt).expect("encoding the salt");
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .expect("hashing the password")
        .to_string()
}

fn verify(hash: &str, password: &str) -> bool {
    PasswordHash::new(hash)
        .map(|h| {
            Argon2::default()
                .verify_password(password.as_bytes(), &h)
                .is_ok()
        })
        .unwrap_or(false)
}

fn token_hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The session token from a `Cookie` header.
pub fn token_from_cookies(header: &str) -> Option<&str> {
    header
        .split(';')
        .filter_map(|part| part.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE)
        .map(|(_, value)| value)
        .filter(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// The API token from an `Authorization: Bearer` header value.
pub fn bearer_token(header: &str) -> Option<&str> {
    let (scheme, value) = header.trim().split_once(' ')?;
    let value = value.trim();
    (scheme.eq_ignore_ascii_case("bearer")
        && value.len() == TOKEN_PREFIX.len() + 64
        && value.starts_with(TOKEN_PREFIX)
        && value[TOKEN_PREFIX.len()..]
            .bytes()
            .all(|b| b.is_ascii_hexdigit()))
    .then_some(value)
}

pub fn session_cookie(token: &str) -> String {
    format!(
        "{COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}",
        SESSION_IDLE.as_secs()
    )
}

pub fn clear_cookie() -> String {
    format!("{COOKIE}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_login_change_logout() {
        let dir = tempfile::tempdir().unwrap();
        let auth = Auth::open(dir.path()).unwrap();
        assert!(!auth.password_set());
        let code = auth.setup_code().unwrap();
        assert_eq!(code.len(), 6);
        assert_eq!(auth.setup("000000x", "long enough"), Err(AuthError::Denied));
        assert!(matches!(
            auth.setup(&code, "short"),
            Err(AuthError::Invalid(_))
        ));
        let t1 = auth.setup(&code, "long enough").unwrap();
        assert!(auth.check(&t1));
        assert_eq!(auth.setup(&code, "long enough"), Err(AuthError::AlreadySet));

        // The password and the session are kept after a restart.
        drop(auth);
        let auth = Auth::open(dir.path()).unwrap();
        assert!(auth.password_set());
        assert!(auth.setup_code().is_none());
        assert!(auth.check(&t1));
        assert_eq!(auth.login("wrong password"), Err(AuthError::Denied));
        let t2 = auth.login("long enough").unwrap();
        assert!(auth.check(&t2));

        let t3 = auth.change_password("long enough", "another one").unwrap();
        assert!(
            !auth.check(&t1),
            "a password change ends the other sessions"
        );
        assert!(auth.check(&t3));
        auth.logout(&t3);
        assert!(!auth.check(&t3));
        assert!(!auth.check("not a token"));
    }

    #[test]
    fn many_wrong_passwords_must_wait() {
        let dir = tempfile::tempdir().unwrap();
        let auth = Auth::open(dir.path()).unwrap();
        let code = auth.setup_code().unwrap();
        auth.setup(&code, "the password").unwrap();
        for _ in 0..FREE_FAILURES {
            assert_eq!(auth.login("wrong"), Err(AuthError::Denied));
        }
        assert!(matches!(
            auth.login("the password"),
            Err(AuthError::Wait(_))
        ));
    }

    #[test]
    fn api_tokens_create_check_revoke() {
        let dir = tempfile::tempdir().unwrap();
        let auth = Auth::open(dir.path()).unwrap();
        assert!(matches!(
            auth.create_token("  "),
            Err(AuthError::Invalid(_))
        ));
        let (t, secret) = auth.create_token("Home Assistant").unwrap();
        assert!(secret.starts_with(TOKEN_PREFIX));
        assert_eq!(t.last_used, None);
        assert!(auth.check_token(&secret));
        assert!(!auth.check_token(&format!("{TOKEN_PREFIX}{}", "0".repeat(64))));
        // A session check does not accept a token, and the reverse.
        assert!(!auth.check(&secret));
        // Only the hash is on the disk.
        let file = std::fs::read_to_string(dir.path().join("tokens.json")).unwrap();
        assert!(!file.contains(&secret[TOKEN_PREFIX.len()..]));
        // The token is kept after a restart, with its last use.
        drop(auth);
        let auth = Auth::open(dir.path()).unwrap();
        assert!(auth.tokens()[0].last_used.is_some());
        assert!(auth.check_token(&secret));
        assert!(auth.revoke_token(&t.id).unwrap());
        assert!(!auth.revoke_token(&t.id).unwrap());
        assert!(!auth.check_token(&secret));
    }

    #[test]
    fn reads_the_bearer_header() {
        let s = format!("{TOKEN_PREFIX}{}", "ab".repeat(32));
        assert_eq!(bearer_token(&format!("Bearer {s}")), Some(s.as_str()));
        assert_eq!(bearer_token(&format!("bearer  {s} ")), Some(s.as_str()));
        assert_eq!(bearer_token(&format!("Basic {s}")), None);
        assert_eq!(bearer_token("Bearer gft_short"), None);
    }

    #[test]
    fn reads_the_cookie() {
        let t = "a".repeat(64);
        assert_eq!(
            token_from_cookies(&format!("x=1; {COOKIE}={t}; y=2")),
            Some(t.as_str())
        );
        assert_eq!(token_from_cookies(&format!("{COOKIE}=short")), None);
    }
}
