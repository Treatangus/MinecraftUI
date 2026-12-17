//! 使用可编辑搜索和键盘高亮选择建议项。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Binding, Component, ComponentContext, Element, Floating, FloatingAlign, FloatingPosition,
    FloatingSide, Key, Layout, Node, Rect, Signal, ValueChange,
};

use crate::{
    minecraft_locale_provider::control_message,
    minecraft_select::{
        ChoiceCallback, ChoiceState, Choose, MinecraftSelectOption, choice_list, update_choice,
    },
    minecraft_text_field::MinecraftTextField,
    ore_ui::Elevation,
    oreui_size::{DEFAULT_ICON_SIZE, valid_icon_size},
};

type SearchHandler = Rc<RefCell<dyn FnMut(String)>>;

/// 选中值和临时搜索各自维护，取消搜索时还原已选标题。
pub struct MinecraftAutocomplete {
    value: Signal<Option<String>>,
    icon_size: f32,
    options: Binding<Vec<MinecraftSelectOption>>,
    placeholder: Option<Binding<String>>,
    empty: Option<Binding<String>>,
    disabled: Binding<bool>,
    readonly: Binding<bool>,
    no_filter: Binding<bool>,
    elevation: u8,
    on_search: Option<SearchHandler>,
    on_change: Option<ChoiceCallback>,
}

impl MinecraftAutocomplete {
    pub fn new(value: Signal<Option<String>>) -> Self {
        Self {
            value,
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

    pub fn options(mut self, options: impl Into<Binding<Vec<MinecraftSelectOption>>>) -> Self {
        self.options = options.into();
        self
    }

    /// 设置搜索建议中左侧图标的默认边长。
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).unwrap_or(self.icon_size);
        self
    }

    pub fn placeholder(mut self, text: impl Into<Binding<String>>) -> Self {
        self.placeholder = Some(text.into());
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

    /// 保留输入事件，交由调用方供应筛选后的建议列表。
    pub fn no_filter(mut self, no_filter: impl Into<Binding<bool>>) -> Self {
        self.no_filter = no_filter.into();
        self
    }

    /// 设置建议列表外投影级别。默认为 0，最大为 24。
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }

    pub fn on_search(mut self, search: impl FnMut(String) + 'static) -> Self {
        self.on_search = Some(Rc::new(RefCell::new(search)));
        self
    }

    pub fn on_change(mut self, change: impl FnMut(ValueChange<Option<String>>) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(change)));
        self
    }
}

#[derive(Clone)]
struct AutocompleteState {
    choice: ChoiceState,
    query: Signal<String>,
}

impl Component for MinecraftAutocomplete {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let options: Rc<[_]> = self.options.get().into();
        let value = self.value.get();
        let selected_title = selected_title(&options, value.as_deref()).to_owned();
        let mut state = cx
            .state(|| AutocompleteState {
                choice: ChoiceState::default(),
                query: Signal::new(selected_title.clone()),
            })
            .clone();
        state.choice.icon_size = self.icon_size;
        state.choice.configure_rows(cx, false);
        let allowed = !self.disabled.get() && !self.readonly.get();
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
            let value = self.value.clone();
            let state = state.clone();
            let on_change = self.on_change.clone();
            let on_search = self.on_search.clone();
            Rc::new(move |option, source| {
                if option.disabled {
                    return None;
                }
                state.choice.close();
                state.query.set(option.title.clone());
                report_search(on_search.as_ref(), option.title.clone());
                update_choice(&value, option, source, on_change.as_ref())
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
        let field = MinecraftTextField::new()
            .bind_text(state.query.clone())
            .placeholder(control_message(
                cx,
                self.placeholder.as_ref(),
                "oreui.picker.search",
                "search",
            ))
            .disabled(self.disabled.clone())
            .readonly(self.readonly.clone())
            .on_change({
                let state = state.clone();
                let options = options.clone();
                let on_search = self.on_search.clone();
                move |change| {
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
                cx,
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
                Elevation::inherited(cx, self.elevation),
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

fn selected_title<'a>(items: &'a [MinecraftSelectOption], value: Option<&str>) -> &'a str {
    items
        .iter()
        .find(|item| Some(item.value.as_str()) == value)
        .map_or("", |item| item.title.as_str())
}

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

fn report_search(callback: Option<&SearchHandler>, query: String) {
    if let Some(callback) = callback {
        (callback.borrow_mut())(query);
    }
}
