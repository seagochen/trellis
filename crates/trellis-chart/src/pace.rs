//! When a chart computes what it draws again, kept in egui's memory under its id:
//!
//! - its key: the spec with the program's revision when given ([`Chart::revision`]), reading
//!   no data; otherwise the spec with the mapped columns' values hashed bit for bit, every
//!   frame. The scene is computed again only when the key changes.
//! - the pace of its costly statistics ([`Spec::is_costly`]: bootstrap intervals, densities):
//!   a change of spec (another column, kind or option) always computes everything, as
//!   nothing of another spec's scene may be recalled; a change of data alone computes
//!   everything when the last full computation is at least
//!   [`STATS_INTERVAL`] old (so data that changes now and then is always computed in full, as
//!   before), and otherwise only what is cheap, the costly statistics recalled from the last
//!   full scene ([`Recall`]; densities keep the last scene). Once the key has held for
//!   [`STATS_SETTLE`], or the last full computation is [`STATS_INTERVAL`] old, everything is
//!   computed again: what a chart ends on when its data stops is what it computes for data
//!   that never changed. A repaint is asked for when that is due, so it comes without input.
//!
//! The clock is egui's (`InputState::time`), so tests step it; nothing runs off the UI thread.
//! A full computation still takes as long as it takes on the frame it falls on: the pace only
//! keeps it from falling on every frame.
//!
//! [`Chart::revision`]: crate::Chart::revision

use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::Duration;

use crate::frame::{Column, Frame};
use crate::kinds::{self, Recall, Stats};
use crate::scene::Scene;
use crate::spec::{ChartError, Kind, Spec};

/// The least time, in seconds, between two full computations of a chart's costly statistics
/// while its data keeps changing.
pub const STATS_INTERVAL: f64 = 0.5;

/// How long, in seconds, a chart's data must stand still before it computes its costly
/// statistics in full.
pub const STATS_SETTLE: f64 = 0.2;

/// A scene computed for a key, and what the pace needs.
#[derive(Clone)]
pub(crate) struct Cached {
    pub key: u64,
    /// The hash of the spec alone: a scene is recalled only for the same spec.
    spec: u64,
    pub scene: Result<Arc<Scene>, ChartError>,
    /// The last scene computed in full, whose statistics are recalled.
    full: Option<Arc<Scene>>,
    /// Whether `scene` is computed in full.
    settled: bool,
    /// When the last full computation was.
    full_at: f64,
    /// When the key last changed.
    changed_at: f64,
}

/// What to do this frame.
#[derive(Debug, PartialEq)]
enum Step {
    /// Keep the scene; a full computation is due in so many seconds, if any.
    Keep(Option<f64>),
    /// Compute everything.
    Full,
    /// Compute what is cheap, recalling the rest.
    Quick,
}

/// What to do at `now` for `key` of the spec hashed `spec`, given what is kept.
fn step(kept: Option<&Cached>, key: u64, spec: u64, now: f64, costly: bool) -> Step {
    let Some(kept) = kept else {
        return Step::Full;
    };
    let since_full = now - kept.full_at;
    if kept.key == key {
        if kept.settled {
            return Step::Keep(None);
        }
        let due = (STATS_SETTLE - (now - kept.changed_at)).min(STATS_INTERVAL - since_full);
        return if due <= 0.0 { Step::Full } else { Step::Keep(Some(due)) };
    }
    let recallable = costly && kept.spec == spec && kept.full.is_some();
    if recallable && since_full < STATS_INTERVAL { Step::Quick } else { Step::Full }
}

/// The scene for `spec` over `frame` under `id`, by the program's `revision` when given.
pub(crate) fn scene_for(
    ctx: &egui::Context,
    id: egui::Id,
    frame: &Frame,
    spec: &Spec,
    revision: Option<u64>,
) -> Result<Arc<Scene>, ChartError> {
    let key = match revision {
        Some(revision) => revision_key(spec, revision),
        None => fingerprint(frame, spec),
    };
    let id = id.with("scene");
    let now = ctx.input(|input| input.time);
    let kept = ctx.data(|data| data.get_temp::<Cached>(id));
    let spec_key = spec_key(spec);
    let cached = match step(kept.as_ref(), key, spec_key, now, spec.is_costly()) {
        Step::Keep(due) => {
            if let Some(due) = due {
                ctx.request_repaint_after(Duration::from_secs_f64(due));
            }
            return kept.map_or(Err(ChartError::NoData), |kept| kept.scene);
        }
        Step::Full => {
            let scene = kinds::build(frame, spec).map(|scene| Arc::new(Scene { version: version(key, true), ..scene }));
            Cached {
                key,
                spec: spec_key,
                full: scene.clone().ok(),
                scene,
                settled: true,
                full_at: now,
                changed_at: now,
            }
        }
        Step::Quick => {
            let Some(kept) = kept else {
                return Err(ChartError::NoData);
            };
            ctx.request_repaint_after(Duration::from_secs_f64(STATS_SETTLE));
            let scene = quick(frame, spec, kept.full.as_ref(), version(key, false));
            Cached { key, scene, settled: false, changed_at: now, ..kept }
        }
    };
    let scene = cached.scene.clone();
    ctx.data_mut(|data| data.insert_temp(id, cached));
    scene
}

