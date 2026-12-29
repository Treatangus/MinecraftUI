/*! Ore 控件的声明式构造和公共属性。 */
use crate::*;
use minecraftui_runtime::*;
use std::{any::Any, ops::RangeInclusive, rc::Rc, sync::Arc};
/** 行、列与叠层共用的布局属性与交互。 */
mod containers;
/** 链式属性和 Modifier 使用同一套展开规则。直接设置时不构建中间列表。 */
mod modifier;
pub use modifier::Modifier;
/** 普通函数组合、身份分组和挂载生命周期。 */
mod ui;
pub use containers::StackContent;
pub use ui::Ui;

/** 将控件属性转接到声明式构建器，布局配置仍由 Builder 单独处理。 */
macro_rules! control_properties {
    ($control:ty { $($(#[$info:meta])+ $method:ident: $value:ty),+ $(,)? }) => {
        impl Builder<'_, $control> {
            $(
                $(#[$info])+
                #[track_caller]
                pub fn $method(self, value: $value) -> Self {
                    #[cfg(debug_assertions)]
                    let this = self.check_binding(stringify!($method));
                    #[cfg(not(debug_assertions))]
                    let this = self;
                    this.configure(|control| control.$method(value))
                }
            )+
        }
    };
}

/** 为具名内容区域生成可反复渲染子内容的方法。 */
macro_rules! content_methods {
    ($control:ty { $($(#[$info:meta])+ $method:ident),+ $(,)? }) => {
        impl Builder<'_, $control> {
            $(
                $(#[$info])+
                pub fn $method(self, compose: impl Fn(&mut Ui) + 'static) -> Self {
                    self.configure(|control| control.$method(named_content(compose)))
                }
            )+
        }
    };
}

impl Ui {
    /** 直接声明实现了 Component 的自定义控件。 */
    #[track_caller]
    pub fn component<C: Component>(&mut self, component: C) -> Builder<'_, C> {
        let id = self.identity(std::any::type_name::<C>());
        self.component_with_identity(id, component)
    }

    /** 声明可组合组件。组件属性由调用者配置，布局可以继续链式配置。 */
    fn component_with_identity<C: Component>(
        &mut self,
        id: impl Into<String>,
        component: C,
    ) -> Builder<'_, C> {
        self.builder(id, component, |id, layout, component, _| {
            Node::component(id, layout, component)
        })
    }

    /** 在当前容器登记一条声明，返回只配置该声明的构建器。 */
    fn builder<T: 'static>(
        &mut self,
        id: impl Into<String>,
        content: T,
        node: fn(String, Layout, T, Option<Box<ChildContent>>) -> Node,
    ) -> Builder<'_, T> {
        /* 节点立即加入当前容器，链式调用只配置这条已注册的声明。 */
        self.children.push(Box::new(TypedDeclaration {
            #[cfg(debug_assertions)]
            bindings: Vec::new(),
            id: id.into(),
            provided: self.provided.clone(),
            layout: Layout::default(),
            accessibility_label: None,
            options: Default::default(),
            content: Some(content),
            children: None,
            node,
        }));
        let declaration = self
            .children
            .last_mut()
            .and_then(|declaration| (declaration.as_mut() as &mut dyn Any).downcast_mut())
            .expect("刚注册的声明必须具有对应的控件类型");
        Builder { declaration }
    }

    /** 保持声明顺序，生成可挂载的同级节点。 */
    fn into_nodes(self) -> Vec<Node> {
        self.children
            .into_iter()
            .map(|declaration| declaration.into_node())
            .collect()
    }
}

/** 在链式配置结束后将声明转成可挂载节点。 */
trait Declaration: Any {
    /** 结束当前声明并创建可挂载的节点。 */
    fn into_node(self: Box<Self>) -> Node;
}

impl Declaration for Node {
    /** 结束当前声明并创建可挂载的节点。 */
    fn into_node(self: Box<Self>) -> Node {
        *self
    }
}

/** 在构建期间保存具体控件、布局属性和子内容。 */
struct TypedDeclaration<T> {
    /** 仅在调试时记录同一属性不同来源的覆盖，不保留应用值。 */
    #[cfg(debug_assertions)]
    bindings: Vec<(&'static str, &'static str)>,
    /** 当前声明继承的类型化上下文。 */
    provided: Vec<Rc<dyn Any>>,
    /** 当前作用域内的稳定标识。 */
    id: String,
    /** 子内容的布局配置。 */
    layout: Layout,
    /** 供宿主语义树读取的标签。 */
    accessibility_label: Option<Binding<String>>,
    /** 与当前控件关联的配置。 */
    options: minecraftui_runtime::NodeOptions,
    /** 等待配置或转成交互节点的控件实例。 */
    content: Option<T>,
    /** 按显示顺序排列的子节点。 */
    children: Option<Box<ChildContent>>,
    /** 按布局、属性和子内容构造节点的函数。 */
    node: fn(String, Layout, T, Option<Box<ChildContent>>) -> Node,
}

impl<T: 'static> Declaration for TypedDeclaration<T> {
    /** 结束当前声明并创建可挂载的节点。 */
    fn into_node(self: Box<Self>) -> Node {
        let content = self.content.expect("挂载前必须完成控件配置");
        let node = (self.node)(self.id, self.layout, content, self.children)
            .with_options(self.options)
            .with_environment(&self.provided);
        match self.accessibility_label {
            Some(label) => node.with_accessibility_label(label),
            None => node,
        }
    }
}

/** 同一容器收集的子节点及其间距。 */
#[derive(Default)]
struct ChildContent {
    /** 相邻内容之间的逻辑间距。 */
    gap: f32,
    /** 子容器在声明期间使用的独立作用域。 */
    ui: Option<Ui>,
}

impl ChildContent {
    /** 取出子内容的间距与节点，区分未设置和空内容。 */
    fn into_nodes(self: Box<Self>) -> Option<(f32, Vec<Node>)> {
        let Self { gap, ui } = *self;
        ui.map(|ui| (gap, ui.into_nodes()))
    }
}

/** 配置一条已经加入父容器的节点声明。 */
pub struct Builder<'ui, T> {
    /** 当前构建器唯一可以更新的已登记声明。 */
    declaration: &'ui mut TypedDeclaration<T>,
}

