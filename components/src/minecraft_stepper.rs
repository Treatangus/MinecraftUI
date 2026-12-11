//! 以可点击步骤组织多段流程，并组合各步的正文和导航操作。

use std::{cell::RefCell, collections::HashSet, rc::Rc};

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt,
    InputSource, Insets, Label, Layout, Node, Rect, RectFrame, Signal, ValueChange, VisualState,
};

use crate::{
    ore_ui::{Bevel, rect},
    oreui_colors::{BACKGROUND, INK, PRIMARY, SURFACE, SURFACE_LIGHT, TEXT, TEXT_MUTED},
};

const STEP_HEIGHT: f32 = 48.0;
const STEP_MIN_WIDTH: f32 = 112.0;
const STEP_GAP: f32 = 4.0;
const GAP: f32 = 8.0;
const ACTION_WIDTH: f32 = 94.0;
type Content = Rc<dyn Fn(&MinecraftStepperItem, usize) -> Vec<Node>>;
type Actions = Rc<dyn Fn(MinecraftStepperActions) -> Vec<Node>>;
type Changed = Rc<RefCell<dyn FnMut(ValueChange<Option<MinecraftStepperValue>>)>>;

/// 区分数字和字符串步骤标识，便于用业务 ID 绑定。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MinecraftStepperValue {
    Number(i64),
    Text(String),
}

impl From<i64> for MinecraftStepperValue {
    fn from(value: i64) -> Self {
        Self::Number(value)
    }
}

impl From<String> for MinecraftStepperValue {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<&str> for MinecraftStepperValue {
    fn from(value: &str) -> Self {
        Self::Text(value.into())
    }
}

impl MinecraftStepperValue {
    fn node_id(&self) -> String {
        match self {
            Self::Number(value) => format!("number_{value}"),
            Self::Text(value) => format!("text_{value}"),
        }
    }
}

/// 步骤显示内容及其交互配置。
#[derive(Clone)]
pub struct MinecraftStepperItem {
    value: MinecraftStepperValue,
    title: Binding<String>,
    optional: bool,
    editable: bool,
    disabled: bool,
}

impl MinecraftStepperItem {
    /// 创建一个具有稳定业务标识的步骤。
    pub fn new(value: impl Into<MinecraftStepperValue>, title: impl Into<Binding<String>>) -> Self {
        Self {
            value: value.into(),
            title: title.into(),
            optional: false,
            editable: false,
            disabled: false,
        }
    }

    /// 在标题下显示可选标记。
    pub fn optional(mut self, optional: bool) -> Self {
        self.optional = optional;
        self
    }

    /// 在线性模式下允许跳转到该步骤。
    pub fn editable(mut self, editable: bool) -> Self {
        self.editable = editable;
        self
    }

    /// 禁止选择该步骤。
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// 读取传入的步骤业务标识。
    pub fn value(&self) -> &MinecraftStepperValue {
        &self.value
    }

    /// 读取当前文案，可用于正文内容。
    pub fn label(&self) -> String {
        self.title.get()
    }
}

/// 自定义操作区收到的导航状态和方法。索引从 0 开始。
#[derive(Clone)]
pub struct MinecraftStepperActions {
    selection: Rc<Selection>,
    selected: Option<usize>,
}

impl MinecraftStepperActions {
    /// 当前所选步骤的索引，尚未选择时为 `None`。
    pub fn selected_index(&self) -> Option<usize> {
        self.selected
    }

    /// 当前是否允许转到前一项。
    pub fn can_previous(&self) -> bool {
        self.selection.adjacent(false).is_some()
    }

    /// 当前是否允许转到后一项。
    pub fn can_next(&self) -> bool {
        self.selection.adjacent(true).is_some()
    }

    /// 尝试转到前一项。
    pub fn previous(&self, source: InputSource) -> bool {
        self.selection.move_by(false, source)
    }

