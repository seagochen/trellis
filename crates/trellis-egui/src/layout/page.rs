//! A page's chrome: a fixed heading, and a body that scrolls or fills the
//! space below it.

use egui::{InnerResponse, Ui};

use crate::look::SPACE_S;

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

/// A page: a fixed heading, then a body that scrolls or fills the space below it. Built with
/// the salt that keeps its scroll position apart, its parts set as needed, then drawn by
/// [`Page::show`].
#[must_use = "draw it with `show`"]
#[derive(Clone, Copy, Debug)]
pub struct Page<'a> {
    /// Keeps the page's own scroll position apart from other pages', salted with the `Ui`'s id.
    id_salt: egui::Id,
    /// The title; with none, the heading's actions draw a heading of their own (or none).
    title: Option<&'a str>,
    /// The muted line under the title, if any.
    subtitle: Option<&'a str>,
    /// How the body takes the space below.
    body: Body,
}

impl<'a> Page<'a> {
    /// A page with no title whose body scrolls across the whole width; `id_salt` keeps its
    /// scroll position apart from other pages', salted with the id of the `Ui` it is shown in.
    pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
        Self { id_salt: egui::Id::new(id_salt), title: None, subtitle: None, body: Body::Scroll { max_width: None } }
    }

    /// The page's title, drawn as a [`page_header`](super::page_header) with the actions at
    /// its right and the room every page leaves below it; none at first.
    pub fn title(mut self, title: impl Into<Option<&'a str>>) -> Self {
        self.title = title.into();
        self
    }

    /// The muted line under the title (shown only with a title); none at first.
    pub fn subtitle(mut self, subtitle: impl Into<Option<&'a str>>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    /// How the body takes the space below the heading ([`Body::Scroll`] across the whole width
    /// at first).
    pub fn body(mut self, body: Body) -> Self {
        self.body = body;
        self
    }

    /// Draw the fixed heading first, then hand over the remaining area. `actions` go at the
    /// title's right; with no title they can draw a custom fixed header, or leave it empty.
    /// `state` is shared between the heading's actions and the body, without overlapping
    /// mutable borrows or copying a page's data every frame (`&mut ()` when they share
    /// nothing). What `body` gave, with the whole page's response.
    pub fn show<S, R>(
        self,
        ui: &mut Ui,
        state: &mut S,
        actions: impl FnOnce(&mut Ui, &mut S),
        body: impl FnOnce(&mut Ui, &mut S) -> R,
    ) -> InnerResponse<R> {
        ui.push_id(self.id_salt, |ui| {
            if let Some(title) = self.title {
                super::page_header(ui, title, self.subtitle, |ui| actions(ui, state));
                ui.add_space(SPACE_S);
            } else {
                actions(ui, state);
            }
            match self.body {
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
}
