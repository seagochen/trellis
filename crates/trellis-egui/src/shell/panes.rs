//! The editing area split into panes: one, two side by
//! side, or four two by two, a line between them. Which pane a press lands in is read before
//! anything is drawn, so the program can choose it first; what each pane shows is the
//! program's.

use egui::{Rect, Ui};

use crate::look::Palette;

/// The most panes a split has.
pub const MOST_PANES: usize = 4;

/// How the editing area is split.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Split {
    /// One pane.
    #[default]
    One,
    /// Two panes side by side.
    Two,
    /// Four, two by two.
    Four,
}

impl Split {
    /// How many panes it has.
    pub fn panes(self) -> usize {
        match self {
            Split::One => 1,
            Split::Two => 2,
            Split::Four => 4,
        }
    }

    /// The split with `panes` panes (1, 2 or 4), as a program keeps it.
    pub fn from_panes(panes: u64) -> Option<Self> {
        match panes {
            1 => Some(Split::One),
            2 => Some(Split::Two),
            4 => Some(Split::Four),
            _ => None,
        }
    }

    /// Its panes' rectangles in `area`, in order (left to right, then top to bottom), `gap`
    /// apart.
    pub fn rects(self, area: Rect, gap: f32) -> Vec<Rect> {
        let half_x = (area.width() - gap) / 2.0;
        let half_y = (area.height() - gap) / 2.0;
        let column = |x: usize, top: f32, height: f32| {
            let left = area.left() + x as f32 * (half_x + gap);
            Rect::from_min_size(egui::pos2(left, top), egui::vec2(half_x, height))
        };
        match self {
            Split::One => vec![area],
            Split::Two => vec![column(0, area.top(), area.height()), column(1, area.top(), area.height())],
            Split::Four => {
                let bottom = area.top() + half_y + gap;
                vec![
                    column(0, area.top(), half_y),
                    column(1, area.top(), half_y),
                    column(0, bottom, half_y),
                    column(1, bottom, half_y),
                ]
            }
        }
    }
}

/// The editing area laid out for a split this frame: where each pane is and which one a press
/// landed in.
#[derive(Clone, Debug)]
pub struct Panes {
    split: Split,
    rects: Vec<Rect>,
    pressed: Option<usize>,
}

impl Panes {
    /// Lay out what `ui` has left as `split` says, with the lines between the panes drawn
    /// (none for one pane), and read which pane a press this frame landed in (one that lands
    /// on a dialog or menu over them is not theirs).
    pub fn new(ui: &Ui, split: Split) -> Self {
        let area = ui.available_rect_before_wrap();
        if split == Split::One {
            return Self { split, rects: vec![area], pressed: None };
        }
        // The line between panes is also the gap between them: bolder under high contrast.
        let palette = Palette::of(ui);
        let rects = split.rects(area, palette.line_width());
        let line = palette.line(palette.border);
        ui.painter().vline(area.center().x, area.y_range(), line);
        if split == Split::Four {
            ui.painter().hline(area.x_range(), area.center().y, line);
        }
        // Only a press that lands on the panes' layer: not one on a dialog or menu over them.
        let at = crate::input::pressed_in(ui, area);
        let pressed = at.and_then(|at| rects.iter().position(|rect| rect.contains(at)));
        Self { split, rects, pressed }
    }

    /// The pane a press landed in this frame, if any (never with one pane).
    pub fn pressed(&self) -> Option<usize> {
        self.pressed
    }

    /// Each pane's place, in order.
    pub fn rects(&self) -> &[Rect] {
        &self.rects
    }

    /// Draw each pane in its place with `pane` (given its number), each filling its place; one
    /// pane is drawn in `ui` itself.
    pub fn show(self, ui: &mut Ui, mut pane: impl FnMut(&mut Ui, usize)) {
        if self.split == Split::One {
            pane(ui, 0);
            return;
        }
        for (at, rect) in self.rects.into_iter().enumerate() {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.set_min_size(ui.available_size());
                pane(ui, at);
            });
        }
    }
}
