//! 可独立使用或由面板组管理的展开区域。

use std::{
    cell::{Cell, RefCell},
    f32::consts::PI,
    rc::Rc,
};

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt,
    InputSource, Insets, Label, Layout, Node, Rect, RectFrame, Signal, ValueChange, VisualState,
};

use crate::{
    ore_ui::{Bevel, animation_progress, interpolate, rect},
    oreui_colors::{BACKGROUND, INK, SURFACE, SURFACE_LIGHT, TEXT, TEXT_MUTED},
};

const HEADER_HEIGHT: f32 = 44.0;
const FRAME: f32 = 2.0;
const TRANSITION_MS: u64 = 150;
type Slot = Rc<dyn Fn() -> Vec<Node>>;
type Changed = Rc<RefCell<dyn FnMut(ValueChange<bool>)>>;

/// 可用作展开值的数字或字符串业务标识。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MinecraftExpansionValue {
    Number(i64),
    Text(String),
}

impl From<i64> for MinecraftExpansionValue {
    fn from(value: i64) -> Self {
        Self::Number(value)
    }
}

impl From<String> for MinecraftExpansionValue {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<&str> for MinecraftExpansionValue {
    fn from(value: &str) -> Self {
        Self::Text(value.into())
    }
}

/// 带标题、展开标记和声明式正文的面板。
#[derive(Clone, Default)]
pub struct MinecraftExpansionPanel {
    value: Option<MinecraftExpansionValue>,
    title: Option<Binding<String>>,
    title_content: Option<Slot>,
    content: Option<Slot>,
    gap: f32,
    disabled: Option<Binding<bool>>,
    readonly: Option<Binding<bool>>,
    default_open: bool,
    open: Option<Signal<bool>>,
    on_change: Option<Changed>,
    group: Option<GroupState>,
}

impl MinecraftExpansionPanel {
    /// 创建默认收起的面板。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置面板加入面板组时使用的业务值。
    pub fn value(mut self, value: impl Into<MinecraftExpansionValue>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// 设置固定或响应式标题文案。
    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// 用声明式显示内容替代默认标题。
    pub fn title_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.title_content = Some(Rc::new(compose));
        self
    }

    /// 声明展开时挂载的正文节点。
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /// 设置相邻正文子节点间的逻辑像素间距。
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// 禁用面板标题的焦点和切换操作。
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = Some(disabled.into());
        self
    }

    /// 保留标题焦点但禁止用户改变展开状态。
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.readonly = Some(readonly.into());
        self
    }

    /// 设置独立面板首次挂载时的展开值。
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// 绑定独立面板的展开值。组内面板由组统一绑定。
    pub fn bind_open(mut self, open: Signal<bool>) -> Self {
        self.open = Some(open);
        self
    }

    /// 用户成功切换展开状态后触发。
    pub fn on_change(mut self, callback: impl FnMut(ValueChange<bool>) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }

    pub(crate) fn group_value(&self, id: &str) -> MinecraftExpansionValue {
        self.value.clone().unwrap_or_else(|| id.into())
    }

    pub(crate) fn group_disabled(&self) -> bool {
        self.disabled.as_ref().is_some_and(Binding::get)
    }

    pub(crate) fn is_default_open(&self) -> bool {
        self.default_open
    }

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

    fn header(&self, current: Binding<bool>, disabled: Binding<bool>, toggle: Toggle) -> Node {
        let title_children = self
            .title_content
            .as_ref()
            .map_or_else(Vec::new, |slot| slot());
        let title = self.title.clone().filter(|_| self.title_content.is_none());
        Node::component_with_children(
            "header",
            Layout {
                height: Some(HEADER_HEIGHT),
                padding: Some(Insets::new(14.0, 0.0, 42.0, 0.0)),
                ..Layout::default()
            },
            PanelHeader {
                title,
                current,
                disabled,
                toggle,
            },
            0.0,
            title_children,
        )
    }
}

type Toggle = Rc<dyn Fn(InputSource) -> bool>;

#[derive(Clone)]
struct GroupState {
    expanded: Binding<bool>,
    toggle: Toggle,
}

impl Component for MinecraftExpansionPanel {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let (current, update): (Binding<bool>, Toggle) = if let Some(group) = &self.group {
            (group.expanded.clone(), group.toggle.clone())
        } else {
            let value = self
                .open
                .clone()
                .unwrap_or_else(|| cx.state(|| Signal::new(self.default_open)).clone());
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
        let press: Toggle = Rc::new(move |source| {
            if readonly.as_ref().is_some_and(Binding::get) {
                return false;
            }
            let old_value = read.get();
            if !update(source) {
                return false;
            }
            let new_value = read.get();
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
        let mut children = vec![self.header(current.clone(), disabled.clone(), press)];
        if current.get() {
            let children_content = self.content.as_ref().map_or_else(Vec::new, |slot| slot());
            children.push(Node::column(
                "body",
                Layout {
                    padding: Some(14.0.into()),
                    ..Layout::default()
                },
                self.gap,
                children_content,
            ));
        }
        let content = Node::column(
            "content",
            Layout {
                padding: Some(FRAME.into()),
                ..Layout::default()
            },
            0.0,
            children,
        );
        let frame = Rect::new(0.0).with_frame(move |_| panel_frame(disabled.get()));
        Element::new(frame).with_children(0.0, vec![content])
    }
}

struct PanelHeader {
    title: Option<Binding<String>>,
    current: Binding<bool>,
    disabled: Binding<bool>,
    toggle: Toggle,
}

impl Component for PanelHeader {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let progress = cx
            .state(|| Rc::new(Cell::new(Chevron::new(self.current.get()))))
            .clone();
        let direction = progress.clone();
        let target = self.current.clone();
        let toggle = self.toggle.clone();
        Element::new(HeaderFace {
            title: self.title.clone(),
            disabled: self.disabled.clone(),
            angle: progress,
        })
        .with_activation(Activation::button(self.disabled.clone(), move |source| {
            toggle(source);
            None
        }))
        .with_animation(move |now| {
            let mut motion = direction.get();
            let active = motion.advance(target.get(), now);
            direction.set(motion);
            active
        })
    }
}

#[derive(Clone, Copy)]
struct Chevron {
    from: f32,
    position: f32,
    open: bool,
    started: u64,
}

impl Chevron {
    fn new(open: bool) -> Self {
        let position = if open { 1.0 } else { 0.0 };
        Self {
            from: position,
            position,
            open,
            started: 0,
        }
    }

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
        // 最后一帧需要绘制精确的终点。
        true
    }
}

struct HeaderFace {
    title: Option<Binding<String>>,
    disabled: Binding<bool>,
    angle: Rc<Cell<Chevron>>,
}

impl ElementExt for HeaderFace {
    fn height(&self) -> f32 {
        HEADER_HEIGHT
    }

    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let disabled = self.disabled.get();
        let color = if disabled { TEXT_MUTED } else { TEXT };
        let face = if disabled { BACKGROUND } else { SURFACE_LIGHT };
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
        if let Some(title) = &self.title {
            let text = padding.unwrap_or_default().apply(frame);
            Label::paint_text(out, &title.get(), text, 17.0, color, false);
        }
        if bounds.width >= 30.0 {
            let center = (bounds.x + bounds.width - 20.0, frame.y + frame.height * 0.5);
            paint_chevron(out, center, self.angle.get().position, color);
        }
    }
}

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

fn paint_chevron(out: &mut Vec<Command>, (x, y): (f32, f32), progress: f32, color: u32) {
    let (sine, cosine) = (PI * progress).sin_cos();
    // 像素单元共用相同边长，旋转时保持笔画粗细。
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
