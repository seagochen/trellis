//! The tools on a real canvas in a harness: clicks, drags and keys read from egui, and what is
//! drawn in every theme, its sizes the look's.

mod read_events;

use egui::epaint::ColorMode;
use egui::{Color32, Event, Key as EguiKey, Modifiers, PointerButton, Pos2, Rect, Shape, Vec2, pos2, vec2};
use egui_kittest::Harness;
use trellis_egui::canvas::{Canvas, CanvasResponse, Pan, View};
use trellis_egui::look::annotate::{
    ANNOTATE_EMPHASIS_WIDTH, ANNOTATE_HANDLE, ANNOTATE_RING, ANNOTATE_RING_WIDTH, ANNOTATE_VERTEX,
    ANNOTATE_VERTEX_PICKED, AnnotateColours,
};
use trellis_egui::look::{Ink, Look, Theme};
use trellis_egui::testing;

use crate::geometry::Geometry;
use crate::hit::Handles;
use crate::paint::{Emphasis, paint_drawing, paint_handles, paint_placing, paint_selection_marks, paint_shape};
use crate::tools::{
    Edit, Event as ToolEvent, Modifiers as ToolModifiers, PolygonTool, RectTool, SelectTool, read_events,
};
use trellis_egui::look::ClassColour;

/// The picture's size, content units.
const PICTURE: Vec2 = Vec2::new(200.0, 100.0);
/// The colour the program gives its shapes.
const CLASS: ClassColour = ClassColour::rgb(230, 120, 20);
/// [`CLASS`] as the ink the drawing functions take.
const INK: Ink = Ink::Data(CLASS);

/// Which tool the board uses.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    Polygon,
    Select,
}

/// A program's canvas: its shapes, the tools, the last view.
struct Board {
    canvas: Canvas,
    view: Option<View>,
    shapes: Vec<Geometry>,
    polygon: PolygonTool,
    select: SelectTool,
    using: Use,
    /// Whether the edit going on was given up.
    cancelled: bool,
}

impl Board {
    fn new(using: Use) -> Self {
        Board {
            canvas: Canvas::default(),
            view: None,
            shapes: vec![
                Geometry::Polygon(vec![pos2(20.0, 20.0), pos2(60.0, 20.0), pos2(60.0, 60.0), pos2(20.0, 60.0)]),
                Geometry::Rect(Rect::from_min_max(pos2(100.0, 10.0), pos2(130.0, 40.0))),
            ],
            polygon: PolygonTool::default(),
            select: SelectTool::default(),
            using,
            cancelled: false,
        }
    }

    /// One frame: the canvas, the events given to the tool, what it made stored, everything
    /// drawn.
    fn show(&mut self, ui: &mut egui::Ui) {
        let CanvasResponse { response, view } = self.canvas.show(ui, PICTURE, Pan::Secondary);
        self.view = Some(view);
        for event in read_events(ui, &response) {
            let made = match self.using {
                Use::Polygon => self.polygon.event(&view, &event).done(),
                Use::Select => match self.select.event(&view, &self.shapes, &event) {
                    Edit::Done(edit) => {
                        self.shapes[edit.index] = edit.geometry;
                        None
                    }
                    Edit::Cancelled => {
                        self.cancelled = true;
                        None
                    }
                    _ => None,
                },
            };
            self.shapes.extend(made);
        }
        let painter = ui.painter_at(view.rect);
        for (index, geometry) in self.shapes.iter().enumerate() {
            let selected = self.select.selected() == Some(index);
            let shown = self.select.preview().filter(|(dragged, _)| *dragged == index).map_or(geometry, |(_, now)| now);
            paint_shape(&painter, &view, shown, INK, if selected { Emphasis::Selected } else { Emphasis::Plain });
        }
        paint_placing(&painter, &view, &self.polygon, INK);
    }

