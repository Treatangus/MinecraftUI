//! 带浮动选项列表的单选下拉框。

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt,
    Floating, FloatingAlign, FloatingPosition, FloatingSide, InputSource, Insets, Key, Label,
    Layout, Node, Rect, RectFrame, SemanticRole, Signal, Sound, ValueChange, VisualState,
};

use crate::{
    minecraft_icon::paint_named_icon,
    minecraft_locale_provider::control_message,
    minecraft_scroll_view::MinecraftScrollView,
    ore_ui::{Bevel, Elevation, label, paint_matrix, rect},
    oreui_colors::{
        BACKGROUND, DISABLED_EDGE, DISABLED_FACE, DISABLED_SHADOW, DISABLED_TEXT, INK,
        POPUP_PRESSED, PRIMARY, SURFACE, SURFACE_LIGHT, TEXT, TEXT_MUTED,
    },
    oreui_size::{DEFAULT_ICON_SIZE, valid_icon_size},
    oreui_theme::{MinecraftTheme, ORE_COLORS},
};

const ROW_HEIGHT: f32 = 40.0;
const OPTION_ICON_GAP: f32 = 8.0;
const MAX_LIST_HEIGHT: f32 = 260.0;
const LIST_INSET: f32 = 4.0;
const DIALOG_WIDTH: f32 = 480.0;
const DIALOG_ROW_HEIGHT: f32 = 48.0;
const DIALOG_TEXT_SIZE: f32 = 16.0;
const DIALOG_EDGE: f32 = 2.0;
const DIALOG_HEADER_GAP: f32 = 2.0;
const DIALOG_PREFERRED_ROWS: usize = 5;
const DIALOG_CONTROL_WIDTH: f32 = 52.0;
const DIALOG_CONTENT_INSET: f32 = 16.0;
const DIALOG_TEXT: u32 = 0xffffffff;

/// 选项以锚定下拉列表或居中模态对话框呈现。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftSelectPresentation {
    /// 按可用宽度、字号和锚点两侧的空间自动选择呈现方式。
    #[default]
    Auto,
    Dropdown,
    Dialog,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MinecraftSelectOption {
    pub value: String,
    pub title: String,
    pub disabled: bool,
    pub icon: Option<String>,
    icon_size: Option<f32>,
}

// 私有边长只通过 valid_icon_size 写入，排除了破坏自反性的 NaN。
impl Eq for MinecraftSelectOption {}

impl MinecraftSelectOption {
    pub fn new(value: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            title: title.into(),
            disabled: false,
            icon: None,
            icon_size: None,
        }
    }

    /// 设置展开列表左侧的命名图标，支持 `mc-`、`mc-key-` 和 `mc-x-` 前缀。
    pub fn icon(mut self, name: impl Into<String>) -> Self {
        let name = name.into();
        self.icon = (!name.trim().is_empty()).then_some(name);
        self
    }

    /// 覆盖这一个选项的图标边长，同组文字沿最宽的图标列对齐。
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).or(self.icon_size);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

pub(crate) type ChoiceCallback = Rc<RefCell<dyn FnMut(ValueChange<Option<String>>)>>;
pub(crate) type Choose = Rc<dyn Fn(&MinecraftSelectOption, InputSource) -> Option<Sound>>;

/// 与可选值信号绑定。选择项以独立的值与标题表示。
pub struct MinecraftSelect {
    value: Signal<Option<String>>,
    icon_size: f32,
    options: Binding<Vec<MinecraftSelectOption>>,
    placeholder: Option<Binding<String>>,
    label: Option<Binding<String>>,
    empty: Option<Binding<String>>,
    presentation: MinecraftSelectPresentation,
    elevation: u8,
    disabled: Binding<bool>,
    readonly: Binding<bool>,
    on_change: Option<ChoiceCallback>,
}

impl MinecraftSelect {
    pub fn new(value: Signal<Option<String>>) -> Self {
        Self {
            value,
            icon_size: DEFAULT_ICON_SIZE,
            options: Vec::new().into(),
            placeholder: None,
            label: None,
            empty: None,
            presentation: MinecraftSelectPresentation::Auto,
            elevation: 0,
            disabled: false.into(),
            readonly: false.into(),
            on_change: None,
        }
    }

