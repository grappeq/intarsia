//! How a thread ends: whole up to a free end, through a chamfer and into a relief groove, and by a
//! shoulder or in the middle of a peg as far as the V comes. Nothing of the part beside it is cut.

use super::super::turning_tasks::lathe;
use super::measured::M6;
use super::*;

/// How far out a part turned to `profile` reaches, the greater at a step.
fn out(profile: &[[f64; 2]], x: f64) -> f64 {
    let on = |w: &[[f64; 2]]| {
        let share = if w[1][0] > w[0][0] { (x - w[0][0]) / (w[1][0] - w[0][0]) } else { 1.0 };
        (w[0][1] + (w[1][1] - w[0][1]) * share).max(if share <= 0.0 { w[0][1] } else { 0.0 })
    };
    profile.windows(2).filter(|w| (w[0][0]..=w[1][0]).contains(&x)).map(on).fold(0.0, f64::max)
}

/// Asserts that nothing of the part is cut from one place to another, all round.
fn untouched(cut: &Cut, profile: &[[f64; 2]], [from, to]: [f64; 2]) {
    for i in 0..=((to - from) / 0.02) as usize {
        let x = from + 0.02 * i as f64;
        for k in 0..36 {
            let (is, was) = (cut.stands(x, f64::from(k) / 36.0, out(profile, x)), out(profile, x));
            assert!(is > was - 0.0015, "{} into the part at {x}", was - is);
        }
    }
}

/// The thread is whole from one place to another: M6, and what is not of the peg as it was.
fn whole(cut: &Cut, profile: &[[f64; 2]], along: [f64; 2]) {
    let [deep, stays] = M6.off(cut, along, |x| out(profile, x));
    assert!(deep < 0.003 && stays < 0.0085, "{deep} too deep, {stays} stays");
}

/// The place in "The thread is not whole from a to b mm".
fn not_whole(file: &Built) -> Vec<[f64; 2]> {
    file.warnings.iter().filter_map(|line| line.strip_prefix("The thread is not whole from ")).map(|line| {
        let words: Vec<&str> = line.split(' ').collect();
        assert!(line.ends_with(" mm: what stands beside it keeps \"v\" up there.") || line.contains("on a shank"), "{line}");
        [words[0], words[2]].map(|word| word.parse().unwrap())
    }).collect()
}

const PEG: f64 = 2.97;

/// Right off the end of a bar that is held by nothing there, and off the low end over a thin stem.
#[test]
fn free_ends() {
    let profile = [[0.0, 1.5], [5.0, 1.5], [5.0, PEG], [12.0, PEG]];
    let mut scene = in_a(Far::Free, 12.0, &profile, thread(5.0, 12.0, |_| ()));
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    let (file, cut) = cut(&scene);
    whole(&cut, &profile, [5.0, 12.0]);
    untouched(&cut, &profile, [0.0, 4.99]);
    assert_eq!(not_whole(&file), [[0.0; 2]; 0]);
}

/// The first turn is as thin as the others: a chamfer does not hold up the V. Of 45° and of 30°, at
/// both ends, and round like a dome.
#[test]
fn through_a_chamfer() {
    let dome: Vec<[f64; 2]> = (0..=30).map(|i| f64::from(i) / 30.0 * std::f64::consts::FRAC_PI_2).map(|a| [8.0 + PEG * a.sin(), PEG * a.cos()]).collect();
    let domed: Vec<[f64; 2]> = [[0.0, 2.2], [0.77, PEG]].into_iter().chain(dome).collect();
    let steep = vec![[0.0, 2.0], [0.97, PEG], [8.0, PEG], [9.7, 2.0]];
    for (profile, to) in [(steep, 8.0), (domed, 8.2)] {
        let from = profile[1][0];
        let end = profile[profile.len() - 1][0];
        let mut scene = in_a(Far::Free, 6.0, &profile, thread(from, to, |_| ()));
        scene.p.steps.insert(0, lathe("turned", |_| ()));
        let (file, cut) = cut(&scene);
        whole(&cut, &profile, [0.0, end - 0.8]);
        assert_eq!(not_whole(&file), [[0.0; 2]; 0]);
    }
}

