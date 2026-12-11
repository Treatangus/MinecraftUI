//! 以独立的数值编辑、校验与步进逻辑组合输入框。

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use minecraftui_core::{
    Binding, Component, ComponentContext, Element, InputSource, Key, Layout, Node, Rect, Signal,
    ValueChange,
};

use crate::{
    minecraft_button::MinecraftButton, minecraft_form_field::MinecraftFormField,
    minecraft_text_field::MinecraftTextField,
};

type Change = Rc<RefCell<dyn FnMut(ValueChange<Option<f64>>)>>;

/// 支持键入、步进、边界、空值与只读的数值输入框。
#[derive(Clone)]
pub struct MinecraftNumberInput {
    value: Option<Signal<Option<f64>>>,
    min: f64,
    max: f64,
    step: f64,
    disabled: Binding<bool>,
    readonly: Binding<bool>,
    placeholder: Binding<String>,
    label: Binding<String>,
    description: Binding<String>,
    hint: Binding<String>,
    required: Binding<bool>,
    on_change: Option<Change>,
}

impl Default for MinecraftNumberInput {
    fn default() -> Self {
        Self {
            value: None,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            step: 1.0,
            disabled: false.into(),
            readonly: false.into(),
            placeholder: "".into(),
            label: "".into(),
            description: "".into(),
            hint: "".into(),
            required: false.into(),
            on_change: None,
        }
    }
}

impl MinecraftNumberInput {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bind_value(mut self, value: Signal<Option<f64>>) -> Self {
        self.value = Some(value);
        self
    }

    pub fn min(mut self, value: f64) -> Self {
        if value.is_finite() {
            self.min = value;
        }
        self
    }

    pub fn max(mut self, value: f64) -> Self {
        if value.is_finite() {
            self.max = value;
        }
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        if step.is_finite() && step > 0.0 {
            self.step = step;
        }
        self
    }

    pub fn disabled(mut self, value: impl Into<Binding<bool>>) -> Self {
        self.disabled = value.into();
        self
    }

    pub fn readonly(mut self, value: impl Into<Binding<bool>>) -> Self {
        self.readonly = value.into();
        self
    }

    pub fn placeholder(mut self, value: impl Into<Binding<String>>) -> Self {
        self.placeholder = value.into();
        self
    }

    pub fn label(mut self, value: impl Into<Binding<String>>) -> Self {
        self.label = value.into();
        self
    }

    pub fn description(mut self, value: impl Into<Binding<String>>) -> Self {
        self.description = value.into();
        self
    }

    pub fn hint(mut self, value: impl Into<Binding<String>>) -> Self {
        self.hint = value.into();
        self
    }

    pub fn required(mut self, value: impl Into<Binding<bool>>) -> Self {
        self.required = value.into();
        self
    }

