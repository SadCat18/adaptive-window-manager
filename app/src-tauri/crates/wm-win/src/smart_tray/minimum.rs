//! 拖动下限只排除目标，不生成或修改建议，也不用于认可尺寸。
#[cfg(windows)]
mod native;
#[cfg(windows)]
pub(super) use native::{allows, display_matches};

use wm_core::frame_geometry::Rect;

const UNKNOWN: &str = "无法核实应用的尺寸下限，未调整。";

pub(super) fn requested(enabled: bool, before: Rect, goal: Rect) -> bool {
    enabled && (goal.width < before.width || goal.height < before.height)
}

// 两边都是同一缩放下的物理外框。系统预填值没有提供独立于系统的应用线索。
fn accepts(
    current: Rect,
    goal: Rect,
    system: [i32; 2],
    minimum: [i32; 2],
    maximum: [i32; 2],
) -> Result<bool, &'static str> {
    let current = [current.width, current.height];
    let goal = [goal.width, goal.height];
    for i in 0..2 {
        if minimum[i] < system[i] || minimum[i] > current[i] || maximum[i] < current[i].max(goal[i])
        {
            return Err(UNKNOWN);
        }
    }
    Ok(!(0..2).any(|i| minimum[i] > system[i] && goal[i] < minimum[i]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wm_core::frame_geometry::{outer_for_visible, FrameMargins};

    const CURRENT: Rect = Rect {
        x: -900,
        y: 32,
        width: 900,
        height: 720,
    };
    const SYSTEM: [i32; 2] = [136, 39];
    const MAX: [i32; 2] = [1920, 1080];

    #[test]
    fn ask_only_when_opted_in_and_at_least_one_axis_shrinks() {
        let larger = Rect {
            width: 920,
            height: 740,
            ..CURRENT
        };
        let narrower = Rect {
            width: 899,
            ..larger
        };
        assert!(!requested(false, CURRENT, narrower));
        assert!(!requested(true, CURRENT, CURRENT));
        assert!(!requested(true, CURRENT, Rect { x: -860, ..CURRENT }));
        assert!(!requested(true, CURRENT, larger));
        assert!(requested(true, CURRENT, narrower));
        assert!(requested(
            true,
            CURRENT,
            Rect {
                height: 719,
                ..larger
            }
        ));
    }

    #[test]
    fn compare_both_axes_of_outer_bounds_including_exact_limit() {
        let goal = outer_for_visible(
            Rect {
                width: 724,
                height: 580,
                ..CURRENT
            },
            FrameMargins {
                left: 5,
                top: 0,
                right: 7,
                bottom: 8,
            },
        )
        .unwrap();
        let permits = |minimum| accepts(CURRENT, goal, SYSTEM, minimum, MAX);
        assert_eq!(permits(SYSTEM), Ok(true));
        assert_eq!(permits([736, 588]), Ok(true));
        assert_eq!(permits([737, 39]), Ok(false));
        assert_eq!(permits([136, 589]), Ok(false));
        assert_eq!(permits([737, 589]), Ok(false));
        assert_eq!(permits([135, 589]), Err(UNKNOWN));
        assert_eq!(permits([737, 721]), Err(UNKNOWN));
        assert_eq!(
            accepts(CURRENT, goal, SYSTEM, [737, 588], [736, 720]),
            Err(UNKNOWN)
        );
    }
}
