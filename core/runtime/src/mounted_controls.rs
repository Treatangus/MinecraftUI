//! 控件实例的稳定槽位与延迟卸载队列。

use std::any::Any;

use crate::component::ComponentEffect;
use crate::reactive::untracked;
use crate::{Bounds, Control};

pub(crate) struct MountedControl {
    pub control: Box<dyn Control>,
    pub bounds: Option<Bounds>,
    effects: Option<Box<ComponentEffects>>,
}

#[derive(Default)]
struct ComponentEffects {
    active: Vec<ActiveEffect>,
    pending: Option<Vec<ComponentEffect>>,
}

struct ActiveEffect {
    key: &'static str,
    dependencies: Box<dyn Any>,
    cleanup: Option<Box<dyn FnOnce()>>,
}

impl Drop for ActiveEffect {
    fn drop(&mut self) {
        if let Some(cleanup) = self.cleanup.take() {
            untracked(cleanup);
        }
    }
}

enum PendingEffect {
    Keep(ActiveEffect),
    Start(ComponentEffect),
}

impl ComponentEffects {
    fn apply(&mut self, pending: Vec<ComponentEffect>) {
        // 等值依赖直接保留资源。清理过期资源后，按新声明的顺序启动剩余副作用。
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

    fn clear(&mut self) {
        while let Some(effect) = self.active.pop() {
            drop(effect);
        }
    }
}

#[derive(Default)]
pub(crate) struct MountedControls {
    slots: Vec<Option<MountedControl>>,
    free: Vec<usize>,
    inserted: Vec<usize>,
    updated: Vec<usize>,
    retired: Vec<usize>,
    pending_effects: Vec<usize>,
}

impl MountedControls {
    pub(crate) fn insert(&mut self, control: Box<dyn Control>) -> usize {
        // 已移除的槽只有在清理完指针、焦点和动画后才能再次分配。
        let record = Some(MountedControl {
            control,
            bounds: None,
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

    pub(crate) fn try_update(&mut self, index: usize, control: &mut dyn Control) -> bool {
        let previous = self.get_mut(index);
        let updated = same_type(previous, control) && previous.update_from(control);
        if updated {
            self.updated.push(index);
        }
        updated
    }

    pub(crate) fn remove(&mut self, index: usize) {
        self.retired.push(index);
    }

    pub(crate) fn take_retired(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.retired)
    }

    pub(crate) fn take_inserted(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.inserted)
    }

    pub(crate) fn take_updated(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.updated)
    }

    pub(crate) fn release(&mut self, index: usize) {
        if let Some(mut effects) = self.record_mut(index).effects.take() {
            effects.clear();
        }
        self.slots[index] = None;
        self.free.push(index);
    }

    pub(crate) fn stage_effects(&mut self, index: usize, next: Vec<ComponentEffect>) {
        let record = self.record_mut(index);
        if next.is_empty() && record.effects.is_none() {
            return;
        }
        let effects = record.effects.get_or_insert_with(Box::default);
        // 在同一轮内多次声明时，以最后一次为准。
        if effects.pending.replace(next).is_none() {
            self.pending_effects.push(index);
        }
    }

    pub(crate) fn flush_effects(&mut self) {
        for index in self.pending_effects.drain(..) {
            let Some(record) = &mut self.slots[index] else {
                // 本轮内被移除的节点不启动副作用。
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

    pub(crate) fn len(&self) -> usize {
        self.slots.len()
    }

    pub(crate) fn get(&self, index: usize) -> &dyn Control {
        self.slots[index].as_ref().unwrap().control.as_ref()
    }

    pub(crate) fn get_mut(&mut self, index: usize) -> &mut dyn Control {
        self.record_mut(index).control.as_mut()
    }

    pub(crate) fn record_mut(&mut self, index: usize) -> &mut MountedControl {
        self.slots[index].as_mut().expect("有效节点应有已挂载实例")
    }
}

fn same_type(previous: &dyn Control, next: &dyn Control) -> bool {
    previous.type_id() == next.type_id()
}
