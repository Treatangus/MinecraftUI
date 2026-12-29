/*! 连接触发控件的命令菜单。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Binding, Component, ComponentContext, Element, Floating, FloatingAlign, FloatingPosition,
    FloatingSide, InputSource, Key, Layout, Node, Rect, Signal, Sound,
};

use crate::{
    minecraft_button::MinecraftButton,
    minecraft_locale_provider::control_message,
    minecraft_select::{ChoiceState, Choose, MinecraftSelectOption, menu_list},
    ore_ui::Elevation,
    oreui_size::{DEFAULT_ICON_SIZE, valid_icon_size},
};

/** 接收菜单打开状态并生成触发控件。 */
type Trigger = Rc<dyn Fn(Signal<bool>) -> Node>;

/** 菜单中的可操作条目、标题或分隔线。 */
#[derive(Clone)]
enum MenuEntry {
    /** 普通菜单操作。 */
    Item,
    /** 独立开关项。 */
    Checkbox(/** 该菜单项是否勾选的可写状态。 */ Signal<bool>),
    /** 同组互斥项。 */
    Radio(
        /** 同组共用的当前选中值。 */ Signal<String>,
        /** 这一项对应的业务标识。 */ String,
    ),
    /** 分隔相邻操作组的横线。 */
    Divider,
    /** 菜单分组标题。 */
    Header,
}

/** 行绘制信息与应用闭包分离。复用选择器的焦点移动、悬浮层定位和滚动逻辑。 */
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct MenuDecoration {
    /** 是否显示分隔线。 */
    pub divider: bool,
    /** 是否按分组标题绘制。 */
    pub header: bool,
    /** 是否使用危险操作的提示色。 */
    pub danger: bool,
    /** 选择标记当前是否选中。 */
    pub checked: Option<bool>,
    /** 是否使用单选标记。 */
    pub radio: bool,
    /** 菜单项末尾的提示内容。 */
    pub trailing: Option<String>,
}
impl MenuDecoration {
    /** 根据菜单装饰类型计算占位高度。 */
    pub(crate) fn height(&self, normal: f32) -> f32 {
        if self.divider {
            8.
        } else if self.header {
            (normal - 8.).max(24.)
        } else {
            normal
        }
    }
}

/** 菜单项依次声明，禁用、分隔线和分组标题自动从键盘导航跳过。 */
#[derive(Clone)]
pub struct MinecraftMenuItem {
    /** 决定行或条目的绘制方式。 */
    kind: MenuEntry,
    /** 是否使用高风险操作配色。 */
    danger: bool,
    /** 菜单项末尾显示的快捷键提示。 */
    shortcut: Option<Binding<String>>,
    /** 当前项是否覆盖菜单默认的关闭策略。 */
    close: Option<bool>,
    /** 展示给用户的标签。 */
    label: Binding<String>,
    /** 用于展示的图标资源。 */
    icon: Option<Binding<String>>,
    /** 图标的逻辑边长。 */
    icon_size: Option<f32>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 一次有效激活调用的处理函数。 */
    on_activate: Option<crate::ActivationHandler>,
}

impl MinecraftMenuItem {
    /** 使用可绑定的标签创建菜单项。 */
    pub fn new(label: impl Into<Binding<String>>) -> Self {
        Self {
            kind: MenuEntry::Item,
            danger: false,
            shortcut: None,
            close: None,
            label: label.into(),
            icon: None,
            icon_size: None,
            disabled: false.into(),
            on_activate: None,
        }
    }

