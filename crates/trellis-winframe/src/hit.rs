//! What a point of the client area is and whether a press is a double click: the
//! arithmetic behind the window procedure's answers, apart from the Win32 calls so the tests
//! check it on every system.

use super::{Area, Regions};

impl Area {
    /// Whether the point `(x, y)` is inside (right and bottom edges excluded).
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// What a point of the client area is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hit {
    Client,
    Top,
    TopLeft,
    TopRight,
    Caption,
    Maximize,
}

/// What the point `(x, y)` of a client area `width` wide is, with the
/// system's resize border `border` thick. The left, right and bottom edges
/// are the system's frame; the top one is in the client area, and resizes
/// unless the window is maximized.
pub(crate) fn hit(regions: &Regions, x: i32, y: i32, width: i32, border: i32, maximized: bool) -> Hit {
    if !maximized && y < border {
        return if x < border {
            Hit::TopLeft
        } else if x >= width - border {
            Hit::TopRight
        } else {
            Hit::Top
        };
    }
    if regions.maximize.is_some_and(|area| area.contains(x, y)) {
        Hit::Maximize
    } else if regions.caption.is_some_and(|area| area.contains(x, y))
        && !regions.holes.iter().flatten().any(|hole| hole.contains(x, y))
    {
        Hit::Caption
    } else {
        Hit::Client
    }
}

/// A press on the caption.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Press {
    /// The message time, in milliseconds (it wraps).
    pub(crate) time: u32,
    pub(crate) x: i32,
    pub(crate) y: i32,
}

/// Whether `press` is the second of a double click after `previous`: soon
/// enough (`limit` ms) and near enough (`reach` pixels each way).
pub(crate) fn double_click(previous: Option<Press>, press: Press, limit: u32, reach: (i32, i32)) -> bool {
    previous.is_some_and(|first| {
        press.time.wrapping_sub(first.time) <= limit
            && (press.x - first.x).abs() <= reach.0 / 2
            && (press.y - first.y).abs() <= reach.1 / 2
    })
}

/// The left button pressed (`down`) or released over the frame, `over` the
/// maximize button or not: whether this completes a click on the button, a
/// release on it after a press on it. `pressed` is whether the button went
/// down on it and has not come up since; a press or release anywhere else
/// ends that, so a drag from the caption let go over the button is no click.
pub(crate) fn maximize_click(pressed: &mut bool, down: bool, over: bool) -> bool {
    let click = !down && *pressed && over;
    *pressed = down && over;
    click
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_top_edge_resizes_the_caption_moves_and_the_rest_is_the_app_s() {
        let regions = Regions {
            caption: Some(Area { left: 300, top: 0, right: 1500, bottom: 40 }),
            maximize: Some(Area { left: 1600, top: 0, right: 1655, bottom: 40 }),
            holes: [Some(Area { left: 700, top: 5, right: 1000, bottom: 35 }), None, None, None],
        };
        let at = |x, y, maximized| hit(&regions, x, y, 1710, 8, maximized);
        assert_eq!(at(800, 3, false), Hit::Top);
        assert_eq!(at(2, 3, false), Hit::TopLeft);
        assert_eq!(at(1708, 3, false), Hit::TopRight);
        assert_eq!(at(800, 3, true), Hit::Caption, "a maximized window does not resize");
        assert_eq!(at(500, 20, false), Hit::Caption);
        assert_eq!(at(800, 20, false), Hit::Client, "the command centre");
        assert_eq!(at(1620, 20, false), Hit::Maximize);
        assert_eq!(at(100, 20, false), Hit::Client, "the menus");
        assert_eq!(at(800, 300, false), Hit::Client);
        assert_eq!(
            hit(&Regions::default(), 800, 20, 1710, 8, false),
            Hit::Client,
            "before the UI says where the caption is"
        );
    }

    #[test]
    fn a_double_click_is_two_presses_soon_and_near() {
        let press = |time, x, y| Press { time, x, y };
        let first = Some(press(1000, 500, 20));
        assert!(double_click(first, press(1300, 502, 21), 500, (4, 4)));
        assert!(!double_click(first, press(1600, 500, 20), 500, (4, 4)), "too late");
        assert!(!double_click(first, press(1300, 520, 20), 500, (4, 4)), "too far");
        assert!(!double_click(None, press(1300, 500, 20), 500, (4, 4)));
        assert!(
            double_click(Some(press(u32::MAX - 100, 500, 20)), press(100, 500, 20), 500, (4, 4)),
            "the message time wraps"
        );
    }

    #[test]
    fn only_a_release_after_a_press_on_the_maximize_button_clicks_it() {
        let mut pressed = false;
        // Pressed and released on it.
        assert!(!maximize_click(&mut pressed, true, true));
        assert!(maximize_click(&mut pressed, false, true));
        // A drag from the caption let go over it.
        assert!(!maximize_click(&mut pressed, true, false));
        assert!(!maximize_click(&mut pressed, false, true), "pressed elsewhere");
        // Pressed on it, let go elsewhere, then let go on it again.
        assert!(!maximize_click(&mut pressed, true, true));
        assert!(!maximize_click(&mut pressed, false, false));
        assert!(!maximize_click(&mut pressed, false, true), "the press was used up");
    }
}
