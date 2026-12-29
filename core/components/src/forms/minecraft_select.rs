/*! 带浮动选项列表的单选下拉框。 */

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use minecraftui_runtime::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt,
    Floating, FloatingAlign, FloatingPosition, FloatingSide, InputSource, Insets, Key, Label,
    Layout, Length, Node, Rect, RectFrame, SemanticRole, Signal, Sound, ValueChange, VisualState,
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

/** 下拉选项的行高。 */
const ROW_HEIGHT: f32 = 40.0;
/** 选项图标和名称之间的间距。 */
const OPTION_ICON_GAP: f32 = 8.0;
/** 下拉列表允许占据的最大高度。 */
const MAX_LIST_HEIGHT: f32 = 260.0;
/** 选项列表边缘的留白。 */
const LIST_INSET: f32 = 4.0;
/** 选择对话框的默认宽度。 */
const DIALOG_WIDTH: f32 = 480.0;
/** 选择对话框内的选项行高。 */
const DIALOG_ROW_HEIGHT: f32 = 48.0;
/** 对话框选项名称的字号。 */
const DIALOG_TEXT_SIZE: f32 = 16.0;
/** 选择对话框外框厚度。 */
const DIALOG_EDGE: f32 = 2.0;
/** 对话框标题与列表之间的间隔。 */
const DIALOG_HEADER_GAP: f32 = 2.0;
/** 对话框计算目标高度时希望显示的行数。 */
const DIALOG_PREFERRED_ROWS: usize = 5;
/** 对话框选项预留给选择控件的宽度。 */
const DIALOG_CONTROL_WIDTH: f32 = 52.0;
/** 选择对话框内容区的内边距。 */
const DIALOG_CONTENT_INSET: f32 = 16.0;
/** 选择对话框中的文本颜色。 */
const DIALOG_TEXT: u32 = 0xffffffff;

/** 选项以锚定下拉列表或居中模态对话框呈现。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftSelectPresentation {
    /** 按可用宽度、字号和锚点两侧的空间自动选择呈现方式。 */
    #[default]
    Auto,
    /** 在锚点旁展示选项列表。 */
    Dropdown,
    /** 在模态对话框内展示选项。 */
    Dialog,
}

/** 可选条目，显示标题与业务值相互独立。 */
#[derive(Clone, Debug, PartialEq)]
pub struct MinecraftSelectOption {
    /** 选项菜单的展示配置。 */
    pub(crate) menu: Option<crate::minecraft_menu::MenuDecoration>,
    /** 独立于显示文案的业务值。 */
    pub value: String,
    /** 在选项列表中展示的标题。 */
    pub title: String,
    /** 为真时阻止用户操作。 */
    pub disabled: bool,
    /** 选项的装饰图标。 */
    pub icon: Option<String>,
    /** 选项的补充说明。 */
    pub description: Option<String>,
    /** 图标的逻辑边长。 */
    icon_size: Option<f32>,
}

/* 私有边长只通过 valid_icon_size 写入，排除了破坏自反性的 NaN。 */
impl Eq for MinecraftSelectOption {}

impl MinecraftSelectOption {
    /** 按业务值和显示标签创建候选项。 */
    pub fn new(value: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            menu: None,
            value: value.into(),
            title: title.into(),
            disabled: false,
            icon: None,
            description: None,
            icon_size: None,
        }
    }

    /** 设置展开列表左侧的命名图标，支持 `mc-`、`mc-key-` 和 `mc-x-` 前缀。 */
    pub fn icon(mut self, name: impl Into<String>) -> Self {
        let name = name.into();
        self.icon = (!name.trim().is_empty()).then_some(name);
        self
    }

    /** 覆盖这一个选项的图标边长，同组文字沿最宽的图标列对齐。 */
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).or(self.icon_size);
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /** 设置补充说明文案。 */
    pub fn description(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        self.description = (!text.trim().is_empty()).then_some(text);
        self
    }
}