    /** 使用复选标记展示菜单项的选中状态。 */
    pub fn checkbox(label: impl Into<Binding<String>>, checked: Signal<bool>) -> Self {
        Self {
            kind: MenuEntry::Checkbox(checked),
            ..Self::new(label)
        }
    }
    /** 使用单选标记展示菜单项的选中状态。 */
    pub fn radio(
        label: impl Into<Binding<String>>,
        value: impl Into<String>,
        selection: Signal<String>,
    ) -> Self {
        Self {
            kind: MenuEntry::Radio(selection, value.into()),
            ..Self::new(label)
        }
    }
    /** 声明头部内容。 */
    pub fn header(label: impl Into<Binding<String>>) -> Self {
        Self {
            kind: MenuEntry::Header,
            ..Self::new(label)
        }
    }
    /** 配置内容之间的分隔线。 */
    pub fn divider() -> Self {
        Self {
            kind: MenuEntry::Divider,
            ..Self::new("")
        }
    }
    /** 仅显示快捷键提示。全局快捷键由宿主处理。 */
    pub fn shortcut(mut self, shortcut: impl Into<Binding<String>>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }
    /** 使用危险操作配色。 */
    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }
    /** 指定激活该菜单项后是否收起菜单。 */
    pub fn close_on_select(mut self, close_on_select: bool) -> Self {
        self.close = Some(close_on_select);
        self
    }
    /** 将菜单项转换为可复用的选择条目。 */
    fn option(&self, index: usize, icon_size: f32) -> MinecraftSelectOption {
        let mut decoration = MenuDecoration {
            danger: self.danger,
            trailing: self.shortcut.as_ref().map(Binding::get),
            ..MenuDecoration::default()
        };
        match &self.kind {
            MenuEntry::Divider => decoration.divider = true,
            MenuEntry::Header => decoration.header = true,
            MenuEntry::Checkbox(checked) => decoration.checked = Some(checked.get()),
            MenuEntry::Radio(value, key) => {
                decoration.radio = true;
                decoration.checked = Some(value.get() == *key);
            }
            MenuEntry::Item => {}
        }
        let disabled = self.disabled.get() || decoration.divider || decoration.header;
        let mut option =
            MinecraftSelectOption::new(index.to_string(), self.label.get()).disabled(disabled);
        if let Some(name) = &self.icon {
            option = option
                .icon(name.get())
                .icon_size(self.icon_size.unwrap_or(icon_size));
        }
        option.menu = Some(decoration);
        option
    }
    /** 在菜单文字前显示命名图标。 */
    pub fn icon(mut self, name: impl Into<Binding<String>>) -> Self {
        self.icon = Some(name.into());
        self
    }

    /** 覆盖当前菜单为各项指定的默认图标边长。 */
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).or(self.icon_size);
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 处理一次有效激活，回调携带输入来源。 */
    pub fn on_activate(mut self, click: impl FnMut(InputSource) + 'static) -> Self {
        self.on_activate = Some(Rc::new(RefCell::new(click)));
        self
    }
}

/** 锚定到触发控件的菜单。 */
pub struct MinecraftMenu {
    /** 当前是否展开或显示。 */
    open: Option<Signal<bool>>,
    /** 图标的逻辑边长。 */
    icon_size: f32,
    /** 展示给用户的标签。 */
    label: Option<Binding<String>>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 负责打开并定位浮层的节点。 */
    trigger: Option<Trigger>,
    /** 按声明顺序排列的项目。 */
    items: Vec<MinecraftMenuItem>,
    /** 布局使用的逻辑宽度。 */
    width: f32,
    /** 浮层相对锚点的目标位置。 */
    position: FloatingPosition,
    /** 激活菜单内容后是否关闭。 */
    close_on_content_click: bool,
    /** 表面的立体边缘高度。 */
    elevation: u8,
}

impl Default for MinecraftMenu {
    /** 普通菜单由挂载的选择器状态管理打开与关闭。 */
    fn default() -> Self {
        Self {
            open: None,
            icon_size: DEFAULT_ICON_SIZE,
            label: None,
            disabled: false.into(),
            trigger: None,
            items: Vec::new(),
            width: 180.0,
            position: FloatingPosition::new(FloatingSide::Bottom, FloatingAlign::Start, 6.0),
            close_on_content_click: true,
            elevation: 0,
        }
    }
}

impl MinecraftMenu {
    /** 通过外部开关信号创建菜单。 */
    pub fn new(open: Signal<bool>) -> Self {
        Self::default().bind_open(open)
    }

    /** 允许调用者控制菜单展开。省略时使用当前菜单的局部状态。 */
    pub fn bind_open(mut self, open: impl Into<Signal<bool>>) -> Self {
        self.open = Some(open.into());
        self
    }

