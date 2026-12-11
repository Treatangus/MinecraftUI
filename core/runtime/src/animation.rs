//! 按控件实例跟踪动画依赖，只推进待启动或仍在运行的动画。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::FrameObserver;
use crate::layout::Placement;
use crate::mounted_controls::MountedControls;

type Wake = Rc<dyn Fn()>;

#[derive(Default)]
pub(crate) struct Animations {
    observers: HashMap<usize, FrameObserver>,
    pending: Rc<RefCell<Vec<usize>>>,
    active: Vec<usize>,
    waker: Rc<RefCell<Option<Wake>>>,
}

impl Animations {
    pub(crate) fn set_waker(&self, waker: Option<Wake>) {
        self.waker.replace(waker);
    }

    pub(crate) fn register(&mut self, index: usize) {
        if self.observers.contains_key(&index) {
            self.schedule(index);
            return;
        }
        let observer = FrameObserver::default();
        let pending = self.pending.clone();
        let waker = self.waker.clone();
        observer.set_waker(Some(Rc::new(move || {
            pending.borrow_mut().push(index);
            let wake = waker.borrow().clone();
            if let Some(wake) = wake {
                wake();
            }
        })));
        self.observers.insert(index, observer);
        self.schedule(index);
    }

    pub(crate) fn remove(&mut self, index: usize) {
        if self.observers.remove(&index).is_some() {
            self.pending.borrow_mut().retain(|&id| id != index);
            self.active.retain(|&id| id != index);
        }
    }

    pub(crate) fn schedule(&mut self, index: usize) {
        if self.observers.contains_key(&index) && !self.active.contains(&index) {
            self.active.push(index);
        }
    }

    pub(crate) fn advance(
        &mut self,
        now: u64,
        controls: &mut MountedControls,
        placements: &[Placement],
    ) -> bool {
        self.active.extend(self.pending.borrow_mut().drain(..));
        self.active.sort_unstable();
        self.active.dedup();
        let mut redraw = false;
        self.active.retain(|&index| {
            let control = controls.get_mut(index);
            let active = self.observers[&index]
                .track_isolated(|| control.wants_animation() && control.advance(now));
            // 屏外实例保留进度，下一次可见帧使用当前时钟继续。
            redraw |= active && !placements[index].visible.is_empty();
            active
        });
        redraw
    }
}
