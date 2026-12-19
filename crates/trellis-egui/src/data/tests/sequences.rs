//! A table fed sequences of frames drawn from a fixed seed (clicks, keys, typing, scrolling),
//! the program shrinking or growing its model and giving the edit up between them: whatever
//! the order, the selection stays within the model, every edit names a cell it has, and the
//! model is never asked for a cell it does not have.

use egui::{MouseWheelUnit, TouchPhase, pos2, vec2};

use super::*;
use crate::random::SplitMix64;
use crate::testing::unit;

/// The seed the sequences are drawn from.
const SEED: u64 = 0xe9e1_0005;
/// How many sequences are tried.
const SEQUENCES: usize = 120;
/// At most how many steps a sequence takes.
const STEPS: usize = 16;

/// What happens next: a frame with events, or the program acting.
#[derive(Clone, Debug)]
enum Step {
    Frame(Vec<Event>),
    /// The model becomes this many rows and columns: a new answer.
    Resize(usize, usize),
    CancelEdit,
}

/// A click at `at`, or a double click.
fn clicks(at: Pos2, double: bool) -> Vec<Event> {
    let press = crate::testing::pointer(at, true);
    let release = crate::testing::pointer(at, false);
    let mut events = vec![Event::PointerMoved(at), press.clone(), release.clone()];
    if double {
        events.extend([press, release]);
    }
    events
}

/// The events of the next frame.
fn frame(rng: &mut SplitMix64) -> Vec<Event> {
    let at = pos2(unit(rng) * 600.0, unit(rng) * 300.0);
    const KEYS: [Key; 8] =
        [Key::Enter, Key::F2, Key::Escape, Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight, Key::Tab];
    match rng.below(7) {
        0 => clicks(at, false),
        1 => clicks(at, true),
        2 | 3 => vec![key(KEYS[rng.below(KEYS.len())])],
        4 => vec![Event::Text(["a", "9", "r1", "x y"][rng.below(4)].into())],
        5 => vec![Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -unit(rng) * 2000.0),
            modifiers: Modifiers::NONE,
            phase: TouchPhase::Move,
        }],
        _ => Vec::new(),
    }
}

/// The next step of a sequence.
fn step(rng: &mut SplitMix64) -> Step {
    match rng.below(10) {
        0 => Step::Resize(rng.below(40), rng.below(4)),
        1 => Step::CancelEdit,
        _ => Step::Frame(frame(rng)),
    }
}

/// Take `step` with `model` and `state`; what went wrong.
fn take(ctx: &egui::Context, model: &mut Cells, state: &mut TableState, step: &Step) -> Result<(), String> {
    match step {
        Step::Resize(rows, columns) => {
            *model = Cells { version: model.version + 1, ..Cells::sized(*rows, *columns) };
        }
        Step::CancelEdit => state.cancel_edit(),
        Step::Frame(events) => {
            for events in [events.clone(), Vec::new()] {
                let (actions, _) = table_frame(ctx, model, state, events);
                let (rows, columns) = (model.rows(), model.columns());
                for TableAction::Edit { row, column, .. } in &actions {
                    if *row >= rows || *column >= columns {
                        return Err(format!("an edit of ({row}, {column}) in {rows} × {columns}"));
                    }
                }
                if state.selected.is_some_and(|(row, column)| row >= rows || column >= columns) {
                    return Err(format!("{:?} selected in {rows} × {columns}", state.selected));
                }
            }
        }
    }
    match model.asked_past.get() {
        0 => Ok(()),
        asked => Err(format!("{asked} cells asked for past {} × {}", model.rows(), model.columns())),
    }
}

#[test]
fn a_table_stays_within_its_model_whatever_the_order() {
    let mut rng = SplitMix64::new(SEED);
    for sequence in 0..SEQUENCES {
        let ctx = themed(false);
        let mut model = Cells::sized(rng.below(40), rng.below(4));
        let mut state = TableState::default();
        let mut taken = Vec::new();
        for _ in 0..rng.below(STEPS + 1) {
            let next = step(&mut rng);
            taken.push(next.clone());
            if let Err(wrong) = take(&ctx, &mut model, &mut state, &next) {
                panic!("sequence {sequence}: {wrong}\nsteps: {taken:?}");
            }
        }
    }
}
