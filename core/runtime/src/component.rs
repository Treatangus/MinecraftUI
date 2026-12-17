//! 组件声明与挂载实例的局部状态。

use std::{any::Any, cell::Cell, rc::Rc};

use crate::{Bounds, Element, Layout, Signal, Sound};

/// 读取组件属性与绑定，声明基础元素或子组件。
pub trait Component: Any {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element;
}

/// 在同父级、同 ID、同类型的声明间保留局部状态。
pub struct ComponentContext<'a> {
    state: &'a mut Option<Box<dyn Any>>,
    inherited: &'a ContextValues,
    layout: Layout,
    measured_width: &'a mut Option<Signal<f32>>,
    effects: &'a mut Vec<ComponentEffect>,
}

impl<'a> ComponentContext<'a> {
    pub(crate) fn new(
        state: &'a mut Option<Box<dyn Any>>,
        inherited: &'a ContextValues,
        layout: Layout,
        measured_width: &'a mut Option<Signal<f32>>,
        effects: &'a mut Vec<ComponentEffect>,
    ) -> Self {
        Self {
            state,
            inherited,
            layout,
            measured_width,
            effects,
        }
    }

    /// 读取最近的祖先所提供的同类型配置。
    pub fn inherited<T: 'static>(&self) -> Option<Rc<T>> {
        self.inherited.get()
    }

    /// 当前声明的尺寸约束。实际边界由运行时在测量后分配。
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// 子内容真正可用的宽度，已扣除内边距和滚动条。首次测量前先用声明值。
    pub fn available_width(&mut self) -> f32 {
        let initial = self
            .layout
            .width
            .unwrap_or_else(|| self.inherited.viewport_bounds().width);
        self.measured_width
            .get_or_insert_with(|| Signal::new(initial))
            .get()
    }

    /// 让文字的测量与绘制共享宿主的字号比例。
    pub fn font_size(&self, base: f32) -> f32 {
        self.inherited
            .get::<SceneResources>()
            .map_or(base, |scene| base * scene.font_scale.get())
    }

    /// 读取根视口的逻辑边界，窗口尺寸变化时重新渲染当前组件。
    pub fn viewport(&self) -> Bounds {
        self.inherited
            .get::<SceneResources>()
            .map_or_else(Bounds::default, |scene| scene.viewport.get())
    }

    /// 获取可在事件或动画回调中提交音效的函数，由宿主统一播放。
    pub fn sound_player(&self) -> impl Fn(Sound) + 'static {
        let sound_output = self
            .inherited
            .get::<SceneResources>()
            .map(|scene| scene.sound.clone());
        move |sound| {
            if let Some(output) = &sound_output {
                output.request(Some(sound));
            }
        }
    }

    /// 按需初始化组件的状态。多个字段应放入同一个状态结构。
    pub fn state<T: 'static>(&mut self, init: impl FnOnce() -> T) -> &mut T {
        self.state
            .get_or_insert_with(|| Box::new(init()))
            .downcast_mut()
            .expect("同一组件必须使用固定的状态类型")
    }

    /// 按组件内的唯一名称声明副作用，在本轮组件树更新完成后启动。
    ///
    /// 等值依赖复用当前资源，变更时先清理再启动。声明消失或组件卸载时也会清理。
    /// 用 `()` 表示在该声明的整个存续期间只启动一次。
    /// 需要跟踪的信号应在 `render` 内读取后传入依赖，回调中的读取不建立声明依赖。
    pub fn effect<D: PartialEq + 'static, C: FnOnce() + 'static>(
        &mut self,
        key: &'static str,
        dependencies: D,
        setup: impl FnOnce() -> C + 'static,
    ) {
        assert!(
            !self.effects.iter().any(|effect| effect.key == key),
            "同一组件重复声明副作用 {key:?}"
        );
        self.effects.push(ComponentEffect {
            key,
            dependencies: Box::new(dependencies),
            same_dependencies: |previous, current| {
                previous
                    .downcast_ref::<D>()
                    .zip(current.downcast_ref::<D>())
                    .is_some_and(|(previous, current)| previous == current)
            },
            setup: Box::new(move || Box::new(setup())),
        });
    }
}

type EffectCleanup = Box<dyn FnOnce()>;

pub(crate) struct ComponentEffect {
    pub(crate) key: &'static str,
    pub(crate) dependencies: Box<dyn Any>,
    pub(crate) same_dependencies: fn(&dyn Any, &dyn Any) -> bool,
    pub(crate) setup: Box<dyn FnOnce() -> EffectCleanup>,
}

#[derive(Clone, Default)]
pub(crate) struct ContextValues(Option<Rc<ContextEntry>>);

pub(crate) struct SceneResources {
    pub viewport: Signal<Bounds>,
    pub sound: Rc<SoundOutput>,
    pub font_scale: Signal<f32>,
    pub width_changed: Cell<bool>,
}

#[derive(Default)]
pub(crate) struct SoundOutput(Cell<Option<Sound>>);

impl SoundOutput {
    pub(crate) fn request(&self, sound: Option<Sound>) {
        if sound.is_some() {
            self.0.set(sound);
        }
    }

    pub(crate) fn take(&self) -> Option<Sound> {
        self.0.take()
    }
}

struct ContextEntry {
    value: Rc<dyn Any>,
    parent: ContextValues,
}

impl ContextValues {
    pub(crate) fn viewport_bounds(&self) -> Bounds {
        self.get::<SceneResources>()
            .map_or_else(Bounds::default, |scene| scene.viewport.peek())
    }

    pub(crate) fn for_scene(resources: Rc<SceneResources>) -> Self {
        Self::default().extend(Some(resources))
    }

    pub(crate) fn width_changed(&self) {
        if let Some(resources) = self.get::<SceneResources>() {
            resources.width_changed.set(true);
        }
    }

    pub(crate) fn extend(&self, value: Option<Rc<dyn Any>>) -> Self {
        match value {
            Some(value) => Self(Some(Rc::new(ContextEntry {
                value,
                parent: self.clone(),
            }))),
            None => self.clone(),
        }
    }

    fn get<T: 'static>(&self) -> Option<Rc<T>> {
        let mut entry = self.0.as_deref();
        while let Some(current) = entry {
            if current.value.is::<T>() {
                return current.value.clone().downcast().ok();
            }
            entry = current.parent.0.as_deref();
        }
        None
    }
}