    /// A content point on the screen, as the last frame showed it.
    fn screen(&self, x: f32, y: f32) -> Pos2 {
        self.view.map_or(Pos2::ZERO, |view| view.to_screen(pos2(x, y)))
    }
}

fn harness(using: Use, look: Look, dark: bool) -> Harness<'static, Board> {
    let mut harness = Harness::builder()
        .with_size(Vec2::new(640.0, 400.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(|ui, board: &mut Board| board.show(ui), Board::new(using));
    Theme { look, dark }.install(&harness.ctx);
    harness.run_steps(3);
    harness
}

fn button(harness: &mut Harness<'_, Board>, pos: Pos2, pressed: bool, modifiers: Modifiers) {
    harness.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers });
    harness.step();
}

/// A click at content point `x`, `y`.
fn click(harness: &mut Harness<'_, Board>, x: f32, y: f32) {
    let at = harness.state().screen(x, y);
    harness.hover_at(at);
    harness.step();
    button(harness, at, true, Modifiers::NONE);
    button(harness, at, false, Modifiers::NONE);
}

/// A drag between content points, in a few moves.
fn drag(harness: &mut Harness<'_, Board>, from: Pos2, to: Pos2) {
    let (from, to) = (harness.state().screen(from.x, from.y), harness.state().screen(to.x, to.y));
    harness.hover_at(from);
    harness.step();
    button(harness, from, true, Modifiers::NONE);
    for k in 1..=4 {
        harness.hover_at(from + (to - from) * k as f32 / 4.0);
        harness.step();
    }
    button(harness, to, false, Modifiers::NONE);
}

fn key(harness: &mut Harness<'_, Board>, key: EguiKey) {
    harness.event(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    harness.event(Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
    harness.run_steps(2);
}

/// The widths of the paths stroked in `colour`.
fn path_widths(shapes: &[&Shape], colour: Color32) -> Vec<f32> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Path(path) if path.stroke.color == ColorMode::Solid(colour) => Some(path.stroke.width),
            _ => None,
        })
        .collect()
}

/// How many squares of side `side` are filled with `fill`.
fn squares(shapes: &[&Shape], side: f32, fill: Color32) -> usize {
    shapes
        .iter()
        .filter(|shape| matches!(shape, Shape::Rect(rect) if rect.fill == fill && (rect.rect.width() - side).abs() < 1e-3 && (rect.rect.height() - side).abs() < 1e-3))
        .count()
}

/// How many circles of `radius` are filled with `fill`.
fn dots(shapes: &[&Shape], radius: f32, fill: Color32) -> usize {
    shapes.iter().filter(|shape| matches!(shape, Shape::Circle(circle) if circle.fill == fill && (circle.radius - radius).abs() < 1e-3)).count()
}

/// In every theme: a selected polygon's outline is the program's colour at the look's width
/// (cased under high contrast), its vertices the look's marks (dots, or squares under high
/// contrast); a box's eight handles are the look's squares.
#[test]
fn every_theme_draws_shapes_in_the_programs_colour_and_marks_from_the_look() {
    for theme in Theme::ALL {
        let ctx = testing::in_theme(theme);
        let marks: AnnotateColours = theme.palette().annotate();
        let output = testing::frame_ctx(&ctx, Vec::new(), |ui| {
            let view = View { rect: ui.max_rect(), zoom: 2.0, origin: pos2(10.0, 10.0), size: PICTURE };
            let painter = ui.painter_at(view.rect);
            let polygon =
                Geometry::Polygon(vec![pos2(10.0, 10.0), pos2(50.0, 10.0), pos2(50.0, 50.0), pos2(10.0, 50.0)]);
            paint_shape(&painter, &view, &polygon, INK, Emphasis::Selected);
            let rect = Geometry::Rect(Rect::from_min_max(pos2(100.0, 10.0), pos2(140.0, 40.0)));
            paint_shape(&painter, &view, &rect, INK, Emphasis::Plain);
            paint_handles(&painter, &view, &rect, Handles::Resize);
        });
        let shapes = testing::shapes(&output.shapes);
        let theme = theme.name();
        let widths = path_widths(&shapes, CLASS.colour());
        assert!(widths.contains(&(marks.line_width + ANNOTATE_EMPHASIS_WIDTH)), "{theme}: selected outline {widths:?}");
        assert!(widths.contains(&marks.line_width), "{theme}: plain outline {widths:?}");
        let casing = path_widths(&shapes, marks.casing);
        assert_eq!(
            casing.contains(&(marks.line_width + 2.0 * marks.casing_width)),
            marks.high_contrast,
            "{theme}: casing {casing:?}"
        );
        assert_eq!(squares(&shapes, ANNOTATE_HANDLE, marks.mark), 8, "{theme}: handles");
        let (vertex_squares, vertex_dots) = (
            squares(&shapes, 2.0 * ANNOTATE_VERTEX_PICKED, marks.mark),
            dots(&shapes, ANNOTATE_VERTEX_PICKED, marks.mark),
        );
        assert_eq!(
            (vertex_squares, vertex_dots),
            if marks.high_contrast { (4, 0) } else { (0, 4) },
            "{theme}: vertex shapes"
        );
    }
}