    pub fn options(mut self, options: impl Into<Binding<Vec<MinecraftSelectOption>>>) -> Self {
        self.options = options.into();
        self
    }

    /// 控制下拉箭头和两种选项列表的默认图标边长。
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).unwrap_or(self.icon_size);
        self
    }

    pub fn placeholder(mut self, text: impl Into<Binding<String>>) -> Self {
        self.placeholder = Some(text.into());
        self
    }

    /// 设置对话框标题，也作为未指定占位文案时的触发文字。
    pub fn label(mut self, text: impl Into<Binding<String>>) -> Self {
        self.label = Some(text.into());
        self
    }

    /// 设置选项列表的呈现方式。两种方式共享选项、值绑定和事件。
    pub fn presentation(mut self, presentation: MinecraftSelectPresentation) -> Self {
        self.presentation = presentation;
        self
    }

    /// 设置下拉列表或对话框外投影级别。默认为 0，最大为 24。
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }

    pub fn empty_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.empty = Some(text.into());
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.readonly = readonly.into();
        self
    }

    pub fn on_change(mut self, change: impl FnMut(ValueChange<Option<String>>) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(change)));
        self
    }
}

impl Component for MinecraftSelect {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let mut state = cx.state(ChoiceState::default).clone();
        state.icon_size = self.icon_size;
        let theme = cx.inherited::<MinecraftTheme>();
        let theme = theme.as_deref().unwrap_or(&ORE_COLORS);
        let options: Rc<[_]> = self.options.get().into();
        let dialog = match self.presentation {
            MinecraftSelectPresentation::Dropdown => false,
            MinecraftSelectPresentation::Dialog => true,
            MinecraftSelectPresentation::Auto => {
                let viewport = cx.viewport();
                let width = cx.available_width();
                let anchor = state.anchor.get();
                let row_height = ROW_HEIGHT.max(cx.font_size(15.0) + 16.0);
                let rows = options.len().clamp(1, 3) as f32;
                // 锚点靠近某一边时优先让定位器翻转，双侧都放不下才改用模态列表。
                let before = anchor.y - viewport.y;
                let after = viewport.y + viewport.height - anchor.y - anchor.height;
                let narrow = width < cx.font_size(172.0) && width + 24.0 < viewport.width;
                narrow || (anchor.height > 0.0 && before.max(after) < row_height * rows + 12.0)
            }
        };
        state.configure_rows(cx, dialog);
        let selected = self.value.get();
        let current = options
            .iter()
            .find(|option| Some(&option.value) == selected.as_ref());
        let disabled = self.disabled.get();
        let readonly = self.readonly.get();
        let allowed = !disabled && !readonly;
        let open = state.open.get() && allowed;
        if !allowed {
            state.close();
        } else if open {
            state.ensure_active(&options);
        }
        let trigger = SelectTrigger {
            anchor: state.anchor.clone(),
            title: self.label.clone(),
            icon_size: self.icon_size,
            font_size: cx.font_size(15.0),
            label: current.map_or_else(
                || {
                    control_message(
                        cx,
                        self.placeholder.as_ref().or(self.label.as_ref()),
                        "oreui.picker.open",
                        "open",
                    )
                },
                |option| option.title.clone(),
            ),
            placeholder: current.is_none(),
            disabled: self.disabled.clone(),
            open,
            colors: SelectColors {
                face: theme.secondary,
                hovered: theme.secondary_hover,
                pressed: theme.secondary_active,
                bottom: theme.surface_light,
                border: theme.border,
                label: theme.on_secondary,
            },
            activate: {
                let state = state.clone();
                let options = options.clone();
                let selected = selected.clone();
                let readonly = self.readonly.clone();
                Rc::new(move |source| {
                    if readonly.get() {
                        return None;
                    }
                    if state.open.peek() {
                        state.close();
                        None
                    } else {
                        state.show(&options, selected.as_deref());
                        state
                            .keyboard_navigation
                            .set(source == InputSource::Keyboard);
                        Some(Sound::Click)
                    }
                })
            },
        };
        let choose: Choose = {
            let value = self.value.clone();
            let state = state.clone();
            let on_change = self.on_change.clone();
            Rc::new(move |option, source| {
                state.close();
                update_choice(&value, option, source, on_change.as_ref())
            })
        };
        let key_state = state.clone();
        let outside_state = state.clone();
        let position =
            FloatingPosition::new(FloatingSide::Bottom, FloatingAlign::Start, 4.0).match_width();
        let layer = Floating::new(position);
        let layer = if dialog {
            layer.modal(theme.scrim)
        } else {
            layer.retain_focus()
        }
        .on_outside(move || outside_state.close())
        .on_key({
            let items = options.clone();
            let choose = choose.clone();
            let disabled = self.disabled.clone();
            let readonly = self.readonly.clone();
            let selected = selected.clone();
            move |key| {
                if disabled.get() || readonly.get() {
                    return (false, None);
                }
                if !key_state.open.peek() && matches!(key, Key::Up | Key::Down) {
                    key_state.show(&items, selected.as_deref());
                    key_state.keyboard_navigation.set(true);
                    return (true, Some(Sound::Click));
                }
                if dialog {
                    key_state.dialog_key(key, &items, &choose)
                } else {
                    key_state.key(key, &items, &choose, true)
                }
            }
        });
        let popup = open.then(|| {
            let empty = control_message(
                cx,
                self.empty.as_ref(),
                "oreui.picker.noOptions",
                "noOptions",
            );
            if dialog {
                let title =
                    control_message(cx, self.label.as_ref(), "oreui.picker.select", "select");
                let available_height = layer.available_bounds(cx.viewport()).height;
                let preferred_body =
                    options.len().clamp(1, DIALOG_PREFERRED_ROWS) as f32 * state.row_height;
                // 顶部和每个选项共享同一行高，超出视口的选项在正文滚动。
                let header_height = state
                    .row_height
                    .min((available_height - DIALOG_HEADER_GAP - 4.0 * DIALOG_EDGE).max(0.0) * 0.5);
                let chrome_height = header_height + DIALOG_HEADER_GAP + 4.0 * DIALOG_EDGE;
                let list_height = preferred_body.min((available_height - chrome_height).max(0.0));
                let rows = build_list(
                    &options,
                    &state,
                    selected.as_deref(),
                    empty,
                    choose,
                    ListPresentation::Dialog(list_height),
                );
                select_dialog(
                    title,
                    header_height,
                    list_height,
                    rows,
                    state,
                    Elevation::new(self.elevation, theme.shadow),
                )
            } else {
                build_list(
                    &options,
                    &state,
                    selected.as_deref(),
                    empty,
                    choose,
                    ListPresentation::Select(Elevation::new(self.elevation, theme.shadow)),
                )
            }
        });
        Element::from(Rect::new(0.0)).with_children(
            0.0,
            vec![Node::floating(
                "select",
                Layout::default(),
                layer,
                Some(Node::component("trigger", Layout::default(), trigger)),
                popup,
            )],
        )
    }
}

