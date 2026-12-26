//! 主动试调时可选的少改宽高策略。自动开窗与添加应用仍然使用原建议。
use super::{
    evaluate_window_comfort, frame_inside_work_area,
    scoring::{full_visual_score, ideal_position},
    work_area_margins, ComfortError, ComfortInput, ComfortResult, DecisionKind, DisplayConstraints,
    Rect, Size,
};

/// 仅在用户主动要求少改宽高时调用。保持、仅移动以及展示条件已知的结果不变。
pub fn evaluate_window_trial(input: &ComfortInput) -> Result<ComfortResult, ComfortError> {
    let mut result = evaluate_window_comfort(input)?;
    if result.decision == DecisionKind::VisualSuggestionOnly
        && input.display_constraints == DisplayConstraints::Unknown
        && input.preference == Default::default()
    {
        if let Some(frame) = closer_frame(input, result.recommended_frame) {
            result.recommended_frame = frame;
            result.recommended_margins = work_area_margins(frame, input.work_area);
        }
    }
    Ok(result)
}

// 固定另一边，各项满分区间的交集连续。只在旧建议与原尺寸之间找最靠近原尺寸的一点。
fn approach(start: i32, end: i32, full: impl Fn(i32) -> bool) -> i32 {
    let at = |step| start + (end - start).signum() * step;
    let (mut low, mut high) = (0, (end - start).abs());
    while low < high {
        let mid = low + (high - low + 1) / 2;
        if full(at(mid)) {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    at(low)
}

fn closer_frame(input: &ComfortInput, goal: Rect) -> Option<Rect> {
    let current = input.current_frame;
    let area = input.work_area;
    let mut size = Size::of(goal);
    if !frame_inside_work_area(current, area)
        || input
            .app_min_size
            .is_some_and(|min| !min.fits(Size::of(current)))
        || !full_visual_score(size, input)
    {
        return None;
    }
    // 先尽量保住原高度，再少改宽度。两端尺寸都合法，每步都必须保住各项满分。
    size.height = approach(size.height, current.height, |height| {
        full_visual_score(Size { height, ..size }, input)
    });
    size.width = approach(size.width, current.width, |width| {
        full_visual_score(Size { width, ..size }, input)
    });
    if size == Size::of(goal) || size == Size::of(current) {
        return None;
    }

    // 不越过旧建议，也不向相反方向挪。用原算法确认完整外框已经稳定。
    let mut frame = ideal_position(size, area, input.preference);
    let between = |v: i32, a: i32, b: i32| v.clamp(a.min(b), a.max(b));
    frame.x = between(frame.x, current.x, goal.x);
    frame.y = between(frame.y, current.y, goal.y);
    if !frame_inside_work_area(frame, area) {
        return None;
    }
    let again = evaluate_window_comfort(&ComfortInput {
        current_frame: frame,
        ..input.clone()
    })
    .ok()?;
    (again.decision == DecisionKind::KeepOriginal && again.recommended_frame == frame)
        .then_some(frame)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::window_comfort::{EvidenceSufficiency, VerifiedDisplayConstraints};

    fn sample([width, height]: [i32; 2], [x, y, w, h]: [i32; 4], dpi: u32) -> ComfortInput {
        ComfortInput {
            work_area: Rect {
                x: 0,
                y: 0,
                width,
                height,
            },
            current_frame: Rect {
                x,
                y,
                width: w,
                height: h,
            },
            dpi,
            app_min_size: None,
            display_constraints: DisplayConstraints::Unknown,
            preference: Default::default(),
        }
    }

    #[test]
    fn trial_clips_movement_and_stays_visual_on_scaled_screen() {
        // 若直接采用新锚点，y 会从 115 变为 373，超过原建议的 142。
        let mut input = sample([2080, 2080], [382, 115, 1497, 760], 192);
        let base = evaluate_window_comfort(&input).unwrap();
        let result = evaluate_window_trial(&input).unwrap();
        let goal = result.recommended_frame;
        assert_eq!(
            base.recommended_frame,
            Rect {
                height: 1705,
                ..goal
            }
        );
        assert_eq!(
            goal,
            Rect {
                x: 291,
                y: 142,
                width: 1497,
                height: 1096
            }
        );
        assert_eq!(result.decision, DecisionKind::VisualSuggestionOnly);
        assert_eq!(result.evidence, EvidenceSufficiency::InsufficientVisualOnly);
        assert!(result.usable_options.is_empty());
        assert_eq!(
            result.recommended_margins,
            work_area_margins(goal, input.work_area)
        );
        assert!(full_visual_score(Size::of(goal), &input));
        input.current_frame = goal;
        let again = evaluate_window_trial(&input).unwrap();
        assert_eq!(again.decision, DecisionKind::KeepOriginal);
        assert_eq!(again.recommended_frame, goal);
    }

    #[test]
    fn trial_preserves_other_cases_and_falls_back_if_projected_frame_would_move() {
        let same = |t: &ComfortInput| {
            let old = evaluate_window_comfort(t).unwrap();
            assert_eq!(evaluate_window_trial(t).unwrap(), old);
        };
        // #401 常规样本 2969。夹到 (259, 73) 的 613 × 748 会在下一次试调时再挪一次。
        same(&sample([1440, 840], [7, 73, 430, 748], 96));
        // 分项没有全满，即使原宽或原高碰巧能得到相同总分也照旧。
        same(&sample([1080, 1872], [280, 343, 510, 819], 120));
        let mut t = sample([1920, 1040], [747, 28, 525, 878], 96);
        assert_ne!(evaluate_window_trial(&t), evaluate_window_comfort(&t));
        t.preference.prefer_centered_transient = true;
        same(&t);
        t.preference = Default::default();
        let min = Size {
            width: 640,
            height: 480,
        };
        t.app_min_size = Some(min);
        same(&t);
        t.display_constraints = DisplayConstraints::Verified(VerifiedDisplayConstraints {
            min_usable: min,
            max_useful: None,
            preferred_band: None,
            coupled_options: Vec::new(),
        });
        same(&t);
    }
}