/// In every theme, what the tools show: the outline being placed and the box being dragged
/// out in the program's colour at the look's width, a turned box's corners ringed (diamonds
/// under high contrast), and a point as a vertex mark in the program's colour.
#[test]
fn every_theme_draws_what_the_tools_show_from_the_look() {
    for theme in Theme::ALL {
        let ctx = testing::in_theme(theme);
        let marks = theme.palette().annotate();
        let output = testing::frame_ctx(&ctx, Vec::new(), |ui| {
            let view = View { rect: ui.max_rect(), zoom: 2.0, origin: pos2(10.0, 10.0), size: PICTURE };
            let painter = ui.painter_at(view.rect);
            let modifiers = ToolModifiers::default();
            let mut polygon = PolygonTool::default();
            for (x, y) in [(10.0, 10.0), (50.0, 10.0)] {
                let at = view.to_screen(pos2(x, y));
                polygon.event(&view, &ToolEvent::Press { at, modifiers });
                polygon.event(&view, &ToolEvent::Release { at, modifiers });
            }
            paint_placing(&painter, &view, &polygon, INK);
            let mut rect = RectTool::default();
            rect.event(&view, &ToolEvent::Press { at: view.to_screen(pos2(100.0, 60.0)), modifiers });
            rect.event(&view, &ToolEvent::Move { at: view.to_screen(pos2(140.0, 90.0)), modifiers });
            paint_drawing(&painter, &view, &rect, INK);
            let turned =
                Geometry::Rotated { rect: Rect::from_min_max(pos2(60.0, 40.0), pos2(90.0, 60.0)), angle: 20.0 };
            let mut select = SelectTool::default();
            select.select(Some(0));
            select.set_handles(Handles::Turn);
            paint_selection_marks(&painter, &view, &select, &[turned]);
            paint_shape(&painter, &view, &Geometry::Point(pos2(180.0, 20.0)), INK, Emphasis::Plain);
        });
        let shapes = testing::shapes(&output.shapes);
        let theme = theme.name();
        let widths = path_widths(&shapes, CLASS.colour());
        assert!(widths.contains(&marks.line_width), "{theme}: the outline being placed {widths:?}");
        let drawing = shapes.iter().any(|shape| {
            matches!(shape, Shape::Rect(rect) if rect.stroke.color == CLASS.colour() && rect.stroke.width == marks.line_width)
        });
        assert!(drawing, "{theme}: the box being dragged out");
        let rings = if marks.high_contrast {
            path_widths(&shapes, marks.mark).iter().filter(|width| **width == ANNOTATE_RING_WIDTH).count()
        } else {
            shapes
                .iter()
                .filter(|shape| matches!(shape, Shape::Circle(circle) if circle.radius == ANNOTATE_RING && circle.stroke.color == marks.mark))
                .count()
        };
        assert_eq!(rings, 4, "{theme}: a turned box's corner rings");
        assert_eq!(dots(&shapes, ANNOTATE_VERTEX, CLASS.colour()), 1, "{theme}: the point");
    }
}