fn select_dialog(
    title: String,
    header_height: f32,
    list_height: f32,
    rows: Node,
    state: ChoiceState,
    elevation: Elevation,
) -> Node {
    let header = Node::component_with_children(
        "header",
        Layout {
            height: Some(header_height),
            ..Layout::default()
        },
        SelectDialogHeader(title.into(), state.font_size),
        0.0,
        vec![Node::row(
            "actions",
            Layout::default(),
            0.0,
            vec![
                Node::column("spacer", Layout::default(), 0.0, Vec::new()),
                Node::component(
                    "close",
                    Layout {
                        width: Some(DIALOG_CONTROL_WIDTH),
                        height: Some(header_height),
                        ..Layout::default()
                    },
                    SelectDialogClose(state),
                ),
            ],
        )],
    );
    let body = Node::component_with_children(
        "body",
        Layout {
            height: Some(list_height + 2.0 * DIALOG_EDGE),
            padding: Some(DIALOG_EDGE.into()),
            ..Layout::default()
        },
        SelectDialogBody,
        0.0,
        vec![rows],
    );
    Node::component_with_children(
        "dialog",
        Layout {
            width: Some(DIALOG_WIDTH),
            padding: Some(DIALOG_EDGE.into()),
            ..Layout::default()
        },
        SelectDialogFrame(elevation),
        DIALOG_HEADER_GAP,
        vec![header, body],
    )
}

