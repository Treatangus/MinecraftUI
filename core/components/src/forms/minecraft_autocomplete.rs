/*! 使用可编辑搜索和键盘高亮选择建议项。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Binding, Component, ComponentContext, Element, Floating, FloatingAlign, FloatingPosition,
    FloatingSide, Key, Layout, Node, Rect, Signal, ValueChange,
};

use crate::{
    minecraft_locale_provider::control_message,
    minecraft_select::{ChoiceState, ChoiceUpdate, Choose, MinecraftSelectOption, choice_list},
    minecraft_text_field::MinecraftTextField,
    ore_ui::Elevation,
    oreui_size::{DEFAULT_ICON_SIZE, valid_icon_size},
};

/** 选中值和临时搜索各自维护，取消搜索时还原已选标题。 */
pub struct MinecraftAutocomplete {
    /** 当前选中业务值的可写来源。 */
    value: Option<Signal<Option<String>>>,
    /** 外部提供的只读值来源。 */
    external: Option<Binding<Option<String>>>,
    /** 首次挂载时使用的初始值。 */
    initial: Option<String>,
    /** 是否允许用户主动清空内容。 */
    clearable: bool,
    /** 内容起始侧的图标。 */
    leading_icon: Option<Binding<String>>,
    /** 内容末尾的图标。 */
    trailing_icon: Option<Binding<String>>,
    /** 起始侧自定义操作内容。 */
    leading_content: Option<crate::NodeContent>,
    /** 末尾侧自定义操作内容。 */
    trailing_content: Option<crate::NodeContent>,
    /** 用户主动清空时的回调。 */
    on_clear: Option<crate::NotificationHandler>,
    /** 图标的逻辑边长。 */
    icon_size: f32,
    /** 可随绑定更新的候选项集合。 */
    options: Binding<Vec<MinecraftSelectOption>>,
    /** 尚无值时显示的提示。 */
    placeholder: Option<Binding<String>>,
    /** 无选项时显示的内容。 */
    empty: Option<Binding<String>>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 是否阻止用户改写当前值。 */
    readonly: Binding<bool>,
    /** 是否直接展示全部外部候选结果。 */
    no_filter: Binding<bool>,
    /** 表面的立体边缘高度。 */
    elevation: u8,
    /** 搜索词更改时通知数据提供方的回调。 */
    on_search: Option<crate::EventHandler<String>>,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<Option<String>>>,
}

impl MinecraftAutocomplete {
    /** 双向绑定选中值，创建自动补全。 */
    pub fn new(value: Signal<Option<String>>) -> Self {
        Self::unbound().bind_value(value)
    }
    /** 创建使用局部选择状态的自动补全控件。 */
    pub fn unbound() -> Self {
        Self {
            value: None,
            external: None,
            initial: None,
            clearable: false,
            leading_icon: None,
            trailing_icon: None,
            leading_content: None,
            trailing_content: None,
            on_clear: None,
            icon_size: DEFAULT_ICON_SIZE,
            options: Vec::new().into(),
            placeholder: None,
            empty: None,
            disabled: false.into(),
            readonly: false.into(),
            no_filter: false.into(),
            elevation: 0,
            on_search: None,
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
    /** 允许用户通过清空按钮移除当前内容。 */
    pub fn clearable(mut self, enabled: bool) -> Self {
        self.clearable = enabled;
        self
    }
    /** 在内容起始端显示指定图标。 */
    pub fn leading_icon(mut self, icon: impl Into<Binding<String>>) -> Self {
        self.leading_icon = Some(icon.into());
        self
    }
    /** 在内容末尾显示指定图标。 */
    pub fn trailing_icon(mut self, icon: impl Into<Binding<String>>) -> Self {
        self.trailing_icon = Some(icon.into());
        self
    }
    /** 自定义内容起始端的布局。 */
    pub fn leading_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.leading_content = Some(Rc::new(compose));
        self
    }
    /** 自定义内容末尾的布局。 */
    pub fn trailing_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.trailing_content = Some(Rc::new(compose));
        self
    }
    /** 在用户主动清空时通知调用方。 */
    pub fn on_clear(mut self, handler: impl FnMut() + 'static) -> Self {
        self.on_clear = Some(Rc::new(RefCell::new(handler)));
        self
    }

