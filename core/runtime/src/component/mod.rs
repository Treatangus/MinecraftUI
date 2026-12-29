/*! 组件声明与挂载实例的局部状态。 */

/** 将声明期的局部值、环境与副作用绑定到实际挂载实例。 */
pub(crate) mod composition;
/** 底层控件的交互契约和测量入口。 */
mod control;
/** 基础图元的布局、绘制与交互声明。 */
pub(crate) mod element;
/** 控件实例的稳定槽位与延迟卸载队列。 */
pub(crate) mod mounted_controls;
pub use composition::Composition;
pub use control::Control;
pub use element::{
    Activation, Element, ElementExt, RangeInput, ScrollInput, SemanticRole, TextInput,
};
pub use mounted_controls::LayoutStats;

use std::{
    any::Any,
    cell::{Cell, RefCell},
    collections::VecDeque,
    rc::Rc,
};

use crate::{Bounds, Layout, Signal, Sound};

/** 读取组件属性与绑定，声明基础元素或子组件。 */
pub trait Component: Any {
    /** 仅在检查构建中显示静态类型名称，不读取业务内容或文本值。 */
    #[cfg(feature = "inspector")]
    fn inspection_name(&self) -> &'static str {
        std::any::type_name::<Self>()
    }

    /** 只有可验证新旧输入等价时才返回真。运行时还会核对布局、祖先环境和实际读取的依赖。 */
    fn same_inputs(&self, _previous: &dyn Component) -> bool {
        false
    }

    /** 声明内容自带边距。父容器可据此省去重复的外层留白。 */
    fn edge_to_edge(&self) -> bool {
        false
    }

    /** 独立浮层的声明不消耗父级尺寸、间距或弹性份额。 */
    fn outside_flow(&self) -> bool {
        false
    }

    /** 根据当前配置和挂载状态生成元素。重复声明时应通过上下文保留局部数据。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element;
}

/** 在同父级、同 ID、同类型的声明间保留局部状态。 */
pub struct ComponentContext<'a> {
    /** 本次挂载独享的有类型状态，重声明时继续使用。 */
    state: &'a mut Option<Box<dyn Any>>,
    /** 由祖先提供的局部配置和窗口服务。 */
    pub(crate) inherited: &'a ContextValues,
    /** 父节点分配给当前组件的布局参数。 */
    layout: Layout,
    /** 按需分配的可用宽度信号，供自适应声明跟踪。 */
    pub(crate) measured_width: &'a mut Option<Signal<f32>>,
    /** 本次声明登记的待处理副作用。 */
    pub(crate) effects: &'a mut Vec<ComponentEffect>,
}

impl<'a> ComponentContext<'a> {
    /** 读取当前窗口的交互偏好并跟踪配置变化。 */
    pub fn interaction_settings(&self) -> crate::InteractionSettings {
        self.inherited::<SceneResources>()
            .map_or_else(Default::default, |s| s.settings.get())
    }
    /** 借用当前挂载实例的状态与待处理操作，限定本轮声明的访问范围。 */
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

