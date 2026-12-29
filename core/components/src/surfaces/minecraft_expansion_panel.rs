/*! 可独立使用或由面板组管理的展开区域。 */

use std::{
    cell::{Cell, RefCell},
    f32::consts::PI,
    rc::Rc,
};

use minecraftui_runtime::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, CrossAxisAlignment, Element,
    ElementExt, InputSource, Insets, Layout, Length, Node, Rect, RectFrame, Signal, Sound,
    ValueChange, VisualState,
};

use crate::{
    Density, FrameMode, MinecraftDivider, MinecraftText,
    design::{
        composite::{CompositeFace, content_region, region_width},
        frame::NestedContent,
    },
    media::icon_node::named_icon,
    minecraft_icon::paint_named_icon,
    ore_ui::{Bevel, animation_progress, interpolate, rect},
    oreui_colors::{BACKGROUND, INK, SURFACE, SURFACE_LIGHT, TEXT, TEXT_MUTED},
};

/** 折叠面板标题行的高度。 */
const HEADER_HEIGHT: f32 = 44.0;
/** 折叠面板边框的厚度。 */
const FRAME: f32 = 2.0;
/** 面板展开和折叠过渡所需的毫秒数。 */
const TRANSITION_MS: u64 = 150;

/** 可用作展开值的数字或字符串业务标识。 */
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MinecraftExpansionValue {
    /** 数字类型的展开项业务键。 */
    Number(/** 标识展开面板的整数键。 */ i64),
    /** 文本值。 */
    Text(/** 标识展开面板的字符串键。 */ String),
}

impl From<i64> for MinecraftExpansionValue {
    /** 将输入转换为 MinecraftExpansionValue，保留原值的类型语义。 */
    fn from(value: i64) -> Self {
        Self::Number(value)
    }
}