struct SelectDialogFrame(Elevation);

impl Component for SelectDialogFrame {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(Self(self.0))
    }
}

impl ElementExt for SelectDialogFrame {
    fn height(&self) -> f32 {
        0.0
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        // 外框底色也形成标题和列表之间的分隔线。
        self.0.paint(out, bounds);
        rect(out, bounds.x, bounds.y, bounds.width, bounds.height, INK);
    }
}

struct SelectDialogHeader(Rc<str>, f32);

impl Component for SelectDialogHeader {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(Self(self.0.clone(), self.1))
    }
}

impl ElementExt for SelectDialogHeader {
    fn height(&self) -> f32 {
        DIALOG_ROW_HEIGHT
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        paint_matrix(
            out,
            bounds,
            Bevel {
                face: BACKGROUND,
                light: 0xff6d6d6e,
                shade: 0xff5a5b5c,
            },
        );
        // 左右等宽留白让标题相对弹窗居中，给关闭图标留出独立命中区域。
        let reserve = DIALOG_CONTROL_WIDTH.min(bounds.width * 0.5);
        Label::paint_text(
            out,
            &self.0,
            Insets::new(reserve, 0.0, reserve, 0.0).apply(bounds),
            self.1.min(bounds.height),
            DIALOG_TEXT,
            true,
        );
    }
}

struct SelectDialogBody;

impl Component for SelectDialogBody {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(Self)
    }
}

impl ElementExt for SelectDialogBody {
    fn height(&self) -> f32 {
        0.0
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        paint_matrix(
            out,
            bounds,
            Bevel {
                face: SURFACE_LIGHT,
                light: DISABLED_EDGE,
                shade: DISABLED_EDGE,
            },
        );
    }
}

struct SelectDialogClose(ChoiceState);

impl Component for SelectDialogClose {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let state = self.0.clone();
        Element::new(SelectDialogCloseIcon).with_activation(Activation::button(
            false.into(),
            move |_| {
                state.close();
                None
            },
        ))
    }
}

struct SelectDialogCloseIcon;

impl ElementExt for SelectDialogCloseIcon {
    fn height(&self) -> f32 {
        DIALOG_ROW_HEIGHT
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, state: VisualState, out: &mut Vec<Command>) {
        if state.hovered || state.focused {
            let highlight = Insets::from(DIALOG_EDGE).apply(bounds);
            rect(
                out,
                highlight.x,
                highlight.y,
                highlight.width,
                highlight.height,
                SURFACE_LIGHT,
            );
        }
        paint_named_icon("mc-cross-white", 14.0, DIALOG_TEXT, bounds, out);
    }
}

#[derive(Clone)]
pub(crate) struct ChoiceState {
    pub open: Signal<bool>,
    pub(crate) icon_size: f32,
    active: Signal<Option<usize>>,
    keyboard_navigation: Signal<bool>,
    offset: Signal<f32>,
    viewport_height: Rc<Cell<f32>>,
    row_height: f32,
    font_size: f32,
    anchor: Rc<Cell<Bounds>>,
}

impl Default for ChoiceState {
    fn default() -> Self {
        Self {
            open: Signal::new(false),
            icon_size: DEFAULT_ICON_SIZE,
            active: Signal::new(None),
            keyboard_navigation: Signal::new(false),
            offset: Signal::new(0.0),
            viewport_height: Rc::new(Cell::new(0.0)),
            row_height: ROW_HEIGHT,
            font_size: 15.0,
            anchor: Rc::default(),
        }
    }
}

impl ChoiceState {
    pub(crate) fn configure_rows(&mut self, cx: &ComponentContext<'_>, dialog: bool) {
        self.font_size = cx.font_size(if dialog { DIALOG_TEXT_SIZE } else { 15.0 });
        let height = if dialog {
            DIALOG_ROW_HEIGHT
        } else {
            ROW_HEIGHT
        };
        self.row_height = height.max(self.font_size + 16.0);
    }

