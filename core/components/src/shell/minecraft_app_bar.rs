/*! 支持页面顶部和底部停靠的应用栏。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, InputSource,
    Insets, Layout, MainAxisAlignment, Node, Signal, TextMetrics, VisualState,
};

use crate::{
    MinecraftAppBarIcon, MinecraftMenu, MinecraftMenuItem,
    minecraft_app_bar_button::AppBarActionHeight,
    minecraft_header::{BarLabel, HEADER_FACE, bar_slot},
    ore_ui::rect,
};

/** 应用栏的标准高度。 */
const BAR_HEIGHT: f32 = 40.0;
/** 应用栏底边的厚度。 */
const BOTTOM_EDGE: f32 = 3.0;
/** 应用栏分隔线的尺寸。 */
const SEPARATOR: f32 = 1.0;
/** 应用栏标题字号。 */
const TITLE_SIZE: f32 = 16.0;
/** 标题两端的安全留白。 */
const TITLE_PADDING: f32 = 12.0;
/** 应用栏侧面操作区的默认宽度。 */
const SIDE_WIDTH: f32 = 84.0;

/** 应用栏的纵向停靠边。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftAppBarPosition {
    /** 位于上方。 */
    #[default]
    Top,
    /** 位于下方。 */
    Bottom,
}

/** 应用栏中的辅助操作和激活回调。 */
#[derive(Clone)]
struct SecondaryAction {
    /** 展示给用户的标签。 */
    label: Binding<String>,
    /** 用于展示的图标资源。 */
    icon: Binding<String>,
    /** 用户可触发的操作。 */
    action: crate::ActivationHandler,
}

/** 显示页面标题及其左右操作，可由布局统一排序与停靠。 */
#[derive(Clone)]
pub struct MinecraftAppBar {
    /** 标题文案。 */
    title: Option<Binding<String>>,
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
    /** 当前显示位置。 */
    position: MinecraftAppBarPosition,
    /** 是否固定在滚动区域之外。 */
    fixed: bool,
    /** 相同位置的应用栏之间的排布顺序。 */
    order: i32,
    /** 导航按钮关联的图标。 */
    navigation: Option<Binding<String>>,
    /** 用户激活导航入口时的回调。 */
    on_navigation: Option<crate::NotificationHandler>,
    /** 替换默认标题的组合内容。 */
    title_content: Option<crate::NodeContent>,
    /** 标题在应用栏中的对齐方式。 */
    title_alignment: MainAxisAlignment,
    /** 待放入更多菜单的辅助操作。 */
    secondary: Vec<SecondaryAction>,
    /** 是否绘制应用栏与相邻内容的分隔线。 */
    divider: bool,
    /** 起始侧自定义内容。 */
    leading: Option<crate::NodeContent>,
    /** 左侧内容。 */
    left: Option<crate::NodeContent>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
    /** 右侧内容。 */
    right: Option<crate::NodeContent>,
    /** 起始侧操作区的预留宽度。 */
    leading_width: Option<f32>,
    /** 左侧区域的预留宽度。 */
    left_width: Option<f32>,
    /** 右侧区域的预留宽度。 */
    right_width: Option<f32>,
}

impl Default for MinecraftAppBar {
    /** 返回应用栏的默认配置。 */
    fn default() -> Self {
        Self {
            title: None,
            height: BAR_HEIGHT,
            position: MinecraftAppBarPosition::Top,
            fixed: true,
            order: 0,
            navigation: None,
            on_navigation: None,
            title_content: None,
            title_alignment: MainAxisAlignment::Start,
            secondary: Vec::new(),
            divider: true,
            leading: None,
            left: None,
            content: None,
            right: None,
            leading_width: None,
            left_width: None,
            right_width: None,
        }
    }
}

