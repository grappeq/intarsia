//! The numbers a thread is cut by, whichever way they come: from a size and a fit, or read from a
//! thread drawn on the part. All that lays the passes and all that checks them goes by these.

use super::BarThread;
use crate::drawn_threads::DrawnThread;
use crate::project::Hand;
use crate::screws::{Screw, STEEP};

/// A thread's groove, with what it is cut thinner already in it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Numbers {
    /// The size it has by its name. None of one that is drawn.
    pub(super) screw: Option<Screw>,
    /// From one groove to the next, whichever start that is of.
    pub(super) pitch: f64,
    pub(super) starts: u32,
    /// 1 for a right hand, -1 for a left one.
    pub(super) hand: f64,
    /// Where along the bar the middle of one of its grooves is at the back of the bar as that
    /// first lies.
    pub(super) at: f64,
    /// Across.
    pub(super) root: f64,
    /// Along the bar, between the flanks drawn on to the root.
    pub(super) wide_at_root: f64,
    /// How much further out both flanks are together, across, for each mm between them.
    pub(super) steep: f64,
    /// How much nearer the axis than it is drawn it is cut, root and flanks alike: under 0 for
    /// further out. 0 of one that is not drawn.
    pub(super) nearer: f64,
}

impl Numbers {
    /// By the step's size and fit, on a part that begins at `begins` along the bar.
    pub(super) fn typed(task: &BarThread, begins: f64) -> Numbers {
        let screw = task.screw();
        let hand = if task.hand == Hand::Right { 1.0 } else { -1.0 };
        Numbers { pitch: task.pitch, starts: task.starts, hand, at: begins, root: screw.root(), wide_at_root: screw.wide_at_root(), steep: STEEP, nearer: 0.0, screw: Some(screw) }
    }

    /// Of a thread as it is drawn, cut so much `thinner` across.
    pub(super) fn drawn(thread: &DrawnThread, thinner: f64) -> Numbers {
        let hand = if thread.hand == Hand::Right { 1.0 } else { -1.0 };
        let steep = (thread.crest - thread.root) / (thread.wide_at_crest - thread.wide_at_root);
        Numbers { screw: None, pitch: thread.pitch(), starts: thread.starts, hand, at: thread.at, root: thread.root - thinner, wide_at_root: thread.wide_at_root, steep, nearer: thinner / 2.0 }
    }

    /// From one turn of a groove to its next.
    pub(super) fn lead(&self) -> f64 {
        self.pitch * f64::from(self.starts)
    }

    /// How wide the groove is along the bar where the thread is so thick `across`.
    pub(super) fn wide_at(&self, across: f64) -> f64 {
        self.wide_at_root + (across - self.root) / self.steep
    }

    /// Where the groove is so wide along the bar, across.
    pub(super) fn across_where(&self, wide: f64) -> f64 {
        self.root + (wide - self.wide_at_root) * self.steep
    }
}
