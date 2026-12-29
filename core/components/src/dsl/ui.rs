/*! 普通函数组合、身份分组和挂载生命周期。 */
use super::*;
use minecraftui_runtime::{Composition, Element, Rect};
use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    panic::Location,
};

/** 声明一组同级界面节点。普通自定义 View 直接接收 &mut Ui。 */
pub struct Ui {
    /** 按添加顺序保留的待挂载声明。 */
    pub(super) children: Vec<Box<dyn Declaration>>,
    /** 保存局部状态与生命周期回调的组合环境。 */
    pub(super) composition: Composition,
    /** 当前声明继承的类型化上下文。 */
    pub(super) provided: Vec<Rc<dyn Any>>,
    /** 局部状态所归属的逻辑父级路径。 */
    parent: String,
    /** 当前显式分组键的编码前缀。 */
    prefix: String,
    /** 各调用位置已登记的声明次数。 */
    counts: HashMap<u64, usize>,
    /** 本次声明已使用的局部键集合。 */
    groups: HashSet<String>,
}

impl Default for Ui {
    /** 返回首次声明使用的默认配置。 */
    fn default() -> Self {
        Self::new()
    }
}

impl Ui {
    /** 创建根声明或当前组件的独立内容。 */
    pub fn new() -> Self {
        let composition = Composition::current();
        let parent = format!("body-{}", composition.index());
        let mut provided: Vec<Rc<dyn Any>> = Vec::new();
        if composition.inherited::<MinecraftFilePicker>().is_none() {
            provided.push(Rc::new(MinecraftFilePicker::default()));
        }
        Self::with_parent(parent, composition, provided)
    }

    /** 在声明根视图前读入宿主的快照。 */
    pub fn with_snapshot(snapshot: &minecraftui_runtime::UiSnapshot) -> Self {
        let mut ui = Self::new();
        ui.composition = ui.composition.restored(snapshot);
        ui
    }

    /** 为指定逻辑父级创建独立的身份分配范围。 */
    fn with_parent(parent: String, composition: Composition, provided: Vec<Rc<dyn Any>>) -> Self {
        Self {
            parent,
            composition,
            provided,
            prefix: String::new(),
            counts: HashMap::new(),
            groups: HashSet::new(),
            children: Vec::new(),
        }
    }

    /** 嵌套布局沿用同一声明期，局部数据由逻辑父级隔离。 */
    pub(super) fn nested(&self, id: &str) -> Self {
        Self::with_parent(
            format!("{}/{}", self.parent, id),
            self.composition.clone(),
            self.provided.clone(),
        )
    }

    /** 调用位置只在当前构建版本内有效。测试标签、路由及恢复键均独立管理。 */
    #[track_caller]
    pub(super) fn identity(&mut self, kind: &str) -> String {
        let mut hash = DefaultHasher::new();
        (Location::caller(), kind, &self.prefix).hash(&mut hash);
        let position = hash.finish();
        let index = self.counts.entry(position).or_default();
        let id = format!("@{position:x}.{}", *index);
        *index += 1;
        id
    }

    /** 将显式键的作用域限制在本组，不额外创建行、列或占位节点。 */
    #[track_caller]
    pub fn key<R>(&mut self, key: impl ToString, content: impl FnOnce(&mut Ui) -> R) -> R {
        let key = key.to_string();
        let base = self.prefix.len();
        self.prefix.push_str(&format!("{}:{key}/", key.len()));
        assert!(
            self.groups.insert(self.prefix.clone()),
            "同一父级重复声明键 {key:?}，路径 {}",
            self.prefix
        );
        let result = content(self);
        self.prefix.truncate(base);
        result
    }

    /** 插入、过滤、重排时，让控件和局部状态跟随稳定的数据键。 */
    #[track_caller]
    pub fn items_by_key<I: IntoIterator, K: ToString>(
        &mut self,
        items: I,
        mut key: impl FnMut(&I::Item) -> K,
        mut content: impl FnMut(&mut Ui, I::Item),
    ) {
        let group = self.identity("items");
        self.key(group, |ui| {
            for item in items {
                ui.key(key(&item), |ui| content(ui, item));
            }
        });
    }

