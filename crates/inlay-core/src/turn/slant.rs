//! A slant: how a bar on the 4th axis lies at any angle that is none of 0,
//! 90, 180 and 270, which are four of the 24 lies.

use super::Face;
use crate::axis::{Angle, BarShape, Slanted};
use crate::project::Project;
use crate::views::Shape;

/// An angle about X that is none of the 24 lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Slant(Angle);

impl Slant {
    /// Of a bar turned to `angle`; None at 0, 90, 180 and 270.
    pub fn of(angle: Angle) -> Option<Slant> {
        angle.lie().is_none().then_some(Slant(angle))
    }

    /// The angle, counted from how the bar first lay.
    pub fn angle(self) -> Angle {
        self.0
    }

    /// The rotation of the first lie into the slant, row by row, right-handed
    /// about X: towards 90 the face first at the back comes up, and the face
    /// first up goes to the front.
    pub fn rotation(self) -> [[f64; 3]; 3] {
        about_x(self.0)
    }

    /// How large a bar `size` large as it first lay is as it lies: as long;
    /// as wide and as high as it is seen from there.
    pub(crate) fn size(self, [long, deep, thick]: [f64; 3], shape: BarShape) -> [f64; 3] {
        let [wide, high] = section(deep, thick, shape).seen(self.0.degrees());
        [long, wide, high]
    }

    /// The two faces that are nearest to up, in the order the bar turns
    /// them up.
    pub fn between(self) -> [Face; 2] {
        match self.0.degrees() {
            a if a < 90.0 => [Face::Top, Face::Back],
            a if a < 180.0 => [Face::Back, Face::Bottom],
            a if a < 270.0 => [Face::Bottom, Face::Front],
            _ => [Face::Front, Face::Top],
        }
    }

    /// How the bar lies, in words: "turned to 30°, between the face first up
    /// and the back face". A round bar has no faces to name: "turned to 30°".
    pub fn words(self, shape: BarShape) -> String {
        match shape {
            BarShape::Rectangular => format!("turned to {}, {}", self.0, self.between_words()),
            BarShape::Round => format!("turned to {}", self.0),
        }
    }

    /// Where the bar ends up: "Up: between the face first up and the back
    /// face.", of a round one "Turned to 30°."
    pub(crate) fn ends(self, shape: BarShape) -> String {
        match shape {
            BarShape::Rectangular => format!("Up: {}.", self.between_words()),
            BarShape::Round => format!("Turned to {}.", self.0),
        }
    }

    fn between_words(self) -> String {
        let [one, other] = self.between().map(face);
        format!("between {one} and {other}")
    }

    /// Lays `project` as its bar lies at the slant: the page as long as the
    /// bar and as wide as it is seen, neither scaled nor mirrored, the
    /// material as thick as it stands there, and the bar's own section kept
    /// beside ([`Slanted`]). The part's shapes of this very angle lie on it as
    /// they were found, and the parts as they stand there
    /// ([`super::at_slant`]). No drawn shape does, and none of a face or of
    /// another angle: each is a place on another page.
    pub(crate) fn lay(self, project: &mut Project) {
        let first = crate::views::size_of(project);
        let seen = super::Lying::Slant(self).size_in(project);
        let [long, wide, high] = seen;
        let slanted = Slanted::of(project, self);
        if let Some(bar) = project.base.held.bar_mut() {
            bar.slanted = slanted;
        }
        if let Some(design) = &mut project.design {
            super::at_slant::lay(design, self, first, seen);
            (design.width, design.height, design.scale) = (long, wide, 1.0);
            (design.mirror, design.laid_mirror) = (false, false);
        }
        project.base.thickness = high;
    }
}

/// The section of a bar `deep` across and `thick` high as it first lay.
pub(crate) fn section(deep: f64, thick: f64, shape: BarShape) -> Shape {
    match shape {
        BarShape::Rectangular => Shape::Rectangular { deep, thick },
        BarShape::Round => Shape::Round { diameter: thick },
    }
}

/// The rotation about X by `angle`, right-handed, row by row.
pub(super) fn about_x(angle: Angle) -> [[f64; 3]; 3] {
    let (s, c) = angle.degrees().to_radians().sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

/// A side of a bar in words: on the axis none of its four is an edge.
fn face(face: Face) -> &'static str {
    match face {
        Face::Back => "the back face",
        Face::Front => "the front face",
        face => face.words(),
    }
}