    /// 尝试转到后一项。
    pub fn next(&self, source: InputSource) -> bool {
        self.selection.move_by(true, source)
    }
}

/// 具有独立步骤按钮、正文和底部导航的流程控件。
pub struct MinecraftStepper {
    items: Vec<MinecraftStepperItem>,
    selection: Option<Signal<Option<MinecraftStepperValue>>>,
    linear: bool,
    disabled: Binding<bool>,
    available_width: Option<Binding<f32>>,
    optional_label: Binding<String>,
    previous_label: Binding<String>,
    next_label: Binding<String>,
    content: Option<Content>,
    actions: Option<Actions>,
    on_change: Option<Changed>,
}

impl Default for MinecraftStepper {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            selection: None,
            linear: false,
            disabled: false.into(),
            available_width: None,
            optional_label: "Optional".into(),
            previous_label: "Previous".into(),
            next_label: "Next".into(),
            content: None,
            actions: None,
            on_change: None,
        }
    }
}

impl MinecraftStepper {
    /// 创建空步骤条。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置步骤及其显示顺序。每个业务 ID 必须唯一。
    pub fn items(mut self, items: Vec<MinecraftStepperItem>) -> Self {
        let mut unique = HashSet::with_capacity(items.len());
        for item in &items {
            assert!(unique.insert(&item.value), "步骤 ID 重复：{:?}", item.value);
        }
        self.items = items;
        self
    }

    /// 绑定选中步骤的业务 ID，`None` 表示没有选中项。
    pub fn bind_step(mut self, selection: Signal<Option<MinecraftStepperValue>>) -> Self {
        self.selection = Some(selection);
        self
    }

    /// 限制用户跳转至当前步、已完成步或下一步。可编辑项不受次序限制。
    pub fn linear(mut self, linear: bool) -> Self {
        self.linear = linear;
        self
    }

    /// 禁用整个步骤条的选择与导航。
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// 设置分配的宽度，步骤在狭窄区域按最小宽度换行。
    pub fn available_width(mut self, width: impl Into<Binding<f32>>) -> Self {
        self.available_width = Some(width.into());
        self
    }

    /// 配置可选步骤提示，支持语言绑定。
    pub fn optional_label(mut self, text: impl Into<Binding<String>>) -> Self {
        self.optional_label = text.into();
        self
    }

    /// 配置默认上一项按钮文案。
    pub fn previous_label(mut self, text: impl Into<Binding<String>>) -> Self {
        self.previous_label = text.into();
        self
    }

    /// 配置默认下一项按钮文案。
    pub fn next_label(mut self, text: impl Into<Binding<String>>) -> Self {
        self.next_label = text.into();
        self
    }

    /// 按被选中的步骤声明正文。没有选中时隐藏正文。
    pub fn content(
        mut self,
        compose: impl Fn(&MinecraftStepperItem, usize) -> Vec<Node> + 'static,
    ) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /// 使用自己的控件声明底部导航区。
    pub fn actions(
        mut self,
        compose: impl Fn(MinecraftStepperActions) -> Vec<Node> + 'static,
    ) -> Self {
        self.actions = Some(Rc::new(compose));
        self
    }

    /// 注册用户选步后的事件。程序直接修改绑定不触发。
    pub fn on_change(
        mut self,
        callback: impl FnMut(ValueChange<Option<MinecraftStepperValue>>) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }

    fn header(&self, selection: &Rc<Selection>, selected: Option<usize>) -> Node {
        let width = self.available_width.as_ref().map(Binding::get);
        let per_line = width
            .filter(|value| value.is_finite() && *value >= 0.0)
            .map_or(self.items.len(), |width| {
                ((width + STEP_GAP) / (STEP_MIN_WIDTH + STEP_GAP)) as usize
            })
            .max(1);
        let mut lines = Vec::new();
        for first in (0..self.items.len()).step_by(per_line) {
            let end = first.saturating_add(per_line).min(self.items.len());
            let mut row = Vec::new();
            for index in first..end {
                let item = &self.items[index];
                let face = StepFace {
                    number: (index + 1).to_string(),
                    title: item.title.clone(),
                    optional: item.optional.then(|| self.optional_label.clone()),
                    // 当前步骤和它之前的步骤共享参考实现的绿色背景。
                    highlighted: selected.is_some_and(|selected| index <= selected),
                    disabled: !selection.allowed_from(index, selected.unwrap_or(0)),
                };
                let choose = selection.clone();
                row.push(Node::component(
                    item.value.node_id(),
                    Layout::default(),
                    StepButton {
                        face,
                        choose: Rc::new(move |source| choose.select(index, source)),
                    },
                ));
                if index + 1 < end {
                    row.push(connector(index));
                }
            }
            lines.push(Node::row(
                format!("line_{first}"),
                Layout::default(),
                0.0,
                row,
            ));
        }
        Node::column("header", Layout::default(), STEP_GAP, lines)
    }