    /** 提供可选项及其业务值。 */
    pub fn options(mut self, options: impl Into<Binding<Vec<MinecraftSelectOption>>>) -> Self {
        self.options = options.into();
        self
    }

    /** 设置搜索建议中左侧图标的默认边长。 */
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).unwrap_or(self.icon_size);
        self
    }

    /** 内容为空时显示占位提示。 */
    pub fn placeholder(mut self, text: impl Into<Binding<String>>) -> Self {
        self.placeholder = Some(text.into());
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

    /** 保留输入事件，交由调用方供应筛选后的建议列表。 */
    pub fn no_filter(mut self, no_filter: impl Into<Binding<bool>>) -> Self {
        self.no_filter = no_filter.into();
        self
    }

    /** 设置建议列表外投影级别。默认为 0，最大为 24。 */
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }

    /** 输入搜索词时通知调用方，可据此更新候选项。 */
    pub fn on_search(mut self, search: impl FnMut(String) + 'static) -> Self {
        self.on_search = Some(Rc::new(RefCell::new(search)));
        self
    }

    /** 监听用户提出的值变更，受控模式由调用方决定是否采纳。 */
    pub fn on_change(mut self, change: impl FnMut(ValueChange<Option<String>>) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(change)));
        self
    }
}

/** 跟踪搜索词和候选项列表的交互状态。 */
#[derive(Clone)]
struct AutocompleteState {
    /** 与选择器共用的候选项状态。 */
    choice: ChoiceState,
    /** 当前搜索文本。 */
    query: Signal<String>,
    /** 未提供外部绑定时保存的本地值。 */
    local: Signal<Option<String>>,
}

