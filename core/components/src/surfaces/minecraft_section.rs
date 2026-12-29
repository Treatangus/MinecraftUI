/*! 分区统一管理内容的密度与相邻分隔线。自定义内容保留自己的布局。 */
use crate::{
    Density, FrameMode, MinecraftDivider, MinecraftListDivider, MinecraftText,
    design::{
        composite::{content_region, region_width},
        frame::NestedContent,
    },
    media::icon_node::named_icon,
    oreui_theme::{MinecraftTheme, ORE_COLORS},
};
use minecraftui_runtime::{
    Binding, Component, ComponentContext, CrossAxisAlignment, Element, Insets, Layout, Node, Rect,
};
use std::rc::Rc;

/** 组合标题、说明、操作区与正文的 Ore UI 分区。 */
#[derive(Default)]
pub struct MinecraftSection {
    /** 标题文案。 */
    title: Option<Binding<String>>,
    /** 标题或字段下的补充说明。 */
    description: Option<Binding<String>>,
    /** 内容起始侧的图标。 */
    leading_icon: Option<Binding<String>>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 头部区域的内容。 */
    header: Option<crate::NodeContent>,
    /** 构建操作区域的内容。 */
    actions: Option<crate::NodeContent>,
    /** 相邻内容之间的逻辑间距。 */
    gap: f32,
    /** 影响高度和留白的密度配置。 */
    density: Option<Density>,
    /** 分隔线的绘制配置。 */
    divider: Option<MinecraftListDivider>,
    /** 标题区内边距。 */
    header_padding: Option<Insets>,
    /** 内部内容的留白。 */
    content_padding: Option<Insets>,
    /** 外框的绘制规则。 */
    frame: Option<FrameMode>,
}
impl MinecraftSection {
    /** 创建设置分区。 */
    pub fn new() -> Self {
        Self::default()
    }
    /** 设置标题文案。 */
    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = Some(title.into());
        self
    }
    /** 设置补充说明文案。 */
    pub fn description(mut self, description: impl Into<Binding<String>>) -> Self {
        self.description = Some(description.into());
        self
    }
    /** 在内容起始端显示指定图标。 */
    pub fn leading_icon(mut self, leading_icon: impl Into<Binding<String>>) -> Self {
        self.leading_icon = Some(leading_icon.into());
        self
    }
    /** 自定义头部布局。 */
    pub fn header_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.header = Some(Rc::new(compose));
        self
    }
    /** 用普通组合函数声明内部内容。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }
    /** 在操作区域声明按钮或其他控件。 */
    pub fn actions(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.actions = Some(Rc::new(compose));
        self
    }
    /** 设置相邻内容之间的逻辑间距。 */
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
    /** 设置控件内部的布局密度。 */
    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }
    /** 配置内容之间的分隔线。 */
    pub fn divider(mut self, divider: MinecraftListDivider) -> Self {
        self.divider = Some(divider);
        self
    }
    /** 设置标题区域内边距。 */
    pub fn header_padding(mut self, header_padding: impl Into<Insets>) -> Self {
        self.header_padding = Some(header_padding.into());
        self
    }
    /** 设置正文区域的内边距。 */
    pub fn content_padding(mut self, content_padding: impl Into<Insets>) -> Self {
        self.content_padding = Some(content_padding.into());
        self
    }
    /** 配置外框的绘制方式。 */
    pub fn frame(mut self, frame: impl Into<FrameMode>) -> Self {
        self.frame = Some(frame.into());
        self
    }
}
impl Component for MinecraftSection {
    /** 判断内容是否延伸到父容器边缘。 */
    fn edge_to_edge(&self) -> bool {
        true
    }
    /** 将设置分区的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let inherited = context.inherited::<MinecraftTheme>();
        let theme = inherited.as_deref().unwrap_or(&ORE_COLORS);
        let density = Density::resolve(context, self.density, Density::Compact);
        let nested = context.inherited::<NestedContent>().is_some()
            || context
                .inherited::<crate::design::frame::PanelBody>()
                .is_some();
        let padding = self.header_padding.unwrap_or_else(|| match density {
            Density::Compact => Insets::new(12., 10., 12., 6.),
            Density::Standard => Insets::new(16., 12., 16., 8.),
            Density::Comfortable => Insets::new(20., 16., 20., 10.),
        });
        let mut children = Vec::new();
        let mut heading = Vec::new();
        if let Some(header) = &self.header {
            heading = header()
        } else {
            if let Some(title) = &self.title {
                heading.push(Node::component(
                    "title",
                    Layout::default(),
                    MinecraftText::new(title.clone()).font_size(20.).wrap(true),
                ))
            }
            if let Some(description) = &self.description {
                heading.push(Node::component(
                    "description",
                    Layout::default(),
                    MinecraftText::new(description.clone())
                        .color(theme.text_secondary)
                        .font_size(15.)
                        .wrap(true),
                ))
            }
        }
        if !heading.is_empty() || self.actions.is_some() || self.leading_icon.is_some() {
            let mut row = Vec::new();
            if let Some(icon) = &self.leading_icon {
                row.push(named_icon(icon))
            }
            row.push(Node::column("labels", Layout::default(), 2., heading));
            if let Some(actions) = &self.actions {
                let action = actions();
                let width = region_width(&action, 40., 4.);
                row.push(content_region("actions", action, width, 4.))
            }
            children.push(Node::row(
                "header",
                Layout {
                    padding: Some(padding),
                    align: CrossAxisAlignment::Center,
                    ..Layout::default()
                },
                8.,
                row,
            ));
            children.push(
                MinecraftDivider::new()
                    .color(theme.divider_light)
                    .into_node("line", Layout::default()),
            );
        }
        if let Some(compose) = &self.content {
            let divider = self.divider.unwrap_or(MinecraftListDivider::Full);
            let mut items = Vec::new();
            let inline = minecraftui_runtime::Composition::within(Rc::new(density), || {
                minecraftui_runtime::Composition::within(Rc::new(NestedContent), || compose())
            });
            let mut siblings = inline.into_iter().peekable();
            while let Some(item) = siblings.next() {
                let inset = item.group_inset();
                items.push(item);
                if divider == MinecraftListDivider::None
                    || siblings.peek().and_then(Node::group_inset).is_none()
                {
                    continue;
                }
                if let Some(inset) = inset {
                    let inset = if divider == MinecraftListDivider::Inset {
                        inset
                    } else {
                        0.
                    };
                    let lines = [("dark", theme.divider_dark), ("light", theme.divider_light)]
                        .into_iter()
                        .map(|(id, color)| {
                            MinecraftDivider::new()
                                .color(color)
                                .into_node(id, Layout::default())
                        })
                        .collect();
                    items.push(Node::column(
                        format!("@separator-{}", items.len()),
                        Layout {
                            margin: Insets::new(inset, 0., 0., 0.),
                            ..Layout::default()
                        },
                        0.,
                        lines,
                    ));
                }
            }
            children.push(
                Node::column(
                    "content",
                    Layout {
                        padding: self.content_padding,
                        ..Layout::default()
                    },
                    self.gap,
                    items,
                )
                .with_context(Rc::new(density)),
            );
        }
        let framed = self.frame.unwrap_or(FrameMode::Auto);
        let mut area = Node::column("section", Layout::default(), 0., children)
            .with_context(Rc::new(NestedContent));
        if framed == FrameMode::Framed {
            area = area.with_backdrop((theme.background, theme.border));
        }
        let face = if framed == FrameMode::Frameless || (framed == FrameMode::Auto && nested) {
            Rect::new(0.)
        } else {
            Rect::new(0.).with_fill(theme.background)
        };
        Element::new(face).with_children(0., vec![area])
    }
}
