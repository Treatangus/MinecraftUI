/*! 用稳定业务值协调多个展开面板的单选、多选和必选状态。 */

use std::{cell::RefCell, collections::HashSet, rc::Rc};

use minecraftui_runtime::{
    Binding, Component, ComponentContext, Element, InputSource, Layout, Node, Rect, Signal,
    ValueChange,
};

use crate::minecraft_expansion_panel::{MinecraftExpansionPanel, MinecraftExpansionValue};

/** 垂直排列可展开的面板，并集中处理展开状态的变更。 */
pub struct MinecraftExpansionPanels {
    /** 按声明次序保存的面板及其业务值。 */
    panels: Vec<Panel>,
    /** 协调当前值与操作的状态模型。 */
    model: Option<Model>,
    /** 是否允许同时选择多项。 */
    multiple: bool,
    /** 是否必须保留一个有效选项。 */
    mandatory: bool,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 是否阻止用户改写当前值。 */
    readonly: Binding<bool>,
    /** 相邻内容之间的逻辑间距。 */
    gap: f32,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<Vec<MinecraftExpansionValue>>>,
}

impl Default for MinecraftExpansionPanels {
    /** 返回折叠面板组的默认配置。 */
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
    /** 创建默认单选、允许全部收起的面板组。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 业务值同时决定选中状态和面板身份。数字与同名文本属于不同的值。 */
    pub fn panel(
        mut self,
        value: impl Into<MinecraftExpansionValue>,
        panel: MinecraftExpansionPanel,
    ) -> Self {
        let value = value.into();
        assert!(
            self.panels.iter().all(|entry| entry.value != value),
            "展开面板组中的业务值重复 {value:?}"
        );
        self.panels.push(Panel { value, panel });
        self
    }

    /** 控制未绑定面板组是否允许同时展开多个面板。 */
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /** 保留至少一个展开项。空值时显示首个可用面板。 */
    pub fn mandatory(mut self, mandatory: bool) -> Self {
        self.mandatory = mandatory;
        self
    }

    /** 禁用全部面板标题，保留展开内容。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 保持标题可获得焦点，禁止用户切换展开状态。 */
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.readonly = readonly.into();
        self
    }

    /** 单选绑定。`None` 表示全部收起，必选时使用首个可用面板。 */
    pub fn bind_open(mut self, open: impl Into<Signal<Option<MinecraftExpansionValue>>>) -> Self {
        self.model = Some(Model::Single(open.into()));
        self
    }

    /** 多选绑定。集合中保存全部展开的业务值。 */
    pub fn bind_opens(mut self, open: impl Into<Signal<Vec<MinecraftExpansionValue>>>) -> Self {
        self.model = Some(Model::Multiple(open.into()));
        self
    }

    /** 设置相邻面板的纵向间距，默认 4 逻辑像素。 */
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /** 在用户切换后通知应用展开值。单选组返回至多一项。 */
    pub fn on_change(
        mut self,
        callback: impl FnMut(ValueChange<Vec<MinecraftExpansionValue>>) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 根据默认展开项和必选规则决定初始选择。 */
    fn initial_open(&self) -> Vec<MinecraftExpansionValue> {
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
    /** 将折叠面板组的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let model = self.model.clone().unwrap_or_else(|| {
            Model::Local(
                context.state(|| Signal::new(self.initial_open())).clone(),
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
                let id = match &panel.value {
                    MinecraftExpansionValue::Number(number) => format!("n:{number}"),
                    MinecraftExpansionValue::Text(text) => format!("s:{text}"),
                };
                Node::component(id, Layout::default(), item)
            })
            .collect();
        Element::new(Rect::new(0.0)).with_children(self.gap, children)
    }
}

/** 保存折叠面板和分组内唯一的选中值。 */
struct Panel {
    /** 控件当前的业务值。 */
    value: MinecraftExpansionValue,
    /** 参与分组选中的折叠面板。 */
    panel: MinecraftExpansionPanel,
}

/** 描述单选、多选或本地管理的展开值。 */
#[derive(Clone)]
enum Model {
    /** 通过外部单选值控制展开项。 */
    Single(/** 当前展开的面板键，空值表示全部折叠。 */ Signal<Option<MinecraftExpansionValue>>),
    /** 通过外部键列表控制展开项。 */
    Multiple(/** 外部持有的已展开业务键。 */ Signal<Vec<MinecraftExpansionValue>>),
    /** 在面板组内部保存展开项。 */
    Local(
        /** 面板组自行维护的展开项集合。 */ Signal<Vec<MinecraftExpansionValue>>,
        /** 是否允许多个面板同时展开。 */ bool,
    ),
}

impl Model {
    /** 统一读取单选、多选与本地展开状态。 */
    fn get(&self) -> Vec<MinecraftExpansionValue> {
        match self {
            Self::Single(open) => open.get().into_iter().collect(),
            Self::Multiple(open) | Self::Local(open, _) => open.get(),
        }
    }

    /** 将合法的展开值集合写回当前来源。 */
    fn set(&self, values: Vec<MinecraftExpansionValue>) {
        match self {
            Self::Single(open) => {
                open.set(values.into_iter().next());
            }
            Self::Multiple(open) | Self::Local(open, _) => {
                open.set(values);
            }
        }
    }

    /** 判断当前展开模型是否支持多选。 */
    fn multiple(&self) -> bool {
        match self {
            Self::Single(_) => false,
            Self::Multiple(_) => true,
            Self::Local(_, multiple) => *multiple,
        }
    }
}

/** 归并面板的启用状态并应用必选和互斥规则。 */
struct Group {
    /** 协调当前值与操作的状态模型。 */
    model: Model,
    /** 按业务键保存的值。 */
    values: HashSet<MinecraftExpansionValue>,
    /** 必须保留选中项时使用的回退业务值。 */
    fallback: Option<MinecraftExpansionValue>,
    /** 是否必须保留一个有效选项。 */
    mandatory: bool,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 是否阻止用户改写当前值。 */
    readonly: Binding<bool>,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<Vec<MinecraftExpansionValue>>>,
}

impl Group {
    /** 校验当前展开值并应用必选回退。 */
    fn selected(&self) -> Vec<MinecraftExpansionValue> {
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
            /* 只补齐显示值，外部绑定仍由调用方决定何时初始化。 */
            values.push(fallback.clone());
        }
        values
    }

    /** 应用互斥与必选约束，再通知有效变化。 */
    fn toggle(&self, value: &MinecraftExpansionValue, source: InputSource) -> bool {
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
