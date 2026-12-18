//! The loops of two long tests of `down_to_the_part`, a test a case, so
//! that the cases run side by side. Each case calls the body of the loop
//! it came from, with the same inputs, in the order the loop had.

use super::*;

/// One test a part, in the order of the loop: with each part, the tool
/// sets one tool and two, and with each the allowances 0 and 0.4.
pub(super) mod a_part_is_cleared_down_to_level_by_level_with_nothing_cut_into_it {
    use super::*;

    macro_rules! parts {
        ($($part:ident: $name:literal, $make:expr;)*) => {$(
            mod $part {
                use super::*;

                fn make() -> Vec<Triangle> {
                    $make
                }

                #[test]
                fn one_tool_no_allowance() {
                    a_part_is_cleared_down_to($name, &make(), &["t-six"], 0.0);
                }

                #[test]
                fn one_tool_allowance_0_4() {
                    a_part_is_cleared_down_to($name, &make(), &["t-six"], 0.4);
                }

                #[test]
                fn two_tools_no_allowance() {
                    a_part_is_cleared_down_to($name, &make(), &["t-six", "t-endmill"], 0.0);
                }

                #[test]
                fn two_tools_allowance_0_4() {
                    a_part_is_cleared_down_to($name, &make(), &["t-six", "t-endmill"], 0.4);
                }
            }
        )*};
    }

    parts! {
        plate: "plate", crate::model::fixtures::plate_with_pocket();
        fillet: "fillet", crate::model::fixtures::pocket_with_fillet();
        drafted: "drafted", crate::model::fixtures::drafted_pocket();
        hill: "hill", crate::model::fixtures::hill(30.0, 24);
        two_hollows: "two hollows", two_hollows();
    }
}

/// One test a part and a pattern, in the order of the loop: with each
/// part, rings then rows.
pub(super) mod only_what_is_left_is_cleared_after_a_wide_step {
    use super::*;

    macro_rules! parts {
        ($($part:ident: $name:literal, $make:expr;)*) => {$(
            mod $part {
                use super::*;

                fn make() -> Vec<Triangle> {
                    $make
                }

                #[test]
                fn offset() {
                    only_what_is_left_after_a_wide_step($name, &make(), Pattern::Offset);
                }

                #[test]
                fn raster() {
                    only_what_is_left_after_a_wide_step($name, &make(), Pattern::Raster);
                }
            }
        )*};
    }

    parts! {
        fillet: "fillet", crate::model::fixtures::pocket_with_fillet();
        drafted: "drafted", crate::model::fixtures::drafted_pocket();
        hill: "hill", crate::model::fixtures::hill(30.0, 24);
    }
}