/** 选中候选项后向上层传递输入来源和可选音效。 */
pub(crate) type Choose = Rc<dyn Fn(&MinecraftSelectOption, InputSource) -> Option<Sound>>;
/** 为选择框当前值提供自定义的内容节点。 */
type CurrentContent = Rc<dyn Fn(&MinecraftSelectOption) -> Vec<Node>>;

/** 与可选值信号绑定。选择项以独立的值与标题表示。 */
pub struct MinecraftSelect {
    /** 当前选中业务值的可写来源。 */
    value: Option<Signal<Option<String>>>,
    /** 外部提供的只读值来源。 */
    external: Option<Binding<Option<String>>>,
    /** 首次挂载时使用的初始值。 */
    initial: Option<String>,
    /** 内容起始侧的图标。 */
    leading_icon: Option<String>,
    /** 展开标记使用的图标。 */
    expand_icon: String,
    /** 自定义选中值的显示内容。 */
    current_content: Option<CurrentContent>,
    /** 图标的逻辑边长。 */
    icon_size: f32,
    /** 可随绑定更新的候选项集合。 */
    options: Binding<Vec<MinecraftSelectOption>>,
    /** 尚无值时显示的提示。 */
    placeholder: Option<Binding<String>>,
    /** 展示给用户的标签。 */
    label: Option<Binding<String>>,
    /** 无选项时显示的内容。 */
    empty: Option<Binding<String>>,
    /** 选项面板以锚定浮层或对话框呈现。 */
    presentation: MinecraftSelectPresentation,
    /** 表面的立体边缘高度。 */
    elevation: u8,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 是否阻止用户改写当前值。 */
    readonly: Binding<bool>,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<Option<String>>>,
}

impl MinecraftSelect {
    /** 双向绑定选中值，创建选择器。 */
    pub fn new(value: Signal<Option<String>>) -> Self {
        Self::unbound().bind_value(value)
    }

    /** 创建使用局部选择状态的选择器。 */
    pub fn unbound() -> Self {
        Self {
            value: None,
            external: None,
            initial: None,
            leading_icon: None,
            expand_icon: "mc-chevron-down".into(),
            current_content: None,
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

    /** 连接可读写的值信号，接受信号或其引用。 */
    pub fn bind_value(mut self, value: impl Into<Signal<Option<String>>>) -> Self {
        self.value = Some(value.into());
        self.external = None;
        self
    }
    /** 由外部控制当前值，变更候选通过 on_change 交给调用方。 */
    pub fn value(mut self, value: impl Into<Binding<Option<String>>>) -> Self {
        self.external = Some(value.into());
        self.value = None;
        self
    }
    /** 指定非受控实例首次挂载时的初始值。 */
    pub fn default_value(mut self, value: Option<String>) -> Self {
        self.initial = value;
        self.value = None;
        self.external = None;
        self
    }
    /** 在内容起始端显示指定图标。 */
    pub fn leading_icon(mut self, icon: impl Into<String>) -> Self {
        self.leading_icon = Some(icon.into());
        self
    }
    /** 指定展开状态指示图标。 */
    pub fn expand_icon(mut self, icon: impl Into<String>) -> Self {
        self.expand_icon = icon.into();
        self
    }
    /** 用组合函数自定义当前选中项的展示。 */
    pub fn current_content(
        mut self,
        content: impl Fn(&MinecraftSelectOption) -> Vec<Node> + 'static,
    ) -> Self {
        self.current_content = Some(Rc::new(content));
        self
    }

    /** 提供可选项及其业务值。 */
    pub fn options(mut self, options: impl Into<Binding<Vec<MinecraftSelectOption>>>) -> Self {
        self.options = options.into();
        self
    }

    /** 控制下拉箭头和两种选项列表的默认图标边长。 */
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).unwrap_or(self.icon_size);
        self
    }

    /** 内容为空时显示占位提示。 */
    pub fn placeholder(mut self, text: impl Into<Binding<String>>) -> Self {
        self.placeholder = Some(text.into());
        self
    }

