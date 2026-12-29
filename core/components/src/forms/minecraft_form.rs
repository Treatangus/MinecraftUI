/*! 组合字段、表单数据、同步校验与提交操作。 */

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use minecraftui_runtime::{
    Binding, Component, ComponentContext, Element, Layout, Node, Rect, Signal,
};

/** 控制首次提交之前的校验时机。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftValidateOn {
    /** 每次输入时校验。 */
    #[default]
    Input,
    /** 失去焦点时校验。 */
    Blur,
    /** 提交表单时校验。 */
    Submit,
}

/** 表单校验快照。错误以声明时的字段 ID 索引。 */
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MinecraftFormResult {
    /** 以字段名关联的校验错误。 */
    pub errors: BTreeMap<String, String>,
    /** 表单内容是否偏离初始值。 */
    pub dirty: bool,
}

impl MinecraftFormResult {
    /** 判断所有参与校验的字段是否通过检查。 */
    pub fn valid(&self) -> bool {
        self.errors.is_empty()
    }
}

/** 供调用方观察校验结果，或由字段声明标记失焦。 */
#[derive(Clone)]
pub struct MinecraftFormHandle {
    /** 最近一次表单校验的结果。 */
    result: Signal<MinecraftFormResult>,
    /** 已经发生用户交互的字段名。 */
    touched: Signal<Vec<String>>,
    /** 表单是否已提交过。 */
    submitted: Signal<bool>,
}

impl Default for MinecraftFormHandle {
    /** 返回首次声明使用的默认配置。 */
    fn default() -> Self {
        Self {
            result: Signal::new(MinecraftFormResult::default()),
            touched: Signal::new(Vec::new()),
            submitted: Signal::new(false),
        }
    }
}

impl MinecraftFormHandle {
    /** 获取表单的当前校验结果。 */
    pub fn result(&self) -> MinecraftFormResult {
        self.result.get()
    }

    /** 将字段标记为用户已操作。 */
    pub fn touch(&self, field: &str) {
        let mut touched = self.touched.peek();
        if !touched.iter().any(|id| id == field) {
            touched.push(field.to_owned());
            self.touched.set(touched);
        }
    }
}

/** 对应一个字段的校验、初始值与重置逻辑。 */
struct FieldRule {
    /** 当前作用域内的稳定标识。 */
    id: String,
    /** 校验对应字段并返回可能的错误。 */
    validate: Box<dyn Fn() -> Option<String>>,
    /** 比较字段当前值与初始值的函数。 */
    dirty: Box<dyn Fn() -> bool>,
    /** 将字段恢复到初始值的操作。 */
    reset: Box<dyn Fn()>,
}

/** 通过表单操作对象构建提交与重置区。 */
type ActionsContent = Rc<dyn Fn(MinecraftFormActions) -> Vec<Node>>;

/** 供表单内的提交、重置与清除校验按钮使用。 */
#[derive(Clone)]
pub struct MinecraftFormActions {
    /** 按登记顺序保存的表单字段。 */
    fields: Vec<Rc<FieldRule>>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 当前表单的操作句柄。 */
    handle: MinecraftFormHandle,
    /** 是否在第一个校验错误后结束。 */
    fast_fail: bool,
    /** 确认提交时调用的处理函数。 */
    on_submit: Option<crate::EventHandler<MinecraftFormResult>>,
}

impl MinecraftFormActions {
    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(&self) -> Binding<bool> {
        self.disabled.clone()
    }

    /** 按表单校验策略提交并返回校验结果。 */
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

    /** 恢复全部字段的初始值并清空校验状态。 */
    pub fn reset(&self) {
        if !self.disabled.get() {
            for field in &self.fields {
                (field.reset)();
            }
            self.clear_validation();
        }
    }

    /** 清空校验提示，保留当前输入。 */
    pub fn clear_validation(&self) {
        self.handle.submitted.set(false);
        self.handle.touched.set(Vec::new());
        self.handle.result.set(self.evaluate(|_| false));
    }

    /** 依据当前校验策略计算表单结果。 */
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

/** 表单的规则与值由应用声明，控件通过信号共享字段数据。 */
#[derive(Default)]
pub struct MinecraftForm {
    /** 按登记顺序保存的表单字段。 */
    fields: Vec<Rc<FieldRule>>,
    /** 当前表单的操作句柄。 */
    handle: Option<MinecraftFormHandle>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Option<Binding<bool>>,
    /** 是否在第一个校验错误后结束。 */
    fast_fail: bool,
    /** 触发表单校验的时机。 */
    validate_on: MinecraftValidateOn,
    /** 确认提交时调用的处理函数。 */
    on_submit: Option<crate::EventHandler<MinecraftFormResult>>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 构建操作区域的内容。 */
    actions: Option<ActionsContent>,
}

impl MinecraftForm {
    /** 创建表单。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 将表单与操作句柄关联，供外部触发校验和重置。 */
    pub fn bind(mut self, handle: MinecraftFormHandle) -> Self {
        self.handle = Some(handle);
        self
    }

    /** 注册字段规则。`initial` 同时用作比较脏状态与重置的初始值。 */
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

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = Some(disabled.into());
        self
    }

    /** 指定执行表单校验的时机。 */
    pub fn validate_on(mut self, mode: MinecraftValidateOn) -> Self {
        self.validate_on = mode;
        self
    }

    /** 首次校验失败后停止继续检查。 */
    pub fn fast_fail(mut self, enabled: bool) -> Self {
        self.fast_fail = enabled;
        self
    }

    /** 处理提交结果。 */
    pub fn on_submit(mut self, callback: impl FnMut(MinecraftFormResult) + 'static) -> Self {
        self.on_submit = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 用普通组合函数声明内部内容。 */
    pub fn content(mut self, content: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(content));
        self
    }

    /** 在操作区域声明按钮或其他控件。 */
    pub fn actions(
        mut self,
        actions: impl Fn(MinecraftFormActions) -> Vec<Node> + 'static,
    ) -> Self {
        self.actions = Some(Rc::new(actions));
        self
    }
}

impl Component for MinecraftForm {
    /** 将表单的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let mounted = context.state(MinecraftFormHandle::default);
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
        let handle = Rc::new(handle);
        let mut children = minecraftui_runtime::Composition::within(handle.clone(), || {
            self.content
                .as_ref()
                .map_or_else(Vec::new, |compose| compose())
        });
        if let Some(slot) = &self.actions {
            children.push(Node::row("_actions", Layout::default(), 8.0, slot(actions)));
        }
        let scope = Node::column("_form", Layout::default(), 8.0, children).with_context(handle);
        Element::new(Rect::new(0.0)).with_children(0.0, vec![scope])
    }
}
