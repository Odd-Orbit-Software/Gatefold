//! Slideshow order: upload order, or a shuffle in which no photo shows again
//! before all photos showed.

use std::time::Duration;

use crate::PhotoId;

/// Plan §5.4: the interval is at least 2 minutes.
pub const MIN_INTERVAL: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Order {
    #[default]
    Shuffle,
    Upload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlideshowSettings {
    pub interval: Duration,
    pub order: Order,
}

impl Default for SlideshowSettings {
    fn default() -> Self {
        Self {
            interval: Duration::from_secs(15 * 60),
            order: Order::Shuffle,
        }
    }
}

#[derive(Debug)]
pub(crate) struct Slideshow {
    settings: SlideshowSettings,
    previous_interval: Duration,
    photos: Vec<PhotoId>,
    /// Shuffle: the photos that did not show in this round, in show order.
    bag: Vec<PhotoId>,
    rng: u64,
}

impl Slideshow {
    pub(crate) fn new(settings: SlideshowSettings, seed: u64) -> Self {
        Self {
            settings,
            previous_interval: settings.interval.max(MIN_INTERVAL),
            photos: Vec::new(),
            bag: Vec::new(),
            // xorshift needs a non-zero state.
            rng: seed | 1,
        }
    }

    pub(crate) fn interval(&self) -> Duration {
        self.settings.interval.max(MIN_INTERVAL)
    }

    /// The interval before the last settings change.
    pub(crate) fn previous_interval(&self) -> Duration {
        self.previous_interval
    }

    pub(crate) fn set_settings(&mut self, settings: SlideshowSettings) {
        self.previous_interval = self.interval();
        if settings.order != self.settings.order {
            self.bag.clear();
        }
        self.settings = settings;
    }

    pub(crate) fn contains(&self, photo: &str) -> bool {
        self.photos.iter().any(|p| p == photo)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.photos.is_empty()
    }

    pub(crate) fn set_photos(&mut self, photos: Vec<PhotoId>) {
        self.bag.retain(|p| photos.contains(p));
        self.photos = photos;
    }

    /// The next photo after `current`, or `None` if `current` is the only one.
    pub(crate) fn next(&mut self, current: Option<&str>) -> Option<PhotoId> {
        let others = self.photos.iter().filter(|p| Some(p.as_str()) != current);
        // `None` when `current` is the only photo.
        others.clone().next()?;
        match self.settings.order {
            Order::Upload => {
                let pos = current.and_then(|c| self.photos.iter().position(|p| p == c));
                let start = pos.map_or(0, |i| i + 1);
                (0..self.photos.len())
                    .map(|k| &self.photos[(start + k) % self.photos.len()])
                    .find(|p| Some(p.as_str()) != current)
                    .cloned()
            }
            Order::Shuffle => {
                self.bag.retain(|p| Some(p.as_str()) != current);
                if self.bag.is_empty() {
                    let mut round: Vec<PhotoId> = others.cloned().collect();
                    self.shuffle(&mut round);
                    self.bag = round;
                }
                Some(self.bag.remove(0))
            }
        }
    }

    fn shuffle(&mut self, items: &mut [PhotoId]) {
        for i in (1..items.len()).rev() {
            let j = (self.random() % (i as u64 + 1)) as usize;
            items.swap(i, j);
        }
    }

    fn random(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x
    }
}
