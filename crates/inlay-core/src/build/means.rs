//! What a step that turns the bar in its cuts means to do to it that would be a
//! fault of any other: how thin it leaves the bar and where. The run of its file asks
//! the stock by it (`timeline::cut_through`, [`crate::around::run_meaning`]). It is
//! said by the step as it is built, from where the part itself begins and ends.

/// See the module. Nothing of it for every other step. Places are mm along the bar
/// from its low end.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Means {
    /// Where the mill's middle may be with its tip at the axis: past the part at a
    /// free end, and in the slot of a cut right through.
    pub to_the_axis: Option<[f64; 2]>,
    /// Where it cuts the bar in two. Not past a free end, where the step turns away
    /// all the bar there is: what it left standing there would be cut off.
    pub through: Option<[f64; 2]>,
    /// What it is to leave between the part and the rest of the bar.
    pub neck: Option<Neck>,
}

/// A neck that was asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Neck {
    /// Where it is, and how thick it is to be, mm across.
    pub from: f64,
    pub to: f64,
    pub across: f64,
}
