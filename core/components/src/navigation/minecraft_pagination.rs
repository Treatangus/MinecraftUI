/*! 显示当前页及其附近页码，并提供鼠标和键盘翻页。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Activation, Binding, Component, ComponentContext, Element, InputSource, Insets, Key, Label,
    Layout, Node, RangeInput, Rect, RectFrame, Signal, ValueChange, VisualState,
};

use crate::{
    ore_ui::Bevel,
    oreui_colors::{BACKGROUND, DISABLED_EDGE, INK, PRIMARY, SURFACE, SURFACE_LIGHT, TEXT},
};

/** 单个页码按钮的边长。 */
const SIZE: f32 = 34.0;
/** 页码按钮之间的间距。 */
const GAP: f32 = 4.0;
/** 省略页码占位符所需的宽度。 */
const ELLIPSIS_WIDTH: f32 = 24.0;
/** 页码标签的字号。 */
const FONT: f32 = 16.0;

/** 从第 1 页开始的分页导航，可绑定应用持有的页码。 */
pub struct MinecraftPagination {
    /** 参与计算的总长度。 */
    length: usize,
    /** 当前页码。 */
    page: Option<Signal<usize>>,
    /** 分页栏可同时显示的页码数。 */
    total_visible: usize,
    /** 是否提供首页和末页入口。 */
    show_first_last: bool,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 是否按从右到左的方向排列。 */
    rtl: bool,
    /** 布局可分配的逻辑宽度。 */
    available_width: Option<Binding<f32>>,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<usize>>,
}

impl Default for MinecraftPagination {
    /** 返回分页的默认配置。 */
    fn default() -> Self {
        Self {
            length: 0,
            page: None,
            total_visible: 7,
            show_first_last: false,
            disabled: false.into(),
            rtl: false,
            available_width: None,
            on_change: None,
        }
    }
}

impl MinecraftPagination {
    /** 创建尚未配置页数的分页导航。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 设置总页数。零页时保留禁用的翻页箭头。 */
    pub fn length(mut self, length: usize) -> Self {
        self.length = length;
        self
    }

    /** 绑定从 1 开始的当前页。越界值显示为最近的有效页。 */
    pub fn bind_page(mut self, page: impl Into<Signal<usize>>) -> Self {
        self.page = Some(page.into());
        self
    }

    /** 设置页码数量上限，省略号和翻页箭头不计入。 */
    pub fn total_visible(mut self, total_visible: usize) -> Self {
        self.total_visible = total_visible.max(3);
        self
    }

    /** 在上一页和下一页之外显示首页和末页按钮。 */
    pub fn show_first_last(mut self, show: bool) -> Self {
        self.show_first_last = show;
        self
    }

    /** 禁用所有分页按钮及键盘操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 按从右向左的阅读顺序排列按钮并反转方向键。 */
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /** 设置当前分配的逻辑宽度，用于窄区域中的按钮换行。 */
    pub fn available_width(mut self, width: impl Into<Binding<f32>>) -> Self {
        self.available_width = Some(width.into());
        self
    }

