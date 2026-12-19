//! The Director: Gatefold's decision state machine.
//!
//! The Director is pure. It receives events and the current time, and it
//! returns effects. It does no I/O and reads no clock, so tests can run hours
//! of a slideshow in microseconds.
//!
//! This version has only the photo slideshow. Account selection and the
//! now-playing timing rules (plan §5.2–5.3) come later, in the same
//! `handle` function.

pub mod select;
pub mod slideshow;

use std::time::{Duration, Instant};

pub use slideshow::{Order, SlideshowSettings};

/// The id of a photo in the store.
pub type PhotoId = String;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The photos that can show now: processed and enabled, in upload order.
    Photos(Vec<PhotoId>),
    Slideshow(SlideshowSettings),
    /// The panel worker finished a request.
    Refreshed {
        request: u64,
        ok: bool,
    },
    /// The owner asked for the next photo now (web UI, API or button).
    NextPhoto,
    /// The owner asked for this photo now. If the panel is busy, the photo
    /// shows after the refresh in progress.
    ShowNow(PhotoId),
    /// The time from [`Director::next_wakeup`] came.
    Tick,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Send this photo's frame to the panel worker with this request id.
    ShowPhoto { request: u64, photo: PhotoId },
}

/// After a failed refresh, wait this long before the next try.
pub const RETRY_AFTER: Duration = Duration::from_secs(60);

#[derive(Debug)]
pub struct Director {
    slideshow: slideshow::Slideshow,
    /// The photo on the panel, after a successful refresh.
    current: Option<PhotoId>,
    /// When the next photo is due. `None`: nothing to do.
    due: Option<Instant>,
    /// The request that the panel worker has now.
    in_flight: Option<(u64, PhotoId)>,
    /// A photo the owner asked for, to show at the next step.
    wanted: Option<PhotoId>,
    next_request: u64,
}

impl Director {
    /// `seed` drives the shuffle order. Use a fixed value in tests.
    pub fn new(settings: SlideshowSettings, seed: u64) -> Self {
        Self {
            slideshow: slideshow::Slideshow::new(settings, seed),
            current: None,
            due: None,
            in_flight: None,
            wanted: None,
            next_request: 1,
        }
    }

    pub fn current_photo(&self) -> Option<&PhotoId> {
        self.current.as_ref()
    }

    /// The time at which the caller must send [`Event::Tick`]. `None` while a
    /// refresh is in progress or when there is nothing to do.
    pub fn next_wakeup(&self) -> Option<Instant> {
        if self.in_flight.is_some() {
            None
        } else {
            self.due
        }
    }

    pub fn handle(&mut self, event: Event, now: Instant) -> Vec<Effect> {
        match event {
            Event::Photos(photos) => {
                let current_gone = self.current.as_ref().is_some_and(|c| !photos.contains(c));
                self.slideshow.set_photos(photos);
                if self.slideshow.is_empty() {
                    self.due = None;
                } else if self.current.is_none() || current_gone {
                    self.due = Some(now);
                } else if self.due.is_none() {
                    // A second photo arrived while one photo was showing.
                    self.due = Some(now + self.slideshow.interval());
                }
            }
            Event::Slideshow(settings) => {
                self.slideshow.set_settings(settings);
                if let Some(due) = self.due
                    && self.current.is_some()
                    && self.in_flight.is_none()
                {
                    // Keep the time of the last change; apply the new interval.
                    let shown = due.checked_sub(self.slideshow.previous_interval());
                    if let Some(shown) = shown {
                        self.due = Some(shown + self.slideshow.interval());
                    }
                }
            }
            Event::Refreshed { request, ok } => {
                if let Some((_, photo)) = self.in_flight.take_if(|(id, _)| *id == request) {
                    if ok {
                        self.current = Some(photo);
                        self.due = Some(now + self.slideshow.interval());
                    } else {
                        self.due = Some(now + RETRY_AFTER);
                    }
                    if self.wanted.is_some() {
                        self.due = Some(now);
                    }
                }
            }
            Event::NextPhoto => {
                if !self.slideshow.is_empty() {
                    self.due = Some(now);
                }
            }
            Event::ShowNow(photo) => {
                if self.slideshow.contains(&photo) {
                    self.wanted = Some(photo);
                    self.due = Some(now);
                }
            }
            Event::Tick => {}
        }
        self.step(now)
    }

