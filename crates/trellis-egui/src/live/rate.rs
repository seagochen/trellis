//! Frames per second over a sliding window: the frames shown in the last second, so the rate
//! follows the stream and falls to nothing when it stops.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How far back the rate looks.
pub const RATE_WINDOW: Duration = Duration::from_secs(1);

/// The most frames kept: enough for a 240 Hz stream over the window.
const MOST_KEPT: usize = 240;

/// When the recent frames were shown, for their rate.
#[derive(Clone, Debug, Default)]
pub struct FrameRate {
    stamps: VecDeque<Instant>,
}

impl FrameRate {
    /// No frames yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// A frame shown at `now`; frames older than the window are forgotten.
    pub fn record(&mut self, now: Instant) {
        while self.stamps.front().is_some_and(|first| now.saturating_duration_since(*first) > RATE_WINDOW) {
            self.stamps.pop_front();
        }
        if self.stamps.len() == MOST_KEPT {
            self.stamps.pop_front();
        }
        self.stamps.push_back(now);
    }

    /// Frames per second over the window before `now`: the gaps between the frames shown in
    /// it; `None` with fewer than two there (a stream not started, or stopped).
    pub fn per_second(&self, now: Instant) -> Option<f32> {
        let mut recent = self.stamps.iter().filter(|stamp| now.saturating_duration_since(**stamp) <= RATE_WINDOW);
        let first = *recent.next()?;
        let (count, last) = recent.fold((0_u32, first), |(count, _), stamp| (count + 1, *stamp));
        let span = last.saturating_duration_since(first).as_secs_f32();
        (count > 0 && span > 0.0).then(|| count as f32 / span)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rate_is_the_frames_in_the_last_second_and_none_once_they_stop() {
        let start = Instant::now();
        let mut rate = FrameRate::new();
        assert_eq!(rate.per_second(start), None);
        rate.record(start);
        assert_eq!(rate.per_second(start), None, "one frame has no rate");
        for at in 1..=30 {
            rate.record(start + Duration::from_secs_f32(at as f32 / 30.0));
        }
        let now = start + Duration::from_secs(1);
        assert!(rate.per_second(now).is_some_and(|fps| (fps - 30.0).abs() < 0.01), "{:?}", rate.per_second(now));
        // A faster stream after a pause: only the window counts.
        let later = now + Duration::from_secs(5);
        assert_eq!(rate.per_second(later), None, "stopped");
        for at in 0..=60 {
            rate.record(later + Duration::from_secs_f32(at as f32 / 60.0));
        }
        let fps = rate.per_second(later + Duration::from_secs(1));
        assert!(fps.is_some_and(|fps| (fps - 60.0).abs() < 0.01), "{fps:?}");
        assert!(rate.stamps.len() <= MOST_KEPT);
    }
}