    /** 读取最近的祖先所提供的同类型配置。 */
    pub fn inherited<T: 'static>(&self) -> Option<Rc<T>> {
        self.inherited.get()
    }

    /** 读取祖先必须提供的服务。缺失时报告完整的类型名。 */
    #[track_caller]
    pub fn require<T: 'static>(&self) -> Rc<T> {
        self.inherited()
            .unwrap_or_else(|| panic!("缺少环境值 {}", std::any::type_name::<T>()))
    }

    /** 声明独立的具名可写状态，可与结构体状态同时使用。 */
    pub fn signal<T: Clone + 'static>(&mut self, name: &str, initial: T) -> Signal<T> {
        crate::Composition::current().remember(
            format!("named/{name}"),
            |_| true,
            || Signal::new(initial),
        )
    }

    /** 在实例首次挂载并完成子树声明后调用。 */
    pub fn on_mount(&mut self, start: impl FnOnce() + 'static) {
        self.effect("@mount", (), || {
            start();
            || {}
        });
    }

    /** 卸载时执行一次。 */
    pub fn on_unmount(&mut self, cleanup: impl FnOnce() + 'static) {
        self.effect("@unmount", (), || cleanup);
    }

    /** 当前声明的尺寸约束。实际边界由运行时在测量后分配。 */
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /** 子内容真正可用的宽度，已扣除内边距和滚动条。首次测量前先用声明值。 */
    pub fn available_width(&mut self) -> f32 {
        let initial = self
            .layout
            .width
            .unwrap_or_else(|| self.inherited.viewport_bounds().width);
        self.measured_width
            .get_or_insert_with(|| Signal::new(initial))
            .get()
    }

    /** 一个布局单位对应的物理像素数。图片选择解码尺寸时计入设备密度和用户缩放。 */
    pub fn pixel_scale(&self) -> f32 {
        self.inherited::<SceneResources>()
            .map_or(1., |resources| resources.pixel_scale.get())
    }

    /** 让文字的测量与绘制共享宿主的字号比例。 */
    pub fn font_size(&self, base: f32) -> f32 {
        self.inherited
            .get::<SceneResources>()
            .map_or(base, |scene| base * scene.font_scale.get())
    }

    /** 读取根视口的逻辑边界，窗口尺寸变化时重新渲染当前组件。 */
    pub fn viewport(&self) -> Bounds {
        self.inherited
            .get::<SceneResources>()
            .map_or_else(Bounds::default, |scene| scene.viewport.get())
    }

    /** 读取系统栏及屏幕缺口占用的逻辑边距。 */
    pub fn safe_area(&self) -> crate::Insets {
        self.inherited::<SceneResources>()
            .map_or_else(Default::default, |scene| scene.safe_area.get())
    }

    /** 获取可在事件或动画回调中提交音效的函数，由宿主统一播放。 */
    pub fn sound_player(&self) -> impl Fn(Sound) + 'static {
        let sound_output = self
            .inherited
            .get::<SceneResources>()
            .filter(|_| self.inherited.get::<Muted>().is_none())
            .map(|scene| scene.sound.clone());
        move |sound| {
            if let Some(output) = &sound_output {
                output.request(Some(sound));
            }
        }
    }

    /** 按需初始化组件的状态。多个字段应放入同一个状态结构。 */
    pub fn state<T: 'static>(&mut self, init: impl FnOnce() -> T) -> &mut T {
        self.state
            .get_or_insert_with(|| Box::new(init()))
            .downcast_mut()
            .expect("同一组件必须使用固定的状态类型")
    }

    /** 按组件内的唯一名称声明副作用，在本轮组件树更新完成后启动。

    等值依赖复用当前资源，变更时先清理再启动。声明消失或组件卸载时也会清理。
    用 `()` 表示在该声明的整个存续期间只启动一次。
    需要跟踪的信号应在 `render` 内读取后传入依赖，回调中的读取不建立声明依赖。
    */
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
        self.effects
            .push(ComponentEffect::new(key.into(), dependencies, setup));
    }
}

/** 资源失效或组件卸载时执行一次的清理操作。 */
type EffectCleanup = Box<dyn FnOnce()>;

/** 本轮声明申请的副作用，按键和依赖决定是否沿用上一轮资源。 */
pub(crate) struct ComponentEffect {
    /** 组件内稳定的副作用标识。 */
    pub(crate) key: String,
    /** 启动时的依赖值，保留原类型用于下轮比较。 */
    pub(crate) dependencies: Box<dyn Any>,
    /** 比较两轮声明的依赖类型和值。 */
    pub(crate) same_dependencies: fn(&dyn Any, &dyn Any) -> bool,
    /** 提交本轮声明时创建资源并返回清理函数。 */
    pub(crate) setup: Box<dyn FnOnce() -> EffectCleanup>,
}

impl ComponentEffect {
    /** 包装依赖比较和资源初始化逻辑，延后到提交时执行。 */
    pub(crate) fn new<D: PartialEq + 'static, C: FnOnce() + 'static>(
        key: String,
        dependencies: D,
        setup: impl FnOnce() -> C + 'static,
    ) -> Self {
        Self {
            key,
            dependencies: Box::new(dependencies),
            same_dependencies: |previous, current| {
                previous
                    .downcast_ref::<D>()
                    .zip(current.downcast_ref::<D>())
                    .is_some_and(|(previous, current)| previous == current)
            },
            setup: Box::new(move || Box::new(setup())),
        }
    }
}

/** 从最近祖先开始查找共享配置的不可变链。 */
#[derive(Clone, Default)]
pub(crate) struct ContextValues(/** 当前作用域最近的一项配置。 */ Option<Rc<ContextEntry>>);

/** 标记子树不发送交互反馈音。 */
pub(crate) struct Muted;