    pub fn ensure_active(&self, items: &[MinecraftSelectOption]) {
        let active = self.active.peek();
        if !active.is_some_and(|index| items.get(index).is_some_and(|item| !item.disabled)) {
            self.move_to(enabled(items, None, false));
        }
    }

    pub fn show(&self, items: &[MinecraftSelectOption], selected: Option<&str>) {
        let active = items
            .iter()
            .position(|item| !item.disabled && Some(item.value.as_str()) == selected)
            .or_else(|| enabled(items, None, false));
        self.move_to(active);
        self.keyboard_navigation.set(false);
        self.open.set(true);
    }

    pub fn close(&self) {
        self.open.set(false);
        self.active.set(None);
        self.keyboard_navigation.set(false);
        self.offset.set(0.0);
        self.viewport_height.set(0.0);
    }

    pub fn key(
        &self,
        key: Key,
        items: &[MinecraftSelectOption],
        choose: &Choose,
        accepts_space: bool,
    ) -> (bool, Option<Sound>) {
        if !self.open.peek() {
            return (false, None);
        }
        let active = self.active.peek();
        match key {
            Key::Up => self.navigate_to(enabled(items, active, true)),
            Key::Down => self.navigate_to(enabled(items, active, false)),
            Key::Home => self.navigate_to(enabled(items, None, false)),
            Key::End => self.navigate_to(enabled(items, None, true)),
            Key::Enter | Key::Space if key == Key::Enter || accepts_space => {
                let sound = active
                    .and_then(|index| items.get(index))
                    .and_then(|item| choose(item, InputSource::Keyboard));
                return (true, sound);
            }
            Key::Escape => self.close(),
            Key::Tab | Key::BackTab => {
                self.close();
                return (false, None);
            }
            _ => return (false, None),
        }
        (true, None)
    }

    fn dialog_key(
        &self,
        key: Key,
        items: &[MinecraftSelectOption],
        choose: &Choose,
    ) -> (bool, Option<Sound>) {
        match key {
            Key::Tab | Key::BackTab if self.open.peek() => {
                self.keyboard_navigation.set(false);
                (false, None)
            }
            Key::Enter | Key::Space if !self.keyboard_navigation.peek() => (false, None),
            _ => self.key(key, items, choose, true),
        }
    }

    fn navigate_to(&self, active: Option<usize>) {
        self.keyboard_navigation.set(true);
        self.move_to(active);
    }

    fn move_to(&self, active: Option<usize>) {
        self.active.set(active);
        if let Some(index) = active {
            // 键盘高亮进入列表可视区域时同步滚动。
            let page = self.viewport_height.get().max(self.row_height);
            let top = index as f32 * self.row_height;
            let offset = self.offset.peek();
            self.offset
                .set(offset.clamp((top + self.row_height - page).max(0.0), top));
        }
    }
}

pub(crate) fn enabled(
    items: &[MinecraftSelectOption],
    from: Option<usize>,
    reverse: bool,
) -> Option<usize> {
    let count = items.len();
    let start = match (from, reverse) {
        (Some(index), true) => index % count.max(1),
        (Some(index), false) => (index + 1) % count.max(1),
        (None, _) => 0,
    };
    (0..count)
        .map(|step| {
            if reverse {
                (start + count - 1 - step) % count
            } else {
                (start + step) % count
            }
        })
        .find(|index| !items[*index].disabled)
}

pub(crate) fn update_choice(
    value: &Signal<Option<String>>,
    option: &MinecraftSelectOption,
    source: InputSource,
    on_change: Option<&ChoiceCallback>,
) -> Option<Sound> {
    if option.disabled {
        return None;
    }
    let old_value = value.peek();
    let new_value = Some(option.value.clone());
    value.set(new_value.clone());
    if let Some(on_change) = on_change {
        (on_change.borrow_mut())(ValueChange {
            old_value,
            new_value,
            source,
        });
    }
    Some(Sound::Click)
}