    pub fn on_change(mut self, callback: impl FnMut(ValueChange<Option<f64>>) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

#[derive(Clone)]
struct NumberState {
    local: Signal<Option<f64>>,
    draft: Signal<String>,
    editing: Rc<Cell<bool>>,
}

#[derive(Clone)]
struct Editor {
    state: NumberState,
    value: Signal<Option<f64>>,
    options: MinecraftNumberInput,
}

impl Editor {
    fn text(&self) -> MinecraftTextField {
        let keyboard = self.clone();
        let focus = self.clone();
        MinecraftTextField::new()
            .bind_text(self.state.draft.clone())
            .placeholder(self.options.placeholder.clone())
            .disabled(self.options.disabled.clone())
            .readonly(self.options.readonly.clone())
            .on_focus(move |focused| {
                if focus.state.editing.replace(focused) && !focused {
                    focus.commit(InputSource::Keyboard);
                }
            })
            .on_key(move |key| keyboard.key(key))
    }

    fn stepper(&self, increment: bool) -> MinecraftButton {
        let editor = self.clone();
        let is_blocked = self.clone();
        let disabled = Binding::derive(move || {
            let at_limit = is_blocked.value.get().is_some_and(|value| {
                if increment {
                    value >= is_blocked.max()
                } else {
                    value <= is_blocked.options.min
                }
            });
            at_limit || is_blocked.blocked()
        });
        MinecraftButton::with_text(if increment { "+" } else { "−" })
            .disabled(disabled)
            .on_activate(move |source| editor.step(increment, source))
    }

    fn blocked(&self) -> bool {
        self.options.disabled.get() || self.options.readonly.get()
    }

    fn max(&self) -> f64 {
        self.options.max.max(self.options.min)
    }

    fn key(&self, key: Key) -> bool {
        if self.blocked() {
            return false;
        }
        match key {
            Key::Up => self.step(true, InputSource::Keyboard),
            Key::Down => self.step(false, InputSource::Keyboard),
            Key::Enter => self.commit(InputSource::Keyboard),
            Key::Escape => {
                self.state.draft.set(format_value(self.value.peek()));
            }
            _ => return false,
        }
        true
    }

    fn commit(&self, source: InputSource) {
        if !self.blocked() {
            let text = self.state.draft.peek();
            self.publish(text.trim().parse().ok(), source);
        }
    }

    fn step(&self, increment: bool, source: InputSource) {
        if !self.blocked() {
            let base = self
                .value
                .peek()
                .filter(|value| value.is_finite())
                .unwrap_or_else(|| {
                    if self.options.min.is_finite() {
                        self.options.min
                    } else {
                        0.0
                    }
                });
            let step = if increment {
                self.options.step
            } else {
                -self.options.step
            };
            let value = base + step;
            if value.is_finite() {
                // 限制有效位数，避免 IEEE 754 的步进误差显示在输入框里。
                self.publish(format!("{value:.11e}").parse().ok(), source);
            }
        }
    }

    fn publish(&self, value: Option<f64>, source: InputSource) {
        let new_value = value
            .filter(|number| number.is_finite())
            .map(|number| number.clamp(self.options.min, self.max()));
        let old_value = self.value.peek();
        self.state.draft.set(format_value(new_value));
        if self.value.set(new_value)
            && let Some(callback) = &self.options.on_change
        {
            (callback.borrow_mut())(ValueChange {
                old_value,
                new_value,
                source,
            });
        }
    }

    fn row(&self) -> Node {
        let step_size = Layout {
            width: Some(50.0),
            height: Some(42.0),
            ..Layout::default()
        };
        Node::row(
            "number",
            Layout::default(),
            0.0,
            vec![
                Node::component("decrease", step_size, self.stepper(false)),
                Node::component(
                    "editor",
                    Layout {
                        height: Some(42.0),
                        ..Layout::default()
                    },
                    self.text(),
                ),
                Node::component("increase", step_size, self.stepper(true)),
            ],
        )
    }
}

impl Component for MinecraftNumberInput {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let state = cx
            .state(|| NumberState {
                local: Signal::new(None),
                draft: Signal::new(String::new()),
                editing: Rc::new(Cell::new(false)),
            })
            .clone();
        let value = self.value.as_ref().unwrap_or(&state.local).clone();
        let current = value.get();
        if !state.editing.get() {
            state.draft.set(format_value(current));
        }
        let editor = Editor {
            state,
            value,
            options: self.clone(),
        };
        let field = MinecraftFormField::new()
            .label(self.label.clone())
            .description(self.description.clone())
            .hint(self.hint.clone())
            .required(self.required.clone())
            .disabled(self.disabled.clone())
            .content(move || vec![editor.row()]);
        Element::new(Rect::new(0.0)).with_children(
            0.0,
            vec![Node::component("field", Layout::default(), field)],
        )
    }
}

fn format_value(value: Option<f64>) -> String {
    value
        .filter(|number| number.is_finite())
        .map_or_else(String::new, |number| number.to_string())
}
