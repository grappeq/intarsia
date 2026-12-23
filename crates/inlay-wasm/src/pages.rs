//! The page of each face of the material, for the page to draw a part's
//! shapes of that face on and to place them on the material: worked out in
//! `inlay_core::turn`; this only says it in JSON.

use inlay_core::project::Project;
use inlay_core::turn::shapes::{is_edge, lie_of};
use inlay_core::turn::{Lie, Lying};
use wasm_bindgen::prelude::*;

/// The page of `face` of the project's material, as `FacePage` JSON:
/// `{ face, width, depth, thickness, rotation }`. `face` is `top`, `bottom`,
/// `front`, `back`, `left` or `right`, as the material first lay.
///
/// - **The top and the bottom** have the drawing's own page: `width` and
///   `depth` the drawing's as placed, `thickness` the project's, `rotation`
///   the first lie's (the identity). A shape of the bottom is kept on it as
///   the material first lay, seen from above through the material.
/// - **An edge** has a page of its own: the material seen from above once
///   the one quarter turn about X or Y that brings that edge up is done
///   from the first lie (about X by 90 the back edge, by 270 the front;
///   about Y by 90 the left edge, by 270 the right). `width` and `depth` the
///   material's as it then lies, X to the right and Y to the back from its
///   lower left corner, `thickness` how thick it is with that edge up (its
///   depth for the front and back edges, its width for the left and right),
///   `rotation` that lie's: row by row, a direction `v` of the material as
///   it first lay is `rotation · v` on the page, Z up.
///
/// `modelFeaturesOfFace` gives a part's shapes of the face on this page. A
/// project with no drawing, whose material has no size, is refused in
/// words; a face by any other name is an internal error.
#[wasm_bindgen(js_name = facePage)]
pub fn face_page(project_json: &str, face: &str) -> Result<String, JsError> {
    page(project_json, face).map_err(|e| JsError::new(&e))
}

/// [`face_page`], its error in words.
pub(crate) fn page(project_json: &str, face: &str) -> Result<String, String> {
    let project: Project = serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    let face = crate::faces::face_named(face)?;
    if project.design.is_none() {
        return Err(format!(
            "The project has no drawing, so the material's size is not known: the page of {} cannot be laid. Bring in a drawing or a part first.",
            face.words()
        ));
    }
    let size = inlay_core::views::size_of(&project);
    // The top and the bottom keep the drawing's page; an edge has its own.
    let lie = if is_edge(face) { lie_of(face).unwrap_or(Lie::FIRST) } else { Lie::FIRST };
    let [width, depth, thickness] = lie.size(size);
    Ok(crate::to_json(&serde_json::json!({
        "face": face,
        "width": width,
        "depth": depth,
        "thickness": thickness,
        "rotation": lie.rotation(),
    })))
}

/// The page of the bar on the 4th axis turned to `angle`, degrees from how it
/// first lay, any angle, as `AnglePage` JSON:
/// `{ angle, width, depth, thickness, rotation }`, each as `facePage` has it
/// with the angle in place of the face: the bar seen from above once it is
/// turned there, X from 0 along it, Y from the edge of the bar as it is seen;
/// `width` as long as the bar, `depth` as wide as it is seen, `thickness` as
/// high; `rotation` whole at 0, 90, 180 and 270 and at no other. The bar's
/// middle is the page's, and turned about it by `rotation` the material as it
/// first lay is as it lies there. `modelFeaturesOfAngle` gives a part's shapes
/// on it.
///
/// Refused in words for material held on the bed and for a project with no
/// drawing; an angle that is no number is an internal error.
#[wasm_bindgen(js_name = anglePage)]
pub fn angle_page(project_json: &str, angle: f64) -> Result<String, JsError> {
    page_at(project_json, angle).map_err(|e| JsError::new(&e))
}