    /** 设置对话框标题，也作为未指定占位文案时的触发文字。 */
    pub fn label(mut self, text: impl Into<Binding<String>>) -> Self {
        self.label = Some(text.into());
        self
    }

    /** 设置选项列表的呈现方式。两种方式共享选项、值绑定和事件。 */
    pub fn presentation(mut self, presentation: MinecraftSelectPresentation) -> Self {
        self.presentation = presentation;
        self
    }

    /** 设置下拉列表或对话框外投影级别。默认为 0，最大为 24。 */
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }

    /** 没有可用选项时显示的提示。 */
    pub fn empty_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.empty = Some(text.into());
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 允许查看当前值，阻止用户修改。 */
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.readonly = readonly.into();
        self
    }

    /** 监听用户提出的值变更，受控模式由调用方决定是否采纳。 */
    pub fn on_change(mut self, change: impl FnMut(ValueChange<Option<String>>) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(change)));
        self
    }
}

impl Component for MinecraftSelect {
    /** 将选择器的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let (mut state, local) = context
            .state(|| (ChoiceState::default(), Signal::new(self.initial.clone())))
            .clone();
        let value = self.value.as_ref().unwrap_or(&local).clone();
        state.icon_size = self.icon_size;
        let theme = context.inherited::<MinecraftTheme>();
        let theme = theme.as_deref().unwrap_or(&ORE_COLORS);
        let options: Rc<[_]> = self.options.get().into();
        let description = options.iter().any(|option| option.description.is_some());
        let description_height = if description {
            context.font_size(13.0) + 4.0
        } else {
            0.0
        };
        let dialog = match self.presentation {
            MinecraftSelectPresentation::Dropdown => false,
            MinecraftSelectPresentation::Dialog => true,
            MinecraftSelectPresentation::Auto => {
                let viewport = context.viewport();
                let width = context.available_width();
                let anchor = state.anchor.get();
                let row_height =
                    ROW_HEIGHT.max(context.font_size(15.0) + 16.0) + description_height;
                let rows = options.len().clamp(1, 3) as f32;
                /* 锚点靠近某一边时优先让定位器翻转，双侧都放不下才改用模态列表。 */
                let before = anchor.y - viewport.y;
                let after = viewport.y + viewport.height - anchor.y - anchor.height;
                let narrow = width < context.font_size(172.0) && width + 24.0 < viewport.width;
                narrow || (anchor.height > 0.0 && before.max(after) < row_height * rows + 12.0)
            }
        };
        state.configure_rows(context, dialog);
        state.row_height += description_height;
        let selected = self
            .external
            .as_ref()
            .map_or_else(|| value.get(), Binding::get);
        let current = options
            .iter()
            .find(|option| Some(&option.value) == selected.as_ref());
        let blocked = crate::minecraft_form_field::field_disabled(context, &self.disabled);
        let disabled = blocked.get();
        let readonly = self.readonly.get();
        let allowed = !disabled && !readonly;
        let custom_content =
            current.and_then(|o| self.current_content.as_ref().map(|compose| compose(o)));
        let open = state.open.get() && allowed;
        if !allowed {
            state.close();
        } else if open {
            state.ensure_active(&options);
        }
        let trigger = SelectTrigger {
            leading_icon: self.leading_icon.clone(),
            expand_icon: self.expand_icon.clone(),
            custom: custom_content.is_some(),
            anchor: state.anchor.clone(),
            title: self.label.clone(),
            icon_size: self.icon_size,
            font_size: context.font_size(15.0),
            label: current.map_or_else(
                || {
                    control_message(
                        context,
                        self.placeholder.as_ref().or(self.label.as_ref()),
                        "oreui.picker.open",
                        "open",
                    )
                },
                |option| option.title.clone(),
            ),
            placeholder: current.is_none(),
            disabled: blocked.clone(),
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
        let update = ChoiceUpdate {
            value,
            external: self.external.clone(),
            on_change: self.on_change.clone(),
        };
        let choose: Choose = {
            let state = state.clone();
            Rc::new(move |option, source| {
                if option.disabled {
                    return None;
                }
                state.close();
                update.publish(Some(option.value.clone()), source)
            })
        };
        /* 外层声明只约束收起按钮。浮层列表沿用独立的行高和最大高度。 */
        let outer = context.layout();
        let natural = ROW_HEIGHT.max(trigger.font_size + 16.0);
        let min = outer.min_height.unwrap_or(0.0);
        let max = outer.max_height.unwrap_or(f32::INFINITY).max(min);
        let fixed = outer.height.unwrap_or(natural).clamp(min, max);
        let anchor_layout = if outer.height.is_none() && outer.has_bounded_height() {
            Layout::default().with_height(Length::Fill)
        } else {
            Layout::default().with_height(fixed)
        };
        let trigger_node = if let Some(content) = custom_content {
            let arrow_size = trigger.icon_size.min((fixed - 8.0).max(0.0));
            let leading = if self.leading_icon.is_some() {
                arrow_size + OPTION_ICON_GAP
            } else {
                0.0
            };
            let detail = Node::row(
                "details",
                Layout {
                    height: Some(fixed),
                    padding: Some(Insets::new(10.0 + leading, 0.0, 10.0 + arrow_size, 0.0)),
                    align: minecraftui_runtime::CrossAxisAlignment::Center,
                    ..Layout::default()
                },
                0.0,
                vec![Node::column("current", Layout::default(), 0.0, content)],
            );
            Node::component_with_children("trigger", anchor_layout, trigger, 0.0, vec![detail])
        } else {
            Node::component("trigger", anchor_layout, trigger)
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
            let disabled = blocked;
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
                context,
                self.empty.as_ref(),
                "oreui.picker.noOptions",
                "noOptions",
            );
            if dialog {
                let title = control_message(
                    context,
                    self.label.as_ref(),
                    "oreui.picker.select",
                    "select",
                );
                let available_height = layer.available_bounds(context.viewport()).height;
                let preferred_body =
                    options.len().clamp(1, DIALOG_PREFERRED_ROWS) as f32 * state.row_height;
                /* 顶部和每个选项共享同一行高，超出视口的选项在正文滚动。 */
                let header_height = (state.row_height - description_height)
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
                anchor_layout,
                layer,
                Some(trigger_node),
                popup,
            )],
        )
    }
}

