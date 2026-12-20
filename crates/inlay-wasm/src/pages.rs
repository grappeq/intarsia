//! The page of each face of the material, for the page to draw a part's
//! shapes of that face on and to place them on the material: worked out in
//! `inlay_core::turn`; this only says it in JSON.

use inlay_core::project::Project;
use inlay_core::turn::shapes::{is_edge, lie_of};
use inlay_core::turn::Lie;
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
}
