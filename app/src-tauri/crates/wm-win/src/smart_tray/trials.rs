//! 试调候选只引用原有撤销记录的窗口代次。确认后只留显示条件和宽高，不保留坐标或下限。
use super::rules::{Layout, Rule};
use std::{collections::HashMap, hash::Hash};
use wm_core::frame_geometry::Rect;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    Unavailable,
    Offer,
    Revert,
}

pub struct Trials<W> {
    pub less: bool,
    pub check: bool,
    samples: HashMap<W, String>,
    approved: HashMap<String, Rule>,
}

impl<W: Copy + Eq + Hash> Trials<W> {
    pub fn new() -> Self {
        Self {
            less: false,
            check: false,
            samples: HashMap::new(),
            approved: HashMap::new(),
        }
    }

    // 返回是否撤回实际生效的临时授权。只有候选消失时，不清空其他应用的自动结果。
    pub fn options(&mut self, less: bool, check: bool) -> bool {
        self.less = less;
        self.check = check;
        if !less || !check {
            let changed = !self.approved.is_empty();
            self.clear();
            return changed;
        }
        false
    }

    pub fn clear(&mut self) {
        self.samples.clear();
        self.approved.clear();
    }

    pub fn reset(&mut self, key: &str) {
        self.samples.retain(|_, k| k != key);
        self.approved.remove(key);
    }

    // 只从主动试调成功分支调用。原有应用授权仅证明应用已启用，不能替用户确认新尺寸。
    pub fn offer(
        &mut self,
        id: W,
        app: &Rule,
        before: &Layout,
        goal: Rect,
        after: &Layout,
    ) -> bool {
        if !self.less
            || !self.check
            || !app.matches(before)
            || self.approved.contains_key(&app.key)
            || !before.same_context(after)
            || after.rect() != goal
            || before.frame[2..] == after.frame[2..]
        {
            return false;
        }
        self.samples.insert(id, app.key.clone());
        true
    }

    // 关闭窗口或撤销只影响未消费的候选，不替用户切换已确认的方案。
    pub fn discard(&mut self, id: W) -> bool {
        self.samples.remove(&id).is_some()
    }

    pub fn unique(&self, key: &str) -> Option<W> {
        let mut items = self.samples.iter().filter(|(_, k)| *k == key);
        let (&first, _) = items.next()?;
        items.next().is_none().then_some(first)
    }

    pub fn choice(&self, key: &str) -> Choice {
        if self.approved.contains_key(key) {
            Choice::Revert
        } else if self.unique(key).is_some() {
            Choice::Offer
        } else {
            Choice::Unavailable
        }
    }

    // 只有紧接着确认、复核仍指向原窗口时才能生效。关掉再打开选项也不能复活确认框。
    pub fn confirm(&mut self, id: W, agreed: Option<&Layout>, asked: u64, answered: u64) -> bool {
        let Some(after) = agreed else {
            return false;
        };
        if asked.wrapping_add(1) != answered || self.unique(&after.key) != Some(id) {
            return false;
        }
        self.discard(id);
        self.approved
            .insert(after.key.clone(), Rule::approved(after, after.rect()));
        true
    }