/** 构造对话框形式的选项列表与交互回调。 */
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

/** 选择对话框的背景和外框。 */
struct SelectDialogFrame(/** 选择弹窗相对底层界面的阴影高度。 */ Elevation);

impl Component for SelectDialogFrame {
    /** 将选择对话框的外框样式应用到当前元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(Self(self.0))
    }
}

impl ElementExt for SelectDialogFrame {
    /** 选择对话框外框不单独占用内容高度。 */
    fn height(&self) -> f32 {
        0.0
    }

    /** 在选择对话框的边界内填充外框底色。 */
    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        /* 外框底色也形成标题和列表之间的分隔线。 */
        self.0.paint(out, bounds);
        rect(out, bounds.x, bounds.y, bounds.width, bounds.height, INK);
    }
}

/** 对话框的提示标题和关闭区域。 */
struct SelectDialogHeader(
    /** 选择弹窗的标题文字。 */ Rc<str>,
    /** 标题绘制使用的逻辑字号。 */ f32,
);

impl Component for SelectDialogHeader {
    /** 将标题文字和样式组合成选择对话框标题栏。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(Self(self.0.clone(), self.1))
    }
}

impl ElementExt for SelectDialogHeader {
    /** 标题栏占用一行对话框选项的高度。 */
    fn height(&self) -> f32 {
        DIALOG_ROW_HEIGHT
    }