impl MinecraftAppBar {
    /** 创建默认固定在顶部、高 40 逻辑像素的应用栏。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 设置标题在应用栏中的对齐方式。 */
    pub fn title_alignment(mut self, title_alignment: MainAxisAlignment) -> Self {
        self.title_alignment = title_alignment;
        self
    }
    /** 以自定义布局替换标题文本。 */
    pub fn title_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.title_content = Some(Rc::new(compose));
        self
    }
    /** 指定导航按钮的图标。 */
    pub fn navigation_icon(mut self, navigation_icon: impl Into<Binding<String>>) -> Self {
        self.navigation = Some(navigation_icon.into());
        self
    }
    /** 响应导航按钮的激活。 */
    pub fn on_navigation(mut self, handler: impl FnMut() + 'static) -> Self {
        self.on_navigation = Some(Rc::new(RefCell::new(handler)));
        self
    }
    /** 配置内容之间的分隔线。 */
    pub fn divider(mut self, show: bool) -> Self {
        self.divider = show;
        self
    }
    /** 有语义标签的次要操作在窄屏收进更多菜单，无需复制业务闭包。 */
    pub fn secondary_action(
        mut self,
        label: impl Into<Binding<String>>,
        icon: impl Into<Binding<String>>,
        handler: impl FnMut(InputSource) + 'static,
    ) -> Self {
        self.secondary.push(SecondaryAction {
            label: label.into(),
            icon: icon.into(),
            action: Rc::new(RefCell::new(handler)),
        });
        self
    }
    /** 设置左侧响应式标题。 */
    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = Some(title.into());
        self
    }

    /** 设置应用栏所占逻辑高度。 */
    pub fn height(mut self, height: f32) -> Self {
        if height.is_finite() && height >= 0.0 {
            self.height = height;
        }
        self
    }

    /** 操作区扣除底边后的净高度，也用于计算方形图标按钮的宽度。 */
    pub fn action_height(&self) -> f32 {
        self.content_height(self.height)
    }

    /** 从应用栏总高度计算操作区的可用高度。 */
    fn content_height(&self, height: f32) -> f32 {
        (height - BOTTOM_EDGE - if self.divider { SEPARATOR } else { 0.0 }).max(0.0)
    }

    /** 设置由 `MinecraftLayout` 处理的停靠边。 */
    pub fn position(mut self, position: MinecraftAppBarPosition) -> Self {
        self.position = position;
        self
    }

    /** 将该栏标记为固定停靠；置于普通容器时按声明顺序排布。 */
    pub fn fixed(mut self, fixed: bool) -> Self {
        self.fixed = fixed;
        self
    }

    /** 设置多条应用栏在同一边的排序。 */
    pub fn order(mut self, order: i32) -> Self {
        self.order = order;
        self
    }

    /** 在标题之前放置导航等前置操作。 */
    pub fn leading_content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.leading = Some(Rc::new(compose));
        self
    }

    /** 在标题之后放置左侧操作。 */
    pub fn left(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.left = Some(Rc::new(compose));
        self
    }

    /** 声明应用栏中央内容。 */
    pub fn content(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(compose));
        self
    }

    /** 声明应用栏右侧操作。 */
    pub fn actions(mut self, compose: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.right = Some(Rc::new(compose));
        self
    }

    /** 设置前置操作区的宽度，默认等于应用栏的可用高度。 */
    pub fn leading_width(mut self, width: f32) -> Self {
        self.leading_width = valid_width(width);
        self
    }

    /** 设置左侧额外操作区宽度，标题独立测量。 */
    pub fn left_width(mut self, width: f32) -> Self {
        self.left_width = valid_width(width);
        self
    }

    /** 设置右侧操作区宽度，默认 84 逻辑像素。 */
    pub fn right_width(mut self, width: f32) -> Self {
        self.right_width = valid_width(width);
        self
    }

    /** 使用应用栏声明的高度创建节点。 */
    pub fn into_node(mut self, id: impl Into<String>, mut layout: Layout) -> Node {
        let height = *layout.height.get_or_insert(self.height);
        self = self.height(height);
        Node::component(id, layout, self)
    }

    /** 判断应用栏是否固定在滚动内容之外。 */
    pub(crate) fn is_fixed(&self) -> bool {
        self.fixed
    }
    /** 获取同一区域内多条应用栏的排列顺序。 */
    pub(crate) fn layout_order(&self) -> i32 {
        self.order
    }
    /** 获取应用栏所在的停靠区域。 */
    pub(crate) fn layout_position(&self) -> MinecraftAppBarPosition {
        self.position
    }

    /** 在自定义内容与默认标题之间选择。 */
    fn title_node(&self, context: &ComponentContext<'_>, height: f32) -> Option<Node> {
        let title = self.title.as_ref()?.get();
        if title.is_empty() {
            return None;
        }
        /* 向上取整并留出误差余量，避免恰好等宽时被单行标签提前截断。 */
        let size = context.font_size(TITLE_SIZE).min(height);
        let metrics = context.inherited::<TextMetrics>();
        let width = TextMetrics::measure_with(metrics.as_deref(), &title, size, f32::INFINITY)
            .width()
            .ceil()
            + 1.0;
        Some(Node::component(
            "title",
            Layout {
                width: Some(width + 2.0 * TITLE_PADDING),
                padding: Some(Insets::new(TITLE_PADDING, 0.0, TITLE_PADDING, 0.0)),
                ..Layout::default()
            },
            BarLabel::new(title.into(), size, height),
        ))
    }
}

