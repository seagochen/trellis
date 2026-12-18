//! Annotate: trellis::annotate over a canvas showing a synthetic picture. Shapes of every kind
//! (a polygon, a quadrilateral, boxes upright and turned, a point), a mask painted on a pixel
//! layer, a pixel selection, and the tools that make and edit them: select, polygon, box,
//! brush, eraser and marquee. The page holds the shapes and layers, as a program would; a tool
//! hands over what it made and the page stores it. A PNG shows a turned box selected with its
//! handles, a polygon being placed and the brush's circle.

use egui::{Pos2, Rect, TextureOptions, Ui, Vec2, pos2};
use trellis::annotate::geometry::Geometry;
use trellis::annotate::paint::{
    Emphasis, paint_brush_cursor, paint_drawing, paint_marquee, paint_placing, paint_selection_marks, paint_shape,
};
use trellis::annotate::tools::{
    BrushTool, Edit, Event, MarqueeTool, Modifiers, PolygonTool, RectTool, SelectTool, read_events,
};
use trellis::annotate::{ClassColour, PixelLayer, Raster, ValueColours, selection};
use trellis::egui::canvas::{Canvas, View};
use trellis::egui::look::{NO_TINT, Palette};
use trellis::egui::nav;
use trellis::egui::texture::{Texture, rgba_image};

use super::{boxed, caption, group};

/// The picture's size in pixels.
const WIDTH: usize = 320;
const HEIGHT: usize = 200;
/// What the page says of its picture.
const SYNTHETIC: &str = "Synthetic picture: a sky, hills and a sun computed from each pixel's place, not a photo. The \
                         class colours are the look's first chart hues, standing in for a program's own.";

/// A texture's whole extent, to show it over a rect.
const WHOLE: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

/// The tool in hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Select,
    Polygon,
    Box,
    Brush,
    Eraser,
    Marquee,
}

impl Tool {
    /// Every tool, in the bar's order, with its label.
    const ALL: [(Tool, &'static str); 6] = [
        (Tool::Select, "Select"),
        (Tool::Polygon, "Polygon"),
        (Tool::Box, "Box"),
        (Tool::Brush, "Brush"),
        (Tool::Eraser, "Eraser"),
        (Tool::Marquee, "Marquee"),
    ];

    /// What it does, under the bar.
    fn help(self) -> &'static str {
        match self {
            Tool::Select => {
                "Drag a shape to move it, a handle to resize; drag or click an edge of the selected polygon to add a \
                 point, Delete removes the picked one."
            }
            Tool::Polygon => {
                "Click to place points; click the first point or press Enter to close. Shift: 45°. Backspace takes \
                 back, Escape gives up."
            }
            Tool::Box => "Drag out a box.",
            Tool::Brush => "Paint the mask (one undo step per stroke in a program).",
            Tool::Eraser => "Erase the mask.",
            Tool::Marquee => "Drag a rect to select pixels; Shift adds, Alt takes away.",
        }
    }
}

/// The page's picture, shapes, layers and tools.
pub struct State {
    /// Drawn for a PNG: a polygon half placed, the brush's circle where no pointer is.
    shot: bool,
    seeded: bool,
    canvas: Canvas,
    picture: Texture,
    /// The shapes and their class (an index into the class colours).
    shapes: Vec<(Geometry, usize)>,
    mask: PixelLayer,
    selection: PixelLayer,
    tool: Tool,
    select: SelectTool,
    polygon: PolygonTool,
    rect: RectTool,
    brush: BrushTool,
    marquee: MarqueeTool,
}

