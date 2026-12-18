//! A chart's table view: the rows it draws (its shown series' only) in Trellis's data table
//! ([`trellis_egui::data::table_ui`]), read-only, sortable by any column. Every value a
//! tooltip shows is here too, so none is reached by hovering alone.

use egui::Ui;
use trellis_egui::data::{TableModel, table_ui};

use crate::scene::Scene;
use crate::view::{Shown, TableKept};

/// The rows of a scene its shown series draw.
pub(crate) struct ChartTable<'a> {
    titles: &'a [String],
    rows: Vec<&'a [String]>,
    version: u64,
}

impl<'a> ChartTable<'a> {
    /// The table of `scene`'s rows that `shown` keeps.
    pub fn of(scene: &'a Scene, shown: &Shown) -> ChartTable<'a> {
        let rows: Vec<&[String]> =
            scene.table.rows.iter().filter(|(tag, _)| shown.tag(*tag)).map(|(_, cells)| cells.as_slice()).collect();
        // The scene's version tells its computations apart (new data, a new spec, statistics
        // completed); within one, which series are shown is all that changes the rows.
        let version = shown
            .hues
            .iter()
            .chain(&shown.styles)
            .fold(scene.version, |hash, shown| hash.wrapping_mul(31).wrapping_add(u64::from(*shown)));
        ChartTable { titles: &scene.table.titles, rows, version }
    }
}

impl TableModel for ChartTable<'_> {
    fn rows(&self) -> usize {
        self.rows.len()
    }

    fn columns(&self) -> usize {
        self.titles.len()
    }

    fn cell(&self, row: usize, column: usize) -> &str {
        self.rows.get(row).and_then(|cells| cells.get(column)).map_or("", String::as_str)
    }

    fn title(&self, column: usize) -> String {
        self.titles.get(column).cloned().unwrap_or_default()
    }

    fn version(&self) -> u64 {
        self.version
    }

    fn editable(&self) -> bool {
        false
    }
}

/// Draw `scene`'s table view in `ui`, its state kept under `id`.
pub(crate) fn show(ui: &mut Ui, id: egui::Id, scene: &Scene, shown: &Shown) {
    let model = ChartTable::of(scene, shown);
    let mut kept: TableKept = ui.ctx().data_mut(|data| data.remove_temp(id)).unwrap_or_default();
    ui.push_id(id, |ui| {
        table_ui(ui, &model, &mut kept.0, None);
    });
    ui.ctx().data_mut(|data| data.insert_temp(id, kept));
}