    fn action_row(&self, actions: MinecraftStepperActions) -> Node {
        let children = if let Some(compose) = &self.actions {
            compose(actions)
        } else {
            let previous = actions.clone();
            let previous_disabled = !previous.can_previous();
            let next_disabled = !actions.can_next();
            vec![
                Node::column("space", Layout::default(), 0.0, Vec::new()),
                action(
                    "previous",
                    self.previous_label.clone(),
                    previous_disabled,
                    move |source| previous.previous(source),
                ),
                action(
                    "next",
                    self.next_label.clone(),
                    next_disabled,
                    move |source| actions.next(source),
                ),
            ]
        };
        Node::row(
            "actions",
            Layout {
                padding: Some(Insets::new(0.0, 10.0, 0.0, 0.0)),
                ..Layout::default()
            },
            GAP,
            children,
        )
    }
}

impl Component for MinecraftStepper {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let model = self
            .selection
            .clone()
            .unwrap_or_else(|| cx.state(|| Signal::new(None)).clone());
        let value = model.get();
        let selected = self
            .items
            .iter()
            .position(|item| Some(&item.value) == value.as_ref());
        let choose = Rc::new(Selection {
            model,
            items: self.items.clone(),
            linear: self.linear,
            disabled: self.disabled.clone(),
            on_change: self.on_change.clone(),
        });
        let mut children = vec![self.header(&choose, selected)];
        if let Some(index) = selected {
            let item = &self.items[index];
            let content = self
                .content
                .as_ref()
                .map_or_else(Vec::new, |slot| slot(item, index));
            children.push(Node::component_with_children(
                item.value.node_id(),
                Layout {
                    padding: Some(18.0.into()),
                    ..Layout::default()
                },
                StepBody,
                0.0,
                content,
            ));
        }
        children.push(self.action_row(MinecraftStepperActions {
            selection: choose,
            selected,
        }));
        Element::new(Rect::new(0.0)).with_children(0.0, children)
    }
}

struct Selection {
    model: Signal<Option<MinecraftStepperValue>>,
    items: Vec<MinecraftStepperItem>,
    linear: bool,
    disabled: Binding<bool>,
    on_change: Option<Changed>,
}

impl Selection {
    fn current(&self) -> usize {
        let selected = self.model.get();
        self.items
            .iter()
            .position(|item| Some(&item.value) == selected.as_ref())
            .unwrap_or(0)
    }

    fn allowed(&self, index: usize) -> bool {
        self.allowed_from(index, self.current())
    }

    fn allowed_from(&self, index: usize, current: usize) -> bool {
        if self.disabled.get() {
            return false;
        }
        self.items.get(index).is_some_and(|item| {
            !item.disabled && (!self.linear || item.editable || index <= current + 1)
        })
    }

    fn adjacent(&self, next: bool) -> Option<usize> {
        let current = self.current();
        let index = if next {
            current.checked_add(1)
        } else {
            current.checked_sub(1)
        }?;
        self.allowed(index).then_some(index)
    }

    fn move_by(&self, next: bool, source: InputSource) -> bool {
        self.adjacent(next)
            .is_some_and(|index| self.select(index, source))
    }

    fn select(&self, index: usize, source: InputSource) -> bool {
        if !self.allowed(index) {
            return false;
        }
        let old_value = self.model.get();
        let new_value = Some(self.items[index].value.clone());
        if old_value == new_value {
            return false;
        }
        self.model.set(new_value.clone());
        if let Some(callback) = &self.on_change {
            (callback.borrow_mut())(ValueChange {
                old_value,
                new_value,
                source,
            });
        }
        true
    }
}

fn connector(index: usize) -> Node {
    Node::component(
        format!("connector_{index}"),
        Layout {
            width: Some(STEP_GAP),
            ..Layout::default()
        },
        StepConnector,
    )
}

struct StepConnector;

impl Component for StepConnector {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(
            Rect::new(STEP_HEIGHT)
                .with_centered_height(4.0)
                .with_fill(INK),
        )
    }
}

