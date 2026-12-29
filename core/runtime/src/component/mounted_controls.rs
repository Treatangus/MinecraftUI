/*! 控件实例的稳定槽位与延迟卸载队列。 */

use std::any::Any;

use crate::component::ComponentEffect;
use crate::state::reactive::untracked;
use crate::{Bounds, Control};

/** 运行时保留的控件实例及其绘制、手势和清理资源。 */
pub(crate) struct MountedControl {
    /** 负责尺寸、输入与绘制的实际控件。 */
    pub control: Box<dyn Control>,
    /** 该实例按几何和状态复用的绘制命令。 */
    pub paint: crate::graphics::cache::PaintCache,
    /** 最近一次摆放得到的逻辑区域。 */
    pub bounds: Option<Bounds>,
    /** 额外手势或只读激活观察者。 */
    pub gestures: Option<std::rc::Rc<crate::GestureHandlers>>,
    /** 只为使用了生命周期操作的实例分配的资源表。 */
    effects: Option<Box<ComponentEffects>>,
}

/** 将声明收集到的副作用与上一次已启动的资源配对。 */
#[derive(Default)]
struct ComponentEffects {
    /** 按声明次序持有的已启动资源。 */
    active: Vec<ActiveEffect>,
    /** 最近一轮已声明但尚未提交的副作用。 */
    pending: Option<Vec<ComponentEffect>>,
}

/** 已经启动、依赖变化或卸载时需要清理的资源。 */
struct ActiveEffect {
    /** 同一挂载实例内区分多个副作用的稳定名称。 */
    key: String,
    /** 创建资源时使用的依赖快照。 */
    dependencies: Box<dyn Any>,
    /** 资源结束时只允许执行一次的释放函数。 */
    cleanup: Option<Box<dyn FnOnce()>>,
}

impl Drop for ActiveEffect {
    /** 取走清理函数并在资源离开时执行。 */
    fn drop(&mut self) {
        if let Some(cleanup) = self.cleanup.take() {
            untracked(cleanup);
        }
    }
}

/** 比较前后两轮声明后准备提交的资源操作。 */
enum PendingEffect {
    /** 沿用上一轮仍有效的资源。 */
    Keep(/** 匹配到的旧资源。 */ ActiveEffect),
    /** 在本轮提交时初始化新资源。 */
    Start(/** 需要初始化的资源声明。 */ ComponentEffect),
}

impl ComponentEffects {
    /** 复用键和依赖均未变化的资源，清理过期资源后启动新增项。 */
    fn apply(&mut self, pending: Vec<ComponentEffect>) {
        /* 等值依赖直接保留资源。清理过期资源后，按新声明的顺序启动剩余副作用。 */
        let ordered: Vec<_> = pending
            .into_iter()
            .map(|effect| {
                let current = self.active.iter().position(|current| {
                    current.key == effect.key
                        && (effect.same_dependencies)(
                            current.dependencies.as_ref(),
                            effect.dependencies.as_ref(),
                        )
                });
                if let Some(index) = current {
                    PendingEffect::Keep(self.active.remove(index))
                } else {
                    PendingEffect::Start(effect)
                }
            })
            .collect();
        self.clear();
        self.active
            .extend(ordered.into_iter().map(|effect| match effect {
                PendingEffect::Keep(active) => active,
                PendingEffect::Start(effect) => ActiveEffect {
                    key: effect.key,
                    dependencies: effect.dependencies,
                    cleanup: Some(untracked(effect.setup)),
                },
            }));
    }

    /** 按逆序释放已启动的资源。 */
    fn clear(&mut self) {
        while let Some(effect) = self.active.pop() {
            drop(effect);
        }
    }
}

/** 逻辑窗口自挂载以来的累计工作量。帧前、帧后的差值包含同一帧内的所有布局轮次。 */
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct LayoutStats {
    /** 实际执行的组件或作用域声明次数，包括首次挂载。 */
    pub declarations: u64,
    /** 实际进入节点测量的次数，包括宽度和边框收敛带来的复测。 */
    pub measurements: u64,
    /** 复用整棵子树尺寸的次数。每次只计跳过的子树根。 */
    pub reused_measurements: u64,
}

/** 以可回收编号存放窗口中的挂载实例，先注销旧实例再复用编号。 */
#[derive(Default)]
pub(crate) struct MountedControls {
    /** 自挂载以来的声明和测量计数。 */
    stats: std::cell::Cell<LayoutStats>,
    /** 编号对应的可选挂载实例。 */
    slots: Vec<Option<MountedControl>>,
    /** 已经完成清理、允许再次分配的编号。 */
    free: Vec<usize>,
    /** 等待注册手势与动画等场景信息的新增编号。 */
    inserted: Vec<usize>,
    /** 沿用实例但已替换控件配置的编号。 */
    updated: Vec<usize>,
    /** 等待从场景撤销焦点、手势和依赖的编号。 */
    retired: Vec<usize>,
    /** 本轮需要提交副作用的控件编号。 */
    pending_effects: Vec<usize>,
}

