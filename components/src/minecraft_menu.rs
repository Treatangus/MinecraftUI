//! 连接触发控件的命令菜单。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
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

type Handler = Rc<RefCell<dyn FnMut(InputSource)>>;
type Trigger = Rc<dyn Fn(Signal<bool>) -> Node>;

/// 菜单项依次声明，禁用的项目自动从键盘导航跳过。
pub struct MinecraftMenuItem {
    label: Binding<String>,
    icon: Option<Binding<String>>,
    icon_size: Option<f32>,
    disabled: Binding<bool>,
    on_click: Option<Handler>,
}

impl MinecraftMenuItem {
    pub fn new(label: impl Into<Binding<String>>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            icon_size: None,
            disabled: false.into(),
            on_click: None,
        }
    }

    /// 在菜单文字前显示命名图标。
    pub fn icon(mut self, name: impl Into<Binding<String>>) -> Self {
        self.icon = Some(name.into());
        self
    }

    /// 覆盖当前菜单为各项指定的默认图标边长。
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).or(self.icon_size);
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    pub fn on_click(mut self, click: impl FnMut(InputSource) + 'static) -> Self {
        self.on_click = Some(Rc::new(RefCell::new(click)));
        self
    }
}

pub struct MinecraftMenu {
    open: Signal<bool>,
    icon_size: f32,
    label: Option<Binding<String>>,
    disabled: Binding<bool>,
    trigger: Option<Trigger>,
    items: Vec<MinecraftMenuItem>,
    width: f32,
    position: FloatingPosition,
    close_on_content_click: bool,
    elevation: u8,
}

impl MinecraftMenu {
    pub fn new(open: Signal<bool>) -> Self {
        Self {
            open,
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

    pub fn label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// 设置菜单项图标的默认边长。
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).unwrap_or(self.icon_size);
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    pub fn trigger(mut self, trigger: impl Fn(Signal<bool>) -> Node + 'static) -> Self {
        self.trigger = Some(Rc::new(trigger));
        self
    }

    pub fn item(mut self, item: MinecraftMenuItem) -> Self {
        self.items.push(item);
        self
    }

    pub fn items(mut self, items: Vec<MinecraftMenuItem>) -> Self {
        self.items = items;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.width = width;
        }
        self
    }

    pub fn location(mut self, position: FloatingPosition) -> Self {
        self.position = position;
        self
    }

    pub fn close_on_content_click(mut self, close: bool) -> Self {
        self.close_on_content_click = close;
        self
    }

    /// 设置菜单外投影级别。默认为 0，最大为 24。
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }
}

impl Component for MinecraftMenu {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let state = cx.state(ChoiceState::default);
        state.open = self.open.clone();
        state.icon_size = self.icon_size;
        let mut state = state.clone();
        state.configure_rows(cx, false);
        let items: Rc<[_]> = self
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let option = MinecraftSelectOption::new(index.to_string(), item.label.get())
                    .disabled(item.disabled.get());
                match &item.icon {
                    Some(name) => option
                        .icon(name.get())
                        .icon_size(item.icon_size.unwrap_or(self.icon_size)),
                    None => option,
                }
            })
            .collect::<Vec<_>>()
            .into();
        let open = self.open.get() && !self.disabled.get();
        if open {
            state.ensure_active(&items);
        } else if state.open.peek() {
            state.close();
        }
        let trigger = self.trigger.as_ref().map_or_else(
            || {
                let title = control_message(cx, self.label.as_ref(), "oreui.picker.menu", "menu");
                let state = state.clone();
                let items = items.clone();
                Node::component(
                    "trigger",
                    Layout::default(),
                    MinecraftButton::with_text(title)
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
            |trigger| trigger(self.open.clone()),
        );
        let choose: Choose = {
            let state = state.clone();
            let close = self.close_on_content_click;
            let callbacks: Vec<_> = self
                .items
                .iter()
                .map(|item| item.on_click.clone())
                .collect();
            Rc::new(move |item, source| {
                if item.disabled {
                    return None;
                }
                if close {
                    state.close();
                }
                if let Ok(index) = item.value.parse::<usize>()
                    && let Some(Some(callback)) = callbacks.get(index)
                {
                    (callback.borrow_mut())(source);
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
            let empty = control_message(cx, None, "oreui.picker.noOptions", "noOptions");
            menu_list(
                &items,
                &state,
                empty,
                choose,
                self.width,
                Elevation::inherited(cx, self.elevation),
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