impl Component for MinecraftAppBar {
    /** 将应用栏的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        /* 显式高度包含安全区。布局器已将子节点移到内边距内，操作区只占剩余高度。 */
        let layout = context.layout();
        let padding = layout.padding.unwrap_or_default();
        let height = self
            .content_height(layout.height.unwrap_or(self.height) - padding.top - padding.bottom);
        let mut children = Vec::with_capacity(5);
        if let Some(leading) = &self.leading {
            children.push(bar_slot(
                "leading",
                Some(self.leading_width.unwrap_or(height)),
                height,
                0.0,
                Some(leading),
            ));
        } else if let Some(icon) = &self.navigation {
            let mut action = MinecraftAppBarIcon::new().icon(icon.clone());
            if let Some(callback) = self.on_navigation.clone() {
                action = action.on_activate(move |_| (callback.borrow_mut())());
            }
            children.push(action.into_node(
                "navigation",
                Layout::default().with_width(height).with_height(height),
            ));
        }
        let mut title = if let Some(c) = &self.title_content {
            Some(bar_slot("title", None, height, 4., Some(c)))
        } else {
            self.title_node(context, height)
        };
        let align = self.title_alignment;
        let title_index = children.len();
        if align == MainAxisAlignment::Start {
            children.extend(title.take());
        }
        if self.left.is_some() {
            let width = self.left_width.unwrap_or(SIDE_WIDTH);
            children.push(bar_slot(
                "left",
                Some(width),
                height,
                0.0,
                self.left.as_ref(),
            ));
        }
        if align == MainAxisAlignment::Start || self.content.is_some() {
            children.push(bar_slot("center", None, height, 8.0, self.content.as_ref()));
        }
        if !self.secondary.is_empty() {
            let fixed = children
                .iter()
                .filter_map(|n| n.layout().width)
                .sum::<f32>()
                + if self.right.is_some() {
                    self.right_width.unwrap_or(SIDE_WIDTH)
                } else {
                    0.
                };
            let available = context.available_width()
                - fixed
                - if align == MainAxisAlignment::Start {
                    12.
                } else {
                    context.font_size(100.)
                };
            if available >= height * self.secondary.len() as f32 {
                for (index, item) in self.secondary.iter().enumerate() {
                    let handler = item.action.clone();
                    children.push(
                        MinecraftAppBarIcon::new()
                            .icon(item.icon.clone())
                            .tip(item.label.clone())
                            .with_action(handler)
                            .into_node(
                                format!("action:{index}"),
                                Layout::default().with_width(height).with_height(height),
                            ),
                    );
                }
            } else {
                let open = context.state(|| Signal::new(false)).clone();
                let items = self
                    .secondary
                    .iter()
                    .map(|item| {
                        let handler = item.action.clone();
                        MinecraftMenuItem::new(item.label.clone())
                            .icon(item.icon.clone())
                            .on_activate(move |src| (handler.borrow_mut())(src))
                    })
                    .collect();
                let menu = MinecraftMenu::new(open).items(items).trigger(move |open| {
                    MinecraftAppBarIcon::new()
                        .icon("mc-menu")
                        .on_activate(move |_| {
                            open.set(!open.peek());
                        })
                        .into_node(
                            "overflow",
                            Layout::default().with_width(height).with_height(height),
                        )
                });
                children.push(Node::component(
                    "more",
                    Layout::default().with_width(height).with_height(height),
                    menu,
                ));
            }
        }
        if self.right.is_some() {
            let width = self.right_width.unwrap_or(SIDE_WIDTH);
            children.push(bar_slot(
                "right",
                Some(width),
                height,
                0.0,
                self.right.as_ref(),
            ));
        }
        if align != MainAxisAlignment::Start {
            let mut title_layout = Layout {
                justify: align,
                height: Some(height),
                ..Layout::default()
            };
            if align == MainAxisAlignment::Center
                && self.content.is_none()
                && let Some(width) = title.as_ref().and_then(|node| node.layout().width)
            {
                /* 按整条应用栏的中线定位。空间不足时先让出偏移量，保留两端的操作区。 */
                let occupied =
                    |nodes: &[Node]| nodes.iter().filter_map(|n| n.layout().width).sum::<f32>();
                let start = occupied(&children[..title_index]);
                let end = occupied(&children[title_index..]);
                let spare = (context.available_width() - start - end - width).max(0.0);
                let delta = (end + padding.right - start - padding.left).clamp(-spare, spare);
                title_layout.padding = Some(Insets::new(delta.max(0.), 0., (-delta).max(0.), 0.));
            }
            children.insert(
                title_index,
                Node::row(
                    "aligned_title",
                    title_layout,
                    0.,
                    title.into_iter().collect(),
                ),
            );
        }
        /* 槽内按钮的默认高度贴合底边，同时保留独立使用时的默认尺寸。 */
        let content = Node::row("bar", Layout::default(), 0.0, children)
            .with_context(Rc::new(AppBarActionHeight(height)));
        Element::new(AppBarSurface(self.height, self.divider)).with_children(0.0, vec![content])
    }
}

