//! The system's material behind a window: Mica or Acrylic on Windows, vibrancy on macOS. A
//! program asks for one once its window exists and hears back which it got, or why none:
//! Linux has none (its compositor decides), older systems lack them, and a call off the main
//! thread is refused. Nothing panics and nothing fails silently: the answer is a
//! [`Result`], and a program whose window got none keeps its solid look.
//!
//! The material shows only through what the window leaves transparent, so the window must be
//! made transparent and cleared to nothing. With eframe:
//!
//! ```text
//! let viewport = egui::ViewportBuilder::default().with_transparent(true);
//! let options = eframe::NativeOptions { viewport, ..Default::default() };
//! // In the creator, with the window made:
//! let got = trellis_winframe::apply_system_backdrop(creation, dark).is_ok();
//! // In the eframe::App, clear to nothing while the material is behind:
//! fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] { [0.0; 4] }
//! ```
//!
//! Then the look's glass grounds are drawn over the material (trellis-egui's `Look`, whose
//! `with_system` falls back to solid when no material was got). Mica and vibrancy follow the
//! window's active state as the system's own windows do.
//!
//! Mica's kind (light or dark) is the one it was given in, not the program's theme: when the
//! theme turns light or dark, give the material again in the new kind. eframe's `Frame` is
//! the window's handle in `App::ui`:
//!
//! ```text
//! fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
//!     let dark = ui.ctx().theme() == egui::Theme::Dark;
//!     if self.material && self.material_dark != dark {
//!         self.material_dark = dark;
//!         let _ = trellis_winframe::apply_system_backdrop(frame, dark);
//!     }
//! }
//! ```

use std::fmt;

use raw_window_handle::HasWindowHandle;

/// A system material a window can be given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Backdrop {
    /// Windows 11's Mica: the desktop's colours, blurred and faint, behind the whole window.
    Mica,
    /// Windows 10 (1809) and 11's Acrylic: the desktop itself, blurred. Moving or resizing the
    /// window may lag on some builds; [`Backdrop::Mica`] is preferred where it exists.
    Acrylic,
    /// macOS's vibrancy (an `NSVisualEffectView` under the window's content, the material
    /// under a window's background).
    Vibrancy,
}

/// Why a window could not be given a material.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unavailable {
    /// This system has no such material (Linux has none at all; Mica is Windows', vibrancy
    /// macOS').
    Platform,
    /// This version of the system is too old for it (Mica before Windows 11).
    SystemVersion,
    /// Asked off the main thread, where macOS refuses it.
    NotMainThread,
    /// The window's handle could not be had.
    NoWindow,
    /// The system was asked and refused.
    Refused,
}

impl fmt::Display for Unavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Unavailable::Platform => "this system has no such window material",
            Unavailable::SystemVersion => "this version of the system lacks the window material",
            Unavailable::NotMainThread => "a window material is given only on the main thread",
            Unavailable::NoWindow => "the window's handle could not be had",
            Unavailable::Refused => "the system refused the window material",
        })
    }
}

impl std::error::Error for Unavailable {}

/// The materials this system may have, the best first: what [`apply_system_backdrop`] tries.
pub const fn preferred() -> &'static [Backdrop] {
    if cfg!(windows) {
        &[Backdrop::Mica, Backdrop::Acrylic]
    } else if cfg!(target_os = "macos") {
        &[Backdrop::Vibrancy]
    } else {
        &[]
    }
}

/// Give `window` the system's best material ([`preferred`]), dark when `dark` where the
/// material has a dark kind (Mica); which one it got, or why none (the last refusal; on
/// Linux, [`Unavailable::Platform`]). Call it on the main thread, once the window exists.
pub fn apply_system_backdrop(window: &impl HasWindowHandle, dark: bool) -> Result<Backdrop, Unavailable> {
    let mut why = Unavailable::Platform;
    for &backdrop in preferred() {
        match apply_backdrop(window, backdrop, dark) {
            Ok(()) => return Ok(backdrop),
            Err(refusal) => why = refusal,
        }
    }
    Err(why)
}