    /** 绘制选择对话框标题栏的立体表面与标题文字。 */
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
        /* 左右等宽留白让标题相对弹窗居中，给关闭图标留出独立命中区域。 */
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

/** 对话框中可以滚动的候选项列表。 */
struct SelectDialogBody;

impl Component for SelectDialogBody {
    /** 为选择对话框的选项列表创建背景元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(Self)
    }
}

impl ElementExt for SelectDialogBody {
    /** 列表背景高度由选项区域决定。 */
    fn height(&self) -> f32 {
        0.0
    }

    /** 为对话框选项区绘制立体背景。 */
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

/** 处理对话框右上角的关闭请求。 */
struct SelectDialogClose(/** 标题栏关闭按钮与选择列表共用的交互状态。 */ ChoiceState);

impl Component for SelectDialogClose {
    /** 将选择对话框的关闭操作绑定到关闭图标。 */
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

/** 绘制选项对话框的关闭图形。 */
struct SelectDialogCloseIcon;

impl ElementExt for SelectDialogCloseIcon {
    /** 为关闭图标预留与标题栏一致的高度。 */
    fn height(&self) -> f32 {
        DIALOG_ROW_HEIGHT
    }

    /** 根据交互状态绘制关闭按钮底色和图标。 */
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

/** 在候选项变化后维护浮层开关和高亮位置。 */
#[derive(Clone)]
pub(crate) struct ChoiceState {
    /** 选项面板所需的外框边缘。 */
    menu_edges: Vec<f32>,
    /** 选项浮层的当前显示状态。 */
    pub open: Signal<bool>,
    /** 图标的逻辑边长。 */
    pub(crate) icon_size: f32,
    /** 当前高亮候选项的索引。 */
    active: Signal<Option<usize>>,
    /** 当前是否使用键盘导航。 */
    keyboard_navigation: Signal<bool>,
    /** 候选项列表的滚动位置。 */
    offset: Signal<f32>,
    /** 视口的逻辑高度。 */
    viewport_height: Rc<Cell<f32>>,
    /** 单行占用的逻辑高度。 */
    row_height: f32,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 记录浮层定位所需的触发控件边界。 */
    anchor: Rc<Cell<Bounds>>,
}

impl Default for ChoiceState {
    /** 返回首次声明使用的默认配置。 */
    fn default() -> Self {
        Self {
            menu_edges: Vec::new(),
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
    /** 根据菜单尺寸和可选项更新导航范围。 */
    pub(crate) fn configure_menu(&mut self, items: &[MinecraftSelectOption]) {
        self.menu_edges.clear();
        let mut y = 0.;
        for item in items {
            self.menu_edges.push(y);
            y += item
                .menu
                .as_ref()
                .map_or(self.row_height, |d| d.height(self.row_height));
        }
        if !items.is_empty() {
            self.menu_edges.push(y);
        }
    }
    /** 记录候选项的布局和可用状态。 */
    pub(crate) fn configure_rows(&mut self, context: &ComponentContext<'_>, dialog: bool) {
        self.font_size = context.font_size(if dialog { DIALOG_TEXT_SIZE } else { 15.0 });
        let height = if dialog {
            DIALOG_ROW_HEIGHT
        } else {
            ROW_HEIGHT
        };
        self.row_height = height.max(self.font_size + 16.0);
    }

    /** 将高亮位置限制在可选项范围内。 */
    pub(crate) fn ensure_active(&self, items: &[MinecraftSelectOption]) {
        let active = self.active.peek();
        if !active.is_some_and(|index| items.get(index).is_some_and(|item| !item.disabled)) {
            self.move_to(enabled(items, None, false));
        }
    }

    /** 打开选项面板，优先高亮当前选中的条目。 */
    pub(crate) fn show(&self, items: &[MinecraftSelectOption], selected: Option<&str>) {
        let active = items
            .iter()
            .position(|item| !item.disabled && Some(item.value.as_str()) == selected)
            .or_else(|| enabled(items, None, false));
        self.move_to(active);
        self.keyboard_navigation.set(false);
        self.open.set(true);
    }

    /** 关闭选项面板。 */
    pub(crate) fn close(&self) {
        self.open.set(false);
        self.active.set(None);
        self.keyboard_navigation.set(false);
        self.offset.set(0.0);
        self.viewport_height.set(0.0);
    }

    /** 根据按键调整高亮位置或确认当前选择。 */
    pub(crate) fn key(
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

    /** 处理模态选项列表中的键盘输入。 */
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

    /** 将高亮位置移动到目标项并保持它可见。 */
    fn navigate_to(&self, active: Option<usize>) {
        self.keyboard_navigation.set(true);
        self.move_to(active);
    }

    /** 更新当前候选项的高亮位置。 */
    fn move_to(&self, active: Option<usize>) {
        self.active.set(active);
        if let Some(index) = active {
            /* 键盘高亮进入列表可视区域时同步滚动。 */
            let page = self.viewport_height.get().max(self.row_height);
            let top = self
                .menu_edges
                .get(index)
                .copied()
                .unwrap_or(index as f32 * self.row_height);
            let bottom = self
                .menu_edges
                .get(index + 1)
                .copied()
                .unwrap_or(top + self.row_height);
            let offset = self.offset.peek();
            self.offset.set(offset.clamp((bottom - page).max(0.0), top));
        }
    }
}

/** 判断选项当前是否可用。 */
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

/** 选择与自动补全共用受控、非受控和双向绑定的提交顺序。 */
#[derive(Clone)]
pub(crate) struct ChoiceUpdate {
    /** 双向绑定或局部状态保存的当前选择。 */
    pub value: Signal<Option<String>>,
    /** 外部提供的只读选中值。 */
    pub external: Option<Binding<Option<String>>>,
    /** 选中值变化时接收候选值和输入来源的回调。 */
    pub on_change: Option<crate::ChangeHandler<Option<String>>>,
}
impl ChoiceUpdate {
    /** 读取当前选项的业务值。 */
    pub(super) fn current(&self) -> Option<String> {
        self.external
            .as_ref()
            .map_or_else(|| self.value.get(), Binding::get)
    }
    /** 向当前绑定和回调转交一次选择变化。 */
    pub(super) fn publish(&self, new_value: Option<String>, source: InputSource) -> Option<Sound> {
        let old_value = self.current();
        if old_value == new_value {
            return None;
        }
        if self.external.is_none() {
            self.value.set(new_value.clone());
        }
        if let Some(on_change) = &self.on_change {
            (on_change.borrow_mut())(ValueChange {
                old_value,
                new_value,
                source,
            });
        }
        Some(Sound::Click)
    }
}

/** 构建可反映选中状态的选项列表。 */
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

/** 构建菜单形式的选项列表。 */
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

/** 指定选择列表所属的触发控件和呈现容器。 */
enum ListPresentation {
    /** 锚定选择按钮的弹出列表。 */
    Select(/** 弹出列表相对基底的阴影高度。 */ Elevation),
    /** 弹窗内容区内按可用高度排列的列表。 */
    Dialog(/** 扣除标题和操作区后分配给列表的逻辑高度。 */ f32),
    /** 文本输入框的候选列表。 */
    Autocomplete(/** 弹出列表相对基底的阴影高度。 */ Elevation),
    /** 按菜单宽度显示的操作列表。 */
    Menu(
        /** 菜单列表的逻辑宽度。 */ f32,
        /** 弹出菜单的阴影高度。 */ Elevation,
    ),
}

/** 选择条目按所在控件采用的外观。 */
#[derive(Clone, Copy)]
enum RowStyle {
    /** 选择框选项行。 */
    Select {
        /** 以模态对话框显示时使用的状态。 */
        dialog: bool,
    },
    /** 自动补全结果行。 */
    Autocomplete,
    /** 菜单操作行。 */
    Menu,
}

/** 按展示模式生成选项节点。 */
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
            let menu_height = state.menu_edges.last().map_or(default_height, |h| {
                (*h + 2. * LIST_INSET).min(MAX_LIST_HEIGHT)
            });
            (RowStyle::Menu, Some(width), menu_height, elevation)
        }
    };
    let embedded = matches!(style, RowStyle::Select { dialog: true });
    /* 只为存在图标的列表留出一列，不同尺寸的素材按列中心对齐。 */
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
                    height: item
                        .menu
                        .as_ref()
                        .map_or(state.row_height, |d| d.height(state.row_height)),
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
            /* 对话框已提供外框，选项从标题底边开始铺满正文。 */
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

/** 显示当前选中值并处理打开列表的输入。 */
#[derive(Clone)]
struct SelectTrigger {
    /** 内容起始侧的图标。 */
    leading_icon: Option<String>,
    /** 展开标记使用的图标。 */
    expand_icon: String,
    /** 是否使用自定义内容呈现当前值。 */
    custom: bool,
    /** 标题文案。 */
    title: Option<Binding<String>>,
    /** 展示给用户的标签。 */
    label: String,
    /** 记录浮层定位所需的触发控件边界。 */
    anchor: Rc<Cell<Bounds>>,
    /** 图标的逻辑边长。 */
    icon_size: f32,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 当前是否展示占位提示。 */
    placeholder: bool,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 当前是否展开或显示。 */
    open: bool,
    /** 当前使用的配色。 */
    colors: SelectColors,
    /** 发起一次有效操作的回调。 */
    activate: Rc<dyn Fn(InputSource) -> Option<Sound>>,
}

/** 选择器表面、边缘和文字配色。 */
#[derive(Clone, Copy)]
struct SelectColors {
    /** 表面的基础填充色。 */
    face: u32,
    /** 悬停时的外观。 */
    hovered: u32,
    /** 按下时的外观。 */
    pressed: u32,
    /** 下边缘所占区域。 */
    bottom: u32,
    /** 外框颜色。 */
    border: u32,
    /** 输入区域的文字颜色。 */
    label: u32,
}

impl Component for SelectTrigger {
    /** 组合选择框当前值、触发回调与无障碍标题。 */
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
    /** 根据字号扩大选择框触发区域的最小高度。 */
    fn height(&self) -> f32 {
        ROW_HEIGHT.max(self.font_size + 16.0)
    }