/// Each drawing function gives back where it painted, its marks and casing included, in every
/// theme; nothing when there was nothing to paint.
#[test]
fn what_is_painted_says_where_it_went() {
    for theme in Theme::ALL {
        let ctx = testing::in_theme(theme);
        testing::frame_ctx(&ctx, Vec::new(), |ui| {
            let view = View { rect: ui.max_rect(), zoom: 2.0, origin: pos2(10.0, 10.0), size: PICTURE };
            let painter = ui.painter_at(view.rect);
            let content = Rect::from_min_max(pos2(20.0, 20.0), pos2(60.0, 40.0));
            let screen = view.rect_to_screen(content);
            let shape = paint_shape(&painter, &view, &Geometry::Rect(content), INK, Emphasis::Selected);
            assert!(shape.contains_rect(screen) && shape.width() < screen.width() + 30.0, "{shape:?} {screen:?}");
            let handles = paint_handles(&painter, &view, &Geometry::Rect(content), Handles::Resize);
            assert!(handles.contains_rect(screen), "{handles:?}");
            let point = paint_shape(&painter, &view, &Geometry::Point(pos2(80.0, 20.0)), INK, Emphasis::Plain);
            assert!(point.contains(view.to_screen(pos2(80.0, 20.0))) && point.is_positive(), "{point:?}");
            let line = Geometry::Polygon(vec![pos2(1.0, 1.0), pos2(2.0, 2.0), pos2(3.0, 1.0)]);
            assert_eq!(paint_handles(&painter, &view, &line, Handles::Resize), Rect::NOTHING);
            assert_eq!(paint_placing(&painter, &view, &PolygonTool::default(), INK), Rect::NOTHING);
            assert_eq!(paint_drawing(&painter, &view, &RectTool::default(), INK), Rect::NOTHING);
            assert_eq!(paint_selection_marks(&painter, &view, &SelectTool::default(), &[line]), Rect::NOTHING);
        });
    }
}

#[test]
fn a_polygon_is_placed_by_clicks_on_the_canvas_and_closed_on_its_first_point() {
    let mut harness = harness(Use::Polygon, Look::STANDARD, false);
    for (x, y) in [(80.0, 70.0), (120.0, 70.0), (100.0, 95.0)] {
        click(&mut harness, x, y);
    }
    assert_eq!(harness.state().polygon.points().len(), 3);
    click(&mut harness, 80.5, 70.5);
    let board = harness.state();
    assert!(!board.polygon.is_placing());
    let Some(Geometry::Polygon(points)) = board.shapes.last() else { panic!("no polygon: {:?}", board.shapes) };
    assert_eq!(points.len(), 3);
    assert!(points[0].distance(pos2(80.0, 70.0)) < 0.5 && points[2].distance(pos2(100.0, 95.0)) < 0.5, "{points:?}");
}

#[test]
fn keys_over_the_canvas_reach_the_tool() {
    let mut harness = harness(Use::Polygon, Look::HIGH_CONTRAST, true);
    for (x, y) in [(80.0, 70.0), (120.0, 70.0), (100.0, 95.0), (90.0, 90.0)] {
        click(&mut harness, x, y);
    }
    key(&mut harness, EguiKey::Backspace);
    assert_eq!(harness.state().polygon.points().len(), 3);
    key(&mut harness, EguiKey::Enter);
    assert_eq!(harness.state().shapes.len(), 3, "closed with Enter");
    click(&mut harness, 80.0, 70.0);
    key(&mut harness, EguiKey::Escape);
    assert!(!harness.state().polygon.is_placing(), "given up with Escape");
    assert_eq!(harness.state().shapes.len(), 3);
}

