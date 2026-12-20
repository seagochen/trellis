//! A page's chrome: a fixed heading, and a body that scrolls or fills the
//! space below it.

use egui::{InnerResponse, Ui};

/// Who owns the space below the heading.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Body {
    /// The body scrolls, at most `max_width` wide when given.
    Scroll {
        /// The body's widest; the heading keeps the whole width.
        max_width: Option<f32>,
    },
    /// The body is handed the whole rectangle left.
    Fill,
}

/// A page's heading and how its body takes the space below.
#[derive(Clone, Copy, Debug)]
pub struct PageSpec<'a> {
    /// Keeps the page's own scroll position apart from other pages', salted with the `Ui`'s
    /// id (`"settings".into()`).
    pub id_salt: egui::Id,
    /// The title; with none, the heading's actions draw a heading of their own (or none).
    pub title: Option<&'a str>,
    /// The muted line under the title, if any.
    pub subtitle: Option<&'a str>,
    /// How the body takes the space below.
    pub body: Body,
}

/// Draw the fixed heading first, then hand over the remaining area. With no title, `actions`
/// can draw a custom fixed header, or leave it empty. What `body` gave, with the whole page's
/// response.
pub fn page<R>(
    ui: &mut Ui,
    spec: PageSpec<'_>,
    actions: impl FnOnce(&mut Ui),
    body: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    page_with(ui, spec, &mut (), |ui, ()| actions(ui), |ui, ()| body(ui))
}

/// [`page`] sharing `state` between the heading's actions and the body, without overlapping
/// mutable borrows or copying a page's data every frame.
pub fn page_with<S, R>(
    ui: &mut Ui,
    spec: PageSpec<'_>,
    state: &mut S,
    actions: impl FnOnce(&mut Ui, &mut S),
    body: impl FnOnce(&mut Ui, &mut S) -> R,
) -> InnerResponse<R> {
    ui.push_id(spec.id_salt, |ui| {
        if let Some(title) = spec.title {
            super::page_header_with(ui, title, spec.subtitle, |ui| actions(ui, state));
        } else {
            actions(ui, state);
        }
        match spec.body {
            Body::Scroll { max_width } => {
                egui::ScrollArea::vertical()
                    .id_salt("page-body")
                    .auto_shrink([false, false])
                    .show(ui, |ui| match max_width {
                        Some(width) => super::narrow(ui, width, |ui| body(ui, state)).inner,
                        None => body(ui, state),
                    })
                    .inner
            }
            Body::Fill => {
                ui.allocate_ui_with_layout(ui.available_size(), egui::Layout::top_down(egui::Align::Min), |ui| {
                    body(ui, state)
                })
                .inner
            }
        }
    })
}
