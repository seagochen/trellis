//! The keyboard focus ring: one ring round whatever has the keyboard, in every theme.
//!
//! A focusable part says where its ring goes with [`focus_ring_for`]; at the end of each pass
//! the look's [`FocusRing`] plugin rings the part that has the keyboard, round the rect it
//! said, else round the part's own rect (egui's widgets, a program's). The plugin observes and
//! paints, nothing more: it reads which part has the keyboard and the rects this pass laid out,
//! keeps what parts said in itself, and never calls an egui API that changes focus, memory or
//! interaction state (a `Response` read back from egui does: it can give up the keyboard). So
//! where the keyboard goes is the same with the look installed as without it.

use egui::{Id, LayerId, Rect, Stroke, Ui};

use super::{LINE_WIDTH, Palette, RADIUS, opaque};

/// Say where `response`'s keyboard focus ring goes: round `rect` (a row's inset, a button's
/// outside, a legend entry's room), clipped as `ui` clips. The one way a focusable part of
/// Trellis (or of a program) places its ring. Nothing is painted here: at the end of each
/// pass the look rings whatever has the keyboard once ([`paint_focus_ring`]), round the rect
/// said here, or round the part's own rect when it said none (egui's own widgets, a part
/// that needs no other). So every focusable part has exactly one ring in every theme, and
/// egui's own borders for a focused or pressed widget are never the ring. Without the look
/// installed ([`Look::install`](super::Look::install)) there is no ring, and this does nothing.
pub fn focus_ring_for(ui: &Ui, response: &egui::Response, rect: Rect) {
    if response.has_focus() {
        let at = Ring { id: response.id, layer: response.layer_id, rect, clip: ui.clip_rect() };
        ui.ctx().with_plugin(|ring: &mut FocusRing| ring.asked = Some(at));
    }
}

/// Paint the keyboard focus ring inside `rect`, in the theme of the painter's context:
/// [`Palette::focus_ring`], and under high contrast a line in the page's colour inside it, so
/// the ring shows on a fill of any colour (the text's colour alone fades on the accent); where
/// it was painted, `rect`. This only draws the ring (a swatch of it, the look's end-of-pass
/// ring); a focusable part calls [`focus_ring_for`] to place its ring.
pub fn paint_focus_ring(painter: &egui::Painter, rect: Rect) -> Rect {
    let palette = Palette::of_ctx(painter.ctx());
    painter.rect_stroke(rect, RADIUS, palette.focus_ring(), egui::StrokeKind::Inside);
    if palette.is_high_contrast() {
        let inner = Stroke::new(LINE_WIDTH, opaque(palette.page));
        painter.rect_stroke(rect.shrink(palette.focus_width()), RADIUS, inner, egui::StrokeKind::Inside);
    }
    rect
}

/// A ring to paint: round `rect` of part `id` on `layer`, clipped to `clip`.
#[derive(Clone, Copy, Debug)]
struct Ring {
    id: Id,
    layer: LayerId,
    rect: Rect,
    clip: Rect,
}

/// Rings whatever has the keyboard at the end of every pass, in every look: where the part
/// said ([`focus_ring_for`]), else round its rect. Added once by
/// [`Look::install`](super::Look::install).
#[derive(Debug, Default)]
pub(super) struct FocusRing {
    /// Where the part with the keyboard asked for its ring this pass.
    asked: Option<Ring>,
}

impl egui::Plugin for FocusRing {
    fn debug_name(&self) -> &'static str {
        "trellis-focus-ring"
    }

    fn on_begin_pass(&mut self, _: &mut Ui) {
        self.asked = None;
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx();
        if let Some(ring) = ring_this_pass(ctx, self.asked.take()) {
            let painter = ctx.layer_painter(ring.layer).with_clip_rect(ring.clip);
            paint_focus_ring(&painter, ring.rect);
        }
    }
}

/// The ring this pass ends with: the part with the keyboard, if it was laid out this pass,
/// where it asked (`asked`) or round its own rect. Only reads: which part has the keyboard
/// and the rects this pass laid out.
fn ring_this_pass(ctx: &egui::Context, asked: Option<Ring>) -> Option<Ring> {
    let id = ctx.memory(|memory| memory.focused())?;
    let widget = ctx.viewport(|viewport| viewport.this_pass.widgets.get(id).copied())?;
    let ring = match asked {
        Some(at) if at.id == id => at,
        _ => Ring { id, layer: widget.layer_id, rect: widget.rect, clip: widget.interact_rect },
    };
    ring.rect.is_positive().then_some(ring)
}