impl Default for State {
    fn default() -> Self {
        let mut mask = Raster::new(WIDTH, HEIGHT, 0);
        for (x, y, radius) in [(250.0, 128.0, 18.0), (268.0, 140.0, 16.0), (238.0, 146.0, 12.0)] {
            mask.stamp(pos2(x, y), radius, &mut |pixel| *pixel = 1);
        }
        let selected = selection::rect(WIDTH, HEIGHT, Rect::from_min_max(pos2(12.0, 150.0), pos2(70.0, 190.0)));
        let mut select = SelectTool::default();
        select.select(Some(2));
        Self {
            shot: false,
            seeded: false,
            canvas: Canvas::default(),
            picture: Texture::new("gallery-annotate", TextureOptions::LINEAR),
            shapes: vec![
                (
                    Geometry::Polygon(vec![pos2(40.0, 120.0), pos2(80.0, 70.0), pos2(120.0, 120.0), pos2(95.0, 135.0)]),
                    0,
                ),
                (Geometry::Rect(Rect::from_min_max(pos2(140.0, 95.0), pos2(190.0, 140.0))), 1),
                (Geometry::Rotated { rect: Rect::from_min_max(pos2(205.0, 40.0), pos2(275.0, 70.0)), angle: 18.0 }, 2),
                (Geometry::Quad([pos2(20.0, 20.0), pos2(70.0, 26.0), pos2(64.0, 52.0), pos2(16.0, 44.0)]), 1),
                (Geometry::Point(pos2(160.0, 60.0)), 0),
            ],
            mask: PixelLayer::new(mask, "gallery-annotate-mask"),
            selection: PixelLayer::new(selected, "gallery-annotate-selection"),
            tool: Tool::Select,
            select,
            polygon: PolygonTool::default(),
            rect: RectTool::default(),
            brush: BrushTool::default(),
            marquee: MarqueeTool::default(),
        }
    }
}

impl State {
    /// The page as a PNG shows it.
    pub fn for_shot() -> Self {
        Self { shot: true, ..Self::default() }
    }

    /// The picture's texture, made once.
    fn picture(&mut self, ui: &Ui) -> Option<egui::TextureId> {
        if self.picture.id().is_none()
            && let Ok(image) = rgba_image([WIDTH, HEIGHT], &synthetic())
        {
            self.picture.set(ui.ctx(), image);
        }
        self.picture.id()
    }

    /// In a PNG, a polygon half placed: three clicks and the pointer on its way to a fourth.
    fn seed(&mut self, view: &View) {
        if !self.shot || self.seeded {
            return;
        }
        self.seeded = true;
        let modifiers = Modifiers::default();
        for (x, y) in [(150.0, 160.0), (205.0, 150.0), (220.0, 185.0)] {
            let at = view.to_screen(pos2(x, y));
            self.polygon.event(view, &Event::Press { at, modifiers });
            self.polygon.event(view, &Event::Release { at, modifiers });
        }
        self.polygon.event(view, &Event::Move { at: view.to_screen(pos2(165.0, 190.0)), modifiers });
    }

    /// What the canvas's events do with the tool in hand.
    fn edit(&mut self, view: &View, events: &[Event]) {
        let geometries: Vec<Geometry> = self.shapes.iter().map(|(geometry, _)| geometry.clone()).collect();
        for event in events {
            match self.tool {
                Tool::Select => {
                    if let Edit::Done(edit) = self.select.event(view, &geometries, event)
                        && let Some(shape) = self.shapes.get_mut(edit.index)
                    {
                        shape.0 = edit.geometry;
                    }
                }
                Tool::Polygon => {
                    let made = self.polygon.event(view, event).done();
                    self.add(made, 0);
                }
                Tool::Box => {
                    let made = self.rect.event(view, event).done();
                    self.add(made, 1);
                }
                Tool::Brush | Tool::Eraser => {
                    self.brush.erase = self.tool == Tool::Eraser;
                    // A program keeps the patch as its undo step.
                    let _patch = self.brush.event(view, event, &mut self.mask).done();
                }
                Tool::Marquee => {
                    self.marquee.event(view, event, &mut self.selection);
                }
            }
        }
    }

    /// Store a shape a tool made, of class `class`.
    fn add(&mut self, made: Option<Geometry>, class: usize) {
        if let Some(geometry) = made {
            self.shapes.push((geometry, class));
        }
    }

