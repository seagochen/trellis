//! The colours a program gives its shapes. They are data, not looks: a class's colour is
//! chosen by whoever defines the classes and travels with the labels, the way a colour map's
//! colours travel with a heat map. So this is the one place a colour enters trellis-annotate
//! from outside, as numbers in a type that says so ([`ClassColour`]); everything else drawn
//! (handles, rings, widths, how translucent a fill is) comes from the look
//! (`trellis_egui::look::annotate`).

use egui::Color32;
use trellis_egui::look::chart::data_colour;

/// A shape's colour, as the program's data says it (a class's colour, say): red, green, blue
/// and alpha, not premultiplied. The look decides how it is drawn (outline width, how
/// translucent its fill is); the colour itself is the program's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClassColour([u8; 4]);

impl ClassColour {
    /// An opaque colour.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        ClassColour([r, g, b, 255])
    }

    /// A colour with its alpha, not premultiplied.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        ClassColour([r, g, b, a])
    }

    /// Its red, green, blue and alpha.
    pub const fn to_array(self) -> [u8; 4] {
        self.0
    }

    /// The colour egui paints with: the look's one door from data's numbers into the painter.
    pub fn colour(self) -> Color32 {
        data_colour(self.0)
    }
}

impl From<Color32> for ClassColour {
    /// A colour a program already holds as egui's.
    fn from(colour: Color32) -> Self {
        ClassColour(colour.to_srgba_unmultiplied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_class_colour_is_its_numbers_and_comes_from_egui_unchanged() {
        let colour = ClassColour::rgba(200, 40, 10, 128);
        assert_eq!(colour.to_array(), [200, 40, 10, 128]);
        let [r, g, b, a] = colour.colour().to_srgba_unmultiplied();
        assert!(r.abs_diff(200) <= 1 && (g, b, a) == (40, 10, 128), "premultiplied, within rounding");
        assert_eq!(ClassColour::rgb(200, 40, 10).colour().to_srgba_unmultiplied(), [200, 40, 10, 255]);
        assert_eq!(ClassColour::from(ClassColour::rgb(1, 2, 3).colour()), ClassColour::rgb(1, 2, 3));
    }
}