impl From<String> for MinecraftExpansionValue {
    /** 将输入转换为 MinecraftExpansionValue，保留原值的类型语义。 */
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<&str> for MinecraftExpansionValue {
    /** 将输入转换为 MinecraftExpansionValue，保留原值的类型语义。 */
    fn from(value: &str) -> Self {
        Self::Text(value.into())
    }
}

/** 带标题、展开标记和声明式正文的面板。 */
#[derive(Clone, Default)]
pub struct MinecraftExpansionPanel {
    /** 标题文案。 */
    title: Option<Binding<String>>,
    /** 替换默认标题的组合内容。 */
    title_content: Option<crate::NodeContent>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 相邻内容之间的逻辑间距。 */
    gap: f32,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Option<Binding<bool>>,
    /** 是否阻止用户改写当前值。 */
    readonly: Option<Binding<bool>>,
    /** 未绑定状态时的初始展开值。 */
    default_open: bool,
    /** 当前是否展开或显示。 */
    open: Option<Signal<bool>>,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<bool>>,
    /** 当前条目所属的组及其选择规则。 */
    group: Option<GroupState>,
    /** 影响高度和留白的密度配置。 */
    density: Option<Density>,
    /** 外框的绘制规则。 */
    frame: FrameMode,
    /** 标题行的逻辑高度。 */
    header_height: Option<f32>,
    /** 内部内容的留白。 */
    content_padding: Option<Insets>,
    /** 收起时可见的摘要文案。 */
    summary: Option<Binding<String>>,
    /** 标题或字段下的补充说明。 */
    description: Option<Binding<String>>,
    /** 内容起始侧的图标。 */
    leading_icon: Option<Binding<String>>,
    /** 起始侧自定义内容。 */
    leading: Option<crate::NodeContent>,
    /** 末尾的自定义内容。 */
    trailing: Option<crate::NodeContent>,
    /** 构建操作区域的内容。 */
    actions: Option<crate::NodeContent>,
    /** 展开标记使用的图标。 */
    expand_icon: Option<Binding<String>>,
    /** 展开时是否分隔标题与正文。 */
    divider: bool,
    /** 由外部提供的受控值。 */
    controlled: Option<Binding<bool>>,
}

impl MinecraftExpansionPanel {
    /** 创建默认收起的面板。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 设置控件内部的布局密度。 */
    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }
    /** 配置外框的绘制方式。 */
    pub fn frame(mut self, frame: impl Into<FrameMode>) -> Self {
        self.frame = frame.into();
        self
    }
    /** 设置标题区域的逻辑高度。 */
    pub fn header_height(mut self, header_height: f32) -> Self {
        self.header_height = Some(header_height)
            .filter(|header_height| header_height.is_finite() && *header_height > 0.);
        self
    }
    /** 设置正文区域的内边距。 */
    pub fn content_padding(mut self, content_padding: impl Into<Insets>) -> Self {
        self.content_padding = Some(content_padding.into());
        self
    }
    /** 配置内容之间的分隔线。 */
    pub fn divider(mut self, divider: bool) -> Self {
        self.divider = divider;
        self
    }
    /** 设置补充说明文案。 */
    pub fn description(mut self, description: impl Into<Binding<String>>) -> Self {
        self.description = Some(description.into());
        self
    }
    /** 设置面板的简要说明。 */
    pub fn summary(mut self, summary: impl Into<Binding<String>>) -> Self {
        self.summary = Some(summary.into());
        self
    }
    /** 在内容起始端显示指定图标。 */
    pub fn leading_icon(mut self, leading_icon: impl Into<Binding<String>>) -> Self {
        self.leading_icon = Some(leading_icon.into());
        self
    }
    /** 指定展开状态指示图标。 */
    pub fn expand_icon(mut self, expand_icon: impl Into<Binding<String>>) -> Self {
        self.expand_icon = Some(expand_icon.into());
        self
    }
    /** 自定义内容起始端的布局。 */
    pub fn leading_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.leading = Some(Rc::new(compose));
        self
    }
    /** 自定义内容末尾的布局。 */
    pub fn trailing_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.trailing = Some(Rc::new(compose));
        self
    }
    /** 便捷尾部图标操作。与正文和标题展开开关分开命中。 */
    pub fn action_icon(
        self,
        icon: impl Into<Binding<String>>,
        handler: impl FnMut(InputSource) + 'static,
    ) -> Self {
        let icon = icon.into();
        let callback = Rc::new(RefCell::new(handler));
        self.actions(move || {
            let callback = callback.clone();
            vec![Node::component(
                "action",
                Layout::default().with_width(36.).with_height(34.),
                crate::MinecraftIconButton::new()
                    .icon(icon.clone())
                    .on_activate(move |source| (callback.borrow_mut())(source)),
            )]
        })
    }
    /** 在操作区域声明按钮或其他控件。 */
    pub fn actions(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.actions = Some(Rc::new(compose));
        self
    }
    /** 从外部读取展开状态，展开请求由调用方处理。 */
    pub fn open(mut self, value: impl Into<Binding<bool>>) -> Self {
        self.controlled = Some(value.into());
        self.open = None;
        self
    }
    /** 设置固定或响应式标题文案。 */
    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = Some(title.into());
        self
    }

    /** 用声明式显示内容替代默认标题。 */
    pub fn title_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.title_content = Some(Rc::new(compose));
        self
    }

    /** 声明展开时挂载的正文节点。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 设置相邻正文子节点间的逻辑像素间距。 */
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /** 禁用面板标题的焦点和切换操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = Some(disabled.into());
        self
    }

    /** 保留标题焦点但禁止用户改变展开状态。 */
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.readonly = Some(readonly.into());
        self
    }

    /** 设置独立面板首次挂载时的展开值。 */
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = None;
        self.controlled = None;
        self.default_open = open;
        self
    }

    /** 绑定独立面板的展开值。组内面板由组统一绑定。 */
    pub fn bind_open(mut self, open: impl Into<Signal<bool>>) -> Self {
        self.controlled = None;
        self.open = Some(open.into());
        self
    }

    /** 用户成功切换展开状态后触发。 */
    pub fn on_change(mut self, callback: impl FnMut(ValueChange<bool>) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 判断折叠面板是否允许作为组内有效选择。 */
    pub(crate) fn group_disabled(&self) -> bool {
        self.disabled.as_ref().is_some_and(Binding::get)
    }

    /** 返回初次挂载时是否默认展开。 */
    pub(crate) fn is_default_open(&self) -> bool {
        self.default_open
    }

    /** 接入面板组提供的展开选择和操作限制。 */
    pub(crate) fn with_group(
        mut self,
        expanded: Binding<bool>,
        disabled: Binding<bool>,
        readonly: Binding<bool>,
        toggle: impl Fn(InputSource) -> bool + 'static,
    ) -> Self {
        let own_disabled = self.disabled.take();
        self.disabled = Some(Binding::derive(move || {
            disabled.get() || own_disabled.as_ref().is_some_and(Binding::get)
        }));
        let own_readonly = self.readonly.take();
        self.readonly = Some(Binding::derive(move || {
            readonly.get() || own_readonly.as_ref().is_some_and(Binding::get)
        }));
        self.group = Some(GroupState {
            expanded,
            toggle: Rc::new(toggle),
        });
        self
    }

    /** 构造带展开标记和独立操作的标题行。 */
    fn header(
        &self,
        current: Binding<bool>,
        disabled: Binding<bool>,
        toggle: Toggle,
        density: Density,
    ) -> Node {
        let mut children = Vec::new();
        let leading = self
            .leading
            .as_ref()
            .map(|f| f())
            .unwrap_or_else(|| self.leading_icon.iter().map(named_icon).collect());
        if !leading.is_empty() {
            let width = region_width(&leading, 32., 4.);
            children.push(content_region("leading", leading, width, 4.));
        }
        let mut labels = if let Some(slot) = &self.title_content {
            slot()
        } else {
            self.title
                .iter()
                .map(|title| {
                    Node::component(
                        "title",
                        Layout::default(),
                        MinecraftText::new(title.clone())
                            .font_size(17.)
                            .wrap(true)
                            .color(if disabled.get() { TEXT_MUTED } else { TEXT }),
                    )
                })
                .collect()
        };
        if let Some(description) = &self.description {
            labels.push(Node::component(
                "description",
                Layout::default(),
                MinecraftText::new(description.clone())
                    .font_size(14.)
                    .color(0xffd0d1d4)
                    .wrap(true),
            ));
        }
        children.push(Node::column(
            "labels",
            Layout {
                min_width: Some(28.),
                flex_grow: Some(1.),
                ..Layout::default().with_width(Length::Fill)
            },
            2.,
            labels,
        ));
        if let Some(slot) = &self.trailing {
            let nodes = slot();
            if !nodes.is_empty() {
                let width = region_width(&nodes, 70., 4.);
                children.push(content_region("trailing", nodes, width, 4.));
            }
        } else if let Some(summary) = &self.summary
            && !summary.get().is_empty()
        {
            children.push(Node::component(
                "summary",
                Layout {
                    max_width: Some(160.),
                    ..Layout::default().with_width(Length::Auto)
                },
                MinecraftText::new(summary.clone())
                    .font_size(15.)
                    .color(0xffd8ebcf)
                    .wrap(true),
            ));
        }
        if let Some(slot) = &self.actions {
            let nodes = slot();
            if !nodes.is_empty() {
                let width = region_width(&nodes, 36., 4.);
                children.push(content_region("actions", nodes, width, 4.));
            }
        }
        let height = self.header_height.unwrap_or(match density {
            Density::Compact => 40.,
            Density::Standard => HEADER_HEIGHT,
            Density::Comfortable => 52.,
        });
        let row = Node::row(
            "row",
            Layout {
                min_height: Some(height),
                align: CrossAxisAlignment::Center,
                wrap: true,
                padding: Some(Insets::new(0., 3., 0., 5.)),
                ..Layout::default()
            },
            8.,
            children,
        );
        Node::component_with_children(
            "header",
            Layout {
                padding: Some(Insets::new(12., 0., 38., 0.)),
                ..Layout::default()
            },
            PanelHeader {
                title: self.title.clone(),
                icon: self.expand_icon.clone(),
                current,
                disabled,
                toggle,
            },
            0.,
            vec![row],
        )
    }
}