    fn step(&mut self, now: Instant) -> Vec<Effect> {
        if self.in_flight.is_some() || self.due.is_none_or(|due| due > now) {
            return Vec::new();
        }
        let wanted = self.wanted.take().filter(|p| self.slideshow.contains(p));
        match wanted.or_else(|| self.slideshow.next(self.current.as_deref())) {
            Some(photo) => {
                let request = self.next_request;
                self.next_request += 1;
                self.in_flight = Some((request, photo.clone()));
                vec![Effect::ShowPhoto { request, photo }]
            }
            None => {
                // Only the current photo can show. Look again later.
                self.due = Some(now + self.slideshow.interval());
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: Duration = Duration::from_secs(60);

    fn settings(order: Order) -> SlideshowSettings {
        SlideshowSettings {
            interval: 15 * MIN,
            order,
        }
    }

    fn ids(n: usize) -> Vec<PhotoId> {
        (0..n).map(|i| format!("p{i}")).collect()
    }

    /// Run the Director until `end`: answer each show at once with success.
    /// Returns the shown photos with their times since `start`.
    fn run(d: &mut Director, start: Instant, end: Duration) -> Vec<(Duration, PhotoId)> {
        let mut shown = Vec::new();
        let mut effects = d.handle(Event::Tick, start);
        let mut now = start;
        loop {
            for Effect::ShowPhoto { request, photo } in std::mem::take(&mut effects) {
                shown.push((now - start, photo));
                effects.extend(d.handle(Event::Refreshed { request, ok: true }, now));
            }
            match d.next_wakeup() {
                Some(t) if t - start <= end => {
                    now = t;
                    effects = d.handle(Event::Tick, now);
                }
                _ => return shown,
            }
        }
    }

    #[test]
    fn show_now_waits_for_the_panel_then_shows_the_photo() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        let fx = d.handle(Event::Photos(ids(3)), t0);
        let [Effect::ShowPhoto { request, .. }] = fx.as_slice() else {
            panic!("{fx:?}")
        };
        assert!(
            d.handle(Event::ShowNow("p2".into()), t0).is_empty(),
            "the panel is busy"
        );
        assert!(d.handle(Event::ShowNow("gone".into()), t0).is_empty());
        let fx = d.handle(
            Event::Refreshed {
                request: *request,
                ok: true,
            },
            t0,
        );
        assert_eq!(
            fx,
            [Effect::ShowPhoto {
                request: 2,
                photo: "p2".into()
            }]
        );
    }

    #[test]
    fn first_photo_shows_at_once_then_every_interval() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        let fx = d.handle(Event::Photos(ids(3)), t0);
        assert_eq!(
            fx,
            [Effect::ShowPhoto {
                request: 1,
                photo: "p0".into()
            }]
        );
        assert_eq!(d.next_wakeup(), None, "no tick while the panel works");
        d.handle(
            Event::Refreshed {
                request: 1,
                ok: true,
            },
            t0,
        );
        assert_eq!(d.next_wakeup(), Some(t0 + 15 * MIN));
        let shown = run(&mut d, t0, 60 * MIN);
        let photos: Vec<&str> = shown.iter().map(|(_, p)| p.as_str()).collect();
        assert_eq!(photos, ["p1", "p2", "p0", "p1"]);
        assert_eq!(shown[0].0, 15 * MIN);
        assert_eq!(shown[3].0, 60 * MIN);
    }

    #[test]
    fn shuffle_shows_each_photo_once_per_round() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Shuffle), 42);
        let photos = ids(5);
        let mut fx = d.handle(Event::Photos(photos.clone()), t0);
        let Effect::ShowPhoto { request, photo } = fx.remove(0);
        d.handle(Event::Refreshed { request, ok: true }, t0);
        let mut shown = vec![photo];
        shown.extend(run(&mut d, t0, 15 * MIN * 9).into_iter().map(|(_, p)| p));
        assert_eq!(shown.len(), 10);
        for round in shown.chunks(5) {
            let mut r = round.to_vec();
            r.sort();
            assert_eq!(r, photos, "each round has each photo once: {shown:?}");
        }
        assert!(
            shown.windows(2).all(|w| w[0] != w[1]),
            "no photo twice in a row"
        );
    }

    #[test]
    fn failed_refresh_retries_after_a_minute() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        d.handle(Event::Photos(ids(2)), t0);
        d.handle(
            Event::Refreshed {
                request: 1,
                ok: false,
            },
            t0,
        );
        assert_eq!(d.current_photo(), None);
        assert_eq!(d.next_wakeup(), Some(t0 + RETRY_AFTER));
        let fx = d.handle(Event::Tick, t0 + RETRY_AFTER);
        assert!(matches!(&fx[..], [Effect::ShowPhoto { request: 2, .. }]));
    }

    #[test]
    fn one_photo_shows_once() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Shuffle), 1);
        d.handle(Event::Photos(ids(1)), t0);
        d.handle(
            Event::Refreshed {
                request: 1,
                ok: true,
            },
            t0,
        );
        assert!(run(&mut d, t0, 120 * MIN).is_empty());
    }

    #[test]
    fn deleting_the_current_photo_replaces_it_now() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        d.handle(Event::Photos(ids(3)), t0);
        d.handle(
            Event::Refreshed {
                request: 1,
                ok: true,
            },
            t0,
        );
        let t1 = t0 + 3 * MIN;
        let fx = d.handle(Event::Photos(vec!["p1".into(), "p2".into()]), t1);
        assert!(matches!(&fx[..], [Effect::ShowPhoto { photo, .. }] if photo == "p1"));
    }

    #[test]
    fn next_photo_action_and_stale_reports() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        d.handle(Event::Photos(ids(3)), t0);
        // A report for another request changes nothing.
        assert!(
            d.handle(
                Event::Refreshed {
                    request: 99,
                    ok: true
                },
                t0
            )
            .is_empty()
        );
        assert_eq!(d.next_wakeup(), None);
        d.handle(
            Event::Refreshed {
                request: 1,
                ok: true,
            },
            t0,
        );
        let fx = d.handle(Event::NextPhoto, t0 + MIN);
        assert!(matches!(&fx[..], [Effect::ShowPhoto { photo, .. }] if photo == "p1"));
    }

    #[test]
    fn a_new_interval_keeps_the_time_of_the_last_change() {
        let t0 = Instant::now();
        let mut d = Director::new(settings(Order::Upload), 1);
        d.handle(Event::Photos(ids(2)), t0);
        d.handle(
            Event::Refreshed {
                request: 1,
                ok: true,
            },
            t0,
        );
        d.handle(
            Event::Slideshow(SlideshowSettings {
                interval: 5 * MIN,
                order: Order::Upload,
            }),
            t0 + MIN,
        );
        assert_eq!(d.next_wakeup(), Some(t0 + 5 * MIN));
    }

    #[test]
    fn interval_has_a_minimum() {
        let t0 = Instant::now();
        let mut d = Director::new(
            SlideshowSettings {
                interval: Duration::from_secs(5),
                order: Order::Upload,
            },
            1,
        );
        d.handle(Event::Photos(ids(2)), t0);
        d.handle(
            Event::Refreshed {
                request: 1,
                ok: true,
            },
            t0,
        );
        assert_eq!(d.next_wakeup(), Some(t0 + slideshow::MIN_INTERVAL));
    }
}
