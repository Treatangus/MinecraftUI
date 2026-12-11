//! 将当前页面与可返回的上级路径排列在一起。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt,
    InputSource, Insets, Layout, Node, Rect, Sound, VisualState,
};

use crate::ore_ui::{estimate, label, rect};
use crate::oreui_colors::{DISABLED_EDGE, TEXT, TEXT_MUTED};

type ClickHandler = Rc<RefCell<dyn FnMut(InputSource)>>;

/// 可绑定文案和导航回调的单级路径。
pub struct MinecraftBreadcrumbItem {
    id: String,
    title: Binding<String>,
    disabled: Binding<bool>,
    on_click: Option<ClickHandler>,
}

impl MinecraftBreadcrumbItem {
    pub fn new(id: impl Into<String>, title: impl Into<Binding<String>>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            disabled: false.into(),
            on_click: None,
        }
    }

    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = title.into();
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// 导航目标由应用处理。也可声明无回调的只读路径。
    pub fn on_click(mut self, callback: impl FnMut(InputSource) + 'static) -> Self {
        self.on_click = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

/// 横向导航路径，末项显示当前页面。
pub struct MinecraftBreadcrumbs {
    items: Vec<MinecraftBreadcrumbItem>,
    divider: Binding<String>,
    disabled: Binding<bool>,
    font_size: f32,
    gap: f32,
}

impl MinecraftBreadcrumbs {
    pub fn new(items: Vec<MinecraftBreadcrumbItem>) -> Self {
        Self {
            items,
            divider: "/".into(),
            disabled: false.into(),
            font_size: 16.0,
            gap: 8.0,
        }
    }

    pub fn items(mut self, items: Vec<MinecraftBreadcrumbItem>) -> Self {
        self.items = items;
        self
    }

    pub fn divider(mut self, divider: impl Into<Binding<String>>) -> Self {
        self.divider = divider.into();
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        if gap.is_finite() && gap >= 0.0 {
            self.gap = gap;
        }
        self
    }
}

impl Component for MinecraftBreadcrumbs {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let size = self.font_size;
        let height = size + 10.0;
        let divider: Rc<str> = self.divider.get().into();
        let mut segments = Vec::with_capacity(self.items.len().saturating_mul(2));
        for (index, item) in self.items.iter().enumerate() {
            if index > 0 && !divider.is_empty() {
                segments.push(crumb_node(
                    format!("divider:{index}"),
                    Crumb {
                        title: divider.clone(),
                        size,
                        color: TEXT_MUTED,
                        disabled: false.into(),
                        callback: None,
                    },
                ));
            }
            let group_disabled = self.disabled.clone();
            let item_disabled = item.disabled.clone();
            let disabled = Binding::derive(move || group_disabled.get() || item_disabled.get());
            segments.push(crumb_node(
                format!("item:{}", item.id),
                Crumb {
                    title: item.title.get().into(),
                    size,
                    color: if index + 1 == self.items.len() {
                        0xffffffff
                    } else {
                        TEXT
                    },
                    disabled,
                    callback: item.on_click.clone(),
                },
            ));
        }
        Element::from(Rect::new(height)).with_children(
            0.0,
            vec![Node::row("segments", Layout::default(), self.gap, segments)],
        )
    }
}

fn crumb_node(id: String, crumb: Crumb) -> Node {
    let width = (crumb.title.chars().map(estimate).sum::<f32>() * crumb.size).ceil();
    let layout = Layout {
        width: Some(width),
        ..Layout::default()
    };
    Node::component(id, layout, crumb)
}

struct Crumb {
    title: Rc<str>,
    size: f32,
    color: u32,
    disabled: Binding<bool>,
    callback: Option<ClickHandler>,
}

impl Component for Crumb {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        let mut result = Element::new(CrumbLabel {
            title: self.title.clone(),
            size: self.size,
            color: if self.disabled.get() {
                DISABLED_EDGE
            } else {
                self.color
            },
        });
        if let Some(callback) = self.callback.clone() {
            result =
                result.with_activation(Activation::button(self.disabled.clone(), move |source| {
                    (callback.borrow_mut())(source);
                    Some(Sound::Click)
                }));
        }
        result
    }
}

struct CrumbLabel {
    title: Rc<str>,
    size: f32,
    color: u32,
}

impl ElementExt for CrumbLabel {
    fn height(&self) -> f32 {
        self.size + 10.0
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, state: VisualState, out: &mut Vec<Command>) {
        label(out, &self.title, bounds, self.size, self.color, false);
        if state.focused || state.hovered {
            // 悬停或键盘聚焦时只强调可导航的路径。
            let y = bounds.y + (bounds.height + self.size * 0.75) * 0.5;
            rect(out, bounds.x, y, bounds.width, 2.0, self.color);
        }
    }
}