/// Give `window` the material `backdrop`, dark when `dark` where it has a dark kind (Mica).
pub fn apply_backdrop(window: &impl HasWindowHandle, backdrop: Backdrop, dark: bool) -> Result<(), Unavailable> {
    #[cfg(any(windows, target_os = "macos"))]
    {
        use window_vibrancy::{NSVisualEffectMaterial, NSVisualEffectState};
        let result = match backdrop {
            Backdrop::Mica => window_vibrancy::apply_mica(window, Some(dark)),
            Backdrop::Acrylic => window_vibrancy::apply_acrylic(window, None),
            Backdrop::Vibrancy => window_vibrancy::apply_vibrancy(
                window,
                NSVisualEffectMaterial::UnderWindowBackground,
                Some(NSVisualEffectState::FollowsWindowActiveState),
                None,
            ),
        };
        result.map_err(unavailable)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (window, backdrop, dark);
        Err(Unavailable::Platform)
    }
}

/// Take the material `backdrop` from `window` again.
pub fn clear_backdrop(window: &impl HasWindowHandle, backdrop: Backdrop) -> Result<(), Unavailable> {
    #[cfg(any(windows, target_os = "macos"))]
    {
        let result = match backdrop {
            Backdrop::Mica => window_vibrancy::clear_mica(window),
            Backdrop::Acrylic => window_vibrancy::clear_acrylic(window),
            Backdrop::Vibrancy => window_vibrancy::clear_vibrancy(window).map(drop),
        };
        result.map_err(unavailable)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (window, backdrop);
        Err(Unavailable::Platform)
    }
}

/// What a refusal from the material's binding means here.
#[cfg(any(windows, target_os = "macos"))]
fn unavailable(error: window_vibrancy::Error) -> Unavailable {
    match error {
        window_vibrancy::Error::UnsupportedPlatform(_) => Unavailable::Platform,
        window_vibrancy::Error::UnsupportedPlatformVersion(_) => Unavailable::SystemVersion,
        window_vibrancy::Error::NotMainThread(_) => Unavailable::NotMainThread,
        window_vibrancy::Error::NoWindowHandle(_) => Unavailable::NoWindow,
        #[cfg(windows)]
        window_vibrancy::Error::Win32Error { .. } => Unavailable::Refused,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use raw_window_handle::{HandleError, WindowHandle};

    /// A window whose handle cannot be had.
    struct NoHandle;

    impl HasWindowHandle for NoHandle {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            Err(HandleError::Unavailable)
        }
    }

    #[test]
    fn every_refusal_reads_as_a_sentence() {
        let all = [
            Unavailable::Platform,
            Unavailable::SystemVersion,
            Unavailable::NotMainThread,
            Unavailable::NoWindow,
            Unavailable::Refused,
        ];
        for why in all {
            assert!(!why.to_string().is_empty(), "{why:?}");
        }
    }

    #[test]
    fn the_preferred_materials_are_this_system_s() {
        let expected: &[Backdrop] = if cfg!(windows) {
            &[Backdrop::Mica, Backdrop::Acrylic]
        } else if cfg!(target_os = "macos") {
            &[Backdrop::Vibrancy]
        } else {
            &[]
        };
        assert_eq!(preferred(), expected);
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    #[test]
    fn elsewhere_no_material_is_had_and_the_answer_says_so() {
        assert_eq!(apply_system_backdrop(&NoHandle, true), Err(Unavailable::Platform));
        assert_eq!(apply_backdrop(&NoHandle, Backdrop::Mica, false), Err(Unavailable::Platform));
        assert_eq!(clear_backdrop(&NoHandle, Backdrop::Vibrancy), Err(Unavailable::Platform));
    }

    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn without_a_window_handle_no_material_is_had() {
        assert_eq!(apply_system_backdrop(&NoHandle, true), Err(Unavailable::NoWindow));
    }
}