pub(crate) fn choice_list(
    items: &[MinecraftSelectOption],
    state: &ChoiceState,
    value: Option<&str>,
    empty: String,
    choose: Choose,
    elevation: Elevation,
) -> Node {
    build_list(
        items,
        state,
        value,
        empty,
        choose,
        ListPresentation::Autocomplete(elevation),
    )
}

pub(crate) fn menu_list(
    items: &[MinecraftSelectOption],
    state: &ChoiceState,
    empty: String,
    choose: Choose,
    width: f32,
    elevation: Elevation,
) -> Node {
    build_list(
        items,
        state,
        None,
        empty,
        choose,
        ListPresentation::Menu(width, elevation),
    )
}

enum ListPresentation {
    Select(Elevation),
    Dialog(f32),
    Autocomplete(Elevation),
    Menu(f32, Elevation),
}

#[derive(Clone, Copy)]
enum RowStyle {
    Select { dialog: bool },
    Autocomplete,
    Menu,
}

fn build_list(
    items: &[MinecraftSelectOption],
    state: &ChoiceState,
    value: Option<&str>,
    empty: String,
    choose: Choose,
    presentation: ListPresentation,
) -> Node {
    let default_height =
        (items.len().max(1) as f32 * state.row_height + 2.0 * LIST_INSET).min(MAX_LIST_HEIGHT);
    let (style, width, height, elevation) = match presentation {
        ListPresentation::Select(elevation) => (
            RowStyle::Select { dialog: false },
            None,
            default_height,
            elevation,
        ),
        ListPresentation::Dialog(body_height) => (
            RowStyle::Select { dialog: true },
            None,
            body_height,
            Elevation::new(0, 0),
        ),
        ListPresentation::Autocomplete(elevation) => {
            (RowStyle::Autocomplete, None, default_height, elevation)
        }
        ListPresentation::Menu(width, elevation) => {
            (RowStyle::Menu, Some(width), default_height, elevation)
        }
    };
    let embedded = matches!(style, RowStyle::Select { dialog: true });
    // 只为存在图标的列表留出一列，不同尺寸的素材按列中心对齐。
    let icon_column = items
        .iter()
        .filter(|item| item.icon.is_some())
        .map(|item| item.icon_size.unwrap_or(state.icon_size))
        .fold(0.0_f32, f32::max);
    let mut rows: Vec<Node> = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            Node::component(
                index.to_string(),
                Layout::default(),
                ChoiceRow {
                    title: item.title.clone(),
                    height: state.row_height,
                    font_size: state.font_size,
                    active: Some((state.active.clone(), index)),
                    keyboard_navigation: state.keyboard_navigation.clone(),
                    selected: Some(item.value.as_str()) == value,
                    disabled: item.disabled,
                    style,
                    separator: index + 1 < items.len(),
                    icon_column,
                    icon_size: item.icon_size.unwrap_or(state.icon_size),
                    choose: Some((item.clone(), choose.clone())),
                },
            )
        })
        .collect();
    if rows.is_empty() {
        rows.push(Node::component(
            "empty",
            Layout::default(),
            ChoiceRow {
                title: empty,
                height: state.row_height,
                font_size: state.font_size,
                active: None,
                keyboard_navigation: state.keyboard_navigation.clone(),
                selected: false,
                disabled: true,
                style,
                separator: false,
                icon_column: 0.0,
                icon_size: state.icon_size,
                choose: None,
            },
        ));
    }
    Node::component_with_children(
        "list",
        Layout {
            width,
            height: Some(height),
            padding: Some(if embedded { 0.0 } else { LIST_INSET }.into()),
            ..Layout::default()
        },
        MinecraftScrollView::new(Vec::new())
            .with_children()
            .bind_offset(state.offset.clone())
            // 对话框已提供外框，选项从标题底边开始铺满正文。
            .frame(!embedded)
            .for_popup(
                matches!(style, RowStyle::Menu),
                state.viewport_height.clone(),
                elevation,
            ),
        0.0,
        rows,
    )
}

#[derive(Clone)]
struct SelectTrigger {
    title: Option<Binding<String>>,
    label: String,
    anchor: Rc<Cell<Bounds>>,
    icon_size: f32,
    font_size: f32,
    placeholder: bool,
    disabled: Binding<bool>,
    open: bool,
    colors: SelectColors,
    activate: Rc<dyn Fn(InputSource) -> Option<Sound>>,
}