/** 宽高允许分别使用像素、百分比或父容器的剩余空间。 */
pub struct Size(/** 横向尺寸约束。 */ Length, /** 纵向尺寸约束。 */ Length);

impl<W: Into<Length>, H: Into<Length>> From<(W, H)> for Size {
    /** 将输入转换为 Size，保留原值的类型语义。 */
    fn from((width, height): (W, H)) -> Self {
        Self(width.into(), height.into())
    }
}

impl From<MinecraftAvatarSize> for Size {
    /** 将输入转换为 Size，保留原值的类型语义。 */
    fn from(size: MinecraftAvatarSize) -> Self {
        Self::from(<(f32, f32)>::from(size))
    }
}

impl<T> Builder<'_, T> {
    /** 同一属性按写入顺序取末项。仅调试版提示在默认、受控和双向绑定间切换的声明。 */
    #[cfg(debug_assertions)]
    #[track_caller]
    fn check_binding(self, method: &'static str) -> Self {
        let name = method
            .strip_prefix("bind_")
            .or_else(|| method.strip_prefix("default_"))
            .unwrap_or(method);
        if !matches!(
            name,
            "value" | "checked" | "text" | "selection" | "open" | "expanded"
        ) {
            return self;
        }
        let bindings = &mut self.declaration.bindings;
        if let Some((_, previous)) = bindings.iter_mut().find(|(key, _)| *key == name) {
            if *previous != method {
                eprintln!(
                    "{}  {} 的 {} 已被 {} 覆盖",
                    std::panic::Location::caller(),
                    std::any::type_name::<T>(),
                    previous,
                    method
                );
                *previous = method;
            }
        } else {
            bindings.push((name, method));
        }
        self
    }

    /** 允许扩展库修改本控件的属性，不暴露相邻声明。 */
    pub fn map_props(self, apply: impl FnOnce(T) -> T) -> Self {
        self.configure(apply)
    }

    /** 获取当前声明的手势处理集合。 */
    fn gestures(&mut self) -> &mut GestureHandlers {
        Rc::make_mut(
            self.declaration
                .options
                .gestures
                .get_or_insert_with(Default::default),
        )
    }

    /** 注册长按，成立后不再触发普通单击或按住连发。 */
    pub fn on_long_press(mut self, handler: impl FnMut(InputSource) + 'static) -> Self {
        self.gestures().long_press = Some(Rc::new(std::cell::RefCell::new(handler)));
        self
    }

    /** 仅显式注册双击的目标需要等待第二次按压。 */
    pub fn on_double_click(mut self, handler: impl FnMut(InputSource) + 'static) -> Self {
        self.gestures().double_click = Some(Rc::new(std::cell::RefCell::new(handler)));
        self
    }

    /** 观察本区域及其后代已完成的激活。通知不参与命中和反馈。 */
    pub fn observe_activation(mut self, observer: impl Fn(ActivationEvent) + 'static) -> Self {
        self.gestures().observer = Some(Rc::new(observer));
        self
    }

    /** 显式设置自动化定位标签，变化时保留实例。 */
    pub fn test_tag(self, tag: impl Into<String>) -> Self {
        self.declaration.options.test_tag = Some(tag.into());
        self
    }

    /** 将子树作为父级操作的视觉部分，避免重复的点击、焦点和朗读。 */
    pub fn decorative(self, enabled: bool) -> Self {
        self.declaration.options.decorative = enabled;
        self
    }

    /** 与相邻成员共享分隔线。父级支持缩进时，缩进从内容起点计算。 */
    pub fn grouped(self, inset: f32) -> Self {
        self.declaration.options.group_inset = Some(inset.max(0.));
        self
    }

    /** 让外层分区省去其默认内边距。 */
    pub fn edge_to_edge(self, enabled: bool) -> Self {
        self.declaration.options.edge_to_edge = enabled;
        self
    }

    /** 指针悬停或键盘聚焦时显示说明。复杂内容可使用独立的 ui.tooltip。 */
    pub fn tooltip(self, value: impl Into<Binding<String>>) -> Self {
        self.declaration.options.tooltip = Some(value.into());
        self
    }
    /** 为当前语义节点提供补充说明。 */
    pub fn accessibility_description(self, value: impl Into<Binding<String>>) -> Self {
        self.declaration.options.description = Some(value.into());
        self
    }

    /** 为图标按钮或自定义内容提供可朗读的名称，支持响应式多语言文案。 */
    pub fn accessibility_label(self, label: impl Into<Binding<String>>) -> Self {
        self.declaration.accessibility_label = Some(label.into());
        self
    }

    /** 按调用顺序替换控件声明，不重新登记节点。 */
    fn configure(self, apply: impl FnOnce(T) -> T) -> Self {
        let content = self.declaration.content.take().expect("控件声明缺少配置");
        self.declaration.content = Some(apply(content));
        self
    }

    /** 借用当前构建器独占的控件属性。 */
    fn properties(&mut self) -> &mut T {
        self.declaration.content.as_mut().expect("控件声明缺少配置")
    }

    /** 按需创建用于收集子节点的容器。 */
    fn child_content(&mut self) -> &mut ChildContent {
        self.declaration.children.get_or_insert_with(Box::default)
    }
}

