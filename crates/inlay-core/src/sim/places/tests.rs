//! How near a tool passes a place, and how far a bit must stick out for its
//! holder to: by hand where a hand can work it out, and elsewhere against
//! the points of both looked at one by one.

use super::*;

/// The chuck: 50 across about Y 20, Z -8, in to X 15.
const CHUCK: Place = Place { from: f64::NEG_INFINITY, to: 15.0, middle: [20.0, -8.0], radius: 25.0 };
/// The tailstock, 70 across, from X 80 on.
const TAILSTOCK: Place = Place { from: 80.0, to: f64::INFINITY, middle: [20.0, -8.0], radius: 35.0 };

fn near(place: Place, radius: f64, from: P3, to: P3) -> f64 {
    place.nearer(f64::INFINITY, radius, from, to).unwrap()
}

fn is(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-6, "{got} against {want}");
}

#[test]
fn a_tool_beside_the_end_or_over_the_round_passes_as_near_as_by_hand() {
    // Down in front of the jaws: 15 + 3 mm, less its radius of 1.5.
    is(near(CHUCK, 1.5, [18.0, 20.0, 40.0], [18.0, 20.0, -5.0]), 1.5);
    // Over them, its tip at Z 20, 28 over the axis: 3 over the round.
    is(near(CHUCK, 1.5, [0.0, 20.0, 20.0], [60.0, 20.0, 20.0]), 3.0);
    // Along them, 28 from the axis across: 28 - 1.5 - 25.
    is(near(CHUCK, 1.5, [5.0, 48.0, -30.0], [10.0, 48.0, -30.0]), 1.5);
    // Up on the round: 18.5 across and 24 over the axis is 30.3 from it.
    is(near(CHUCK, 1.5, [5.0, 40.0, 16.0], [5.0, 40.0, 16.0]), 18.5f64.hypot(24.0) - 25.0);
    // Past the end and over the round at once, 3 and 4.
    is(near(CHUCK, 2.0, [20.0, 20.0, 21.0], [30.0, 20.0, 21.0]), 5.0);
    is(near(TAILSTOCK, 2.0, [70.0, 20.0, 31.0], [75.0, 20.0, 31.0]), 5.0);
    // Through it, and with no top, under it.
    is(near(CHUCK, 1.5, [30.0, 20.0, 0.0], [10.0, 20.0, 0.0]), 0.0);
    is(near(TAILSTOCK, 1.5, [85.0, 30.0, -90.0], [85.0, 31.0, -90.0]), 0.0);
    // The nearest is in the middle of a move, not at its ends.
    is(near(CHUCK, 1.5, [10.0, -40.0, 20.0], [10.0, 80.0, 20.0]), 3.0);
}

/// Out past the corner of the jaws the round of the tool is reckoned with,
/// not a box round it: 45 degrees off it stands further than either way.
#[test]
fn off_the_corner_of_a_place_the_round_of_the_tool_counts() {
    // From the corner at X 15, Y 45, low enough: 4 and 4 off, less 2.
    is(near(CHUCK, 2.0, [19.0, 49.0, -20.0], [19.0, 49.0, -20.0]), 32f64.sqrt() - 2.0);
}

#[test]
fn a_pass_is_said_only_where_it_is_nearer_than_asked() {
    let at = [18.0, 20.0, -5.0];
    assert!(CHUCK.nearer(1.5, 1.5, at, at).is_none());
    is(CHUCK.nearer(1.6, 1.5, at, at).unwrap(), 1.5);
    is(CHUCK.over(20.0), 3.0);
    is(CHUCK.over(10.0), 0.0);
}

/// Numbers that look like chance and are the same each run.
struct Chance(u64);

impl Chance {
    fn between(&mut self, low: f64, high: f64) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        low + (high - low) * ((self.0 >> 33) as f64 / (1u64 << 31) as f64)
    }

    fn point(&mut self) -> P3 {
        [self.between(0.0, 40.0), self.between(-25.0, 65.0), self.between(-15.0, 45.0)]
    }
}

/// The nearest of the points of the tool's underside, and of the walls over
/// it, along the move, to the place: never nearer than it is, and with
/// points this close no more than `BY_POINTS` off.
fn by_points(place: Place, radius: f64, from: P3, to: P3) -> f64 {
    let mut nearest = f64::INFINITY;
    for step in 0..=200 {
        let [x, y, z] = on(from, to, f64::from(step) / 200.0);
        for turn in 0..90 {
            let a = f64::from(turn) * std::f64::consts::TAU / 90.0;
            for out in 0..=10 {
                let r = radius * f64::from(out) / 10.0;
                let (px, py) = (x + r * a.cos(), y + r * a.sin());
                let past = (place.from - px).max(px - place.to).max(0.0);
                let over = (z - place.middle[1]).max(0.0);
                let round = ((py - place.middle[0]).hypot(over) - place.radius).max(0.0);
                nearest = f64::min(nearest, past.hypot(round));
            }
        }
    }
    nearest
}

const BY_POINTS: f64 = 0.6;