struct StepBody;

impl Component for StepBody {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(
            Rect::new(0.0).with_frame(|_| step_frame(SURFACE, false, VisualState::default(), 0.0)),
        )
    }
}

struct StepButton {
    face: StepFace,
    choose: Rc<dyn Fn(InputSource) -> bool>,
}

impl Component for StepButton {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let event = self.choose.clone();
        Element::new(self.face.clone()).with_activation(Activation::button(
            self.face.disabled.into(),
            move |source| {
                event(source);
                None
            },
        ))
    }
}

#[derive(Clone)]
struct StepFace {
    number: String,
    title: Binding<String>,
    optional: Option<Binding<String>>,
    highlighted: bool,
    disabled: bool,
}

impl ElementExt for StepFace {
    fn height(&self) -> f32 {
        STEP_HEIGHT
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, state: VisualState, out: &mut Vec<Command>) {
        let color = if self.disabled { TEXT_MUTED } else { TEXT };
        let fill = if self.disabled {
            if self.highlighted {
                0xff42673a
            } else {
                BACKGROUND
            }
        } else if self.highlighted {
            PRIMARY
        } else if state.hovered {
            SURFACE_LIGHT
        } else {
            SURFACE
        };
        if let Some(inside) = step_frame(fill, self.disabled, state, 3.0).paint(bounds, out) {
            let inner = Insets::new(8.0, 4.0, 8.0, 4.0).apply(inside);
            let number = Bounds {
                y: inner.y + (inner.height - 22.0).max(0.0) * 0.5,
                width: 22.0_f32.min(inner.width),
                height: 22.0_f32.min(inner.height),
                ..inner
            };
            rect(out, number.x, number.y, number.width, number.height, color);
            let body = Insets::from(2.0).apply(number);
            rect(out, body.x, body.y, body.width, body.height, fill);
            Label::paint_text(out, &self.number, body, 12.0, color, true);
            let text = Insets::new(number.width + 8.0, 0.0, 0.0, 0.0).apply(inner);
            if let Some(optional) = &self.optional {
                let title = Bounds {
                    height: 16.0,
                    ..text
                };
                let extra = Bounds {
                    y: text.y + 16.0,
                    height: (text.height - 16.0).max(0.0),
                    ..text
                };
                Label::paint_text(out, &self.title.get(), title, 15.0, color, false);
                Label::paint_text(out, &optional.get(), extra, 12.0, TEXT_MUTED, false);
            } else {
                Label::paint_text(out, &self.title.get(), text, 15.0, color, false);
            }
        }
    }
}

fn step_frame(face: u32, disabled: bool, state: VisualState, depth: f32) -> RectFrame {
    let bevel = Bevel::highlighted(face, 16, 6);
    RectFrame {
        inset: 0.0,
        depth,
        press: if disabled { 0.0 } else { state.press },
        face,
        light: bevel.light,
        shade: bevel.shade,
        border: if state.focused && !disabled {
            0xffffffff
        } else {
            INK
        },
        shadow: SURFACE,
    }
}

fn action(
    id: &str,
    text: Binding<String>,
    disabled: bool,
    apply: impl Fn(InputSource) -> bool + 'static,
) -> Node {
    Node::component(
        id,
        Layout {
            width: Some(ACTION_WIDTH),
            ..Layout::default()
        },
        StepAction {
            text,
            disabled,
            apply: Rc::new(apply),
        },
    )
}

struct StepAction {
    text: Binding<String>,
    disabled: bool,
    apply: Rc<dyn Fn(InputSource) -> bool>,
}

impl Component for StepAction {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let disabled = self.disabled;
        let apply = self.apply.clone();
        let label = Label::new(
            self.text.clone(),
            14.0,
            if disabled { TEXT_MUTED } else { TEXT },
        )
        .centered();
        Element::new(
            Rect::new(34.0)
                .with_frame(move |state| {
                    let face = if !disabled && state.hovered {
                        SURFACE_LIGHT
                    } else {
                        SURFACE
                    };
                    step_frame(face, disabled, state, 3.0)
                })
                .with_label(label, 4.0.into()),
        )
        .with_activation(Activation::button(disabled.into(), move |source| {
            apply(source);
            None
        }))
    }
}
