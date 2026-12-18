//! The newest frame, handed from any thread to the view: one slot, never a queue. A frame put
//! over one not yet taken replaces it and counts as dropped, so a slow view shows the newest
//! picture instead of falling behind; putting a frame wakes the view through its egui context.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use egui::ColorImage;

use crate::texture::{self, PixelError};

/// A decoded picture ready to show: its pixels as an egui image.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    image: ColorImage,
}

impl Frame {
    /// A frame of `width` × `height` from `rgba`, four bytes a pixel row by row, alpha not
    /// multiplied in (as decoders and readbacks give them); an error when the bytes do not
    /// fit the size. Converted here, on the producer's thread, so the view only uploads it.
    pub fn from_rgba(width: usize, height: usize, rgba: &[u8]) -> Result<Frame, PixelError> {
        texture::rgba_image([width, height], rgba).map(|image| Frame { image })
    }

    /// A frame of an image already made; an error when it has no pixels.
    pub fn from_image(image: ColorImage) -> Result<Frame, PixelError> {
        let [width, height] = image.size;
        texture::rgba_len(width, height)?;
        Ok(Frame { image })
    }

    /// Its size in pixels: width, height.
    pub fn size(&self) -> [usize; 2] {
        self.image.size
    }

    /// Its image, to upload.
    pub fn into_image(self) -> ColorImage {
        self.image
    }
}

/// What has passed through a slot since it was made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlotStats {
    /// Frames put.
    pub received: u64,
    /// Frames taken by the view.
    pub taken: u64,
    /// Frames replaced by a newer one before the view took them.
    pub dropped: u64,
}

/// What the producers and the view share.
#[derive(Default)]
struct Shared {
    /// The newest frame, until taken.
    pending: Option<Frame>,
    /// The view's context, to wake it when a frame is put.
    ctx: Option<egui::Context>,
    /// The counts so far.
    stats: SlotStats,
}

/// The newest frame between producers on any thread and the view: cloned to each producer,
/// cheap to clone (one shared slot).
#[derive(Clone, Default)]
pub struct FrameSlot {
    shared: Arc<Mutex<Shared>>,
}

impl FrameSlot {
    /// An empty slot.
    pub fn new() -> Self {
        Self::default()
    }

    /// The shared state, also when a thread panicked while holding it: it holds only a frame
    /// and counts, whole after every step, so it stays usable.
    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Put `frame` in the slot, replacing (and counting as dropped) one not yet taken, and
    /// wake the view if it was shown once.
    pub fn put(&self, frame: Frame) {
        let ctx = {
            let mut shared = self.lock();
            if shared.pending.replace(frame).is_some() {
                shared.stats.dropped = shared.stats.dropped.saturating_add(1);
            }
            shared.stats.received = shared.stats.received.saturating_add(1);
            shared.ctx.clone()
        };
        // Woken outside the lock: the view may be taking a frame meanwhile.
        if let Some(ctx) = ctx {
            ctx.request_repaint();
        }
    }

    /// Put a frame of `width` × `height` from `rgba` ([`Frame::from_rgba`]); an error, and
    /// nothing put, when the bytes do not fit the size.
    pub fn put_rgba(&self, width: usize, height: usize, rgba: &[u8]) -> Result<(), PixelError> {
        self.put(Frame::from_rgba(width, height, rgba)?);
        Ok(())
    }

    /// The newest frame, if one came since the last taken.
    pub fn take(&self) -> Option<Frame> {
        let mut shared = self.lock();
        let frame = shared.pending.take();
        if frame.is_some() {
            shared.stats.taken = shared.stats.taken.saturating_add(1);
        }
        frame
    }

    /// Wake `ctx` whenever a frame is put from now on (the view does this when shown).
    pub fn attach(&self, ctx: &egui::Context) {
        let mut shared = self.lock();
        if shared.ctx.is_none() {
            shared.ctx = Some(ctx.clone());
        }
    }

    /// What has passed through so far.
    pub fn stats(&self) -> SlotStats {
        self.lock().stats
    }
}