impl MountedControls {
    /** 读取累计工作量，帧间相减可得单帧计数。 */
    pub(crate) fn layout_stats(&self) -> LayoutStats {
        self.stats.get()
    }

    /** 记录一次真实执行的组件或作用域声明。 */
    pub(crate) fn declared(&self) {
        let mut stats = self.stats.get();
        stats.declarations += 1;
        self.stats.set(stats);
    }

    /** 分别累计实际进入测量和命中复用的次数。 */
    pub(crate) fn measured(&self, reused: bool) {
        let mut stats = self.stats.get();
        if reused {
            stats.reused_measurements += 1;
        } else {
            stats.measurements += 1;
        }
        self.stats.set(stats);
    }
    /** 为新控件分配独立编号并登记挂载。 */
    pub(crate) fn insert(&mut self, control: Box<dyn Control>) -> usize {
        /* 已移除的槽只有在清理完指针、焦点和动画后才能再次分配。 */
        let record = Some(MountedControl {
            control,
            paint: Default::default(),
            bounds: None,
            gestures: None,
            effects: None,
        });
        let index = if let Some(free) = self.free.pop() {
            self.slots[free] = record;
            free
        } else {
            let index = self.slots.len();
            self.slots.push(record);
            index
        };
        self.inserted.push(index);
        index
    }

    /** 尝试就地刷新同类型控件，无法复用时由调用方重建。 */
    pub(crate) fn try_update(&mut self, index: usize, control: &mut dyn Control) -> bool {
        let previous = self.get_mut(index);
        let updated = same_type(previous, control) && previous.update_from(control);
        if updated {
            self.updated.push(index);
        }
        updated
    }

    /** 先标记实例待卸载，让场景有机会清理所有引用。 */
    pub(crate) fn remove(&mut self, index: usize) {
        self.retired.push(index);
    }

    /** 移交尚未清理的卸载编号。 */
    pub(crate) fn take_retired(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.retired)
    }

    /** 移交本轮新挂载的编号。 */
    pub(crate) fn take_inserted(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.inserted)
    }

    /** 移交本轮已就地更新的编号。 */
    pub(crate) fn take_updated(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.updated)
    }

    /** 完成清理后回收实例和编号。 */
    pub(crate) fn release(&mut self, index: usize) {
        if let Some(mut effects) = self.record_mut(index).effects.take() {
            effects.clear();
        }
        self.slots[index] = None;
        self.free.push(index);
    }

    /** 暂存本轮声明的最新资源列表，等待树更新完成。 */
    pub(crate) fn stage_effects(&mut self, index: usize, next: Vec<ComponentEffect>) {
        let record = self.record_mut(index);
        if next.is_empty() && record.effects.is_none() {
            return;
        }
        let effects = record.effects.get_or_insert_with(Box::default);
        /* 在同一轮内多次声明时，以最后一次为准。 */
        if effects.pending.replace(next).is_none() {
            self.pending_effects.push(index);
        }
    }

    /** 统一提交仍有效的挂载实例所申请的资源变化。 */
    pub(crate) fn flush_effects(&mut self) {
        for index in self.pending_effects.drain(..) {
            let Some(record) = &mut self.slots[index] else {
                /* 本轮内被移除的节点不启动副作用。 */
                continue;
            };
            if let Some(effects) = &mut record.effects
                && let Some(pending) = effects.pending.take()
            {
                effects.apply(pending);
                if effects.active.is_empty() {
                    record.effects = None;
                }
            }
        }
    }

    /** 返回编号空间长度，包括可复用的空位。 */
    pub(crate) fn len(&self) -> usize {
        self.slots.len()
    }

    /** 查找指定实例的附加手势处理器。 */
    pub(crate) fn gestures(&self, index: usize) -> Option<&crate::GestureHandlers> {
        self.slots[index]
            .as_ref()
            .and_then(|record| record.gestures.as_deref())
    }

    /** 取得有效编号对应的完整挂载记录。 */
    pub(crate) fn record(&self, index: usize) -> &MountedControl {
        self.slots[index].as_ref().expect("有效节点应有已挂载实例")
    }

    /** 只读访问有效编号对应的控件。 */
    pub(crate) fn get(&self, index: usize) -> &dyn Control {
        self.slots[index].as_ref().unwrap().control.as_ref()
    }

    /** 独占访问有效编号对应的控件。 */
    pub(crate) fn get_mut(&mut self, index: usize) -> &mut dyn Control {
        let record = self.record_mut(index);
        record.paint.invalidate();
        record.control.as_mut()
    }

    /** 取得需要修改的完整挂载记录。 */
    pub(crate) fn record_mut(&mut self, index: usize) -> &mut MountedControl {
        self.slots[index].as_mut().expect("有效节点应有已挂载实例")
    }
}

/** 比较控件的具体类型，防止把旧状态移交给不同种类的控件。 */
fn same_type(previous: &dyn Control, next: &dyn Control) -> bool {
    previous.type_id() == next.type_id()
}
