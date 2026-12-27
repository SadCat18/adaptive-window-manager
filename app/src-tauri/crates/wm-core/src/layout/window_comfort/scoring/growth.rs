//! 仅凭外框且有满分参考时，越接近保持区，越少继续放大。

use super::super::trial::{approach, closer_full_frame};
use super::{
    balanced_position, choose_position, full_visual_score, logical_to_px, score_size,
    work_area_margins, CandidateSize, ComfortInput, Rect, Size, EDGE_CRAMP_DIPS, MIN_MOVE_DIPS,
    MIN_SIZE_GAIN,
};
use crate::window_write::READBACK_TOLERANCE_PX;

pub(super) fn ease(
    input: &ComfortInput,
    start: Size,
    candidates: &[CandidateSize],
    base: Rect,
    goal: Rect,
) -> Rect {
    // 同分时可能随一像素切换目标。只在所有满分档位都要放大两边时减量，
    // 越靠近只改一边、缩小或切档的边界，越接近原方案。
    let room = candidates
        .iter()
        .map(|c| c.size)
        .filter(|&s| full_visual_score(s, input))
        .map(|s| (s.width - start.width).min(s.height - start.height))
        .min()
        .unwrap_or(0);
    if room <= 0 {
        return goal;
    }

    let area = input.work_area;
    let current = input.current_frame;
    let origin = Rect {
        x: current.x.clamp(area.x, area.x + area.width - start.width),
        y: current.y.clamp(area.y, area.y + area.height - start.height),
        width: start.width,
        height: start.height,
    };
    // 前半段共同接近少改方案，后半段才走向各自的目标。起点未满分，第一段必有长度。
    let middle = closer_full_frame(input, origin, base);
    let length = (middle.width - start.width).max(middle.height - start.height);

    let at = |from: Rect, to: Rect, step: i64| {
        let n = i64::from(length);
        let lerp = |a: i32, b: i32| {
            let d = i64::from(b) - i64::from(a);
            a + ((d * step + d.signum() * n / 2) / n) as i32
        };
        Rect {
            x: lerp(from.x, to.x),
            y: lerp(from.y, to.y),
            width: lerp(from.width, to.width),
            height: lerp(from.height, to.height),
        }
    };

    // 外观参考不随起点变化。合法中间点复算时自己就是最近项，距满分不到一次触发量即可停住。
    let score = |frame| {
        score_size(
            Size::of(frame),
            Size::of(area),
            input.dpi,
            None,
            input.preference,
        )
    };
    let full = score(base);
    let stable = |frame| full - score(frame) < MIN_SIZE_GAIN;
    let first = approach(length, 0, |step| stable(at(origin, middle, step.into())));
    // 进入保持区后再走同样远。两轴共同的放大余量不足时，逐渐恢复原目标。
    let advance = 2 * i64::from(first.max(length - room.saturating_mul(2)));

    // 不足以单独触发回写的微调，直接采用进入保持区时的原有位置规则。
    let progress = advance - i64::from(READBACK_TOLERANCE_PX);
    let kept = || choose_position(input, Size::of(at(origin, middle, first.into())));
    if progress <= 0 {
        return kept();
    }

    let (mut frame, anchor) = if advance < i64::from(length) {
        let anchor = movement_anchor(input, origin, middle, length, progress, stable);
        // 让位置先于尺寸靠近共同目标，给贴边窗口留出沿边移动、再向内移动的余量。
        let drift = (progress * 2).min(i64::from(length));
        let position = at(anchor, middle, drift);
        let frame = Rect {
            x: position.x,
            y: position.y,
            ..at(origin, middle, advance)
        };
        (frame, Some(anchor))
    } else {
        // 离开共同目标后，保留少改方案已经核实的移动范围。
        (at(middle, goal, advance - i64::from(length)), None)
    };
    // 逻辑像素取整可能让比例分暂时回落，退回搜索时已核实的点。
    if !stable(frame) {
        frame = kept();
    }
    settle_position(input, anchor, frame)
}

fn movement_anchor(
    input: &ComfortInput,
    origin: Rect,
    middle: Rect,
    length: i32,
    progress: i64,
    stable: impl Fn(Rect) -> bool,
) -> Rect {
    // 若只放大变化较多的一轴就能停住，用该边界判定贴边和仅平移。
    // 这样固定位置逐像素改变宽度时，右侧留白不会随起点穿过贴边线。
    let along_axis = |step| {
        if middle.width - origin.width == length {
            Rect {
                width: origin.width + step,
                ..origin
            }
        } else {
            Rect {
                height: origin.height + step,
                ..origin
            }
        }
    };
    let reference = if stable(along_axis(length)) {
        along_axis(approach(length, 0, |step| stable(along_axis(step))))
    } else {
        origin
    };
    let mut anchor = choose_position(input, Size::of(reference));
    if anchor.x == reference.x && anchor.y == reference.y {
        return anchor;
    }

    // 两轴需移动的距离接近时，让另一轴也逐渐靠近，避免突然从横移切换到纵移。
    let near = balanced_position(reference, input.work_area);
    let dx = near.x - reference.x;
    let dy = near.y - reference.y;
    let band = logical_to_px(MIN_MOVE_DIPS, input.dpi);
    let delta = (dx.abs() - dy.abs()).abs();
    if delta < band {
        let extra = (i64::from(dx.abs().min(dy.abs())) * i64::from(band - delta).min(progress)
            / i64::from(band)) as i32;
        if anchor.x == reference.x {
            anchor.x += extra * dx.signum();
        }
        if anchor.y == reference.y {
            anchor.y += extra * dy.signum();
        }
    }
    anchor
}

fn settle_position(input: &ComfortInput, anchor: Option<Rect>, frame: Rect) -> Rect {
    // 最近的一轴回到稳定范围即停。贴边时先沿边平移，另一轴稳定后再离开边缘。
    let area = input.work_area;
    let center = balanced_position(frame, area);
    let limit = logical_to_px(MIN_MOVE_DIPS, input.dpi) - 1;
    let distance = |v: i32| v.signum() * (v.abs() - limit).max(0);
    let mut dx = distance(center.x - frame.x);
    let mut dy = distance(center.y - frame.y);
    if let Some(anchor) = anchor {
        let edge = logical_to_px(EDGE_CRAMP_DIPS, input.dpi);
        let m = work_area_margins(anchor, area);
        // 贴角时固定顺序，避免两边留白只差一个像素就换轴。
        if m.left.min(m.right) <= edge {
            dx = anchor.x.min(area.x + area.width - frame.width) - frame.x;
        } else if m.top.min(m.bottom) <= edge {
            dy = anchor.y.min(area.y + area.height - frame.height) - frame.y;
        }
    }
    let shift = dx.abs().min(dy.abs());
    let frame = Rect {
        x: frame.x + dx.signum() * shift,
        y: frame.y + dy.signum() * shift,
        ..frame
    };
    choose_position(
        &ComfortInput {
            current_frame: frame,
            ..input.clone()
        },
        Size::of(frame),
    )
}