    /** 设置面向用户的标签文案。 */
    pub fn label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.label = Some(label.into());
        self
    }

    /** 设置菜单项图标的默认边长。 */
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).unwrap_or(self.icon_size);
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 指定负责触发浮层的节点。 */
    pub fn trigger(mut self, trigger: impl Fn(Signal<bool>) -> Node + 'static) -> Self {
        self.trigger = Some(Rc::new(trigger));
        self
    }

    /** 追加一个菜单项。 */
    pub fn item(mut self, item: MinecraftMenuItem) -> Self {
        self.items.push(item);
        self
    }

    /** 提供按显示顺序排列的条目。 */
    pub fn items(mut self, items: Vec<MinecraftMenuItem>) -> Self {
        self.items = items;
        self
    }

    /** 指定分配给当前内容的宽度。 */
    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = width;
        }
        self
    }

    /** 指定菜单打开时的位置。 */
    pub fn location(mut self, position: FloatingPosition) -> Self {
        self.position = position;
        self
    }

    /** 点击菜单内容后关闭菜单。 */
    pub fn close_on_content_click(mut self, close: bool) -> Self {
        self.close_on_content_click = close;
        self
    }

    /** 设置菜单外投影级别。默认为 0，最大为 24。 */
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }
}

impl Component for MinecraftMenu {
    /** 将菜单的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let mut state = context.state(ChoiceState::default).clone();
        if let Some(open) = &self.open {
            state.open = open.clone();
        }
        state.icon_size = self.icon_size;
        state.configure_rows(context, false);
        let open = state.open.get() && !self.disabled.get();
        let items: Rc<[_]> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| item.option(i, self.icon_size))
            .collect::<Vec<_>>()
            .into();
        state.configure_menu(&items);
        if open {
            state.ensure_active(&items);
        } else if state.open.peek() {
            state.close();
        }
        let trigger = self.trigger.as_ref().map_or_else(
            || {
                let title =
                    control_message(context, self.label.as_ref(), "oreui.picker.menu", "menu");
                let state = state.clone();
                let items = items.clone();
                Node::component(
                    "trigger",
                    Layout::default(),
                    MinecraftButton::new(title)
                        .disabled(self.disabled.clone())
                        .on_activate(move |_| {
                            if state.open.peek() {
                                state.close();
                            } else {
                                state.show(&items, None);
                            }
                        }),
                )
            },
            |trigger| trigger(state.open.clone()),
        );
        let choose: Choose = {
            let state = state.clone();
            let close = self.close_on_content_click;
            let entries = self.items.clone();
            Rc::new(move |item, source| {
                let index = item.value.parse::<usize>().ok()?;
                let entry = entries.get(index)?;
                if item.disabled || entry.disabled.get() {
                    return None;
                }
                match &entry.kind {
                    MenuEntry::Header | MenuEntry::Divider => return None,
                    MenuEntry::Checkbox(checked) => {
                        checked.set(!checked.peek());
                    }
                    MenuEntry::Radio(value, key) => {
                        value.set(key.clone());
                    }
                    MenuEntry::Item => {}
                }
                if entry.close.unwrap_or(close) {
                    state.close();
                }
                if let Some(handler) = &entry.on_activate {
                    (handler.borrow_mut())(source);
                }
                Some(Sound::Click)
            })
        };
        let layer = Floating::new(self.position)
            .retain_focus()
            .on_outside({
                let state = state.clone();
                move || state.close()
            })
            .on_key({
                let state = state.clone();
                let items = items.clone();
                let choose = choose.clone();
                let disabled = self.disabled.clone();
                move |key| {
                    if disabled.get() {
                        return (false, None);
                    }
                    if !state.open.peek() && matches!(key, Key::Up | Key::Down) {
                        state.show(&items, None);
                        (true, Some(Sound::Click))
                    } else {
                        state.key(key, &items, &choose, true)
                    }
                }
            });
        let popup = open.then(|| {
            let empty = control_message(context, None, "oreui.picker.noOptions", "noOptions");
            menu_list(
                &items,
                &state,
                empty,
                choose,
                self.width,
                Elevation::inherited(context, self.elevation),
            )
        });
        Element::from(Rect::new(0.0)).with_children(
            0.0,
            vec![Node::floating(
                "menu",
                Layout::default(),
                layer,
                Some(trigger),
                popup,
            )],
        )
    }
}
