//! 设置项的标题、右侧响应值、说明与实际操作控件。

use std::rc::Rc;

use minecraftui_core::{
    Binding, Component, ComponentContext, CrossAxisAlignment, Element, Insets, Layout, Length,
    Node, Rect, TextMetrics,
};

use crate::minecraft_app::ShellSlot;
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};
use crate::{MinecraftDivider, MinecraftText};

pub struct MinecraftSettingItem {
    title: Option<Binding<String>>,
    description: Option<Binding<String>>,
    value: Option<Binding<String>>,
    content: Option<ShellSlot>,
    trailing: Option<ShellSlot>,
    divider: bool,
}

impl Default for MinecraftSettingItem {
    fn default() -> Self {
        Self {
            title: None,
            description: None,
            value: None,
            content: None,
            trailing: None,
            divider: true,
        }
    }
}

impl MinecraftSettingItem {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn title(mut self, text: impl Into<Binding<String>>) -> Self {
        self.title = Some(text.into());
        self
    }

    pub fn description(mut self, text: impl Into<Binding<String>>) -> Self {
        self.description = Some(text.into());
        self
    }

    pub fn value(mut self, text: impl Into<Binding<String>>) -> Self {
        self.value = Some(text.into());
        self
    }

    pub fn divider(mut self, enabled: bool) -> Self {
        self.divider = enabled;
        self
    }

    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /// 短操作放在标题与说明右侧，空间不足时自动换到下一行。
    pub fn trailing(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.trailing = Some(Rc::new(compose));
        self
    }
}

impl Component for MinecraftSettingItem {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let inherited = cx.inherited::<MinecraftTheme>();
        let theme = inherited.as_deref().unwrap_or(&ORE_COLORS);
        let width = (cx.available_width() - 32.0).max(0.0);
        let inline = self.trailing.is_some() && width >= cx.font_size(160.0) + 92.0;
        let label_width = if inline { width - 92.0 } else { width };
        let mut children = Vec::new();
        if self.title.is_some() || self.value.is_some() {
            // 标题在窄屏上换行，数值按文字固有宽度贴右。
            let mut row = vec![Node::component(
                "title",
                Layout::default().with_width(Length::Fill),
                MinecraftText::new(self.title.clone().unwrap_or_else(|| "".into()))
                    .font_size(17.0)
                    .wrap(true),
            )];
            let mut stacked = false;
            if let Some(value) = &self.value {
                let font = cx.font_size(17.0);
                let measured = TextMetrics::measure_with(
                    cx.inherited::<TextMetrics>().as_deref(),
                    &value.get(),
                    font,
                    f32::INFINITY,
                );
                stacked = measured.width() + 8.0 + font * 4.0 > label_width;
                row.push(Node::component(
                    "value",
                    Layout::default().with_width(if stacked { Length::Fill } else { Length::Auto }),
                    MinecraftText::new(value.clone())
                        .font_size(17.0)
                        .wrap(stacked),
                ));
            }
            children.push(if stacked {
                Node::column("heading", Layout::default(), 2.0, row)
            } else {
                Node::row("heading", Layout::default(), 8.0, row)
            });
        }
        if let Some(description) = &self.description {
            children.push(Node::component(
                "description",
                Layout::default(),
                MinecraftText::new(description.clone())
                    .font_size(14.0)
                    .color(theme.text_secondary)
                    .wrap(true),
            ));
        }
        if let Some(trailing) = &self.trailing {
            let label = Node::column("label", Layout::default(), 2.0, children);
            let action = Node::column(
                "trailing",
                Layout {
                    width: inline.then_some(80.0),
                    ..Layout::default()
                },
                4.0,
                trailing(),
            );
            children = vec![if inline {
                Node::row(
                    "details",
                    Layout {
                        align: CrossAxisAlignment::Center,
                        ..Layout::default()
                    },
                    12.0,
                    vec![label, action],
                )
            } else {
                Node::column("details", Layout::default(), 6.0, vec![label, action])
            }];
        }
        if let Some(content) = &self.content {
            children.push(Node::column(
                "content",
                Layout {
                    margin: Insets::new(0.0, 6.0, 0.0, 0.0),
                    ..Layout::default()
                },
                6.0,
                content(),
            ));
        }
        let mut rows = vec![Node::column(
            "body",
            Layout {
                padding: Some(Insets::new(16.0, 10.0, 16.0, 10.0)),
                ..Layout::default()
            },
            2.0,
            children,
        )];
        if self.divider {
            for (id, color) in [("dark", theme.divider_dark), ("light", theme.divider_light)] {
                rows.push(
                    MinecraftDivider::new()
                        .color(color)
                        .into_node(id, Layout::default()),
                );
            }
        }
        Element::new(Rect::new(0.0)).with_children(0.0, rows)
    }
}
