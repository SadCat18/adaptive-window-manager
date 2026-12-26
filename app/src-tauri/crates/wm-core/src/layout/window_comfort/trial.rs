//! 主动试调时可选的少改宽高策略。自动开窗与添加应用仍然使用原建议。
use super::{
    evaluate_window_comfort, frame_inside_work_area,
    scoring::{full_visual_score, ideal_position, visual_scores},
    work_area_margins, ComfortError, ComfortInput, ComfortResult, DecisionKind, DisplayConstraints,
    Rect, Size,
};
use crate::window_write::{classify_readback, ReadbackVerdict};

/// 用于主动试调和只读对照。只细化起点在工作区内、符合应用下限的改尺寸建议。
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

// 固定另一边，各项分数不降的区间交集连续。只在旧建议与原尺寸之间找最靠近原尺寸的一点。
fn approach(start: i32, end: i32, accepts: impl Fn(i32) -> bool) -> i32 {
    let at = |step| start + (end - start).signum() * step;
    let (mut low, mut high) = (0, (end - start).abs());
    while low < high {
        let mid = low + (high - low + 1) / 2;
        if accepts(at(mid)) {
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
    if !frame_inside_work_area(current, area)
        || input
            .app_min_size
            .is_some_and(|min| !min.fits(Size::of(current)))
    {
        return None;
    }
    // 优先保留已有的少改结果。只有没找到稳定方案才单独尝试保宽。
    if let Some(frame) = full_score_frame(input, goal) {
        return Some(frame);
    }
    if current.width <= goal.width {
        return None;
    }
    let size = Size::of(goal);
    let bias = input.preference.density_bias;
    let scores = |s| visual_scores(s, Size::of(area), input.dpi, bias);
    let floor = scores(size);
    let at = |width| {
        let x = ideal_position(Size { width, ..size }, area, input.preference).x;
        Rect { x, width, ..goal }
    };
    // 起点合规且原建议改了尺寸，因此原建议已居中。居中放宽时，左边只向左、右边只向右。
    let left = goal.x.min(current.x);
    let right = (goal.x + goal.width).max(current.x + current.width);
    let width = approach(goal.width, current.width, |w| {
        let frame = at(w);
        frame.x >= left
            && frame.x + w <= right
            && scores(Size::of(frame))
                .into_iter()
                .zip(floor)
                .all(|(s, min)| s >= min)
    });
    let frame = at(width);
    if width == goal.width
        || Size::of(frame) == Size::of(current)
        || classify_readback(current, frame) == ReadbackVerdict::WithinTolerance
    {
        return None;
    }
    stable_frame(input, frame)
}

fn full_score_frame(input: &ComfortInput, goal: Rect) -> Option<Rect> {
    let current = input.current_frame;
    let area = input.work_area;
    let mut size = Size::of(goal);
    if !full_visual_score(size, input) {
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
    stable_frame(input, frame)
}

fn stable_frame(input: &ComfortInput, frame: Rect) -> Option<Rect> {
    if !frame_inside_work_area(frame, input.work_area) {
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
    fn preserve_width_stops_at_the_edge_or_first_weaker_score() {
        // 全留原宽会在 1233 时多挪左边一像素。只保留能通过检查的部分，避免退回 690。
        for (mut input, left, width) in [
            (sample([1256, 2292], [12, 52, 1232, 1925], 144), 12, 1232),
            (sample([1256, 2292], [12, 52, 1233, 1925], 144), 12, 1232),
            // 1524 会降低有效宽度分，即使总分仍有改善也不换。
            (sample([2160, 3792], [108, 284, 1944, 3223], 96), 318, 1523),
        ] {
            let base = evaluate_window_comfort(&input).unwrap().recommended_frame;
            let trial = evaluate_window_trial(&input).unwrap();
            let expected = Rect {
                x: left,
                width,
                ..base
            };
            assert_eq!(trial.recommended_frame, expected);
            assert_eq!(trial.evidence, EvidenceSufficiency::InsufficientVisualOnly);
            input.current_frame = expected;
            assert_eq!(
                evaluate_window_trial(&input).unwrap().decision,
                DecisionKind::KeepOriginal
            );
        }
    }

    #[test]
    fn trial_preserves_other_cases_and_falls_back_if_projected_frame_would_move() {
        let same = |t: &ComfortInput| {
            let old = evaluate_window_comfort(t).unwrap();
            assert_eq!(evaluate_window_trial(t).unwrap(), old);
        };
        // #401 常规样本 2969。夹到 (259, 73) 的 613 × 748 会在下一次试调时再挪一次。
        same(&sample([1440, 840], [7, 73, 430, 748], 96));
        // 原建议需要加宽，分项未满时即使总分相同也照旧。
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