/** 同一窗口的所有组件共享的状态与宿主服务。 */
pub(crate) struct SceneResources {
    /** 当前窗口的异步结果接收队列。 */
    pub dispatcher: Rc<crate::Dispatcher>,
    /** 音量、动效和焦点提示等交互偏好。 */
    pub settings: Signal<crate::InteractionSettings>,
    /** 窗口可用于界面布局的逻辑区域。 */
    pub viewport: Signal<Bounds>,
    /** 按当前界面比例换算后的窗口遮挡。 */
    pub safe_area: Signal<crate::Insets>,
    /** 本窗口的短音效队列。 */
    pub sound: Rc<SoundOutput>,
    /** 字号相对于设计字号的倍率。 */
    pub font_scale: Signal<f32>,
    /** 从逻辑单位到设备像素的换算倍率。 */
    pub pixel_scale: Signal<f32>,
    /** 当前布局是否触发了依赖宽度的重声明。 */
    pub width_changed: Cell<bool>,
    /** 导航切换时的焦点交接。 */
    pub pages: crate::navigation::PageFocus,
}

/** 按输入顺序保存窗口尚未消费的短音效。 */
#[derive(Default)]
pub(crate) struct SoundOutput(/** 按请求顺序消费的有界队列。 */ RefCell<VecDeque<Sound>>);

impl SoundOutput {
    /** 追加一次有效反馈，超过十六条时丢弃最早的请求。 */
    pub(crate) fn request(&self, sound: Option<Sound>) {
        if let Some(sound) = sound {
            /* 同一显示帧可以包含多次输入。保留这些音效，避免后一次覆盖前一次。 */
            let mut pending = self.0.borrow_mut();
            if pending.len() == 16 {
                pending.pop_front();
            }
            pending.push_back(sound);
        }
    }

    /** 取出并消费最早的一次反馈。 */
    pub(crate) fn take(&self) -> Option<Sound> {
        self.0.borrow_mut().pop_front()
    }

    /** 丢弃尚未播放的请求，防止恢复窗口时补播。 */
    pub(crate) fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

/** 保存一项局部配置和上层配置的链接。 */
struct ContextEntry {
    /** 当前层提供的共享值，按具体类型查询。 */
    value: Rc<dyn Any>,
    /** 未命中当前类型时继续查询的上层配置。 */
    parent: ContextValues,
}

impl ContextValues {
    /** 按配置链的实际来源判断子树能否复用。 */
    pub(crate) fn same_source(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (None, None) => true,
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }

    /** 读取窗口的逻辑可见区域。 */
    pub(crate) fn viewport_bounds(&self) -> Bounds {
        self.get::<SceneResources>()
            .map_or_else(Bounds::default, |scene| scene.viewport.peek())
    }

    /** 将窗口服务设为配置链的根。 */
    pub(crate) fn for_scene(resources: Rc<SceneResources>) -> Self {
        Self::default()
            .extend(Some(Rc::new(crate::UiState::default())))
            .extend(Some(resources.dispatcher.clone()))
            .extend(Some(resources))
    }

    /** 标记组件依赖的可用宽度发生了变化。 */
    pub(crate) fn width_changed(&self) {
        if let Some(resources) = self.get::<SceneResources>() {
            resources.width_changed.set(true);
        }
    }

    /** 追加当前节点的配置并保留父级链。 */
    pub(crate) fn extend(&self, value: Option<Rc<dyn Any>>) -> Self {
        match value {
            Some(value) => Self(Some(Rc::new(ContextEntry {
                value,
                parent: self.clone(),
            }))),
            None => self.clone(),
        }
    }

    /** 从内向外查找类型匹配的最近配置。 */
    pub(crate) fn get<T: 'static>(&self) -> Option<Rc<T>> {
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

/** 验证批量输入下的音效反馈。 */
#[cfg(test)]
mod sound_tests {
    use super::*;

    /** 检查批量输入保留反馈直到启用静音。 */
    #[test]
    fn batched_input_preserves_feedback_until_muted() {
        let output = SoundOutput::default();
        output.request(Some(Sound::Button));
        output.request(None);
        output.request(Some(Sound::Click));
        output.request(Some(Sound::Click));
        assert_eq!(output.take(), Some(Sound::Button));
        assert_eq!(output.take(), Some(Sound::Click));
        assert_eq!(output.take(), Some(Sound::Click));
        for _ in 0..100 {
            output.request(Some(Sound::Toast));
        }
        assert_eq!(output.0.borrow().len(), 16);
        output.clear();
        assert_eq!(output.take(), None);
    }
}