/** 请求改变展开状态，并报告本次操作是否成功。 */
type Toggle = Rc<dyn Fn(InputSource) -> bool>;

/** 把单个折叠面板的展开请求转发给所属分组。 */
#[derive(Clone)]
struct GroupState {
    /** 当前的展开状态。 */
    expanded: Binding<bool>,
    /** 根据操作来源切换当前展开值。 */
    toggle: Toggle,
}

impl Component for MinecraftExpansionPanel {
    /** 将折叠面板的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let (current, update): (Binding<bool>, Toggle) = if let Some(group) = &self.group {
            (group.expanded.clone(), group.toggle.clone())
        } else if let Some(value) = &self.controlled {
            (value.clone(), Rc::new(|_| true))
        } else {
            let value = self
                .open
                .clone()
                .unwrap_or_else(|| context.state(|| Signal::new(self.default_open)).clone());
            let read = value.clone();
            (
                Binding::derive(move || read.get()),
                Rc::new(move |_| value.set(!value.get())),
            )
        };
        let disabled = self.disabled.clone().unwrap_or_else(|| false.into());
        let read = current.clone();
        let readonly = self.readonly.clone();
        let on_change = self.on_change.clone();
        let controlled = self.group.is_none() && self.controlled.is_some();
        let press: Toggle = Rc::new(move |source| {
            if readonly.as_ref().is_some_and(Binding::get) {
                return false;
            }
            let old_value = read.get();
            if !update(source) {
                return false;
            }
            let new_value = if controlled { !old_value } else { read.get() };
            if old_value != new_value
                && let Some(callback) = &on_change
            {
                (callback.borrow_mut())(ValueChange {
                    old_value,
                    new_value,
                    source,
                });
            }
            true
        });
        let density = Density::resolve(context, self.density, Density::Compact);
        let framed = self
            .frame
            .resolve(context.inherited::<NestedContent>().is_none());
        let mut children = vec![self.header(current.clone(), disabled.clone(), press, density)];
        if current.get() {
            if self.divider {
                children.push(MinecraftDivider::new().into_node("line", Layout::default()));
            }
            let body = self.content.as_ref().map_or_else(Vec::new, |slot| slot());
            let packed = body.iter().all(Node::edge_to_edge);
            let inset = if packed {
                0.
            } else {
                match density {
                    Density::Compact => 8.,
                    Density::Standard => 12.,
                    Density::Comfortable => 16.,
                }
            };
            children.push(
                Node::column(
                    "body",
                    Layout {
                        padding: Some(self.content_padding.unwrap_or_else(|| inset.into())),
                        ..Layout::default()
                    },
                    self.gap,
                    body,
                )
                .with_context(Rc::new(NestedContent)),
            );
        }
        let content = Node::column(
            "content",
            Layout {
                padding: Some(if framed {
                    FRAME.into()
                } else {
                    Insets::default()
                }),
                ..Layout::default()
            },
            0.,
            children,
        )
        .with_context(Rc::new(density));
        let blocked = disabled.get();
        if blocked {
            return Element::new(CompositeFace {
                hover: None,
                frame: framed.then_some(INK),
            })
            .with_children(0., vec![content])
            .with_activation(Activation::button(disabled, |_| None));
        }
        let face = if framed {
            Rect::new(0.).with_frame(move |_| panel_frame(false))
        } else {
            Rect::new(0.)
        };
        Element::new(face).with_children(0., vec![content])
    }
}

/** 布局折叠标题、摘要与操作按钮。 */
struct PanelHeader {
    /** 用于展示的图标资源。 */
    icon: Option<Binding<String>>,
    /** 标题文案。 */
    title: Option<Binding<String>>,
    /** 供标题显示的实时展开状态。 */
    current: Binding<bool>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 根据操作来源切换当前展开值。 */
    toggle: Toggle,
}

impl Component for PanelHeader {
    /** 为折叠面板标题保留展开箭头的过渡状态。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let progress = context
            .state(|| Rc::new(Cell::new(Chevron::new(self.current.get()))))
            .clone();
        let direction = progress.clone();
        let target = self.current.clone();
        let toggle = self.toggle.clone();
        Element::new(HeaderFace {
            icon: self.icon.clone(),
            disabled: self.disabled.clone(),
            angle: progress,
        })
        .with_accessibility_label(self.title.clone().unwrap_or_else(|| "".into()))
        .with_accessibility_checked(Some(self.current.get()))
        .with_activation(Activation::button(self.disabled.clone(), move |source| {
            toggle(source).then_some(Sound::Click)
        }))
        .with_animation(move |now| {
            let mut motion = direction.get();
            let active = motion.advance(target.get(), now);
            direction.set(motion);
            active
        })
    }
}

/** 绘制折叠状态变化时的箭头。 */
#[derive(Clone, Copy)]
struct Chevron {
    /** 过渡开始时的位置。 */
    from: f32,
    /** 当前显示位置。 */
    position: f32,
    /** 当前是否展开或显示。 */
    open: bool,
    /** 动画的起始时刻。 */
    started: u64,
}

impl Chevron {
    /** 按初始展开状态设置箭头角度。 */
    fn new(open: bool) -> Self {
        let position = if open { 1.0 } else { 0.0 };
        Self {
            from: position,
            position,
            open,
            started: 0,
        }
    }

