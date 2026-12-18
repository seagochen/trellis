//! What the components' tests share: a context in any theme, a frame with events, and the
//! events of a pointer and the keyboard.

use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

use crate::look::{Look, Palette};

/// A context with the look installed, in the dark theme when `dark`.
pub fn themed(dark: bool) -> egui::Context {
    Variant { look: Look::STANDARD, dark }.ctx()
}

/// One of the six themes a component is tested in: a look, light or dark.
#[derive(Clone, Copy, Debug)]
pub struct Variant {
    /// Its material and contrast.
    pub look: Look,
    /// Whether it is dark.
    pub dark: bool,
}

impl Variant {
    /// A context with this theme installed and chosen.
    pub fn ctx(self) -> egui::Context {
        let ctx = egui::Context::default();
        self.install(&ctx);
        ctx
    }

    /// Install this theme in `ctx` (a harness's) and choose it.
    pub fn install(self, ctx: &egui::Context) {
        crate::look::install_look(ctx, self.look);
        ctx.set_theme(if self.dark { egui::Theme::Dark } else { egui::Theme::Light });
    }

    /// Its palette.
    pub fn palette(self) -> Palette {
        self.look.palette(self.dark)
    }
}

/// Every theme: each look ([`Look::ALL`]), light and dark.
pub fn variants() -> impl Iterator<Item = Variant> {
    Look::ALL.into_iter().flat_map(|look| [false, true].map(|dark| Variant { look, dark }))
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

/// Install the stand-in icon loader ([`WhiteIcons`]) in `ctx`.
pub fn with_icons(ctx: &egui::Context) {
    ctx.add_image_loader(std::sync::Arc::new(WhiteIcons));
}

/// A 16-point stand-in icon: a texture that is never drawn, for components that take one.
pub fn icon() -> egui::ImageSource<'static> {
    egui::ImageSource::Texture(egui::load::SizedTexture::new(egui::TextureId::default(), egui::Vec2::splat(16.0)))
}

/// Every rect painted with a fill in `shapes`, nested shapes included.
pub fn fills(shapes: &[egui::epaint::ClippedShape]) -> Vec<(Rect, egui::Color32)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(Rect, egui::Color32)>) {
        match shape {
            egui::Shape::Rect(rect) => out.push((rect.rect, rect.fill)),
            egui::Shape::Vec(list) => list.iter().for_each(|inner| walk(inner, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for shape in shapes {
        walk(&shape.shape, &mut out);
    }
    out
}