/** 将内容构造函数转换为可重复创建节点列表的工厂。 */
fn named_content(compose: impl Fn(&mut Ui)) -> impl Fn() -> Vec<Node> {
    move || {
        let mut ui = Ui::new();
        compose(&mut ui);
        ui.into_nodes()
    }
}

/** 通用锚点浮层与窗口覆盖层。内容由同一个组合函数完整声明。 */
mod floating;
/** 按需挂载的普通组合函数与固定高度的 Ore 滚动面板。 */
mod lazy;
pub use floating::{Layer, LayerDismissReason};
/** 基础交互、标签和分隔线的声明式入口。 */
mod basic;
/** 表格与数据表格的声明式入口。 */
mod data;
/** 进度、消息和反馈的声明式入口。 */
mod feedback;
/** 表单、输入与选择的声明式入口。 */
mod forms;
/** 菜单、提示和模态层的声明式入口。 */
mod layers;
/** 容器、网格和滚动视口的声明式入口。 */
mod layout;
/** 图标、图像和皮肤模型的声明式入口。 */
mod media;
/** 导航、列表与分页的声明式入口。 */
mod navigation;
/** 应用外壳、抽屉和工具栏的声明式入口。 */
mod shell;
/** 面板、卡片和分区的声明式入口。 */
mod surfaces;
/** 文案、排版和语言作用域的声明式入口。 */
mod text;
