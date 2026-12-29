/*! 行、列与叠层共用的布局属性与交互。 */
use super::*;
use crate::design::composite::CompositeFace;
use minecraftui_runtime::{Activation, Element, InputSource, SemanticRole, Sound};

/** 决定容器按行、列还是叠放方式布局。 */
enum Direction {
    /** 沿水平方向依次排列。 */
    Row,
    /** 沿竖直方向依次排列。 */
    Column,
    /** 在同一分配区域内按声明顺序叠放。 */
    Stack,
}

/** 行、列与叠层使用同一套子内容声明和输入处理。 */
pub struct StackContent {
    /** 内容排列方向。 */
    direction: Direction,
    /** 相邻内容之间的逻辑间距。 */
    gap: f32,
    /** 容器内部声明子节点的作用域。 */
    children: Ui,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Option<Binding<bool>>,
    /** 发起一次有效操作的回调。 */
    activate: Option<Box<dyn FnMut(InputSource)>>,
    /** 可见时优先处理返回，用于临时展开的面板。 */
    back: Option<Box<dyn FnMut() -> bool>>,
    /** 当前容器向宿主公开的语义角色。 */
    role: SemanticRole,
    /** 当前标记的选中状态。 */
    checked: Option<Binding<bool>>,
    /** 指针悬停时的显示配置。 */
    hover: Option<u32>,
    /** 容器外框的颜色覆盖值。 */
    frame: Option<u32>,
}

impl Ui {
    /** 从上到下排列子节点。 */
    #[track_caller]
    pub fn column(&mut self) -> Builder<'_, StackContent> {
        self.container_layout(Direction::Column)
    }

    /** 水平排列子节点。未指定宽度的子节点平分剩余空间。 */
    #[track_caller]
    pub fn row(&mut self) -> Builder<'_, StackContent> {
        self.container_layout(Direction::Row)
    }

    /** 参与测量的子项取最大占用。按声明顺序绘制，上层先接收输入。 */
    #[track_caller]
    pub fn stack(&mut self) -> Builder<'_, StackContent> {
        self.container_layout(Direction::Stack)
    }

    /** 将容器方向和排版参数转成布局约束。 */
    #[track_caller]
    fn container_layout(&mut self, direction: Direction) -> Builder<'_, StackContent> {
        let id = self.identity("layout");
        let children = self.nested(&id);
        let color = self
            .inherited::<MinecraftTheme>()
            .map_or(crate::oreui_theme::ORE_COLORS.surface_light, |theme| {
                theme.surface_light
            });
        let container = StackContent {
            direction,
            children,
            gap: 0.,
            disabled: None,
            activate: None,
            back: None,
            role: SemanticRole::Button,
            checked: None,
            hover: Some(color),
            frame: None,
        };
        self.builder(id, container, |id, layout, stack, _| {
            stack.finish(id, layout)
        })
    }
}

impl StackContent {
    /** 将子树和容器交互规则交给布局系统。 */
    fn finish(self, id: String, layout: Layout) -> Node {
        let nodes = self.children.into_nodes();
        let node = match self.direction {
            Direction::Column => Node::column(id, layout, self.gap, nodes),
            Direction::Row => Node::row(id, layout, self.gap, nodes),
            Direction::Stack => Node::stack(id, layout, nodes),
        };
        if self.activate.is_none()
            && self.back.is_none()
            && self.disabled.is_none()
            && self.frame.is_none()
        {
            return node;
        }
        let mut handler = self.activate;
        let role = if handler.is_some() {
            self.role
        } else {
            SemanticRole::Group
        };
        let mut surface = Element::new(CompositeFace {
            hover: handler.as_ref().and(self.hover),
            frame: self.frame,
        });
        if let Some(back) = self.back {
            surface = surface.on_escape(back);
        }
        if let Some(checked) = self.checked {
            surface = surface
                .with_accessibility_checked(Binding::from_reader(move || Some(checked.get())));
        }
        if handler.is_some() || self.disabled.is_some() {
            let disabled = self.disabled.unwrap_or_else(|| false.into());
            surface = surface.with_activation(Activation::new(role, disabled, move |source| {
                handler.as_mut()?(source);
                Some(Sound::Click)
            }));
        }
        node.with_container_surface(surface)
    }
}

impl Builder<'_, StackContent> {
    /** 单次有效的指针或键盘激活。内部有独立操作的控件优先接收。 */
    pub fn on_activate(mut self, handler: impl FnMut(InputSource) + 'static) -> Self {
        self.properties().activate = Some(Box::new(handler));
        self
    }

    /** 在页面返回之前处理可见容器的退出动作。返回 true 表示消费本次请求。 */
    pub fn on_back(mut self, handler: impl FnMut() -> bool + 'static) -> Self {
        self.properties().back = Some(Box::new(handler));
        self
    }

    /** 禁用整个交互区域，包括后代的焦点与输入。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.properties().disabled = Some(disabled.into());
        self
    }

    /** 整个容器共用一个布尔状态。激活时先写回，再通知一次变更，独立子操作照常优先。 */
    pub fn bind_toggle(
        self,
        role: SemanticRole,
        value: &Signal<bool>,
        mut on_change: impl FnMut(ValueChange<bool>) + 'static,
    ) -> Self {
        assert!(
            matches!(role, SemanticRole::Switch | SemanticRole::Checkbox),
            "双向布尔切换需要开关或复选语义"
        );
        let writer = value.clone();
        self.toggle_role(role, value).on_activate(move |source| {
            let old_value = writer.peek();
            let new_value = !old_value;
            if writer.set(new_value) {
                on_change(ValueChange {
                    old_value,
                    new_value,
                    source,
                });
            }
        })
    }

    /** 将一个整行操作声明成开关或选项，选中状态与显示值共用数据。 */
    pub fn toggle_role(mut self, role: SemanticRole, checked: impl Into<Binding<bool>>) -> Self {
        assert!(matches!(
            role,
            SemanticRole::Switch | SemanticRole::Checkbox | SemanticRole::Radio
        ));
        self.properties().role = role;
        self.properties().checked = Some(checked.into());
        self
    }

    /** 设置整行悬停的背景色。 */
    pub fn hover_color(mut self, color: Option<u32>) -> Self {
        self.properties().hover = color;
        self
    }

    /** 使用单条外框包围组合内容。 */
    pub fn frame_color(mut self, color: u32) -> Self {
        self.properties().frame = Some(color);
        self
    }
    /** 水平排列时，放不下的子项移到下一行，行间沿用 gap。 */
    pub fn wrap(self, enabled: bool) -> Self {
        self.declaration.layout.wrap = enabled;
        self
    }

    /** 分配主轴上的剩余空间，gap 为最小间距。 */
    pub fn justify(self, alignment: MainAxisAlignment) -> Self {
        self.declaration.layout.justify = alignment;
        self
    }

    /** 指定内容在可用空间内的对齐方式。 */
    pub fn align(self, alignment: CrossAxisAlignment) -> Self {
        self.declaration.layout.align = alignment;
        self
    }

    /** 指定相邻子节点在排列方向上的间距。 */
    pub fn gap(mut self, gap: f32) -> Self {
        self.properties().gap = gap;
        self
    }

    /** 在容器自己的子作用域中声明节点。 */
    pub fn content(mut self, compose: impl FnOnce(&mut Ui)) -> Self {
        compose(&mut self.properties().children);
        self
    }
}