#[test]
fn any_move_passes_as_near_as_its_points_do() {
    let mut chance = Chance(7);
    let (mut clear, mut hits) = (0, 0);
    for k in 0..300 {
        let (from, to) = (chance.point(), chance.point());
        let radius = chance.between(0.5, 6.0);
        let (got, points) = (near(CHUCK, radius, from, to), by_points(CHUCK, radius, from, to));
        assert!(got <= points + 1e-6 && points - got < BY_POINTS, "{k}: {got} against {points}, {radius} {from:?} {to:?}");
        clear += usize::from(got > 0.1);
        hits += usize::from(got < 1e-6);
    }
    assert!(clear > 40 && hits > 40, "{clear} {hits}");
}

fn holder(radius: f64) -> Holder {
    Holder { radius, spindle: None }
}

#[test]
fn a_holder_over_a_place_asks_what_is_worked_out_by_hand() {
    let out = |holder: Holder, shank: f64, from: P3, to: P3| {
        let each = over_a_bit(holder, shank).into_iter().flatten().filter_map(|one| TAILSTOCK.least_out(2.0, one, from, to, 0.0));
        each.fold(None, |most: Option<f64>, one| Some(most.map_or(one, |most| most.max(one))))
    };
    // The tip 12 below the top of the tailstock's round, at Z 27, and 10 mm
    // before it: the holder reaches over it, and must be 2 over it.
    let at = |x: f64, z: f64| [x, 20.0, z];
    is(out(holder(12.5), 3.0, at(70.0, 40.0), at(70.0, 15.0)).unwrap(), 14.0);
    // Only just over it: the same.
    is(out(holder(10.0), 3.0, at(70.0, 15.0), at(70.0, 15.0)).unwrap(), 14.0);
    // 1 short of it: the rest of the 2 kept is kept upward.
    is(out(holder(9.0), 3.0, at(70.0, 15.0), at(70.0, 15.0)).unwrap(), 12.0 + 3f64.sqrt());
    // 2 short of it nothing is asked.
    assert_eq!(out(holder(8.0), 3.0, at(70.0, 15.0), at(70.0, 15.0)), None);
    // A shank wider than the holder is what must pass.
    is(out(holder(8.0), 25.0, at(70.0, 15.0), at(70.0, 15.0)).unwrap(), 14.0);
    // Down in a slant away from it, 20 along and 10 down: over it still at
    // X 67.5, Z 20, and d further on the end asks 7 + sqrt(4 - d^2) + d / 2,
    // the most of which is 7 + sqrt(5).
    is(out(holder(12.5), 3.0, at(77.5, 25.0), at(57.5, 15.0)).unwrap(), 7.0 + 5f64.sqrt());
    // A spindle 8 over the holder's underside, said only past what is asked.
    let spindle = Holder { radius: 5.0, spindle: Some((8.0, 30.0)) };
    is(out(spindle, 3.0, at(60.0, 15.0), at(60.0, 15.0)).unwrap(), 6.0);
    assert_eq!(TAILSTOCK.least_out(2.0, (30.0, 8.0), at(60.0, 15.0), at(60.0, 15.0), 6.5), None);
    // High over it a bit that sticks out nothing passes.
    assert_eq!(out(holder(12.5), 3.0, at(90.0, 30.0), at(90.0, 30.0)), None);
}

/// As far out as is asked, the holder keeps what is kept, and a little less
/// far it does not.
#[test]
fn what_a_holder_asks_is_enough_and_no_more_than_that() {
    let mut chance = Chance(11);
    let mut asked = 0;
    for k in 0..400 {
        let (from, to) = (chance.point(), chance.point());
        let radius = chance.between(4.0, 15.0);
        let up = |by: f64| {
            let lift = |p: P3| [p[0], p[1], p[2] + by];
            near(CHUCK, radius, lift(from), lift(to))
        };
        match CHUCK.least_out(2.0, (radius, 0.0), from, to, 0.0) {
            Some(least) => {
                asked += 1;
                assert!(up(least) >= 2.0 - SAME - 1e-6, "{k}: {}", up(least));
                assert!(up(least - 0.01) < 2.0, "{k}: {}", up(least - 0.01));
            }
            None => assert!(up(0.0) >= 2.0 - SAME - 1e-6, "{k}: {}", up(0.0)),
        }
    }
    assert!(asked > 150, "{asked}");
}

/// However little is kept, a holder that would hit a place is asked to be
/// out of it, and is then: the clearance it keeps is more than nothing.
#[test]
fn a_holder_that_would_hit_is_asked_out_however_little_is_kept() {
    let mut chance = Chance(23);
    let mut asked = 0;
    for k in 0..300 {
        let (from, to) = (chance.point(), chance.point());
        let radius = chance.between(4.0, 15.0);
        let keep = [0.002, 0.001, 0.0004][k % 3];
        let up = |by: f64| near(CHUCK, radius, [from[0], from[1], from[2] + by], [to[0], to[1], to[2] + by]);
        match CHUCK.least_out(keep, (radius, 0.0), from, to, 0.0) {
            Some(least) => {
                asked += 1;
                assert!(up(least) >= keep / 2.0 - 1e-6, "{k}: {}", up(least));
            }
            None => assert!(up(0.0) >= keep / 2.0 - 1e-6, "{k}: {}", up(0.0)),
        }
    }
    assert!(asked > 80, "{asked}");
}