/** 仅接受有限且非负的操作区宽度。 */
fn valid_width(width: f32) -> Option<f32> {
    (width.is_finite() && width >= 0.0).then_some(width)
}

/** 绘制应用栏底色和分隔线。 */
struct AppBarSurface(
    /** 含分隔线的逻辑高度。 */ f32,
    /** 是否额外绘制内侧分隔线。 */ bool,
);

impl ElementExt for AppBarSurface {
    /** 采用调用方设置的应用栏高度。 */
    fn height(&self) -> f32 {
        self.0
    }

    /** 填充应用栏底色并绘制底边及分隔线。 */
    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        let edge = BOTTOM_EDGE.min(bounds.height);
        let height = bounds.height - edge;
        rect(out, bounds.x, bounds.y, bounds.width, height, HEADER_FACE);
        rect(
            out,
            bounds.x,
            bounds.y + height,
            bounds.width,
            edge,
            0xffb1b2b5,
        );
        if !self.1 {
            return;
        }
        let line = SEPARATOR.min(height);
        rect(
            out,
            bounds.x,
            bounds.y + height - line,
            bounds.width,
            line,
            0xffa1a3a5,
        );
    }
}

/** 直接从构造器取值，防止文档按布尔类型猜测默认值。 */
#[cfg(test)]
#[test]
fn documented_default_divider() {
    let control = MinecraftAppBar::new();
    crate::verify_default("MinecraftAppBar.divider", control.divider);
    assert!(!control.divider(false).divider);
}
