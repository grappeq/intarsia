//! What is not said of a list that turns the bar to a slant, in words: that
//! what was cut at a slant is not checked against the part where the part's map
//! for it ([`super::slant_maps`]) or how the bar stood there is not at hand,
//! that what is left between the sides goes unsaid, at the quarter angles of
//! such a list too, and that no tabs are held against the stock. The facts beside them are
//! `notCheckedOn` and [`super::Unsaid::HasSlant`].

use crate::timeline::StepRun;
use crate::turn::side_name;

/// What a part says of a list with a slant.
pub const NOT_SAID: &str = "What is left between the sides, what still joins and the tabs held are not said: the list turns the bar to a slant.";

/// What a step with tabs in such a list is told, wherever in it.
pub const OWN_TABS: &str = "Its tabs are not checked: the list turns the bar to a slant.";

/// The same two of a list that is laid from the axis for a step that turns the
/// bar in its cuts, and has no slant.
pub const NOT_SAID_TURNING: &str = "What is left between the sides, what still joins and the tabs held are not said: the list cuts while the bar turns.";
pub const OWN_TABS_TURNING: &str = "Its tabs are not checked: the list cuts while the bar turns.";

/// What a part says of the sides at a slant it was not checked on.
pub const NOT_CHECKED: &str = "What was cut with the bar at a slant is not checked against the part where the part or the bar as seen from there was not at hand or no step there could be made";

/// The most sides named one by one; of more, how many there are.
const MOST_NAMED: usize = 4;

/// The one line of the sides `sides`, by number, at a slant a part was not
/// checked on: None where there are none.
pub(super) fn not_checked(sides: &[usize]) -> Option<String> {
    let named = match sides.len() {
        0 => return None,
        some if some <= MOST_NAMED => sides.iter().map(|&s| side_name(s)).collect::<Vec<_>>().join(", "),
        many => format!("{many} sides"),
    };
    Some(format!("{NOT_CHECKED}: {named}."))
}

/// The steps that cut tabs, by their places in the list.
pub(super) fn tabbed(steps: &[StepRun]) -> Vec<usize> {
    let has_tabs = |went: &StepRun| {
        let part = went.part.as_deref().and_then(|part| part.as_ref().ok());
        went.cuts() && !went.suppressed && part.is_some_and(|built| !built.tabs.is_empty())
    };
    steps.iter().enumerate().filter(|(_, went)| has_tabs(went)).map(|(index, _)| index).collect()
}
