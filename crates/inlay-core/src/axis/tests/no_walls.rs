//! A test whose subject no file reaches now that what holds a bar is a wall
//! ([`crate::axis::wall`]) asks for the walls to be left out while it runs:
//!
//! - what is said of a chuck as wide and as high as it is, of the bar in its
//!   jaws, and of how far a bit sticks out over it. These checks stand behind
//!   the wall as they were, and are held here to what they said before it;
//! - what is read of a cut at a slant by a list whose facing there is of the
//!   whole bar, the only one there is, which goes past both ends of it.
//!
//! Only a test can: outside of them the walls always stand.

use std::cell::Cell;

thread_local!(static LEFT_OUT: Cell<bool> = const { Cell::new(false) });

/// As it was before, once it is let go of.
pub(crate) struct Before(bool);

impl Drop for Before {
    fn drop(&mut self) {
        LEFT_OUT.set(self.0);
    }
}

/// Leaves the walls out on this thread for as long as what it gives is held.
#[must_use]
pub(crate) fn no_walls() -> Before {
    Before(LEFT_OUT.replace(true))
}

/// What `made` gives with the walls standing, among what leaves them out.
pub(crate) fn with_walls<T>(made: impl FnOnce() -> T) -> T {
    let _before = Before(LEFT_OUT.replace(false));
    made()
}

pub(crate) fn left_out() -> bool {
    LEFT_OUT.get()
}

/// It is of the thread and of the time it is held, and no longer.
#[test]
fn the_walls_stand_again_after_a_test_that_leaves_them_out() {
    assert!(!left_out());
    {
        let _open = no_walls();
        assert!(left_out() && !with_walls(left_out) && left_out());
        assert!(!std::thread::spawn(left_out).join().unwrap());
    }
    assert!(!left_out());
}