#[derive(Clone, Copy)]
struct SelectColors {
    face: u32,
    hovered: u32,
    pressed: u32,
    bottom: u32,
    border: u32,
    label: u32,
}

impl Component for SelectTrigger {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let callback = self.activate.clone();
        let title = self.title.as_ref().map(Binding::get).unwrap_or_default();
        let name = if title.is_empty() || title == self.label {
            self.label.clone()
        } else {
            format!("{title} {}", self.label)
        };
        Element::new(self.clone())
            .with_accessibility_label(name)
            .with_activation(Activation::button(self.disabled.clone(), move |source| {
                callback(source)
            }))
    }
}

impl ElementExt for SelectTrigger {
    fn height(&self) -> f32 {
        ROW_HEIGHT.max(self.font_size + 16.0)
    }

    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        self.anchor.set(bounds);
        let disabled = self.disabled.get();
        let raised = if disabled {
            Bevel::flat(DISABLED_FACE)
        } else if self.open || state.press > 0.5 {
            Bevel::highlighted(self.colors.pressed, 78, 53)
        } else if state.hovered || state.focused {
            Bevel::highlighted(self.colors.hovered, 78, 53)
        } else {
            Bevel::highlighted(self.colors.face, 60, 40)
        };
        let frame = RectFrame {
            inset: 2.0,
            depth: 4.0,
            press: if self.open { 1.0 } else { state.press },
            face: raised.face,
            light: raised.light,
            shade: raised.shade,
            border: if disabled {
                DISABLED_EDGE
            } else {
                self.colors.border
            },
            shadow: if disabled {
                DISABLED_SHADOW
            } else {
                self.colors.bottom
            },
        };
        let Some(body) = frame.paint(bounds, out) else {
            return;
        };
        let inner = padding
            .unwrap_or_else(|| Insets::new(8.0, 0.0, 8.0, 0.0))
            .apply(body);
        let color = if disabled {
            DISABLED_TEXT
        } else {
            self.colors.label
        };
        let text_color = if self.placeholder && !disabled {
            self.colors.bottom
        } else {
            color
        };
        let icon_size = self.icon_size.min(inner.height);
        let text = Bounds {
            width: (inner.width - icon_size).max(0.0),
            ..inner
        };
        label(out, &self.label, text, self.font_size, text_color, false);
        let icon = Bounds {
            x: inner.x + text.width,
            width: inner.width - text.width,
            ..inner
        };
        // 展开时绕图标中心翻转，复用同一个像素路径。
        if self.open {
            out.push(Command::PushRotation {
                center: (icon.x + icon.width * 0.5, icon.y + icon.height * 0.5),
                degrees: 180.0,
            });
        }
        paint_named_icon("mc-chevron-down", icon_size, color, icon, out);
        if self.open {
            out.push(Command::PopTransform);
        }
    }
}

#[derive(Clone)]
struct ChoiceRow {
    title: String,
    height: f32,
    font_size: f32,
    active: Option<(Signal<Option<usize>>, usize)>,
    keyboard_navigation: Signal<bool>,
    selected: bool,
    disabled: bool,
    style: RowStyle,
    separator: bool,
    icon_column: f32,
    icon_size: f32,
    choose: Option<(MinecraftSelectOption, Choose)>,
}

impl Component for ChoiceRow {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let mut element = Element::new(self.clone()).with_accessibility_label(self.title.clone());
        if matches!(self.style, RowStyle::Select { .. }) {
            element = element.with_accessibility_checked(Some(self.selected));
        }
        if let Some((option, choose)) = &self.choose {
            let (option, choose) = (option.clone(), choose.clone());
            // 下拉列表由触发器代理焦点，对话框内的选项则可以通过 Tab 到达。
            let role = if matches!(self.style, RowStyle::Select { dialog: true }) {
                SemanticRole::Radio
            } else {
                SemanticRole::Option
            };
            element = element.with_activation(Activation::new(
                role,
                self.disabled.into(),
                move |source| choose(&option, source),
            ));
        }
        element
    }
}