    /** 在用户选择不同页面后触发。程序更新页码不触发。 */
    pub fn on_change(mut self, callback: impl FnMut(ValueChange<usize>) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 根据总页数和当前页生成页码与省略标记。 */
    fn entries(&self, current: usize) -> Vec<Entry> {
        let mut entries = Vec::new();
        if self.show_first_last {
            entries.push(Entry::jump("first", '«', 1, current <= 1));
        }
        entries.push(Entry::jump(
            "previous",
            '‹',
            current.saturating_sub(1),
            current <= 1,
        ));
        append_pages(&mut entries, current, self.length, self.total_visible);
        let last = current >= self.length;
        entries.push(Entry::jump("next", '›', current.saturating_add(1), last));
        if self.show_first_last {
            entries.push(Entry::jump("last", '»', self.length, last));
        }
        if self.rtl {
            entries.reverse();
            for entry in &mut entries {
                entry.text = match entry.text.as_str() {
                    "‹" => "›".into(),
                    "›" => "‹".into(),
                    "«" => "»".into(),
                    "»" => "«".into(),
                    _ => continue,
                };
            }
        }
        entries
    }
}

impl Component for MinecraftPagination {
    /** 将分页的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let page = self
            .page
            .clone()
            .unwrap_or_else(|| context.state(|| Signal::new(1)).clone());
        let current = normalize(page.get(), self.length);
        let select = Rc::new(Select {
            page,
            length: self.length,
            disabled: self.disabled.clone(),
            on_change: self.on_change.clone(),
            rtl: self.rtl,
        });
        let width = self.available_width.as_ref().map_or(f32::MAX, Binding::get);
        let width = if width.is_finite() {
            width.max(SIZE)
        } else {
            f32::MAX
        };
        let mut rows = Vec::new();
        let mut row = Vec::new();
        let mut used = 0.0;
        for entry in self.entries(current) {
            let item_width = entry.width();
            if !row.is_empty() && used + GAP + item_width > width {
                rows.push(page_row(rows.len(), std::mem::take(&mut row)));
                used = 0.0;
            }
            used += item_width + if row.is_empty() { 0.0 } else { GAP };
            let id = entry.id.clone();
            row.push(Node::component(
                id,
                Layout {
                    width: Some(item_width),
                    ..Layout::default()
                },
                PageItem {
                    entry,
                    select: select.clone(),
                },
            ));
        }
        if !row.is_empty() {
            rows.push(page_row(rows.len(), row));
        }
        Element::new(Rect::new(0.0)).with_children(GAP, rows)
    }
}

/** 将可见页码和翻页操作排列成一行。 */
fn page_row(line: usize, children: Vec<Node>) -> Node {
    Node::row(format!("line_{line}"), Layout::default(), GAP, children)
}

/** 把当前页限制在从一开始的有效页码区间。 */
fn normalize(page: usize, length: usize) -> usize {
    page.clamp(1, length.max(1))
}

/** 围绕当前页添加可见页码和省略标记。 */
fn append_pages(entries: &mut Vec<Entry>, page: usize, length: usize, visible: usize) {
    if length <= visible {
        entries.extend((1..=length).map(|number| Entry::page(number, page)));
        return;
    }
    /* 中间窗口贴近活动页，首页和末页始终可达。 */
    let inner = visible - 2;
    let start = page.saturating_sub(inner / 2).max(2);
    let end = start.saturating_add(inner - 1).min(length - 1);
    let start = (end + 1).saturating_sub(inner).max(2);
    entries.push(Entry::page(1, page));
    if start > 2 {
        entries.push(Entry::ellipsis("ellipsis_start"));
    }
    entries.extend((start..=end).map(|number| Entry::page(number, page)));
    if end < length - 1 {
        entries.push(Entry::ellipsis("ellipsis_end"));
    }
    entries.push(Entry::page(length, page));
}

/** 页码条上的页号或省略标记。 */
struct Entry {
    /** 当前作用域内的稳定标识。 */
    id: String,
    /** 当前显示的文字。 */
    text: String,
    /** 当前页码。 */
    page: Option<usize>,
    /** 当前是否处于活动状态。 */
    active: bool,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: bool,
}

impl Entry {
    /** 创建指定页号的可操作条目。 */
    fn page(number: usize, selected: usize) -> Self {
        Self {
            id: format!("page_{number}"),
            text: number.to_string(),
            page: Some(number),
            active: number == selected,
            disabled: false,
        }
    }

    /** 创建可跨多页移动的导航入口。 */
    fn jump(id: &str, text: char, page: usize, disabled: bool) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            page: Some(page),
            active: false,
            disabled,
        }
    }

    /** 创建表示省略页码的条目。 */
    fn ellipsis(id: &str) -> Self {
        Self {
            id: id.into(),
            text: "…".into(),
            page: None,
            active: false,
            disabled: true,
        }
    }

