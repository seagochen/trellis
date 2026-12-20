//! The costly statistics of a scene kept for the next ones: while a chart's data keeps
//! changing, its lines and bars are drawn from the new data with the intervals last
//! computed (a line's at the same x of the same series, a bar's in the same slot), and its
//! violins with the shapes last computed (in the same slot) round boxes from the new data.
//! What has no counterpart goes without (a line's new x has no band yet) until the chart
//! computes everything again.

use std::collections::HashMap;

use crate::scene::{Mark, Scene, Tag};
use crate::stats::estimate::ErrorBar;

/// Whether a scene computes its costly statistics or recalls the last ones.
#[derive(Clone, Copy)]
pub(crate) enum Stats<'a> {
    /// Compute them.
    Compute,
    /// Recall them.
    Recall(&'a Recall),
}

impl<'a> Stats<'a> {
    /// What to recall an error bar from: only a bootstrap interval is recalled (the costly
    /// one); any other is computed, it costs little.
    pub fn recall_for(self, error: ErrorBar) -> Option<&'a Recall> {
        match (self, error) {
            (Stats::Recall(recall), ErrorBar::Ci { .. }) => Some(recall),
            _ => None,
        }
    }
}

/// A violin's support and half-widths.
pub(crate) type Shape = (Vec<f64>, Vec<f64>);

/// The costly statistics of a scene, by where they were drawn.
#[derive(Clone, Debug, Default)]
pub(crate) struct Recall {
    /// A line's interval by series and x (its bits).
    bands: HashMap<(Tag, u64), (f64, f64)>,
    /// A bar's error bar by its slot's centre (its bits).
    errors: HashMap<u64, (f64, f64)>,
    /// A violin's shape by its slot's centre (its bits).
    violins: HashMap<u64, Shape>,
}

impl Recall {
    /// What `scene` computed.
    pub fn of(scene: &Scene) -> Recall {
        let mut recall = Recall::default();
        for mark in &scene.marks {
            match mark {
                Mark::Area { tag, x, low, high } => {
                    for ((x, low), high) in x.iter().zip(low).zip(high) {
                        recall.bands.insert((*tag, x.to_bits()), (*low, *high));
                    }
                }
                Mark::ErrorBar { x, low, high, .. } => {
                    recall.errors.insert(x.to_bits(), (*low, *high));
                }
                Mark::Violin { centre, support, half, .. } => {
                    recall.violins.insert(centre.to_bits(), (support.clone(), half.clone()));
                }
                // Cheap, or no statistic at all: computed again.
                Mark::Point { .. } | Mark::Path { .. } | Mark::Bar { .. } | Mark::Box { .. } | Mark::Cell { .. } => {}
            }
        }
        recall
    }

    /// The interval last computed for series `tag` at `x`.
    pub fn band(&self, tag: Tag, x: f64) -> Option<(f64, f64)> {
        self.bands.get(&(tag, x.to_bits())).copied()
    }

    /// The error bar last computed for the bar centred at `centre`.
    pub fn error(&self, centre: f64) -> Option<(f64, f64)> {
        self.errors.get(&centre.to_bits()).copied()
    }

    /// The violin last computed in the slot centred at `centre`.
    pub fn violin(&self, centre: f64) -> Option<Shape> {
        self.violins.get(&centre.to_bits()).cloned()
    }
}
