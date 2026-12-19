//! Which account receives the screen (plan.md §5.2).
//!
//! 1. The first account in priority order that plays (not paused) receives
//!    the screen.
//! 2. If no account plays, the account that had the screen keeps it while it
//!    is paused, for the grace period: 3 min for music, 10 min for video.
//! 3. Otherwise the screen shows photos.
//!
//! Stickiness follows from rule 1: when an account with a higher priority
//! pauses, a lower account that plays keeps the screen. The higher account
//! takes the screen back only when it plays again. An account with an error
//! counts as idle.

use std::time::{Duration, Instant};

pub const MUSIC_GRACE: Duration = Duration::from_secs(3 * 60);
pub const VIDEO_GRACE: Duration = Duration::from_secs(10 * 60);

/// One account, in priority order.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate<'a> {
    pub id: &'a str,
    pub state: Activity,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Activity {
    Idle,
    Playing,
    /// Paused since this time.
    Paused {
        since: Instant,
        video: bool,
    },
}

/// The id of the account that receives the screen, or `None` for photos.
pub fn select<'a>(
    accounts: &[Candidate<'a>],
    holder: Option<&str>,
    now: Instant,
) -> Option<&'a str> {
    if let Some(c) = accounts.iter().find(|c| c.state == Activity::Playing) {
        return Some(c.id);
    }
    let held = accounts.iter().find(|c| Some(c.id) == holder)?;
    match held.state {
        Activity::Paused { since, video } => {
            let grace = if video { VIDEO_GRACE } else { MUSIC_GRACE };
            (now.saturating_duration_since(since) < grace).then_some(held.id)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(id: &str, state: Activity) -> Candidate<'_> {
        Candidate { id, state }
    }

    #[test]
    fn the_first_playing_account_wins() {
        let now = Instant::now();
        let list = [
            c("a", Activity::Idle),
            c("b", Activity::Playing),
            c("c", Activity::Playing),
        ];
        assert_eq!(select(&list, None, now), Some("b"));
        assert_eq!(select(&list, Some("c"), now), Some("b"));
    }

    #[test]
    fn a_paused_holder_keeps_the_screen_for_the_grace_period() {
        let t0 = Instant::now();
        let paused = Activity::Paused {
            since: t0,
            video: false,
        };
        let list = [c("a", paused)];
        assert_eq!(
            select(&list, Some("a"), t0 + Duration::from_secs(60)),
            Some("a")
        );
        assert_eq!(select(&list, Some("a"), t0 + MUSIC_GRACE), None);
        // An account that did not have the screen does not take it when paused.
        assert_eq!(select(&list, None, t0), None);
        let video = [c(
            "a",
            Activity::Paused {
                since: t0,
                video: true,
            },
        )];
        assert_eq!(
            select(&video, Some("a"), t0 + Duration::from_secs(5 * 60)),
            Some("a")
        );
    }

    #[test]
    fn a_paused_higher_account_does_not_take_the_screen_back() {
        let t0 = Instant::now();
        let list = [
            c(
                "high",
                Activity::Paused {
                    since: t0,
                    video: false,
                },
            ),
            c("low", Activity::Playing),
        ];
        assert_eq!(select(&list, Some("high"), t0), Some("low"));
        let list = [c("high", Activity::Playing), c("low", Activity::Playing)];
        assert_eq!(select(&list, Some("low"), t0), Some("high"));
    }
}
