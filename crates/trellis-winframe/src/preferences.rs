//! What the system's settings ask of a window's look: high contrast and less transparency.
//! Read where the system says (Windows' high-contrast setting and its "transparency effects";
//! macOS's "increase contrast" and "reduce transparency"); elsewhere unknown, and the program's
//! own choice stands. The program decides whether to follow them (trellis-egui's
//! `Look::with_system` does so).

/// The system's settings about a window's look, each `None` where it cannot be read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SystemLook {
    /// Whether the system asks for high contrast (Windows' high-contrast themes, macOS's
    /// "increase contrast").
    pub high_contrast: Option<bool>,
    /// Whether the system asks for less transparency (Windows' transparency effects off,
    /// macOS's "reduce transparency").
    pub reduce_transparency: Option<bool>,
}

/// The system's settings now. Cheap enough to read again when the program hears the system's
/// settings changed, or on each focus of its window.
pub fn system_look() -> SystemLook {
    #[cfg(windows)]
    {
        SystemLook {
            high_contrast: crate::ffi::high_contrast(),
            reduce_transparency: crate::ffi::transparency_effects().map(|on| !on),
        }
    }
    #[cfg(target_os = "macos")]
    {
        let workspace = objc2_app_kit::NSWorkspace::sharedWorkspace();
        SystemLook {
            high_contrast: Some(workspace.accessibilityDisplayShouldIncreaseContrast()),
            reduce_transparency: Some(workspace.accessibilityDisplayShouldReduceTransparency()),
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    SystemLook::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(any(windows, target_os = "macos")))]
    #[test]
    fn elsewhere_the_settings_are_unknown() {
        assert_eq!(system_look(), SystemLook { high_contrast: None, reduce_transparency: None });
    }

    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn here_the_settings_are_read() {
        assert!(system_look().high_contrast.is_some());
    }
}