/// [`angle_page`], its error in words.
pub(crate) fn page_at(project_json: &str, angle: f64) -> Result<String, String> {
    let project: Project = serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    let angle = crate::directions::angle_of(angle)?;
    if !project.base.held.on_axis() {
        return Err(crate::directions::ON_THE_BED.into());
    }
    if project.design.is_none() {
        return Err(format!(
            "The project has no drawing, so the bar's size is not known: its page turned to {angle} cannot be laid. Bring in a drawing or a part first."
        ));
    }
    let lying = Lying::at(angle);
    let [width, depth, thickness] = lying.size_in(&project);
    Ok(crate::to_json(&serde_json::json!({
        "angle": angle,
        "width": width,
        "depth": depth,
        "thickness": thickness,
        "rotation": lying.rotation(),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use inlay_core::turn::Face;

    /// Of a face's page, the lie whose page it is: the first lie for the top
    /// and the bottom.
    fn lie_of_page(face: Face) -> Lie {
        if is_edge(face) {
            lie_of(face).unwrap()
        } else {
            Lie::FIRST
        }
    }

    /// The project with turns of the core's tests, its material 70 by 50 by 12.
    fn project() -> serde_json::Value {
        let text = include_str!("../../inlay-core/tests/fixtures/project-v23-turns.json");
        let project = inlay_core::project::project_from_file_json(text).unwrap();
        let mut p = serde_json::to_value(&project).unwrap();
        p["base"]["thickness"] = 12.0.into();
        p["design"]["width"] = 70.0.into();
        p["design"]["height"] = 50.0.into();
        p["design"]["scale"] = 1.0.into();
        p
    }

    fn said(face: &str) -> serde_json::Value {
        serde_json::from_str(&page(&project().to_string(), face).unwrap()).unwrap()
    }

    /// Each face's page: the top and the bottom the drawing's, an edge the
    /// material stood on it, as wide, deep and thick as it then lies; the
    /// rotation of the lie whose page it is.
    #[test]
    fn each_face_says_its_page() {
        for (face, size) in [
            ("top", [70.0, 50.0, 12.0]),
            ("bottom", [70.0, 50.0, 12.0]),
            ("front", [70.0, 12.0, 50.0]),
            ("back", [70.0, 12.0, 50.0]),
            ("left", [12.0, 50.0, 70.0]),
            ("right", [12.0, 50.0, 70.0]),
        ] {
            let s = said(face);
            assert_eq!(s["face"], face);
            assert_eq!([s["width"].as_f64().unwrap(), s["depth"].as_f64().unwrap(), s["thickness"].as_f64().unwrap()], size, "{face}");
            let named = crate::faces::face_named(face).unwrap();
            assert_eq!(s["rotation"], serde_json::json!(lie_of_page(named).rotation()), "{face}");
        }
        // The top and the bottom: the first lie. The front edge: about X by
        // 270, so the front edge (-Y) is up (+Z) and the face first up (+Z)
        // looks to the back (+Y).
        assert_eq!(said("bottom")["rotation"], serde_json::json!([[1, 0, 0], [0, 1, 0], [0, 0, 1]]));
        assert_eq!(said("front")["rotation"], serde_json::json!([[1, 0, 0], [0, 0, 1], [0, -1, 0]]));
        assert_eq!(lie_of_page(Face::Front).up(), Face::Front);
        assert_eq!(lie_of_page(Face::Left).up(), Face::Left);
    }

    /// With no drawing the material's size is not known: refused in words.
    /// A face by another name, and project data that is none, are internal
    /// errors.
    #[test]
    fn with_no_drawing_or_no_face_it_is_refused() {
        let mut p = project();
        p.as_object_mut().unwrap().remove("design");
        assert_eq!(
            page(&p.to_string(), "front").unwrap_err(),
            "The project has no drawing, so the material's size is not known: the page of the front edge cannot be laid. Bring in a drawing or a part first."
        );
        assert!(page(&project().to_string(), "side").unwrap_err().starts_with("Internal error"));
        assert!(page("not json", "top").unwrap_err().starts_with("Internal error"));
    }

    /// Turned to an angle the page is as wide as the bar is seen: of a bar 90
    /// by 44 by 30 at 30 degrees 44 · cos 30 + 30 · sin 30 wide, and as wide as
    /// it is across of a round one. At 90 it is the back edge's.
    #[test]
    fn each_angle_says_its_page() {
        use crate::directions::tests::{project, rectangular, round};
        let said = |p: &serde_json::Value, angle: f64| -> serde_json::Value { serde_json::from_str(&page_at(&p.to_string(), angle).unwrap()).unwrap() };
        let of = |s: &serde_json::Value| ["width", "depth", "thickness"].map(|k| s[k].as_f64().unwrap());
        let s = said(&rectangular(), 390.0);
        let c = 0.75f64.sqrt();
        assert_eq!(s["angle"], 30);
        for (got, want) in of(&s).into_iter().zip([90.0, 44.0 * c + 15.0, 22.0 + 30.0 * c]) {
            assert!((got - want).abs() < 1e-9, "{s}");
        }
        assert!((s["rotation"][2][1].as_f64().unwrap() - 0.5).abs() < 1e-12, "{s}");
        assert_eq!(of(&said(&round(), 30.0)), [90.0, 44.0, 44.0]);
        let (mut quarter, back) = (said(&rectangular(), 90.0), serde_json::from_str::<serde_json::Value>(&page(&rectangular().to_string(), "back").unwrap()).unwrap());
        assert_eq!(quarter["angle"], 90);
        quarter.as_object_mut().unwrap().remove("angle");
        quarter["face"] = "back".into();
        assert_eq!(quarter, back);
        // On the bed, with no drawing, and at no angle.
        assert_eq!(page_at(&project(serde_json::json!({}), [44.0, 30.0]).to_string(), 30.0).unwrap_err(), crate::directions::ON_THE_BED);
        let mut undrawn = rectangular();
        undrawn.as_object_mut().unwrap().remove("design");
        assert!(page_at(&undrawn.to_string(), 30.0).unwrap_err().starts_with("The project has no drawing, so the bar's size is not known"));
        assert!(page_at(&rectangular().to_string(), f64::NAN).unwrap_err().starts_with("Internal error: bad angle"));
    }
}
