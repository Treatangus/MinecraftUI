//! 组合字段、表单数据、同步校验与提交操作。

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use minecraftui_core::{Binding, Component, ComponentContext, Element, Layout, Node, Rect, Signal};

use crate::minecraft_app::ShellSlot;

/// 控制首次提交之前的校验时机。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftValidateOn {
    #[default]
    Input,
    Blur,
    Submit,
}

/// 表单校验快照。错误以声明时的字段 ID 索引。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MinecraftFormResult {
    pub errors: BTreeMap<String, String>,
    pub dirty: bool,
}

impl MinecraftFormResult {
    pub fn valid(&self) -> bool {
        self.errors.is_empty()
    }
}

/// 供调用方观察校验结果，或由字段声明标记失焦。
#[derive(Clone)]
pub struct MinecraftFormHandle {
    result: Signal<MinecraftFormResult>,
    touched: Signal<Vec<String>>,
    submitted: Signal<bool>,
}

impl Default for MinecraftFormHandle {
    fn default() -> Self {
        Self {
            result: Signal::new(MinecraftFormResult::default()),
            touched: Signal::new(Vec::new()),
            submitted: Signal::new(false),
        }
    }
}

impl MinecraftFormHandle {
    pub fn result(&self) -> MinecraftFormResult {
        self.result.get()
    }

    pub fn touch(&self, field: &str) {
        let mut touched = self.touched.peek();
        if !touched.iter().any(|id| id == field) {
            touched.push(field.to_owned());
            self.touched.set(touched);
        }
    }
}

struct FieldRule {
    id: String,
    validate: Box<dyn Fn() -> Option<String>>,
    dirty: Box<dyn Fn() -> bool>,
    reset: Box<dyn Fn()>,
}

type Submit = Rc<RefCell<dyn FnMut(MinecraftFormResult)>>;
type ActionsSlot = Rc<dyn Fn(MinecraftFormActions) -> Vec<Node>>;

/// 供表单内的提交、重置与清除校验按钮使用。
#[derive(Clone)]
pub struct MinecraftFormActions {
    fields: Vec<Rc<FieldRule>>,
    disabled: Binding<bool>,
    handle: MinecraftFormHandle,
    fast_fail: bool,
    on_submit: Option<Submit>,
}

impl MinecraftFormActions {
    pub fn disabled(&self) -> Binding<bool> {
        self.disabled.clone()
    }

    pub fn submit(&self) -> Option<MinecraftFormResult> {
        if self.disabled.get() {
            return None;
        }
        self.handle.submitted.set(true);
        let result = self.evaluate(|_| true);
        self.handle.result.set(result.clone());
        if let Some(callback) = &self.on_submit {
            (callback.borrow_mut())(result.clone());
        }
        Some(result)
    }

    pub fn reset(&self) {
        if !self.disabled.get() {
            for field in &self.fields {
                (field.reset)();
            }
            self.clear_validation();
        }
    }

    pub fn clear_validation(&self) {
        self.handle.submitted.set(false);
        self.handle.touched.set(Vec::new());
        self.handle.result.set(self.evaluate(|_| false));
    }

    fn evaluate(&self, include: impl Fn(&str) -> bool) -> MinecraftFormResult {
        let mut result = MinecraftFormResult::default();
        if self.disabled.get() {
            return result;
        }
        for field in &self.fields {
            result.dirty |= (field.dirty)();
            if (!self.fast_fail || result.errors.is_empty())
                && include(&field.id)
                && let Some(error) = (field.validate)().filter(|error| !error.is_empty())
            {
                result.errors.insert(field.id.clone(), error);
            }
        }
        result
    }
}

/// 表单的规则与值由应用声明，控件通过信号共享字段数据。
#[derive(Default)]
pub struct MinecraftForm {
    fields: Vec<Rc<FieldRule>>,
    handle: Option<MinecraftFormHandle>,
    disabled: Option<Binding<bool>>,
    fast_fail: bool,
    validate_on: MinecraftValidateOn,
    on_submit: Option<Submit>,
    content: Option<ShellSlot>,
    actions: Option<ActionsSlot>,
}

impl MinecraftForm {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bind(mut self, handle: MinecraftFormHandle) -> Self {
        self.handle = Some(handle);
        self
    }

    /// 注册字段规则。`initial` 同时用作比较脏状态与重置的初始值。
    pub fn field<T: Clone + PartialEq + 'static>(
        mut self,
        id: impl Into<String>,
        value: Signal<T>,
        initial: T,
        validate: impl Fn(&T) -> Option<String> + 'static,
    ) -> Self {
        let id = id.into();
        let check = value.clone();
        let (dirty_value, dirty_base) = (value.clone(), initial.clone());
        let field = Rc::new(FieldRule {
            id: id.clone(),
            validate: Box::new(move || validate(&check.get())),
            dirty: Box::new(move || dirty_value.get() != dirty_base),
            reset: Box::new(move || {
                value.set(initial.clone());
            }),
        });
        if let Some(existing) = self.fields.iter_mut().find(|field| field.id == id) {
            *existing = field;
        } else {
            self.fields.push(field);
        }
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = Some(disabled.into());
        self
    }

    pub fn validate_on(mut self, mode: MinecraftValidateOn) -> Self {
        self.validate_on = mode;
        self
    }

    pub fn fast_fail(mut self, enabled: bool) -> Self {
        self.fast_fail = enabled;
        self
    }

    pub fn on_submit(mut self, callback: impl FnMut(MinecraftFormResult) + 'static) -> Self {
        self.on_submit = Some(Rc::new(RefCell::new(callback)));
        self
    }

    pub fn content(mut self, content: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(content));
        self
    }

    pub fn actions(
        mut self,
        actions: impl Fn(MinecraftFormActions) -> Vec<Node> + 'static,
    ) -> Self {
        self.actions = Some(Rc::new(actions));
        self
    }
}

impl Component for MinecraftForm {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let mounted = cx.state(MinecraftFormHandle::default);
        let handle = self.handle.as_ref().unwrap_or(mounted).clone();
        let actions = MinecraftFormActions {
            fields: self.fields.clone(),
            disabled: self.disabled.clone().unwrap_or_else(|| false.into()),
            handle: handle.clone(),
            fast_fail: self.fast_fail,
            on_submit: self.on_submit.clone(),
        };
        let touched = handle.touched.get();
        let submitted = handle.submitted.get();
        handle.result.set(actions.evaluate(|id| {
            submitted
                || match self.validate_on {
                    MinecraftValidateOn::Input => true,
                    MinecraftValidateOn::Blur => touched.iter().any(|field| field == id),
                    MinecraftValidateOn::Submit => false,
                }
        }));
        let mut children = self.content.as_ref().map_or_else(Vec::new, |slot| slot());
        if let Some(slot) = &self.actions {
            children.push(Node::row("_actions", Layout::default(), 8.0, slot(actions)));
        }
        let scope =
            Node::column("_form", Layout::default(), 8.0, children).with_context(Rc::new(handle));
        Element::new(Rect::new(0.0)).with_children(0.0, vec![scope])
    }
}