    /** 绘制选择框内容、下拉标记和交互状态。 */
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
        let mut text = Bounds {
            width: (inner.width - icon_size).max(0.0),
            ..inner
        };
        let icon = Bounds {
            x: inner.x + text.width,
            width: inner.width - text.width,
            ..inner
        };
        if let Some(name) = &self.leading_icon {
            let width = icon_size.min(text.width);
            paint_named_icon(name, width, color, Bounds { width, ..text }, out);
            text.x += width + OPTION_ICON_GAP;
            text.width = (text.width - width - OPTION_ICON_GAP).max(0.0);
        }
        if !self.custom {
            label(out, &self.label, text, self.font_size, text_color, false);
        }
        /* 展开时绕图标中心翻转，复用同一个像素路径。 */
        if self.open {
            out.push(Command::PushRotation {
                center: (icon.x + icon.width * 0.5, icon.y + icon.height * 0.5),
                degrees: 180.0,
            });
        }
        paint_named_icon(&self.expand_icon, icon_size, color, icon, out);
        if self.open {
            out.push(Command::PopTransform);
        }
    }
}

/** 保存单个候选项及其选择回调。 */
#[derive(Clone)]
struct ChoiceRow {
    /** 标题文案。 */
    title: String,
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 用于与键盘导航同步高亮位置的信号和行索引。 */
    active: Option<(Signal<Option<usize>>, usize)>,
    /** 当前是否使用键盘导航。 */
    keyboard_navigation: Signal<bool>,
    /** 当前选中状态。 */
    selected: bool,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: bool,
    /** 当前使用的样式。 */
    style: RowStyle,
    /** 是否使用分隔线装饰。 */
    separator: bool,
    /** 为起始图标统一预留的列宽。 */
    icon_column: f32,
    /** 图标的逻辑边长。 */
    icon_size: f32,
    /** 选择有效条目后的处理函数。 */
    choose: Option<(MinecraftSelectOption, Choose)>,
}

impl Component for ChoiceRow {
    /** 将选项信息及响应操作交给可访问的交互行。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let mut element = Element::new(self.clone()).with_accessibility_label(self.title.clone());
        if matches!(self.style, RowStyle::Select { .. }) {
            element = element.with_accessibility_checked(Some(self.selected));
        }
        if let Some((option, choose)) = &self.choose {
            let (option, choose) = (option.clone(), choose.clone());
            let decoration = option.menu.as_ref();
            if decoration.is_some_and(|d| d.divider || d.header) {
                return element;
            }
            let checked = decoration.and_then(|d| d.checked);
            if let Some(v) = checked {
                element = element.with_accessibility_checked(Some(v));
            }
            /* 下拉列表由触发器代理焦点，对话框内的选项则可以通过 Tab 到达。 */
            let role = if checked.is_some() {
                if decoration.is_some_and(|d| d.radio) {
                    SemanticRole::Radio
                } else {
                    SemanticRole::Checkbox
                }
            } else if matches!(self.style, RowStyle::Select { dialog: true }) {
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
    /** 使用当前选项声明的行高。 */
    fn height(&self) -> f32 {
        self.height
    }

    /** 按选中及禁用状态绘制选项内容。 */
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
            let mut text = self.paint_leading_icon(inner, color, out);
            let mut color = color;
            if let Some(style) = self.choose.as_ref().and_then(|(o, _)| o.menu.as_ref()) {
                if style.divider {
                    rect(
                        out,
                        inner.x,
                        bounds.y + bounds.height * 0.5 - 1.,
                        inner.width,
                        2.,
                        SURFACE_LIGHT,
                    );
                    return;
                }
                if style.header {
                    label(
                        out,
                        &self.title,
                        inner,
                        self.font_size * 0.9,
                        DISABLED_FACE,
                        false,
                    );
                    return;
                }
                if style.danger && !self.disabled {
                    color = 0xffff9696;
                }
                if let Some(checked) = style.checked {
                    let w = text.width.min(22.);
                    let mark = match (style.radio, checked) {
                        (true, true) => "◉",
                        (true, false) => "○",
                        (false, true) => "☑",
                        _ => "☐",
                    };
                    label(
                        out,
                        mark,
                        Bounds { width: w, ..text },
                        self.font_size,
                        color,
                        true,
                    );
                    text.width -= w;
                    text.x += w;
                }
                if let Some(t) = &style.trailing {
                    let w = (self.font_size * (t.chars().count() as f32 * 0.65 + 0.45))
                        .min(text.width * 0.45);
                    text.width -= w;
                    label(
                        out,
                        t,
                        Bounds {
                            x: text.x + text.width,
                            width: w,
                            ..text
                        },
                        self.font_size * 0.85,
                        DISABLED_FACE,
                        true,
                    );
                }
            }
            label(out, &self.title, text, self.font_size, color, false);
        }
    }
}

impl ChoiceRow {
    /** 绘制候选项起始端的图标。 */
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

    /** 绘制选中标记与选项内容。 */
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
        /* 选中状态仅绘制勾选图标，各行保持相同的静态灰底。 */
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
        if let Some(description) = self
            .choose
            .as_ref()
            .and_then(|(o, _)| o.description.as_deref())
        {
            let half = text.height * 0.5;
            label(
                out,
                &self.title,
                Bounds {
                    height: half,
                    y: text.y + 2.0,
                    ..text
                },
                self.font_size,
                color,
                false,
            );
            label(
                out,
                description,
                Bounds {
                    height: half,
                    y: text.y + half - 2.0,
                    ..text
                },
                self.font_size * 0.85,
                TEXT_MUTED,
                false,
            );
        } else {
            label(out, &self.title, text, self.font_size, color, false);
        }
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