    /** 按单调时钟推进当前动画并报告是否需要后续帧。 */
    fn advance(&mut self, open: bool, now: u64) -> bool {
        if self.open != open {
            self.open = open;
            self.from = self.position;
            self.started = now;
        }
        let target = if open { 1.0 } else { 0.0 };
        if self.position == target {
            return false;
        }
        let elapsed = now.saturating_sub(self.started);
        self.position = interpolate(
            self.from,
            target,
            animation_progress(elapsed, TRANSITION_MS),
        );
        /* 最后一帧需要绘制精确的终点。 */
        true
    }
}

/** 绘制可展开标题的交互底色。 */
struct HeaderFace {
    /** 用于展示的图标资源。 */
    icon: Option<Binding<String>>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 箭头旋转的当前角度。 */
    angle: Rc<Cell<Chevron>>,
}

impl ElementExt for HeaderFace {
    /** 判断当前交互状态是否允许子控件处理输入。 */
    fn allows_child_input(&self) -> bool {
        true
    }
    /** 折叠面板标题表面使用外层布局指定的高度。 */
    fn height(&self) -> f32 {
        0.
    }

    /** 绘制折叠面板标题的交互外观。 */
    fn paint(
        &self,
        bounds: Bounds,
        _padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let disabled = self.disabled.get();
        let color = if disabled { TEXT_MUTED } else { TEXT };
        let face = if disabled {
            BACKGROUND
        } else if state.press > 0. {
            SURFACE
        } else if state.hovered {
            0xff666769
        } else {
            SURFACE_LIGHT
        };
        let bevel = Bevel::highlighted(face, 16, 6);
        let depth = 3.0_f32.min(bounds.height);
        let frame = Bounds {
            height: bounds.height - depth,
            ..bounds
        };
        RectFrame::paint_matrix(out, frame, [bevel.face, bevel.light, bevel.shade]);
        rect(
            out,
            bounds.x,
            bounds.y + frame.height,
            bounds.width,
            depth,
            SURFACE,
        );
        if state.focused {
            focus_border(bounds, out);
        }
        if bounds.width >= 30.0 {
            let center = (bounds.x + bounds.width - 20.0, frame.y + frame.height * 0.5);
            let progress = self.angle.get().position;
            if let Some(icon) = &self.icon {
                out.push(Command::PushRotation {
                    center,
                    degrees: 180. * progress,
                });
                let painted = paint_named_icon(
                    &icon.get(),
                    20.,
                    color,
                    Bounds {
                        x: center.0 - 10.,
                        y: center.1 - 10.,
                        width: 20.,
                        height: 20.,
                    },
                    out,
                );
                out.push(Command::PopTransform);
                if painted {
                    return;
                }
            }
            paint_chevron(out, center, progress, color);
        }
    }
}

/** 绘制面板的焦点轮廓。 */
fn focus_border(bounds: Bounds, out: &mut Vec<Command>) {
    let width = 2.0_f32.min(bounds.width * 0.5).min(bounds.height * 0.5);
    rect(out, bounds.x, bounds.y, bounds.width, width, TEXT);
    rect(
        out,
        bounds.x,
        bounds.y + bounds.height - width,
        bounds.width,
        width,
        TEXT,
    );
    rect(out, bounds.x, bounds.y, width, bounds.height, TEXT);
    rect(
        out,
        bounds.x + bounds.width - width,
        bounds.y,
        width,
        bounds.height,
        TEXT,
    );
}

/** 按展开方向绘制折叠箭头。 */
pub(crate) fn paint_chevron(out: &mut Vec<Command>, (x, y): (f32, f32), progress: f32, color: u32) {
    let (sine, cosine) = (PI * progress).sin_cos();
    /* 像素单元共用相同边长，旋转时保持笔画粗细。 */
    for (dx, dy) in [
        (-4.0, -2.0),
        (-2.0, 0.0),
        (0.0, 2.0),
        (2.0, 0.0),
        (4.0, -2.0),
    ] {
        let cell_x = x + dx * cosine - dy * sine;
        let cell_y = y + dx * sine + dy * cosine;
        rect(out, cell_x - 1.5, cell_y - 1.5, 3.0, 3.0, color);
    }
}

/** 创建适配当前交互状态的面板外框。 */
fn panel_frame(disabled: bool) -> RectFrame {
    let face = if disabled { 0xff3c3d3e } else { SURFACE };
    let bevel = Bevel::highlighted(face, 10, 6);
    RectFrame {
        inset: 0.0,
        depth: 0.0,
        press: 0.0,
        face,
        light: bevel.light,
        shade: bevel.shade,
        border: INK,
        shadow: INK,
    }
}
