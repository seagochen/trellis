//! Page navigation with application-specific buttons and captions.
use egui::{Ui, WidgetText};

/// A request to move one page. The caller owns offsets and data loading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Previous,
    Next,
}

/// Render both buttons even at the boundaries. The button receives its
/// enabled state. Disabled actions cannot request a page change.
pub fn pager(
    ui: &mut Ui,
    caption: impl Into<WidgetText>,
    back: bool,
    forward: bool,
    mut button: impl FnMut(&mut Ui, Step, bool) -> bool,
) -> Option<Step> {
    let previous = button(ui, Step::Previous, back);
    ui.label(caption);
    let next = button(ui, Step::Next, forward);
    if back && previous {
        Some(Step::Previous)
    } else if forward && next {
        Some(Step::Next)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries_keep_both_controls_but_block_navigation() {
        egui::Context::default()
            .run_ui(Default::default(), |ui| {
                for (back, forward) in [(false, false), (false, true), (true, false), (true, true)] {
                    for clicked in [Step::Previous, Step::Next] {
                        let mut seen = Vec::new();
                        let result = pager(ui, "Page", back, forward, |_, step, enabled| {
                            seen.push((step, enabled));
                            step == clicked
                        });
                        assert_eq!(seen, [(Step::Previous, back), (Step::Next, forward)]);
                        let allowed = if clicked == Step::Previous { back } else { forward };
                        assert_eq!(result, allowed.then_some(clicked));
                    }
                }
            })
            .textures_delta
            .clear();
    }
}