/// What is cheap of `spec` over `frame`, the costly statistics recalled from `full`, as
/// `version`; a density keeps `full` itself (its curve is all statistic, its version too).
fn quick(frame: &Frame, spec: &Spec, full: Option<&Arc<Scene>>, version: u64) -> Result<Arc<Scene>, ChartError> {
    let built = match full {
        Some(full) if spec.kind == Kind::Kde => return Ok(full.clone()),
        Some(full) => kinds::build_with(frame, spec, Stats::Recall(&Recall::of(full))),
        None => kinds::build(frame, spec),
    };
    built.map(|scene| Arc::new(Scene { version, ..scene }))
}

/// The version of the scene computed for `key`, in full or not: the table view's model
/// version, so its order and widths are worked out again whenever the scene's rows may differ.
fn version(key: u64, full: bool) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    ("version", key, full).hash(&mut hasher);
    hasher.finish()
}

/// The hash of `spec` alone.
fn spec_key(spec: &Spec) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    ("spec", spec).hash(&mut hasher);
    hasher.finish()
}

/// The key of `spec` at the program's `revision`.
fn revision_key(spec: &Spec, revision: u64) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    ("revision", spec, revision).hash(&mut hasher);
    hasher.finish()
}

/// A hash of `spec` and of the columns it maps (their values bit for bit).
fn fingerprint(frame: &Frame, spec: &Spec) -> u64 {
    #[cfg(test)]
    tally::FINGERPRINTS.with(|count| count.set(count.get() + 1));
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    spec.hash(&mut hasher);
    for name in spec.mapped.iter().flatten() {
        match frame.column(name) {
            Ok(Column::Numeric(values)) => values.iter().for_each(|value| value.to_bits().hash(&mut hasher)),
            Ok(Column::Categorical(categories)) => (categories.levels(), categories.codes()).hash(&mut hasher),
            Err(_) => name.hash(&mut hasher),
        }
    }
    hasher.finish()
}

/// The scene kept under the chart `id`, for tests.
#[cfg(test)]
pub(crate) fn kept_scene(ctx: &egui::Context, id: egui::Id) -> Option<Arc<Scene>> {
    ctx.data(|data| data.get_temp::<Cached>(id.with("scene"))).and_then(|kept| kept.scene.ok())
}

/// How many times the data was hashed on this thread, for tests that check it is not read.
#[cfg(test)]
pub(crate) mod tally {
    use std::cell::Cell;

    thread_local! {
        pub static FINGERPRINTS: Cell<usize> = const { Cell::new(0) };
    }

    /// The data's hashes on this thread so far.
    pub fn fingerprints() -> usize {
        FINGERPRINTS.with(Cell::get)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The spec hash every kept scene in these tests is of.
    const SPEC: u64 = 7;

    fn kept(key: u64, settled: bool, full_at: f64, changed_at: f64) -> Cached {
        Cached { key, spec: SPEC, scene: Err(ChartError::NoData), full: None, settled, full_at, changed_at }
    }

    /// The first frame and a settled key need nothing more; a change computes in full unless
    /// the statistics are costly and were computed less than an interval ago.
    #[test]
    fn steps_follow_the_pace() {
        assert_eq!(step(None, 1, SPEC, 0.0, true), Step::Full);
        let settled = kept(1, true, 0.0, 0.0);
        assert_eq!(step(Some(&settled), 1, SPEC, 9.0, true), Step::Keep(None));
        assert_eq!(step(Some(&settled), 2, SPEC, 0.1, false), Step::Full, "cheap charts always compute in full");
        assert_eq!(step(Some(&settled), 2, SPEC, 0.1, true), Step::Full, "no full scene to recall from");
        let with_full = Cached { full: Some(Arc::new(empty_scene())), ..settled };
        assert_eq!(step(Some(&with_full), 2, SPEC, 0.1, true), Step::Quick);
        assert_eq!(step(Some(&with_full), 2, SPEC, STATS_INTERVAL, true), Step::Full, "an interval on, in full");
        assert_eq!(step(Some(&with_full), 2, SPEC + 1, 0.1, true), Step::Full, "another spec recalls nothing");
    }

    /// A quick scene is finished once its key has held long enough, or an interval has passed
    /// since the last full one; until then a repaint is due.
    #[test]
    fn quick_scenes_are_finished_when_due() {
        let quick = kept(1, false, 0.0, 0.1);
        assert_eq!(step(Some(&quick), 1, SPEC, 0.15, true), Step::Keep(Some(STATS_SETTLE - 0.05)));
        assert_eq!(step(Some(&quick), 1, SPEC, 0.1 + STATS_SETTLE, true), Step::Full);
        let late = kept(1, false, 0.0, 0.45);
        assert!(matches!(step(Some(&late), 1, SPEC, 0.46, true), Step::Keep(Some(due)) if (due - 0.04).abs() < 1e-9));
        assert_eq!(step(Some(&late), 1, SPEC, STATS_INTERVAL, true), Step::Full);
    }

    fn empty_scene() -> Scene {
        let spec = Spec { kind: Kind::Line, mapped: Default::default(), options: crate::spec::Options::default() };
        kinds::empty(&spec, &crate::semantic::Levels::single(0), crate::scene::Key::Stroke)
    }
}