    /** 可独立订阅响应式读取、持有局部状态和清理资源的组合。普通函数不必使用该入口。 */
    #[track_caller]
    pub fn view(&mut self, compose: impl Fn(&mut Ui) + 'static) -> Builder<'_, impl Component> {
        self.component(View(compose))
    }

    /** 用显式输入声明可复用的视图。函数不能捕获外部变量，所有影响绘制和事件的参数都应参加相等比较。 */
    #[track_caller]
    pub fn view_with<P: PartialEq + 'static>(
        &mut self,
        props: P,
        content: fn(&mut Ui, &P),
    ) -> Builder<'_, impl Component> {
        self.component(InputView { props, content })
    }

    /** 按调用位置初始化一次。仅在局部声明不再出现或父级卸载时丢弃。 */
    #[track_caller]
    pub fn remember<T: Clone + 'static>(&mut self, initial: impl FnOnce() -> T) -> T {
        self.keep(|_| true, initial)
    }

    /** 依赖改变时重新初始化，适合以记录为单位的编辑草稿。 */
    #[track_caller]
    pub fn remember_by<K: Clone + PartialEq + 'static, T: Clone + 'static>(
        &mut self,
        key: K,
        initial: impl FnOnce() -> T,
    ) -> T {
        self.keep(|entry: &(K, T)| entry.0 == key, || (key.clone(), initial()))
            .1
    }

    /** 复用匹配依赖的局部值，首次或换绑时初始化。 */
    #[track_caller]
    pub(super) fn keep<T: Clone + 'static>(
        &mut self,
        reuse: impl FnOnce(&T) -> bool,
        initial: impl FnOnce() -> T,
    ) -> T {
        let id = self.identity(std::any::type_name::<T>());
        self.composition
            .remember(format!("{}/{id}", self.parent), reuse, initial)
    }

    /** 在当前组合中保留可写值。状态变化会唤醒实际读取它的视图。 */
    #[track_caller]
    pub fn state<T: Clone + 'static>(&mut self, initial: T) -> Signal<T> {
        self.remember(|| Signal::new(initial))
    }

    /** 仅显式键参与保存。请勿在这里放置口令、令牌或业务原始数据。 */
    pub fn saveable<T: minecraftui_runtime::Saveable>(
        &self,
        key: impl Into<String>,
        initial: T,
    ) -> Signal<T> {
        self.require::<minecraftui_runtime::UiState>()
            .signal(key, initial)
    }

    /** 自动绑定轻量锚点，插入与重排后优先按业务键定位。 */
    #[track_caller]
    pub fn saveable_scroll(
        &mut self,
        key: impl Into<String>,
    ) -> minecraftui_runtime::ScrollController {
        use minecraftui_runtime::{ScrollAnchor, ScrollController};
        let anchor = self.saveable(key, ScrollAnchor::default());
        self.keep(
            |old: &(Signal<ScrollAnchor>, ScrollController)| old.0.same_source(&anchor),
            || {
                (
                    anchor.clone(),
                    ScrollController::from_anchor(anchor.clone()),
                )
            },
        )
        .1
    }

    /** 将工作线程的结果送回本次挂载与绑定。换绑、移除或关窗后旧请求不再写入。 */
    #[track_caller]
    pub fn reply_to<T: Clone + PartialEq + Send + 'static>(
        &mut self,
        target: &Signal<T>,
    ) -> minecraftui_runtime::Requests<T> {
        let dispatcher = self.require::<minecraftui_runtime::Dispatcher>();
        let delivery = self.keep(
            |current: &Rc<minecraftui_runtime::Delivery<T>>| current.matches(target),
            || dispatcher.register(target),
        );
        delivery.requests()
    }

    /** 局部同类型配置优先，同时传给此处声明的后代组件。 */
    pub fn provide<T: 'static, R>(&mut self, value: T, content: impl FnOnce(&mut Ui) -> R) -> R {
        self.provide_shared(Rc::new(value), content)
    }

    /** 允许宿主和多个子树共享同一服务实例。 */
    pub fn provide_shared<T: 'static, R>(
        &mut self,
        value: Rc<T>,
        content: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        self.provided.push(value);
        let result = content(self);
        self.provided.pop();
        result
    }

    /** 可选环境，返回值沿用原服务的所有权。 */
    pub fn inherited<T: 'static>(&self) -> Option<Rc<T>> {
        self.provided
            .iter()
            .rev()
            .find_map(|value| value.clone().downcast().ok())
            .or_else(|| self.composition.inherited())
    }

    /** 读取必需的宿主服务。 */
    #[track_caller]
    pub fn require<T: 'static>(&self) -> Rc<T> {
        self.inherited()
            .unwrap_or_else(|| panic!("缺少环境值 {}", std::any::type_name::<T>()))
    }

    /** 以最近挂载组件的实际宽度处理响应式布局。 */
    pub fn available_width(&self) -> f32 {
        self.composition.available_width()
    }

    /** 当前窗口的逻辑区域。 */
    pub fn viewport(&self) -> Bounds {
        self.composition.viewport()
    }

    /** 读取系统栏和缺口的逻辑边距。背景可铺满视口，仅对需要避让的内容加边距。 */
    pub fn safe_area(&self) -> minecraftui_runtime::Insets {
        self.composition.safe_area()
    }

    /** 获得参与阈值计算的缩放字号。控件自身仍接收基准字号。 */
    pub fn font_size(&self, base: f32) -> f32 {
        self.composition.font_size(base)
    }

    /** 依赖改变、条件移除或卸载时清理上一次启动的资源。 */
    #[track_caller]
    pub fn effect<D: PartialEq + 'static, C: FnOnce() + 'static>(
        &mut self,
        dependencies: D,
        setup: impl FnOnce() -> C + 'static,
    ) {
        let id = self.identity("effect");
        self.composition
            .effect(format!("{}/{id}", self.parent), dependencies, setup);
    }

    /** 首次挂载完成后执行一次。 */
    #[track_caller]
    pub fn on_mount(&mut self, start: impl FnOnce() + 'static) {
        self.effect((), || {
            start();
            || {}
        });
    }

    /** 声明离开界面时执行一次。 */
    #[track_caller]
    pub fn on_unmount(&mut self, cleanup: impl FnOnce() + 'static) {
        self.effect((), || cleanup);
    }

    /** 在自定义宿主中挂载，使用核心运行时的默认度量。 */
    pub fn mount(self) -> Scene {
        self.into_root().mount()
    }

    /** 使用宿主注入的共享配置挂载。 */
    pub fn mount_with_context<T: 'static>(self, value: Rc<T>) -> Scene {
        self.into_root().with_context(value).mount()
    }

    /** 交给应用入口装配文本度量、资源等宿主服务。 */
    pub fn into_root(self) -> Node {
        let picker = self.require::<MinecraftFilePicker>();
        self.composition
            .clone()
            .root(self.into_nodes())
            .with_context(picker)
    }
}