/// Into a groove down to the root and wide enough, before a shoulder.
#[test]
fn into_a_relief_groove() {
    let profile = [[0.0, PEG], [7.0, PEG], [7.0, 2.3], [11.0, 2.3], [11.0, 5.0], [15.0, 5.0]];
    let mut scene = in_a(Far::Tailstock, 10.0, &profile, thread(0.0, 7.0, |_| ()));
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    let (file, cut) = cut(&scene);
    whole(&cut, &profile, [0.0, 7.0]);
    untouched(&cut, &profile, [7.01, 15.0]);
    assert_eq!(not_whole(&file), [[0.0; 2]; 0]);
}

/// The shoulder stands 2.03 over the peg: 2.65 over the root the V is 1.55 wide to a side.
#[test]
fn by_a_shoulder() {
    let profile = [[0.0, PEG], [8.0, PEG], [8.0, 5.0], [12.0, 5.0]];
    let mut scene = in_a(Far::Tailstock, 10.0, &profile, thread(0.0, 8.0, |_| ()));
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    let (file, cut) = cut(&scene);
    let [[from, to]] = not_whole(&file)[..] else { panic!("{:?}", file.warnings) };
    assert!(to == 8.0 && (5.9..6.1).contains(&from), "{from}");
    whole(&cut, &profile, [0.0, from - 0.02]);
    untouched(&cut, &profile, [8.0, 12.0]);
    // And up to the shoulder the thread's own is all that is taken.
    assert!(M6.off(&cut, [0.0, 8.0], |x| out(&profile, x))[0] < 0.006);
}

/// A shank of 6 mm from 2 over the tip on meets the shoulder long before the V does.
#[test]
fn a_shank_wider_than_the_v_keeps_off_a_shoulder() {
    let profile = [[0.0, PEG], [8.0, PEG], [8.0, 5.0], [12.0, 5.0]];
    let mut scene = in_a(Far::Tailstock, 10.0, &profile, thread(0.0, 8.0, |task| task.tool_id = Some("on a shank".into())));
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    turned_wider(&mut scene);
    let (file, cut) = cut(&scene);
    let [[from, _]] = not_whole(&file)[..] else { panic!("{:?}", file.warnings) };
    assert!((4.4..4.7).contains(&from), "{from}");
    // Of the shank: where it is over the shoulder it is no lower than that.
    for m in super::super::lathe_roughed::moves_of(&scene.p, &file, crate::axis::module_of(&scene.p).a_sign).iter().filter(|m| !m.rapid) {
        for [x, _, low] in [m.stroke.from, m.stroke.to] {
            assert!(x - LOW + 3.0 < 8.0 || low + 2.0 >= 5.0, "{x} {low}");
        }
    }
    whole(&cut, &profile, [0.0, from - 0.02]);
}

/// In the middle of a peg nothing past either end is cut, however the bar lies.
#[test]
fn in_the_middle_of_a_peg() {
    let profile = [[0.0, PEG], [14.0, PEG]];
    let (file, cut) = cut(&in_a(Far::Tailstock, 5.94, &profile, thread(3.0, 11.0, |_| ())));
    let [[a, b], [c, d]] = not_whole(&file)[..] else { panic!("{:?}", file.warnings) };
    assert!(a == 3.0 && d == 11.0 && (0.7..1.0).contains(&(b - a)) && (0.7..1.0).contains(&(d - c)), "{:?}", file.warnings);
    whole(&cut, &profile, [b + 0.01, c - 0.01]);
    untouched(&cut, &profile, [0.0, 2.99]);
    untouched(&cut, &profile, [11.01, 14.0]);
}

