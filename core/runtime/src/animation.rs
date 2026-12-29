/*! 按控件实例跟踪动画依赖，只推进待启动或仍在运行的动画。 */

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::FrameObserver;
use crate::component::mounted_controls::MountedControls;
use crate::layout::Placement;

/** 通知窗口重新安排动画帧的回调。 */
type Wake = Rc<dyn Fn()>;

/** 单个控件的动画依赖和最早更新时间。 */
#[derive(Default)]
struct Animation {
    /** 订阅本次动画采样实际读取的状态。 */
    observer: FrameObserver,
    /** 可再次推进动画的最早时刻，单位为毫秒。 */
    ready_at: u64,
}

/** 仅调度已出现变化或尚未结束的控件动画。 */
#[derive(Default)]
pub(crate) struct Animations {
    /** 按挂载编号索引的动画记录。 */
    entries: HashMap<usize, Animation>,
    /** 因信号变化需要提前采样的控件编号。 */
    pending: Rc<RefCell<Vec<usize>>>,
    /** 尚未结束或等待回到可见区域的动画编号。 */
    active: Vec<usize>,
    /** 可由窗口动态更换的唤醒函数。 */
    waker: Rc<RefCell<Option<Wake>>>,
}

impl Animations {
    /** 替换所有现有动画共享的窗口唤醒函数。 */
    pub(crate) fn set_waker(&self, waker: Option<Wake>) {
        self.waker.replace(waker);
    }

    /** 跟踪控件读取的动画依赖并安排初次采样。 */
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

    /** 在回收挂载编号前清掉该控件的全部动画任务。 */
    pub(crate) fn remove(&mut self, index: usize) {
        if self.entries.remove(&index).is_some() {
            self.pending.borrow_mut().retain(|&id| id != index);
            self.active.retain(|&id| id != index);
        }
    }

    /** 跳过当前等待时间，将控件加入下次采样。 */
    pub(crate) fn schedule(&mut self, index: usize) {
        let Some(animation) = self.entries.get_mut(&index) else {
            return;
        };
        animation.ready_at = 0;
        if !self.active.contains(&index) {
            self.active.push(index);
        }
    }

    /** 合并唤醒并推进可见动画，返回最早需要的下一帧延迟。 */
    pub(crate) fn advance(
        &mut self,
        now: u64,
        controls: &mut MountedControls,
        placements: &[Placement],
    ) -> Option<u64> {
        /* 信号与输入都可以打断等待，例如在滚动条淡出前再次滚动。 */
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
            /* 保留已排队的动画，滚回可见区域时再按当前时钟推进。 */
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