impl ElementExt for ChoiceRow {
    fn height(&self) -> f32 {
        self.height
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, state: VisualState, out: &mut Vec<Command>) {
        let keyboard_active = self
            .active
            .as_ref()
            .is_some_and(|(active, index)| active.get() == Some(*index))
            && (!matches!(self.style, RowStyle::Select { .. }) || self.keyboard_navigation.get());
        let active = !self.disabled && (keyboard_active || state.hovered || state.focused);
        if matches!(self.style, RowStyle::Select { .. }) {
            self.paint_select(bounds, state, active, out);
            return;
        }
        let menu = matches!(self.style, RowStyle::Menu);
        let face = if menu {
            if active && state.press > 0.5 {
                POPUP_PRESSED
            } else if active {
                SURFACE_LIGHT
            } else {
                SURFACE
            }
        } else if self.selected {
            PRIMARY
        } else if active {
            DISABLED_EDGE
        } else {
            SURFACE_LIGHT
        };
        let border = if active {
            TEXT
        } else if menu {
            SURFACE
        } else {
            SURFACE_LIGHT
        };
        let frame = RectFrame {
            inset: 2.0,
            depth: 0.0,
            press: 0.0,
            face,
            light: face,
            shade: face,
            border,
            shadow: border,
        };
        if let Some(body) = frame.paint(bounds, out) {
            let color = if self.disabled { TEXT_MUTED } else { TEXT };
            let inner = Insets::new(8.0, 0.0, 8.0, 0.0).apply(body);
            let text = self.paint_leading_icon(inner, color, out);
            label(out, &self.title, text, self.font_size, color, false);
        }
    }
}

impl ChoiceRow {
    fn paint_leading_icon(&self, mut text: Bounds, color: u32, out: &mut Vec<Command>) -> Bounds {
        if self.icon_column <= 0.0 {
            return text;
        }
        let icon = Bounds {
            width: self
                .icon_column
                .min(text.width)
                .min((text.height - 4.0).max(0.0)),
            ..text
        };
        if let Some(name) = self
            .choose
            .as_ref()
            .and_then(|(option, _)| option.icon.as_deref())
        {
            paint_named_icon(name.trim(), self.icon_size, color, icon, out);
        }
        let leading_width = (icon.width + OPTION_ICON_GAP).min(text.width);
        text.x += leading_width;
        text.width -= leading_width;
        text
    }

    fn paint_select(
        &self,
        bounds: Bounds,
        state: VisualState,
        active: bool,
        out: &mut Vec<Command>,
    ) {
        let dialog = matches!(self.style, RowStyle::Select { dialog: true });
        if active {
            let color = match (dialog, state.press > 0.5) {
                (true, true) => BACKGROUND,
                (true, false) => 0xff676769,
                (false, true) => POPUP_PRESSED,
                (false, false) => DISABLED_EDGE,
            };
            rect(out, bounds.x, bounds.y, bounds.width, bounds.height, color);
        }
        if self.separator {
            let edge = 2.0_f32.min(bounds.height);
            rect(
                out,
                bounds.x,
                bounds.y + bounds.height - edge,
                bounds.width,
                edge,
                DISABLED_EDGE,
            );
        }
        // 选中状态仅绘制勾选图标，各行保持相同的静态灰底。
        let color = if self.disabled {
            TEXT_MUTED
        } else if dialog {
            DIALOG_TEXT
        } else {
            TEXT
        };
        let (inset, icon_area) = if dialog {
            (DIALOG_CONTENT_INSET, 20.0)
        } else {
            (10.0, 24.0)
        };
        let inner = Insets::new(inset, 0.0, inset, 0.0).apply(bounds);
        let check_width = inner.width.min(icon_area);
        let text = Bounds {
            width: (inner.width - check_width - 6.0).max(0.0),
            ..inner
        };
        let text = self.paint_leading_icon(text, color, out);
        label(out, &self.title, text, self.font_size, color, false);
        if self.selected {
            let mark = Bounds {
                x: inner.x + inner.width - check_width,
                width: check_width,
                ..inner
            };
            paint_named_icon("mc-check-white", 16.0, color, mark, out);
        }
    }
}