    pub fn approved(&self, key: &str) -> Option<&Rule> {
        self.approved.get(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::smart_tray::rules::{coords, suggest, suggest_trial};

    fn example() -> (Layout, Rule, Layout) {
        let before = Layout {
            key: format!("app_{}", "1".repeat(32)),
            name: "sample.exe".into(),
            class: "Main".into(),
            monitor: format!("mon_{}", "0".repeat(16)),
            area: [0, 0, 1024, 720],
            dpi: 96,
            frame: [22, 12, 980, 695],
        };
        let app = Rule::approved(&before, suggest(&before).unwrap());
        let after = Layout {
            frame: [120, 12, 783, 686],
            ..before.clone()
        };
        (before, app, after)
    }

    #[test]
    fn only_one_exact_resize_can_be_confirmed_and_never_reused() {
        let (before, mut app, after) = example();
        let goal = after.rect();
        let mut state = Trials::new();
        for (less, check) in [(false, false), (true, false), (false, true)] {
            state.options(less, check);
            assert!(!state.offer(1, &app, &before, goal, &after));
        }
        state.options(true, true);
        app.enabled = false;
        assert!(!state.offer(1, &app, &before, goal, &after));
        app.enabled = true;
        assert!(!state.offer(1, &app, &before, before.rect(), &after));
        let moved = Layout {
            frame: [23, 12, 980, 695],
            ..before.clone()
        };
        assert!(!state.offer(1, &app, &before, moved.rect(), &moved));
        assert!(state.offer(1, &app, &before, goal, &after));
        assert_eq!(state.choice(&app.key), Choice::Offer);
        assert!(state.approved(&app.key).is_none());
        assert!(!state.confirm(1, None, 8, 9));
        assert_eq!(state.choice(&app.key), Choice::Offer);
        assert!(state.offer(2, &app, &before, goal, &after));
        assert_eq!(state.choice(&app.key), Choice::Unavailable);
        assert!(!state.confirm(1, Some(&after), 8, 9));
        assert!(state.discard(2));
        assert!(!state.confirm(2, Some(&after), 8, 9));
        assert!(!state.confirm(1, Some(&after), 8, 10));
        assert!(state.confirm(1, Some(&after), 8, 9));
        assert_eq!(state.choice(&app.key), Choice::Revert);
        assert!(!state.discard(1));
        assert!(state.approved(&app.key).is_some());
        state.reset(&app.key);
        assert!(!state.confirm(1, Some(&after), 10, 11));
        assert!(state.approved(&app.key).is_none());
    }

    #[test]
    fn closing_either_option_pause_or_undo_is_final_for_unconfirmed_samples() {
        let (before, app, after) = example();
        for approved in [true, false] {
            for stop in 0..4 {
                let mut state = Trials::new();
                state.options(true, true);
                assert!(state.offer(1, &app, &before, after.rect(), &after));
                if approved {
                    assert!(state.confirm(1, Some(&after), 1, 2));
                }
                match stop {
                    0 | 1 => assert_eq!(state.options(stop == 0, stop == 1), approved),
                    2 => state.clear(),
                    _ => state.reset(&app.key),
                }
                state.options(true, true);
                assert_eq!(state.choice(&app.key), Choice::Unavailable);
                assert!(!state.confirm(1, Some(&after), 3, 4));
            }
        }
    }

    #[test]
    fn old_approval_and_position_only_exception_do_not_match_a_trial() {
        let (before, app, after) = example();
        let natural = suggest_trial(&before, true).unwrap();
        assert_eq!(coords(natural), [143, 14, 737, 682]);
        let ordinary = suggest(&before).unwrap();
        assert!(app.allows(&before, ordinary));
        assert!(!app.allows(&before, natural));
        let trial = Rule::approved(&after, after.rect());
        assert!(!trial.accepts_trial(&before, natural));
        assert!(!trial.accepts_trial(&before, ordinary));
        assert!(!trial.accepts_trial(&before, before.rect()));
        let mut computed = after.rect();
        computed.x += 1;
        assert!(trial.accepts_trial(&before, computed));
        for i in [2, 3] {
            let mut near = coords(computed);
            near[i] += 1;
            let candidate = Layout {
                frame: near,
                ..before.clone()
            };
            assert!(!trial.accepts_trial(&before, candidate.rect()));
        }
        let mut altered = before.clone();
        altered.area[1] -= 1;
        assert!(!trial.accepts_trial(&altered, computed));
        altered = before.clone();
        altered.monitor.push('1');
        assert!(!trial.accepts_trial(&altered, computed));
        altered = before.clone();
        altered.dpi = 120;
        assert!(!trial.accepts_trial(&altered, computed));
        altered = before.clone();
        altered.class.push('2');
        assert!(!trial.accepts_trial(&altered, computed));
    }
}