/// A thinner pin past the peg, no chamfer: it falls to the root at its own end, and is not the
/// thread's.
#[test]
fn a_pin_past_the_peg_is_not_cut() {
    let profile = [[0.0, PEG], [8.0, PEG], [8.0, 2.7], [10.0, 2.7]];
    let mut scene = in_a(Far::Free, 6.0, &profile, thread(0.0, 8.0, |_| ()));
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    let (file, cut) = cut(&scene);
    untouched(&cut, &profile, [8.01, 10.0]);
    assert_eq!(not_whole(&file).len(), 1);
}

/// Nor is a cone: it falls to the root over more than three pitches.
#[test]
fn a_cone_past_the_peg_is_not_cut() {
    let profile = [[0.0, PEG], [8.0, PEG], [20.0, 1.0]];
    let mut scene = in_a(Far::Free, 6.0, &profile, thread(0.0, 8.0, |_| ()));
    scene.p.steps.insert(0, lathe("turned", |_| ()));
    let (file, cut) = cut(&scene);
    untouched(&cut, &profile, [8.05, 20.0]);
    assert_eq!(not_whole(&file).len(), 1);
}

/// A flat along the peg, and a hole across it: the V goes over them as if they were not there.
#[test]
fn over_a_flat_of_the_peg() {
    // A third of the turn is flattened by 1 mm, at no quarter of the turn.
    let part: Vec<Triangle> = turned(&[[0.0, PEG], [10.0, PEG]], 120).into_iter().map(|t| t.map(|[x, y, z]| {
        let (sin, cos) = 0.7f64.sin_cos();
        let up = (y * cos + z * sin).min(PEG - 1.0);
        let beside = z * cos - y * sin;
        [x, up * cos - beside * sin, up * sin + beside * cos]
    })).collect();
    let scene = of_the(part, Far::Tailstock, 5.94, thread(0.0, 10.0, |_| ()));
    let (file, cut) = cut(&scene);
    assert!(M6.off(&cut, [0.0, 10.0], |_| PEG).iter().all(|off| *off < 0.0085));
    assert_eq!(file.warnings, [""; 0]);
}

/// No rapid goes through what stands: over the bar's skin all the way, or straight up and down where
/// the file has cut. Held against the bar as the file's own moves leave it.
fn keep_clear(tool: &str, from: f64) {
    let profile = [[0.0, PEG], [14.0, PEG]];
    let scene = in_a(Far::Tailstock, 5.94, &profile, thread(from, 11.0, |task| (task.tool_id, task.starts) = (Some(tool.into()), 2)));
    let file = file_of(&scene).unwrap();
    let moves = super::super::lathe_roughed::moves_of(&scene.p, &file, crate::axis::module_of(&scene.p).a_sign);
    let tools = std::collections::HashMap::from([(file.program.tools[0].number, scene.p.tools.iter().find(|one| one.id == tool).unwrap().clone())]);
    let ran = |moves: &[crate::around::RoundMove]| {
        let mut bar = crate::around::Around::uncut(crate::views::Shape::Round { diameter: 5.94 }, 100.0, 0.1);
        crate::around::run_meaning(&mut bar.cutting(), moves, &tools, 1800.0, None, Some([0.0, f64::INFINITY])).problems
    };
    assert_eq!(ran(&moves), []);
    assert!(moves.iter().filter(|m| m.rapid && m.stroke.from[0] != m.stroke.to[0]).all(|m| m.stroke.from[2].min(m.stroke.to[2]) > PEG));
    // As rapids the cuts themselves are found.
    let planted: Vec<_> = moves.iter().map(|m| crate::around::RoundMove { rapid: true, ..*m }).collect();
    assert!(!ran(&planted).is_empty());
}

#[test]
fn rapids_keep_clear_of_the_bar() {
    keep_clear("v", 3.0);
}

#[test]
fn rapids_of_a_sharp_v_keep_clear_of_the_bar() {
    keep_clear("sharp", 0.0);
}