    /** 测量页码或省略标记占用的宽度。 */
    fn width(&self) -> f32 {
        if self.page.is_none() {
            ELLIPSIS_WIDTH
        } else {
            let text = self.text.chars().map(Label::estimate).sum::<f32>();
            SIZE.max(text * FONT + 12.0)
        }
    }
}

/** 把翻页操作写入当前页码并通知调用方。 */
struct Select {
    /** 当前页码。 */
    page: Signal<usize>,
    /** 参与计算的总长度。 */
    length: usize,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<usize>>,
    /** 是否按从右到左的方向排列。 */
    rtl: bool,
}

impl Select {
    /** 校验目标页并只发布有效的翻页。 */
    fn apply(&self, requested: usize, source: InputSource) -> bool {
        if self.disabled.get() || self.length == 0 {
            return false;
        }
        let old_value = normalize(self.page.get(), self.length);
        let new_value = normalize(requested, self.length);
        if old_value == new_value {
            return false;
        }
        self.page.set(new_value);
        if let Some(callback) = &self.on_change {
            (callback.borrow_mut())(ValueChange {
                old_value,
                new_value,
                source,
            });
        }
        true
    }

    /** 处理页码栏上的键盘导航。 */
    fn key(&self, key: Key, source: InputSource) -> bool {
        let current = normalize(self.page.get(), self.length);
        let target = match key {
            Key::Left if !self.rtl => current.saturating_sub(1),
            Key::Right if self.rtl => current.saturating_sub(1),
            Key::Right if !self.rtl => current.saturating_add(1),
            Key::Left if self.rtl => current.saturating_add(1),
            Key::Home => 1,
            Key::End => self.length,
            _ => return false,
        };
        self.apply(target, source);
        true
    }
}

/** 可聚焦的页码或前后翻页按钮。 */
struct PageItem {
    /** 当前分页按钮代表的条目。 */
    entry: Entry,
    /** 执行有效翻页请求的共享操作。 */
    select: Rc<Select>,
}

impl Component for PageItem {
    /** 为页码构建可交互按钮，为省略位置创建占位元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let Some(page) = self.entry.page else {
            return Element::new(Rect::new(SIZE).with_label(
                Label::new(self.entry.text.clone(), FONT, TEXT).centered(),
                Insets::default(),
            ));
        };
        let group = self.select.clone();
        let inactive = self.entry.disabled;
        let disabled = Binding::derive(move || inactive || group.disabled.get());
        let shade = disabled.clone();
        let hover = self.entry.active;
        let root = Rect::new(SIZE)
            .with_frame(move |state| page_frame(hover, shade.get(), state))
            .with_label(
                Label::new(self.entry.text.clone(), FONT, {
                    let disabled = disabled.clone();
                    Binding::derive(move || if disabled.get() { 0xffb1b2b5 } else { TEXT })
                })
                .centered(),
                Insets::from(3.0),
            );
        let click = self.select.clone();
        let keys = self.select.clone();
        Element::new(root)
            .with_activation(Activation::button(disabled.clone(), move |source| {
                click.apply(page, source);
                None
            }))
            .with_range_input(RangeInput::new(
                disabled,
                false,
                |_, _, _, _| (false, None),
                move |key, source| keys.key(key, source),
                None,
            ))
    }
}

/** 根据当前页、禁用和悬停状态选择按钮外框。 */
fn page_frame(active: bool, disabled: bool, state: VisualState) -> RectFrame {
    let face = if disabled {
        if active { 0xff42673a } else { BACKGROUND }
    } else if state.hovered {
        DISABLED_EDGE
    } else if active {
        PRIMARY
    } else {
        SURFACE_LIGHT
    };
    let bevel = Bevel::highlighted(face, 20, 10);
    RectFrame {
        inset: 0.0,
        depth: 3.0,
        press: if disabled { 0.0 } else { state.press / 3.0 },
        face,
        light: bevel.light,
        shade: bevel.shade,
        border: if state.focused && !disabled {
            0xffffffff
        } else {
            INK
        },
        shadow: SURFACE,
    }
}
