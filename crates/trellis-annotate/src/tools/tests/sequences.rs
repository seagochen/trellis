//! The tools fed sequences of events drawn from a fixed seed, the program undoing, redoing,
//! selecting and giving edits up between them as a program would: whatever the order, an edit
//! handed over names the shape it began on, keeps its kind, and stays whole.

use trellis_egui::history::History;
use trellis_egui::random::SplitMix64;
use trellis_egui::testing::unit;

use super::*;
use crate::tools::gesture::big_enough;

/// The seed the sequences are drawn from.
const SEED: u64 = 0xa770_0002;
/// How many sequences are tried.
const SEQUENCES: usize = 600;
/// At most how many steps a sequence takes.
const STEPS: usize = 60;

/// What happens next: an event for the tool in hand, or the program acting.
#[derive(Clone, Copy, Debug)]
enum Step {
    Event(Event),
    /// The program changes the tool (0 select, 1 polygon, 2 quad, 3 box).
    Tool(usize),
    Undo,
    Redo,
    Select(Option<usize>),
    Turn(bool),
    Cancel,
}

/// A program holding shapes and their undo history, with every tool.
struct Program {
    shapes: Vec<Geometry>,
    history: History<Vec<Geometry>>,
    select: SelectTool,
    polygon: PolygonTool,
    quad: PolygonTool,
    rect: RectTool,
    tool: usize,
    /// The shapes as they were at the last press: what a drag or a click began on.
    pressed: Vec<Geometry>,
}

impl Program {
    /// A program with `shapes` and two steps to undo: the last shape's making, and before it
    /// the shapes in the other order (so an undo removes a shape, then puts others in places).
    fn new(shapes: Vec<Geometry>) -> Self {
        let mut history = History::new(1000);
        history.record(shapes.iter().rev().cloned().collect());
        history.record(shapes[..shapes.len().saturating_sub(1)].to_vec());
        Program {
            shapes,
            history,
            select: SelectTool::default(),
            polygon: PolygonTool::new(PathKind::Polygon),
            quad: PolygonTool::new(PathKind::Quad),
            rect: RectTool::default(),
            tool: 0,
            pressed: Vec::new(),
        }
    }

    /// Give up whatever every tool is doing.
    fn cancel(&mut self) {
        self.select.cancel();
        self.polygon.cancel();
        self.quad.cancel();
        self.rect.cancel();
    }

    /// Take `step`; what was wrong with an edit it handed over.
    fn take(&mut self, step: Step) -> Result<(), String> {
        match step {
            Step::Event(event) => return self.event(&event),
            Step::Tool(tool) => {
                self.cancel();
                self.tool = tool;
            }
            // Under an edit going on: the tools must notice for themselves.
            Step::Undo => {
                self.history.undo(&mut self.shapes);
            }
            Step::Redo => {
                self.history.redo(&mut self.shapes);
            }
            Step::Select(index) => self.select.select(index),
            Step::Turn(turn) => self.select.set_handles(if turn { Handles::Turn } else { Handles::Resize }),
            Step::Cancel => self.cancel(),
        }
        Ok(())
    }

    /// `event` to the tool in hand, what it made stored as one undo step.
    fn event(&mut self, event: &Event) -> Result<(), String> {
        if matches!(event, Event::Press { .. }) {
            self.pressed = self.shapes.clone();
        }
        let made = match self.tool {
            0 => return self.select_event(event),
            1 => self.polygon.event(&view(), event).done(),
            2 => self.quad.event(&view(), event).done(),
            _ => self.rect.event(&view(), event).done(),
        };
        if let Some(geometry) = made {
            whole(&geometry)?;
            if !big_enough(&view(), &geometry) {
                return Err(format!("{geometry:?} drawn under the least size"));
            }
            self.history.record(self.shapes.clone());
            self.shapes.push(geometry);
        }
        Ok(())
    }

    /// `event` to the select tool: an edit it hands over is checked, then stored.
    fn select_event(&mut self, event: &Event) -> Result<(), String> {
        let Edit::Done(edit) = self.select.event(&view(), &self.shapes, event) else { return Ok(()) };
        let Some(stored) = self.shapes.get(edit.index) else {
            return Err(format!("an edit of shape {} of {}", edit.index, self.shapes.len()));
        };
        if matches!(event, Event::Release { .. }) && self.pressed.get(edit.index) != Some(stored) {
            return Err(format!("an edit begun on {:?} handed over for {stored:?}", self.pressed.get(edit.index)));
        }
        if stored.as_box().is_some() != edit.geometry.as_box().is_some()
            || (stored.as_box().is_none() && std::mem::discriminant(stored) != std::mem::discriminant(&edit.geometry))
        {
            return Err(format!("{stored:?} edited into {:?}", edit.geometry));
        }
        whole(&edit.geometry)?;
        self.history.record(self.shapes.clone());
        self.shapes[edit.index] = edit.geometry;
        Ok(())
    }
}