    /// Change the tool, giving up what the last one was doing.
    fn choose(&mut self, tool: Tool) {
        self.select.cancel();
        self.polygon.cancel();
        self.rect.cancel();
        self.brush.cancel(&mut self.mask);
        self.marquee.cancel();
        self.tool = tool;
    }
}

/// The class colours: the look's first chart hues, standing in for a program's own.
fn classes(ui: &Ui) -> [ClassColour; 4] {
    let hues = Palette::of(ui).chart().categorical;
    [hues[0], hues[1], hues[2], hues[4]].map(ClassColour::from)
}

/// Draw the page.
pub fn show(ui: &mut Ui, state: &mut State) {
    group(ui, "Shapes, masks and selections over a canvas", |ui| {
        caption(ui, SYNTHETIC);
        if let Some(tool) = nav::segmented(ui, state.tool, &Tool::ALL) {
            state.choose(tool);
        }
        caption(ui, state.tool.help());
        boxed(ui, 440.0, |ui| canvas(ui, state));
    });
}

/// The canvas: the picture, the mask and the selection, the shapes, and what the tool shows.
fn canvas(ui: &mut Ui, state: &mut State) {
    let picture = state.picture(ui);
    let (response, view) = state.canvas.show(ui, Vec2::new(WIDTH as f32, HEIGHT as f32), false);
    state.seed(&view);
    state.edit(&view, &read_events(ui, &response));
    let colours = classes(ui);
    let painter = ui.painter_at(view.rect);
    if let Some(id) = picture {
        painter.image(id, view.content_rect(), WHOLE, NO_TINT);
    }
    state.mask.paint(ui, &view, &ValueColours::binary(colours[3]));
    state.selection.paint_selection(ui, &view);
    let selecting = state.tool == Tool::Select;
    for (index, (geometry, class)) in state.shapes.iter().enumerate() {
        let selected = selecting && state.select.selected() == Some(index);
        let shown = state.select.preview().filter(|(dragged, _)| *dragged == index).map_or(geometry, |(_, now)| now);
        let emphasis = if selected { Emphasis::Selected } else { Emphasis::Plain };
        paint_shape(&painter, &view, shown, colours[*class % colours.len()], emphasis);
    }
    if selecting {
        let geometries: Vec<Geometry> = state.shapes.iter().map(|(geometry, _)| geometry.clone()).collect();
        paint_selection_marks(&painter, &view, &state.select, &geometries);
    }
    paint_placing(&painter, &view, &state.polygon, colours[0]);
    paint_drawing(&painter, &view, &state.rect, colours[1]);
    paint_marquee(&painter, &view, &state.marquee);
    let cursor = match (state.shot, state.tool) {
        (true, _) => Some(view.to_screen(pos2(296.0, 110.0))),
        (false, Tool::Brush | Tool::Eraser) => response.hover_pos(),
        _ => None,
    };
    if let Some(at) = cursor {
        paint_brush_cursor(&painter, at, state.brush.radius * view.zoom);
    }
}

/// The synthetic picture, RGBA row by row: a sky darkening upwards, a sun, two hills.
fn synthetic() -> Vec<u8> {
    let mut rgba = Vec::with_capacity(WIDTH * HEIGHT * 4);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let (fx, fy) = (x as f32, y as f32);
            let sky = fy / HEIGHT as f32;
            let mut pixel = [(70.0 + 120.0 * sky) as u8, (110.0 + 100.0 * sky) as u8, (170.0 + 60.0 * sky) as u8];
            if (fx - 60.0).hypot(fy - 40.0) < 18.0 {
                pixel = [250, 220, 140];
            }
            let near = 150.0 + 18.0 * (fx / 40.0).sin();
            let far = 120.0 + 25.0 * (fx / 70.0 + 1.0).cos();
            if fy > far {
                pixel = [86, 120, 84];
            }
            if fy > near {
                let shade = ((fy - near) * 0.6) as u8;
                pixel =
                    [60u8.saturating_sub(shade / 3), 96u8.saturating_sub(shade / 2), 58u8.saturating_sub(shade / 3)];
            }
            rgba.extend(pixel);
            rgba.push(255);
        }
    }
    rgba
}
