//! The straight pieces of a file, held once however many hold them: the file
//! read back, and each step of the list its own stretch of it. A finishing
//! file has a million, some 100 MB of them.

use std::ops::{Deref, Range};
use std::sync::Arc;

use super::Segment;

/// Segments of a file in order, or a stretch of them, read as a slice. A
/// clone and a stretch hold what they were taken from, and copy none of it.
#[derive(Clone, Default)]
pub struct Segments {
    all: Arc<Vec<Segment>>,
    held: Range<usize>,
}

impl Segments {
    /// Those of these from line `from` of the file up to, and not with,
    /// line `to`. A file is read line by line, so they lie together.
    pub fn of_lines(&self, from: u32, to: u32) -> Segments {
        let before = |line: u32| self.held.start + self.partition_point(|s| s.line < line);
        let start = before(from);
        Segments { all: self.all.clone(), held: start..before(to).max(start) }
    }
}

impl From<Vec<Segment>> for Segments {
    fn from(mut segments: Vec<Segment>) -> Self {
        // As long as they are kept, and no longer grown.
        segments.shrink_to_fit();
        Segments { held: 0..segments.len(), all: Arc::new(segments) }
    }
}

impl FromIterator<Segment> for Segments {
    fn from_iter<I: IntoIterator<Item = Segment>>(segments: I) -> Self {
        segments.into_iter().collect::<Vec<_>>().into()
    }
}

impl Deref for Segments {
    type Target = [Segment];

    fn deref(&self) -> &[Segment] {
        &self.all[self.held.clone()]
    }
}

impl<'a> IntoIterator for &'a Segments {
    type Item = &'a Segment;
    type IntoIter = std::slice::Iter<'a, Segment>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl PartialEq for Segments {
    fn eq(&self, other: &Self) -> bool {
        self[..] == other[..]
    }
}

impl std::fmt::Debug for Segments {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self[..].fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_lines(lines: &[u32]) -> Segments {
        let segment = |(k, line): (usize, &u32)| Segment {
            from: [k as f64, 0.0, 0.0],
            to: [k as f64 + 1.0, 0.0, 0.0],
            rapid: false,
            feed: 600.0,
            tool: 1,
            rpm: 9000,
            line: *line,
            turns: None,
        };
        lines.iter().enumerate().map(segment).collect()
    }

    /// A stretch is what taking each segment by its line gives, an arc's
    /// pieces on one line among them, and copies nothing.
    #[test]
    fn a_stretch_is_the_segments_of_its_lines_and_no_copy() {
        let all = on_lines(&[3, 5, 5, 5, 6, 9, 9, 12]);
        for from in 0..14 {
            for to in (0..14).chain([u32::MAX]) {
                let plain: Vec<Segment> = all.iter().filter(|s| s.line >= from && s.line < to).cloned().collect();
                let stretch = all.of_lines(from, to);
                assert_eq!(stretch[..], plain[..], "{from} to {to}");
                assert!(Arc::ptr_eq(&stretch.all, &all.all));
                // One of a stretch is counted from the file still.
                assert_eq!(stretch.of_lines(5, 9)[..], plain.iter().filter(|s| (5..9).contains(&s.line)).cloned().collect::<Vec<_>>()[..]);
            }
        }
        assert_eq!(all.of_lines(5, 6), on_lines(&[3, 5, 5, 5]).of_lines(4, 12));
        assert!(Segments::default().of_lines(0, 9).is_empty());
    }
}
