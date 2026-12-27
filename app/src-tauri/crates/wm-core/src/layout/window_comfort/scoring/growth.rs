//! 仅凭外框且有满分参考时，越接近保持区，越少继续放大。

use super::super::trial::{approach, closer_full_frame};
use super::{
    balanced_position, choose_position, full_visual_score, logical_to_px, score_size,
    CandidateSize, ComfortInput, Rect, Size, MIN_MOVE_DIPS, MIN_SIZE_GAIN,
};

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
    let frame = if advance < i64::from(length) {
        at(origin, middle, advance)
    } else {
        at(middle, goal, advance - i64::from(length))
    };
    // 逻辑像素取整可能让比例分暂时回落，退回搜索时已核实的点。
    let frame = if stable(frame) {
        frame
    } else {
        at(origin, middle, first.into())
    };
    settle_position(input, frame)
}

fn settle_position(input: &ComfortInput, frame: Rect) -> Rect {
    // 两轴离平衡区都远时，一起向内移动，最近的一轴回到稳定范围即停。
    // 直接二选一会在一像素的变化下从大幅横移切换到大幅纵移。
    let center = balanced_position(frame, input.work_area);
    let dx = center.x - frame.x;
    let dy = center.y - frame.y;
    let limit = logical_to_px(MIN_MOVE_DIPS, input.dpi) - 1;
    let shift = (dx.abs().min(dy.abs()) - limit).max(0);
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