/** 使用可比较输入和无捕获函数的组合声明。 */
struct InputView<P> {
    /** 本次声明的完整参数。 */
    props: P,
    /** 处理布局与事件绑定的纯声明函数。 */
    content: fn(&mut Ui, &P),
}

impl<P: PartialEq + 'static> Component for InputView<P> {
    /** 同一声明函数且输入相等时，保留上次子树并继续跟踪其中的信号。 */
    fn same_inputs(&self, previous: &dyn Component) -> bool {
        (previous as &dyn Any)
            .downcast_ref::<Self>()
            .is_some_and(|old| {
                std::ptr::fn_addr_eq(self.content, old.content) && self.props == old.props
            })
    }

    /** 让运行时按实际调用位置管理子树身份。 */
    fn render(&self, _: &mut minecraftui_runtime::ComponentContext<'_>) -> Element {
        let mut ui = Ui::new();
        (self.content)(&mut ui, &self.props);
        Element::new(Rect::new(0.)).with_children(0., ui.into_nodes())
    }
}

/** 将普通组合函数挂载为可独立重声明的组件。 */
struct View<F>(/** 需要独立跟踪声明依赖的普通组合函数。 */ F);
impl<F: Fn(&mut Ui) + 'static> Component for View<F> {
    /** 执行界面组合函数并收集生成的子节点。 */
    fn render(&self, _context: &mut minecraftui_runtime::ComponentContext<'_>) -> Element {
        let mut ui = Ui::new();
        (self.0)(&mut ui);
        Element::new(Rect::new(0.)).with_children(0., ui.into_nodes())
    }
}