/// Whether a shape a tool made is whole: a polygon of three points or more.
fn whole(geometry: &Geometry) -> Result<(), String> {
    match geometry {
        Geometry::Polygon(points) if points.len() < 3 => Err(format!("a polygon of {} points", points.len())),
        _ => Ok(()),
    }
}

/// The next screen point to press, move or let go at, the pointer last at `last`: on a
/// vertex of a shape, inside one, near the last point (a slip or a short drag) or anywhere
/// over the content and a little past it.
fn point(rng: &mut SplitMix64, shapes: &[Geometry], last: &mut Pos2) -> Pos2 {
    let shape = shapes.get(rng.below(shapes.len().max(1))).map(Geometry::points).unwrap_or_default();
    *last = match rng.below(4) {
        0 if !shape.is_empty() => view().to_screen(shape[rng.below(shape.len())]),
        1 if !shape.is_empty() => {
            let sum = shape.iter().fold(Vec2::ZERO, |sum, point| sum + point.to_vec2());
            view().to_screen((sum / shape.len() as f32).to_pos2())
        }
        2 => *last + vec2(unit(rng) * 40.0 - 20.0, unit(rng) * 40.0 - 20.0),
        _ => at(unit(rng) * 240.0 - 20.0, unit(rng) * 140.0 - 20.0),
    };
    *last
}

/// The next step of a sequence over `shapes`, the pointer last at `last`.
fn step(rng: &mut SplitMix64, shapes: &[Geometry], last: &mut Pos2) -> Step {
    let modifiers = Modifiers { shift: rng.below(5) == 0 };
    match rng.below(16) {
        0..=2 => Step::Event(Event::Press { at: point(rng, shapes, last), modifiers }),
        3..=6 => Step::Event(Event::Move { at: point(rng, shapes, last), modifiers }),
        7..=8 => Step::Event(Event::Release { at: point(rng, shapes, last), modifiers }),
        9 => Step::Event(Event::Key([Key::Close, Key::Back, Key::Delete, Key::Cancel][rng.below(4)])),
        10 => Step::Tool(rng.below(4)),
        11..=13 if rng.below(2) == 0 => Step::Undo,
        11..=13 => Step::Redo,
        14 if rng.below(2) == 0 => Step::Turn(rng.below(2) == 0),
        14 => Step::Select((rng.below(10) < 7).then(|| rng.below(shapes.len() + 2))),
        _ => Step::Cancel,
    }
}

/// The shapes a sequence starts with: a few of every kind, inside the content.
fn start(rng: &mut SplitMix64) -> Vec<Geometry> {
    let mut corner = || pos2(unit(rng) * 160.0, unit(rng) * 70.0);
    let shapes = [
        Geometry::Rect(Rect::from_min_size(corner(), vec2(30.0, 20.0))),
        Geometry::Rotated { rect: Rect::from_min_size(corner() + vec2(5.0, 5.0), vec2(30.0, 16.0)), angle: 30.0 },
        Geometry::Polygon(vec![corner(), corner(), corner(), corner()]),
        Geometry::Quad([corner(), corner(), corner(), corner()]),
        Geometry::Point(corner()),
    ];
    let count = rng.below(shapes.len() + 1);
    shapes.into_iter().take(count).collect()
}

#[test]
fn every_edit_handed_over_names_the_shape_it_began_on() {
    let mut rng = SplitMix64::new(SEED);
    for sequence in 0..SEQUENCES {
        let mut program = Program::new(start(&mut rng));
        let mut last = at(100.0, 50.0);
        let mut taken = Vec::new();
        for _ in 0..rng.below(STEPS + 1) {
            let next = step(&mut rng, &program.shapes, &mut last);
            taken.push(next);
            if let Err(wrong) = program.take(next) {
                panic!("sequence {sequence}: {wrong}\nsteps: {taken:?}");
            }
        }
    }
}