#[test]
fn the_canvas_under_the_tools_zooms_with_a_pinch_and_the_wheel_about_the_pointer() {
    let mut harness = harness(Use::Select, Look::STANDARD, false);
    let fitted = harness.state().canvas.zoom();
    let over = harness.state().screen(50.0, 50.0);
    harness.hover_at(over);
    harness.event(Event::Zoom(1.5));
    harness.run_steps(2);
    assert!((harness.state().canvas.zoom() - (fitted * 1.5).min(64.0)).abs() < 1e-3, "a pinch zooms");
    assert!((harness.state().screen(50.0, 50.0) - over).length() < 0.01, "about the pointer");
    harness.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -120.0),
        phase: egui::TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(60);
    assert!(harness.state().canvas.zoom() < fitted * 1.5, "the wheel down zooms out");
    assert_eq!(harness.state().shapes[0], Board::new(Use::Select).shapes[0], "the tool edited nothing");
}

#[test]
fn the_select_tool_moves_a_shape_by_dragging_on_the_canvas() {
    let mut harness = harness(Use::Select, Look::GLASS, true);
    drag(&mut harness, pos2(40.0, 40.0), pos2(50.0, 45.0));
    let board = harness.state();
    assert_eq!(board.select.selected(), Some(0));
    let moved = board.shapes[0].bounds();
    assert!((moved.min - pos2(30.0, 25.0)).length() < 0.5, "{moved:?}");
    // A drag given up with Escape leaves the shape where it was.
    let from = harness.state().screen(40.0, 40.0);
    harness.hover_at(from);
    harness.step();
    button(&mut harness, from, true, Modifiers::NONE);
    harness.hover_at(from + vec2(60.0, 0.0));
    harness.step();
    key(&mut harness, EguiKey::Escape);
    button(&mut harness, from + vec2(60.0, 0.0), false, Modifiers::NONE);
    assert!(harness.state().cancelled);
    assert_eq!(harness.state().shapes[0].bounds(), moved);
}

/// A selection is bound to the outline it was picked on: once an undo puts a box where the
/// selected polygon was, no handles are drawn on the box, even before the next event, and
/// the next event drops the selection.
#[test]
fn a_selection_an_undo_replaced_draws_no_handles_and_is_dropped() {
    let marks = Theme::ALL[0].palette().annotate();
    let ctx = testing::in_theme(Theme::ALL[0]);
    let polygon = Geometry::Polygon(vec![pos2(10.0, 10.0), pos2(50.0, 10.0), pos2(50.0, 50.0), pos2(10.0, 50.0)]);
    let boxed = Geometry::Rect(Rect::from_min_max(pos2(100.0, 10.0), pos2(140.0, 40.0)));
    let mut select = SelectTool::default();
    let output = testing::frame_ctx(&ctx, Vec::new(), |ui| {
        let view = View { rect: ui.max_rect(), zoom: 2.0, origin: pos2(10.0, 10.0), size: PICTURE };
        let modifiers = ToolModifiers::default();
        let shapes = [polygon.clone()];
        let at = view.to_screen(pos2(30.0, 30.0));
        select.event(&view, &shapes, &ToolEvent::Press { at, modifiers });
        select.event(&view, &shapes, &ToolEvent::Release { at, modifiers });
        assert_eq!(select.selected(), Some(0));
        // The program undid the polygon's making: a box is at its index now.
        paint_selection_marks(&ui.painter_at(view.rect), &view, &select, std::slice::from_ref(&boxed));
        let away = view.to_screen(pos2(180.0, 90.0));
        select.event(&view, std::slice::from_ref(&boxed), &ToolEvent::Move { at: away, modifiers });
    });
    let shapes = testing::shapes(&output.shapes);
    assert_eq!(squares(&shapes, ANNOTATE_HANDLE, marks.mark), 0, "no handles on the box");
    assert_eq!(select.selected(), None, "dropped at the next event");
}
