//! Synthetic frames for the live page, computed from their number alone: a gradient sliding
//! left, a grid moving with it and a dot crossing it. A thread puts them into a slot at about
//! 30 a second while the page is shown and playing; a PNG shows one frame without a thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use trellis::egui::live::FrameSlot;

/// A frame's size in pixels: width, height.
pub const SIZE: [usize; 2] = [320, 180];
/// The gap between frames: about 30 a second.
const GAP: Duration = Duration::from_millis(33);
/// How long the page may go unshown before the thread stops putting frames (so nothing wakes
/// the window for a page not on screen).
const UNSEEN: u64 = 500;
/// The grid's spacing in pixels.
const GRID: usize = 40;
/// The dot's radius in pixels.
const DOT: f32 = 14.0;

/// The pixel at `x`, `y` of frame `index`, RGBA.
fn pixel(index: u64, x: usize, y: usize) -> [u8; 4] {
    let [width, height] = SIZE;
    let shift = (index as usize * 3) % width;
    let across = ((x + shift) % width) as f32 / width as f32;
    let down = y as f32 / height as f32;
    let mut rgb = [40.0 + 150.0 * across, 70.0 + 110.0 * down, 170.0 - 90.0 * across];
    if (x + shift).is_multiple_of(GRID) || y.is_multiple_of(GRID) {
        rgb = rgb.map(|channel| channel * 0.55);
    }
    let dot_x = ((index as usize * 4) % (width + 2 * DOT as usize)) as f32 - DOT;
    let dot_y = height as f32 / 2.0 + (index as f32 * 0.08).sin() * height as f32 / 4.0;
    if (x as f32 - dot_x).hypot(y as f32 - dot_y) <= DOT {
        rgb = [245.0, 240.0, 225.0];
    }
    let [r, g, b] = rgb.map(|channel| channel.clamp(0.0, 255.0) as u8);
    [r, g, b, 255]
}

/// Frame `index`, RGBA row by row.
pub fn frame(index: u64) -> Vec<u8> {
    let [width, height] = SIZE;
    (0..height).flat_map(|y| (0..width).flat_map(move |x| pixel(index, x, y))).collect()
}

/// When the page was last shown, as milliseconds since `start`, shared with the thread.
#[derive(Clone)]
pub struct Seen {
    start: Instant,
    at: Arc<AtomicU64>,
}

impl Seen {
    /// Shown now.
    pub fn new() -> Self {
        Self { start: Instant::now(), at: Arc::new(AtomicU64::new(0)) }
    }

    /// The page is shown now.
    pub fn touch(&self) {
        self.at.store(self.start.elapsed().as_millis() as u64, Ordering::Relaxed);
    }

    /// Whether the page was shown lately.
    fn lately(&self) -> bool {
        (self.start.elapsed().as_millis() as u64).saturating_sub(self.at.load(Ordering::Relaxed)) <= UNSEEN
    }
}

/// The thread putting frames, stopped and joined when dropped.
pub struct Producer {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Producer {
    /// A thread putting frames into `slot` while `playing` and the page is `seen` lately; why
    /// not, when the system gives no thread.
    pub fn start(slot: FrameSlot, playing: Arc<AtomicBool>, seen: Seen) -> std::io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = std::thread::Builder::new().name("gallery-live-frames".to_string()).spawn(move || {
            let mut index = 0_u64;
            while !stopped.load(Ordering::Relaxed) {
                if playing.load(Ordering::Relaxed) && seen.lately() {
                    // The size always fits the bytes made for it.
                    let _ = slot.put_rgba(SIZE[0], SIZE[1], &frame(index));
                    index += 1;
                }
                std::thread::sleep(GAP);
            }
        })?;
        Ok(Self { stop, thread: Some(thread) })
    }
}

impl Drop for Producer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame is the same for its number every time, fills its size, and moves from one
    /// number to the next.
    #[test]
    fn frames_are_computed_from_their_number() {
        assert_eq!(frame(7), frame(7));
        assert_eq!(frame(7).len(), SIZE[0] * SIZE[1] * 4);
        assert_ne!(frame(7), frame(8));
    }

    /// The thread puts frames while playing and seen, and stops when dropped.
    #[test]
    fn the_thread_puts_frames_while_playing_and_stops_when_dropped() {
        let slot = FrameSlot::new();
        let seen = Seen::new();
        seen.touch();
        let producer = Producer::start(slot.clone(), Arc::new(AtomicBool::new(true)), seen);
        std::thread::sleep(GAP * 4);
        drop(producer);
        let received = slot.stats().received;
        assert!(received > 0);
        std::thread::sleep(GAP * 2);
        assert_eq!(slot.stats().received, received, "stopped");
    }
}
