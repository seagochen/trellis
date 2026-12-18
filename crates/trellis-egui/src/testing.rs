//! What components' tests share, here and in a program's: a context in any theme, a frame
//! with events, the events of a pointer and the keyboard, a stand-in icon, and the shapes a
//! frame painted. Built for Trellis's own tests and, with the `testing` feature, for other
//! crates' (turn it on in `[dev-dependencies]` only).

use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

use crate::look::{Look, Theme};

/// A context with the standard look installed, in the dark theme when `dark`.
pub fn themed(dark: bool) -> egui::Context {
    in_theme(Theme { look: Look::STANDARD, dark })
}

/// A context with `theme` installed and chosen.
pub fn in_theme(theme: Theme) -> egui::Context {
    let ctx = egui::Context::default();
    theme.install(&ctx);
    ctx
}

/// The screen every test frame has: 1000 × 700.
pub fn screen() -> Rect {
    Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 700.0))
}

/// One frame of `ctx` with `events`, `add` drawing it; its output, textures dropped.
pub fn frame_ctx(ctx: &egui::Context, events: Vec<Event>, add: impl FnMut(&mut egui::Ui)) -> egui::FullOutput {
    let input = RawInput { screen_rect: Some(screen()), events, ..Default::default() };
    let mut output = ctx.run_ui(input, add);
    output.textures_delta.clear();
    output
}

/// The primary button pressed (or released) at `pos`.
pub fn pointer(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

/// A click at `pos`: the pointer moved there, pressed, released; one event a frame.
pub fn click(pos: Pos2) -> Vec<Event> {
    vec![Event::PointerMoved(pos), pointer(pos, true), pointer(pos, false)]
}

/// `key` pressed.
pub fn key(key: Key) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }
}

/// Stands in for the SVG loader a program installs: every icon loads at once as a white
/// square of the size asked, so what a component paints with it can be read from its shapes.
struct WhiteIcons;

impl egui::load::ImageLoader for WhiteIcons {
    fn id(&self) -> &'static str {
        "trellis-test-white-icons"
    }

    fn load(&self, _: &egui::Context, uri: &str, hint: egui::load::SizeHint) -> egui::load::ImageLoadResult {
        if !uri.starts_with("bytes://trellis-icons/") {
            return Err(egui::load::LoadError::NotSupported);
        }
        let side = match hint {
            egui::load::SizeHint::Size { width, .. } => width.max(1) as usize,
            _ => 24,
        };
        let image = egui::ColorImage::new([side, side], vec![egui::Color32::WHITE; side * side]);
        Ok(egui::load::ImagePoll::Ready { image: std::sync::Arc::new(image) })
    }

    fn forget(&self, _: &str) {}

    fn forget_all(&self) {}

    fn byte_size(&self) -> usize {
        0
    }
}

/// Install a stand-in for the SVG loader a program installs in `ctx`: every Trellis icon loads
/// at once as a white square of the size asked, so what a component paints with it can be read
/// from its shapes.
pub fn with_icons(ctx: &egui::Context) {
    ctx.add_image_loader(std::sync::Arc::new(WhiteIcons));
}

/// A 16-point stand-in icon: a texture that is never drawn, for components that take one.
pub fn icon() -> egui::ImageSource<'static> {
    egui::ImageSource::Texture(egui::load::SizedTexture::new(egui::TextureId::default(), egui::Vec2::splat(16.0)))
}

/// Every shape in `shapes`, those nested in a [`egui::Shape::Vec`] included, in the order
/// painted.
pub fn shapes(shapes: &[egui::epaint::ClippedShape]) -> Vec<&egui::Shape> {
    fn walk<'a>(shape: &'a egui::Shape, out: &mut Vec<&'a egui::Shape>) {
        match shape {
            egui::Shape::Vec(list) => list.iter().for_each(|inner| walk(inner, out)),
            other => out.push(other),
        }
    }
    let mut out = Vec::new();
    for shape in shapes {
        walk(&shape.shape, &mut out);
    }
    out
}

/// Every rect painted with a fill in `shapes`, nested shapes included.
pub fn fills(shapes: &[egui::epaint::ClippedShape]) -> Vec<(Rect, egui::Color32)> {
    self::shapes(shapes)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Rect(rect) => Some((rect.rect, rect.fill)),
            _ => None,
        })
        .collect()
}

/// Every text painted in `shapes`, nested shapes included, in the order painted.
pub fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
    self::shapes(shapes)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) => Some(text.galley.text().to_string()),
            _ => None,
        })
        .collect()
}

/// How many keyboard focus rings ([`Palette::focus_ring`](crate::look::Palette::focus_ring))
/// a frame in `theme` paints once the response `add` gives has the keyboard: one, whoever
/// draws it, for a focusable part that rings through
/// [`focus_ring_for`](crate::look::focus_ring_for).
pub fn focus_rings(theme: Theme, mut add: impl FnMut(&mut egui::Ui) -> egui::Response) -> usize {
    let ctx = in_theme(theme);
    let mut id = None;
    frame_ctx(&ctx, Vec::new(), |ui| id = Some(add(ui).id));
    if let Some(id) = id {
        ctx.memory_mut(|memory| memory.request_focus(id));
    }
    frame_ctx(&ctx, Vec::new(), |ui| {
        add(ui);
    });
    let output = frame_ctx(&ctx, Vec::new(), |ui| {
        add(ui);
    });
    let ring = theme.palette().focus_ring();
    shapes(&output.shapes)
        .into_iter()
        .filter(|shape| matches!(shape, egui::Shape::Rect(rect) if rect.stroke == ring))
        .count()
}