impl Component for MinecraftAutocomplete {
    /** 将自动补全的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let options: Rc<[_]> = self.options.get().into();
        let mut state = context
            .state(|| AutocompleteState {
                choice: ChoiceState::default(),
                query: Signal::new(String::new()),
                local: Signal::new(self.initial.clone()),
            })
            .clone();
        let update = ChoiceUpdate {
            value: self.value.as_ref().unwrap_or(&state.local).clone(),
            external: self.external.clone(),
            on_change: self.on_change.clone(),
        };
        let value = update.current();
        let selected_title = selected_title(&options, value.as_deref()).to_owned();
        state.choice.icon_size = self.icon_size;
        state.choice.configure_rows(context, false);
        let disabled = crate::minecraft_form_field::field_disabled(context, &self.disabled);
        let allowed = !disabled.get() && !self.readonly.get();
        let open = state.choice.open.get() && allowed;
        if !open {
            state.choice.close();
            state.query.set(selected_title.clone());
        }
        let no_filter = self.no_filter.get();
        let filtered_items: Rc<[_]> = filtered(&options, &state.query.get(), no_filter).into();
        if open {
            state.choice.ensure_active(&filtered_items);
        }
        let choose: Choose = {
            let update = update.clone();
            let state = state.clone();
            let on_search = self.on_search.clone();
            Rc::new(move |option, source| {
                if option.disabled {
                    return None;
                }
                state.choice.close();
                state.query.set(option.title.clone());
                report_search(on_search.as_ref(), option.title.clone());
                update.publish(Some(option.value.clone()), source)
            })
        };
        let dismiss = {
            let state = state.clone();
            let on_search = self.on_search.clone();
            Rc::new(move || {
                state.choice.close();
                if state.query.set(selected_title.clone()) {
                    report_search(on_search.as_ref(), selected_title.clone());
                }
            })
        };
        let mut field = MinecraftTextField::new()
            .bind_text(state.query.clone())
            .placeholder(control_message(
                context,
                self.placeholder.as_ref(),
                "oreui.picker.search",
                "search",
            ))
            .disabled(disabled)
            .readonly(self.readonly.clone())
            .clearable(self.clearable)
            .on_clear({
                let state = state.clone();
                let on_clear = self.on_clear.clone();
                move || {
                    state.choice.close();
                    if let Some(handler) = &on_clear {
                        (handler.borrow_mut())();
                    }
                }
            })
            .on_change({
                let state = state.clone();
                let on_search = self.on_search.clone();
                let clearable = self.clearable;
                move |change| {
                    if clearable && change.new_value.is_empty() {
                        update.publish(None, change.source);
                    }
                    let candidates = filtered(&options, &change.new_value, no_filter);
                    state.choice.show(&candidates, None);
                    report_search(on_search.as_ref(), change.new_value);
                }
            })
            .on_focus({
                let state = state.clone();
                let filtered = filtered_items.clone();
                let selected = value.clone();
                let dismiss = dismiss.clone();
                move |focused| {
                    if focused && allowed {
                        state.choice.show(&filtered, selected.as_deref());
                    } else if !focused {
                        dismiss();
                    }
                }
            });
        if let Some(slot) = self.leading_content.clone() {
            field = field.leading_content(move || slot());
        } else if let Some(icon) = &self.leading_icon {
            field = field.leading_icon(icon.clone());
        }
        if let Some(slot) = self.trailing_content.clone() {
            field = field.trailing_content(move || slot());
        } else if let Some(icon) = &self.trailing_icon {
            field = field.trailing_icon(icon.clone());
        }
        let layer = Floating::new(
            FloatingPosition::new(FloatingSide::Bottom, FloatingAlign::Start, 4.0).match_width(),
        )
        .retain_focus()
        .on_outside({
            let dismiss = dismiss.clone();
            move || dismiss()
        })
        .on_key({
            let state = state.clone();
            let filtered = filtered_items.clone();
            let choose = choose.clone();
            let selected = value.clone();
            move |key| {
                if !allowed {
                    return (false, None);
                }
                if !state.choice.open.peek() && matches!(key, Key::Up | Key::Down) {
                    state.choice.show(&filtered, selected.as_deref());
                    return (true, None);
                }
                if state.choice.open.peek() && matches!(key, Key::Escape | Key::Tab | Key::BackTab)
                {
                    dismiss();
                    return (key == Key::Escape, None);
                }
                state.choice.key(key, &filtered, &choose, false)
            }
        });
        let popup = open.then(|| {
            let empty = control_message(
                context,
                self.empty.as_ref(),
                "oreui.picker.noMatches",
                "noMatches",
            );
            choice_list(
                &filtered_items,
                &state.choice,
                value.as_deref(),
                empty,
                choose,
                Elevation::inherited(context, self.elevation),
            )
        });
        Element::from(Rect::new(0.0)).with_children(
            0.0,
            vec![Node::floating(
                "autocomplete",
                Layout::default(),
                layer,
                Some(Node::component("field", Layout::default(), field)),
                popup,
            )],
        )
    }
}

/** 按选中值查找自动补全项的标题。 */
fn selected_title<'a>(items: &'a [MinecraftSelectOption], value: Option<&str>) -> &'a str {
    items
        .iter()
        .find(|item| Some(item.value.as_str()) == value)
        .map_or("", |item| item.title.as_str())
}

/** 根据当前输入筛选候选项。 */
fn filtered(
    items: &[MinecraftSelectOption],
    query: &str,
    no_filter: bool,
) -> Vec<MinecraftSelectOption> {
    let search = query.to_lowercase();
    items
        .iter()
        .filter(|item| no_filter || item.title.to_lowercase().contains(&search))
        .cloned()
        .collect()
}

/** 将查询文本变化通知外部搜索回调。 */
fn report_search(callback: Option<&crate::EventHandler<String>>, query: String) {
    if let Some(callback) = callback {
        (callback.borrow_mut())(query);
    }
}
