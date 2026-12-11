//! 用稳定业务值协调多个展开面板的单选、多选和必选状态。

use std::{cell::RefCell, collections::HashSet, rc::Rc};

use minecraftui_core::{
    Binding, Component, ComponentContext, Element, InputSource, Layout, Node, Rect, Signal,
    ValueChange,
};

use crate::minecraft_expansion_panel::{MinecraftExpansionPanel, MinecraftExpansionValue};

type Value = MinecraftExpansionValue;
type Changed = Rc<RefCell<dyn FnMut(ValueChange<Vec<Value>>)>>;

/// 垂直排列可展开的面板，并集中处理展开状态的变更。
pub struct MinecraftExpansionPanels {
    panels: Vec<Panel>,
    model: Option<Model>,
    multiple: bool,
    mandatory: bool,
    disabled: Binding<bool>,
    readonly: Binding<bool>,
    gap: f32,
    on_change: Option<Changed>,
}

impl Default for MinecraftExpansionPanels {
    fn default() -> Self {
        Self {
            panels: Vec::new(),
            model: None,
            multiple: false,
            mandatory: false,
            disabled: false.into(),
            readonly: false.into(),
            gap: 4.0,
            on_change: None,
        }
    }
}

impl MinecraftExpansionPanels {
    /// 创建默认单选、允许全部收起的面板组。
    pub fn new() -> Self {
        Self::default()
    }

    /// 添加面板。未配置业务值时使用声明 ID。
    pub fn panel(mut self, id: impl Into<String>, panel: MinecraftExpansionPanel) -> Self {
        let id = id.into();
        let value = panel.group_value(&id);
        assert!(
            self.panels
                .iter()
                .all(|panel| panel.id != id && panel.value != value),
            "展开面板组中的 ID 或业务值重复：{id:?}，{value:?}"
        );
        self.panels.push(Panel { id, value, panel });
        self
    }

    /// 控制未绑定面板组是否允许同时展开多个面板。
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// 保留至少一个展开项。空值时显示首个可用面板。
    pub fn mandatory(mut self, mandatory: bool) -> Self {
        self.mandatory = mandatory;
        self
    }

    /// 禁用全部面板标题，保留展开内容。
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// 保持标题可获得焦点，禁止用户切换展开状态。
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.readonly = readonly.into();
        self
    }

    /// 单选绑定。`None` 表示全部收起，必选时使用首个可用面板。
    pub fn bind_open(mut self, open: Signal<Option<Value>>) -> Self {
        self.model = Some(Model::Single(open));
        self
    }

    /// 多选绑定。集合中保存全部展开的业务值。
    pub fn bind_opens(mut self, open: Signal<Vec<Value>>) -> Self {
        self.model = Some(Model::Multiple(open));
        self
    }

    /// 设置相邻面板的纵向间距，默认 4 逻辑像素。
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// 在用户切换后通知应用展开值。单选组返回至多一项。
    pub fn on_change(mut self, callback: impl FnMut(ValueChange<Vec<Value>>) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }

    fn initial_open(&self) -> Vec<Value> {
        let active = self
            .panels
            .iter()
            .filter(|panel| panel.panel.is_default_open());
        if self.multiple {
            active.map(|panel| panel.value.clone()).collect()
        } else {
            active.take(1).map(|panel| panel.value.clone()).collect()
        }
    }
}

impl Component for MinecraftExpansionPanels {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let model = self.model.clone().unwrap_or_else(|| {
            Model::Local(
                cx.state(|| Signal::new(self.initial_open())).clone(),
                self.multiple,
            )
        });
        let group = Rc::new(Group {
            model,
            values: self
                .panels
                .iter()
                .map(|panel| panel.value.clone())
                .collect(),
            fallback: self
                .mandatory
                .then(|| {
                    self.panels
                        .iter()
                        .find(|panel| !panel.panel.group_disabled())
                        .map(|panel| panel.value.clone())
                })
                .flatten(),
            mandatory: self.mandatory,
            disabled: self.disabled.clone(),
            readonly: self.readonly.clone(),
            on_change: self.on_change.clone(),
        });
        let selected = {
            let group = group.clone();
            Binding::derive(move || Rc::new(group.selected().into_iter().collect::<HashSet<_>>()))
        };
        let children = self
            .panels
            .iter()
            .map(|panel| {
                let value = panel.value.clone();
                let read = selected.clone();
                let expanded = Binding::derive(move || read.get().contains(&value));
                let value = panel.value.clone();
                let group = group.clone();
                let item = panel.panel.clone().with_group(
                    expanded,
                    self.disabled.clone(),
                    self.readonly.clone(),
                    move |source| group.toggle(&value, source),
                );
                Node::component(panel.id.clone(), Layout::default(), item)
            })
            .collect();
        Element::new(Rect::new(0.0)).with_children(self.gap, children)
    }
}

struct Panel {
    id: String,
    value: Value,
    panel: MinecraftExpansionPanel,
}

#[derive(Clone)]
enum Model {
    Single(Signal<Option<Value>>),
    Multiple(Signal<Vec<Value>>),
    Local(Signal<Vec<Value>>, bool),
}

impl Model {
    fn get(&self) -> Vec<Value> {
        match self {
            Self::Single(open) => open.get().into_iter().collect(),
            Self::Multiple(open) | Self::Local(open, _) => open.get(),
        }
    }

    fn set(&self, values: Vec<Value>) {
        match self {
            Self::Single(open) => {
                open.set(values.into_iter().next());
            }
            Self::Multiple(open) | Self::Local(open, _) => {
                open.set(values);
            }
        }
    }

    fn multiple(&self) -> bool {
        match self {
            Self::Single(_) => false,
            Self::Multiple(_) => true,
            Self::Local(_, multiple) => *multiple,
        }
    }
}

struct Group {
    model: Model,
    values: HashSet<Value>,
    fallback: Option<Value>,
    mandatory: bool,
    disabled: Binding<bool>,
    readonly: Binding<bool>,
    on_change: Option<Changed>,
}

impl Group {
    fn selected(&self) -> Vec<Value> {
        let mut seen = HashSet::new();
        let mut values: Vec<_> = self
            .model
            .get()
            .into_iter()
            .filter(|value| self.values.contains(value) && seen.insert(value.clone()))
            .collect();
        if !self.model.multiple() {
            values.truncate(1);
        }
        if values.is_empty()
            && let Some(fallback) = &self.fallback
        {
            // 只补齐显示值，外部绑定仍由调用方决定何时初始化。
            values.push(fallback.clone());
        }
        values
    }

    fn toggle(&self, value: &Value, source: InputSource) -> bool {
        if self.disabled.get() || self.readonly.get() {
            return false;
        }
        let old_value = self.selected();
        let new_value = if let Some(index) = old_value.iter().position(|open| open == value) {
            if self.mandatory && old_value.len() == 1 {
                return false;
            }
            let mut remaining = old_value.clone();
            remaining.remove(index);
            remaining
        } else if self.model.multiple() {
            let mut open = old_value.clone();
            open.push(value.clone());
            open
        } else {
            vec![value.clone()]
        };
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
