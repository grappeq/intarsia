//! Which points of a level row are inside a region, for a grid filled cell
//! by cell: the region's outline is walked once a row, not once a cell.

use super::Region;

#[cfg(test)]
mod tests;

/// The level `y` through a region: where its sides cross it.
pub struct Row {
    /// How far along each crossing is, lowest first.
    crossings: Vec<f64>,
}

impl Row {
    pub fn of(region: &Region, y: f64) -> Row {
        let mut crossings = Vec::new();
        for ring in region.rings() {
            for (i, a) in ring.iter().enumerate() {
                let b = ring[(i + 1) % ring.len()];
                // To the letter as `Region::contains` has it, so that no
                // point beside a side is judged another way here.
                if (a[1] > y) != (b[1] > y) {
                    let x = a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                    // No point is short of a crossing that is no number.
                    if !x.is_nan() {
                        crossings.push(x);
                    }
                }
            }
        }
        crossings.sort_unstable_by(f64::total_cmp);
        Row { crossings }
    }

    /// What `Region::contains` says of the point `x` along the row: inside
    /// where the crossings past it are odd in number.
    pub fn contains(&self, x: f64) -> bool {
        let past = self.crossings.len() - self.crossings.partition_point(|&at| !(x < at));
        past % 2 == 1
    }
}
