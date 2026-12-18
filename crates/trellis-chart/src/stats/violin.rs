//! Violins, as seaborn's `violinplot` makes them: per category, a kernel density with
//! `violinplot`'s defaults ([`KdeOptions::VIOLIN`]: Scott's bandwidth, cut 2, 100 points) and
//! the box summary its default inner box draws ([`box_stats`]). A category with fewer than two
//! values, or values that do not vary, has no density (seaborn draws nothing for it either)
//! but keeps its box.

use super::StatError;
use super::boxplot::{BoxStats, box_stats};
use super::kde::{Density, KdeOptions, kde};

/// One category's violin.
#[derive(Clone, Debug, PartialEq)]
pub struct Violin {
    /// Its density, or why there is none.
    pub density: Result<Density, StatError>,
    /// Its inner box.
    pub inner: BoxStats,
}

/// The violin of the finite `values`; an error only when there are none.
pub fn violin(values: &[f64], options: KdeOptions) -> Result<Violin, StatError> {
    let inner = box_stats(values)?;
    Ok(Violin { density: kde(values, options), inner })
}

/// The violins of `groups` (a category's values each, as
/// [`Categorical::split`](crate::Categorical::split) gives them), in order; a category without
/// a finite value is an error in its place.
pub fn violins(groups: &[Vec<f64>], options: KdeOptions) -> Vec<Result<Violin, StatError>> {
    groups.iter().map(|values| violin(values, options)).collect()
}

/// Each violin's half-width, 0 to 1 of the room a category has, as seaborn's
/// `density_norm="area"` scales them: every curve over the greatest density among all of them,
/// so violins of equal area have equal size. Violins without a density are zero.
pub fn area_scaled(violins: &[Result<Violin, StatError>]) -> Vec<Vec<f64>> {
    let densities = || violins.iter().filter_map(|v| v.as_ref().ok()).filter_map(|v| v.density.as_ref().ok());
    let peak = densities().flat_map(|d| d.density.iter().copied()).fold(0.0, f64::max);
    violins
        .iter()
        .map(|v| match v.as_ref().ok().and_then(|v| v.density.as_ref().ok()) {
            Some(d) if peak > 0.0 => d.density.iter().map(|y| y / peak).collect(),
            Some(d) => vec![0.0; d.density.len()],
            None => Vec::new(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests_data::A;
    use super::*;

    // Reference: seaborn 0.13.2 violinplot defaults (cut=2, gridsize=100, bw_method="scott",
    // bw_adjust=1, read from its signature) evaluated with seaborn._statistics.KDE(cut=2,
    // gridsize=100) on A; points 0, 25, 50 and 99.
    #[test]
    fn a_violin_s_density_matches_seaborn() {
        assert_eq!((KdeOptions::VIOLIN.cut, KdeOptions::VIOLIN.gridsize), (2.0, 100));
        let v = violin(&A, KdeOptions::VIOLIN).expect("A has 30 values");
        let d = v.density.expect("A has spread, so a density");
        assert!((d.support[0] - 2.061644789444392).abs() < 1e-12);
        assert!((d.support[99] - 19.81235521055561).abs() < 1e-12);
        for (i, want) in [0, 25, 50, 99]
            .into_iter()
            .zip([0.0028191834975760653, 0.08124752098534128, 0.10314666465124911, 0.0016273158251403175])
        {
            assert!((d.density[i] - want).abs() < 1e-9 * want, "{i}");
        }
        assert!((v.inner.median - 10.7545).abs() < 1e-12);
    }

    #[test]
    fn each_category_has_its_own_violin_scaled_by_area() {
        let groups = vec![A.to_vec(), vec![1.0], vec![], A.iter().map(|v| v * 2.0).collect()];
        let all = violins(&groups, KdeOptions::VIOLIN);
        assert_eq!(all.len(), 4);
        assert!(all[0].as_ref().is_ok_and(|v| v.density.is_ok()));
        assert!(all[1].as_ref().is_ok_and(|v| v.density == Err(StatError::TooFew { needed: 2, found: 1 })));
        assert_eq!(all[2], Err(StatError::TooFew { needed: 1, found: 0 }));
        let widths = area_scaled(&all);
        let peak = |w: &Vec<f64>| w.iter().copied().fold(0.0, f64::max);
        assert!((peak(&widths[0]) - 1.0).abs() < 1e-12, "the tallest density fills its room");
        assert!((peak(&widths[3]) - 0.5).abs() < 0.01, "twice as wide, half as tall");
        assert!(widths[1].is_empty() && widths[2].is_empty());
    }
}
