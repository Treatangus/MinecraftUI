//! 按控件实例跟踪动画依赖，只推进待启动或仍在运行的动画。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::FrameObserver;
use crate::layout::Placement;
use crate::mounted_controls::MountedControls;

type Wake = Rc<dyn Fn()>;

#[derive(Default)]
struct Animation {
    observer: FrameObserver,
    ready_at: u64,
}

#[derive(Default)]
pub(crate) struct Animations {
    entries: HashMap<usize, Animation>,
    pending: Rc<RefCell<Vec<usize>>>,
    active: Vec<usize>,
    waker: Rc<RefCell<Option<Wake>>>,
}

impl Animations {
    pub(crate) fn set_waker(&self, waker: Option<Wake>) {
        self.waker.replace(waker);
    }

    pub(crate) fn register(&mut self, index: usize) {
        if self.entries.contains_key(&index) {
            self.schedule(index);
            return;
        }
        let animation = Animation::default();
        let pending = self.pending.clone();
        let waker = self.waker.clone();
        animation.observer.set_waker(Some(Rc::new(move || {
            pending.borrow_mut().push(index);
            let wake = waker.borrow().clone();
            if let Some(wake) = wake {
                wake();
            }
        })));
        self.entries.insert(index, animation);
        self.schedule(index);
    }

    pub(crate) fn remove(&mut self, index: usize) {
        if self.entries.remove(&index).is_some() {
            self.pending.borrow_mut().retain(|&id| id != index);
            self.active.retain(|&id| id != index);
        }
    }

    pub(crate) fn schedule(&mut self, index: usize) {
        let Some(animation) = self.entries.get_mut(&index) else {
            return;
        };
        animation.ready_at = 0;
        if !self.active.contains(&index) {
            self.active.push(index);
        }
    }

    pub(crate) fn advance(
        &mut self,
        now: u64,
        controls: &mut MountedControls,
        placements: &[Placement],
    ) -> Option<u64> {
        // 信号与输入都可以打断等待，例如在滚动条淡出前再次滚动。
        for index in self.pending.borrow_mut().drain(..) {
            if let Some(animation) = self.entries.get_mut(&index) {
                animation.ready_at = 0;
                self.active.push(index);
            }
        }
        self.active.sort_unstable();
        self.active.dedup();
        let mut next_frame = None;
        self.active.retain(|&index| {
            // 保留已排队的动画，滚回可见区域时再按当前时钟推进。
            if placements[index].visible.is_empty() {
                return true;
            }
            let animation = self.entries.get_mut(&index).expect("活动动画已注册");
            if now >= animation.ready_at {
                let control = controls.get_mut(index);
                let delay = animation.observer.track_isolated(|| {
                    if control.wants_animation() {
                        control.advance_animation(now)
                    } else {
                        None
                    }
                });
                let Some(delay) = delay else {
                    return false;
                };
                animation.ready_at = now.saturating_add(delay);
            }
            let delay = animation.ready_at - now;
            next_frame = Some(next_frame.map_or(delay, |previous: u64| previous.min(delay)));
            true
        });
        next_frame
    }
}
