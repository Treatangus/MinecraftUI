/*! 列表项的主文本、副标题、图标、选中指示器和激活行为。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Activation, Binding, BorderEdges, BorderFrame, Bounds, Command, Component, ComponentContext,
    CrossAxisAlignment, Element, ElementExt, InputSource, Insets, Label, Layout, MainAxisAlignment,
    Node, NodeOptions, RectFrame, SemanticRole, Signal, Sound, TextMetrics, Visibility,
    VisualState,
};

use crate::design::{composite::CompositeFace, frame::NestedContent};
use crate::minecraft_icon_frame::{IconSelectionTrail, paint_selection_icon_in_set};
use crate::minecraft_list::{
    ListGroup, MinecraftIndicatorPosition, MinecraftListDivider, MinecraftListMode,
    MinecraftListSelectionStyle, MinecraftListStyle,
};
use crate::ore_ui::{Bevel, inset, rect};
use crate::oreui_colors::{DISABLED_EDGE, TEXT};
use crate::oreui_size::{
    BORDER_WIDTH, DEFAULT_ICON_SIZE, LIST_ICON_GAP as ITEM_GAP, LIST_INSET as CONTENT_INSET,
    LIST_ROW_HEIGHT as MIN_HEIGHT, LIST_SUBTITLE_HEIGHT, valid_icon_size,
};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};
use crate::{
    Density, MinecraftCheckbox, MinecraftDivider, MinecraftIcon, MinecraftIconSet, MinecraftRadio,
    MinecraftText,
};

/** 列表项状态指示器的边长。 */
const INDICATOR_SIZE: f32 = 24.0;
/** 副标题相对于主标题的字号比例。 */
const SUBTITLE_SCALE: f32 = 0.85;
/** 紧凑布局中的标签字号。 */
const COMPACT_LABEL_SIZE: f32 = 11.0;
/** 紧凑标签与相邻内容的距离。 */
const COMPACT_LABEL_GAP: f32 = 2.0;

/** 创建列表项中独立挂载的单个内容节点。 */
type ItemContent = Rc<dyn Fn() -> Node>;
/** 让列表的旧选项和新选项共享图标移动轨迹。 */
pub(crate) type SharedIconTrail = Rc<RefCell<IconSelectionTrail>>;

/** 列表项图标的资源组与名称。 */
#[derive(Clone)]
struct Icon {
    /** 当前选用的图标集。 */
    set: MinecraftIconSet,
    /** 供查找或显示使用的名称。 */
    name: Binding<String>,
}

/** 列表项一侧内容及其宽度约束。 */
#[derive(Clone)]
struct ItemSide {
    /** 布局使用的逻辑宽度。 */
    width: f32,
    /** 负责构建内部内容的声明。 */
    content: ItemContent,
}

/** 用稳定值标识的单个列表项，可独立声明或交给列表管理选择。 */
#[derive(Clone)]
pub struct MinecraftListItem {
    /** 标识当前行的稳定业务值。 */
    value: String,
    /** 展示给用户的标签。 */
    label: Binding<String>,
    /** 紧凑导航使用短标题。完整名称仍交给无障碍服务和悬停提示。 */
    short_label: Option<Binding<String>>,
    /** 主标题下方的辅助内容。 */
    subtitle: Binding<String>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 是否接收用户交互。 */
    interactive: bool,
    /** 是否采用紧凑布局。 */
    compact: bool,
    /** 紧凑模式下是否仍显示简短标签。 */
    show_compact_label: bool,
    /** 当前使用的样式。 */
    style: Option<MinecraftListStyle>,
    /** 分隔线的绘制配置。 */
    pub(crate) divider: MinecraftListDivider,
    /** 是否紧随分隔线。 */
    pub(crate) after_divider: bool,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 用于展示的图标资源。 */
    icon: Option<Icon>,
    /** 图标的逻辑边长。 */
    icon_size: Option<f32>,
    /** 图标选择过程中的动画状态。 */
    icon_trail: Option<SharedIconTrail>,
    /** 是否将主图标排到内容末尾。 */
    icon_right: Option<Icon>,
    /** 起始端的自定义节点。 */
    leading_nodes: Option<ItemSide>,
    /** 末尾侧的自定义节点。 */
    trailing_nodes: Option<ItemSide>,
    /** 替换默认标题与描述的节点。 */
    main_nodes: Option<ItemContent>,
    /** 跨越整行宽度的底部内容。 */
    footer_nodes: Option<ItemContent>,
    /** 当前项展开时才显示的子树。 */
    expanded_nodes: Option<ItemContent>,
    /** 当前的展开状态。 */
    expanded: Option<Signal<bool>>,
    /** 首次挂载时的展开状态。 */
    default_expanded: bool,
    /** 一次有效激活调用的处理函数。 */
    on_activate: Option<crate::ActivationHandler>,
    /** 当前条目所属的组及其选择规则。 */
    group: Option<Rc<ListGroup>>,
    /** 影响高度和留白的密度配置。 */
    density: Option<Density>,
}

impl MinecraftListItem {
    /** 图标模式下单行高度，可用于计算正方形条目的首选宽度。 */
    pub const COMPACT_SIDE: f32 = MIN_HEIGHT;

    /** `value` 在同一列表中须唯一，列表重排时据此保留节点身份。 */
    pub fn new(value: impl Into<String>, label: impl Into<Binding<String>>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            short_label: None,
            subtitle: "".into(),
            disabled: false.into(),
            interactive: true,
            compact: false,
            show_compact_label: false,
            style: None,
            divider: MinecraftListDivider::None,
            after_divider: false,
            font_size: 16.0,
            icon: None,
            icon_size: None,
            icon_trail: None,
            icon_right: None,
            leading_nodes: None,
            trailing_nodes: None,
            main_nodes: None,
            footer_nodes: None,
            expanded_nodes: None,
            expanded: None,
            default_expanded: false,
            on_activate: None,
            group: None,
            density: None,
        }
    }

    /** 读取列表项的稳定业务值。 */
    pub(crate) fn value(&self) -> &str {
        &self.value
    }

    /** 解析列表行的背景与边框样式。 */
    pub(crate) fn surface_style(&self, inherited: MinecraftListStyle) -> MinecraftListStyle {
        self.style.unwrap_or(inherited)
    }

    /** 展开侧栏按实际标题、左右子内容和图标计算首选宽度，边框由外层统一计入。 */
    pub(crate) fn navigation_width(
        &self,
        metrics: &TextMetrics,
        font_scale: f32,
        icon_size: f32,
    ) -> f32 {
        let font = self.font_size * font_scale;
        let text_width = |text: &str, size: f32| {
            text.lines()
                .map(|line| metrics.measure(line, size, f32::INFINITY).width().ceil())
                .fold(0.0, f32::max)
        };
        let (subtitle, height) = self.subtitle_and_height();
        let mut width = text_width(&self.label.get(), font)
            .max(text_width(&subtitle, font * SUBTITLE_SCALE))
            .max(2.0 * font);
        /* 右侧操作内容和主内容同排时，主内容至少需要五个全角字的空间。 */
        if self.trailing_nodes.is_some() {
            width = width.max(5.0 * font);
        }
        let icon_side = self.icon_size.unwrap_or(icon_size).min(height);
        let side_width =
            |side_content: &Option<ItemSide>, icon: &Option<Icon>| match (side_content, icon) {
                (Some(side_content), _) => side_content.width.max(0.0) + ITEM_GAP,
                (None, Some(_)) => icon_side + ITEM_GAP,
                (None, None) => 0.0,
            };
        2.0 * CONTENT_INSET
            + side_width(&self.leading_nodes, &self.icon)
            + width
            + side_width(&self.trailing_nodes, &self.icon_right)
    }

    /** 紧凑侧栏的外部布局与实际图文共用行高，避免字号变化后裁剪文字。 */
    pub(crate) fn compact_item_height(
        icon_size: f32,
        font_scale: f32,
        raised: bool,
        show_label: bool,
    ) -> f32 {
        if !show_label {
            return MIN_HEIGHT;
        }
        let padding = Self::compact_padding(raised);
        let caption = Label::new("", COMPACT_LABEL_SIZE * font_scale, TEXT).height();
        (padding.top + icon_size.min(MIN_HEIGHT) + COMPACT_LABEL_GAP + caption + padding.bottom)
            .max(MIN_HEIGHT)
    }

    /** 计算紧凑布局的内容内边距。 */
    fn compact_padding(raised: bool) -> Insets {
        if raised {
            /* 先让出黑框和斜面，再给图文各留 4 像素的上下间距。 */
            let frame = 2.0 * BORDER_WIDTH;
            Insets::new(frame, frame + 4.0, frame, frame + 4.0)
        } else {
            Insets::new(3.0, BORDER_WIDTH, 3.0, BORDER_WIDTH)
        }
    }

    /** 优先使用窄屏简短标签。 */
    pub(crate) fn compact_label(&self) -> Option<Binding<String>> {
        self.uses_compact_icon().then(|| self.label.clone())
    }

    /** 关联列表组的选择、激活和禁用规则。 */
    pub(crate) fn with_group(mut self, group: Rc<ListGroup>) -> Self {
        self.group = Some(group);
        self
    }

    /** 应用侧栏对行布局和标签的覆盖配置。 */
    pub(crate) fn with_sidebar_options(
        mut self,
        trail: Option<SharedIconTrail>,
        show_compact_label: bool,
    ) -> Self {
        self.icon_trail = trail;
        self.show_compact_label = show_compact_label;
        self
    }

    /** 判断紧凑布局能否使用起始端图标。 */
    pub(crate) fn has_enabled_leading_icon(&self) -> bool {
        self.leading_nodes.is_none() && self.icon.is_some() && !self.disabled.get()
    }

    /** 仅替换图标下方的短标题，不更改展开时的标签、语义或提示。 */
    pub fn short_label(mut self, text: impl Into<Binding<String>>) -> Self {
        self.short_label = Some(text.into());
        self
    }

    /** 在内容起始端显示指定图标。 */
    pub fn leading_icon(self, name: impl Into<Binding<String>>) -> Self {
        self.icon(MinecraftIconSet::Normal, name)
    }
    /** 在内容末尾显示指定图标。 */
    pub fn trailing_icon(self, name: impl Into<Binding<String>>) -> Self {
        self.icon_right(MinecraftIconSet::Normal, name)
    }
    /** 设置控件内部的布局密度。 */
    pub fn density(mut self, density: Density) -> Self {
        self.density = Some(density);
        self
    }
    /** 设置列表项的主标题。 */
    pub fn title(mut self, label: impl Into<Binding<String>>) -> Self {
        self.label = label.into();
        self
    }

    /** 单独指定行表面时覆盖列表的默认值。 */
    pub fn style(mut self, style: MinecraftListStyle) -> Self {
        self.style = Some(style);
        self
    }

    /** 设置补充说明文案。 */
    pub fn description(mut self, subtitle: impl Into<Binding<String>>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 仅控制悬浮、按下和焦点视觉反馈。 */
    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    /** 将主图标或左侧内容居中显示；未配置时沿用文字布局。 */
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    /** 左右图标共用该边长，独立声明优先于所属列表或侧栏。 */
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).or(self.icon_size);
        self
    }

    /** 为一个侧边图标创建带宽度约束的内容。 */
    fn icon_side(&self) -> f32 {
        self.icon_size
            .or_else(|| self.group.as_ref().map(|group| group.icon_size))
            .unwrap_or(DEFAULT_ICON_SIZE)
    }

    /** 设置显示的图标。 */
    pub fn icon(mut self, set: MinecraftIconSet, name: impl Into<Binding<String>>) -> Self {
        self.icon = Some(Icon {
            set,
            name: name.into(),
        });
        self
    }

    /** 在列表项末尾显示图标。 */
    pub fn icon_right(mut self, set: MinecraftIconSet, name: impl Into<Binding<String>>) -> Self {
        self.icon_right = Some(Icon {
            set,
            name: name.into(),
        });
        self
    }

    /** 用自定义显示节点替换左侧图标。 */
    pub(crate) fn leading_nodes(
        mut self,
        width: f32,
        content: impl Fn() -> Node + 'static,
    ) -> Self {
        self.leading_nodes = Some(ItemSide {
            width,
            content: Rc::new(content),
        });
        self
    }

    /** 用自定义显示节点替换右侧图标。 */
    pub(crate) fn trailing_nodes(
        mut self,
        width: f32,
        content: impl Fn() -> Node + 'static,
    ) -> Self {
        self.trailing_nodes = Some(ItemSide {
            width,
            content: Rc::new(content),
        });
        self
    }

    /** 替换标题和副标题区域，保留原标签作为整行的无障碍名称。 */
    pub(crate) fn main_nodes(mut self, content: impl Fn() -> Node + 'static) -> Self {
        self.main_nodes = Some(Rc::new(content));
        self
    }

    /** 在图文下方放置通栏内容，适合滑块、进度条等独立控件。 */
    pub(crate) fn footer_nodes(mut self, content: impl Fn() -> Node + 'static) -> Self {
        self.footer_nodes = Some(Rc::new(content));
        self
    }

    /** 将本行作为展开标题。右侧显示方向箭头，子内容独立处理选择和点击。 */
    pub(crate) fn expanded_nodes(mut self, content: impl Fn() -> Node + 'static) -> Self {
        self.expanded_nodes = Some(Rc::new(content));
        self
    }

    /** 设置展开行的初始状态，默认收起。 */
    pub fn default_expanded(mut self, expanded: bool) -> Self {
        self.expanded = None;
        self.default_expanded = expanded;
        self
    }

    /** 双向绑定展开状态。与子列表的选择值相互独立。 */
    pub fn bind_expanded(mut self, expanded: impl Into<Signal<bool>>) -> Self {
        self.expanded = Some(expanded.into());
        self
    }

    /** 处理一次有效激活，回调携带输入来源。 */
    pub fn on_activate(mut self, callback: impl FnMut(InputSource) + 'static) -> Self {
        self.on_activate = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 判断当前项是否使用紧凑图标布局。 */
    fn uses_compact_icon(&self) -> bool {
        self.compact
            && self.expanded_nodes.is_none()
            && (self.leading_nodes.is_some() || self.icon.is_some())
    }

    /** 合并显式密度、父级密度和默认预设。 */
    fn resolved_density(&self) -> Density {
        self.density
            .or_else(|| self.group.as_ref().map(|g| g.density))
            .unwrap_or(Density::Compact)
    }
    /** 取得当前行实际使用的列表样式。 */
    fn resolved_style(&self) -> MinecraftListStyle {
        self.surface_style(self.group.as_ref().map(|g| g.style).unwrap_or_default())
    }
    /** 根据当前样式和密度计算内边距。 */
    fn content_padding(&self) -> Insets {
        if let Some(padding) = self.group.as_ref().and_then(|g| g.item_padding) {
            return padding;
        }
        let (x, y) = match self.resolved_density() {
            Density::Compact => (12., 8.),
            Density::Standard => (16., 10.),
            Density::Comfortable => (20., 12.),
        };
        /* 黑色描边和亮暗斜面各占一层，另行留出空间，避免压到文字和图标。 */
        let frame = if self.resolved_style() == MinecraftListStyle::Raised {
            2. * BORDER_WIDTH
        } else {
            0.
        };
        Insets::new(x + frame, y + frame, x + frame, y + frame)
    }
    /** 测量说明文字及其需要的高度。 */
    fn subtitle_and_height(&self) -> (String, f32) {
        let (single, double) = match self.resolved_density() {
            Density::Compact => (40., 56.),
            Density::Standard => (48., 64.),
            Density::Comfortable => (MIN_HEIGHT, LIST_SUBTITLE_HEIGHT),
        };
        let custom = self.group.as_ref().and_then(|g| g.item_height);
        /* 自定义正文自行决定高度，无需订阅被替换的副标题。 */
        if self.main_nodes.is_none() {
            let subtitle = self.subtitle.get();
            if !subtitle.is_empty() {
                return (subtitle, custom.unwrap_or(double));
            }
        }
        (String::new(), custom.unwrap_or(single))
    }

    /** 组合窄侧栏中的图标和可选简短标签。 */
    fn compact_content(
        &self,
        disabled: bool,
        theme: &MinecraftTheme,
        style: MinecraftListStyle,
    ) -> Node {
        if !self.show_compact_label || self.label.get().trim().is_empty() {
            return self.compact_symbol(disabled, MIN_HEIGHT);
        }
        let padding = Self::compact_padding(style == MinecraftListStyle::Raised);
        let icon = self.compact_symbol(disabled, self.icon_side().min(MIN_HEIGHT));
        let caption = Node::component(
            "caption",
            Layout::default(),
            CompactCaption {
                text: self
                    .short_label
                    .clone()
                    .unwrap_or_else(|| self.label.clone()),
                color: if disabled { DISABLED_EDGE } else { theme.text },
            },
        );
        Node::centered_column(
            "stack",
            Layout {
                min_height: Some(MIN_HEIGHT),
                padding: Some(padding),
                ..Layout::default()
            },
            COMPACT_LABEL_GAP,
            vec![icon, caption],
        )
    }

    /** 生成紧凑模式下的主图标或替代内容。 */
    fn compact_symbol(&self, disabled: bool, height: f32) -> Node {
        let layout = Layout {
            height: Some(height),
            ..Layout::default()
        };
        if let Some(side_content) = &self.leading_nodes {
            /* 两侧弹性列均分子内容以外的空间，保留自定义图标宽度。 */
            return Node::row(
                "contents",
                layout,
                0.0,
                vec![
                    Node::column("start", Layout::default(), 0.0, Vec::new()),
                    side_node("symbol", side_content, height),
                    Node::column("end", Layout::default(), 0.0, Vec::new()),
                ],
            );
        }
        let icon = self.icon.as_ref().expect("紧凑列表项必有主图标或左侧内容");
        item_icon_node(
            "contents",
            layout,
            icon,
            self.icon_side().min(MIN_HEIGHT),
            disabled,
            self.leading_trail(),
        )
    }

    /** 组织主标签、说明和两侧操作区。 */
    fn full_content(
        &self,
        context: &mut ComponentContext<'_>,
        mode: MinecraftListMode,
        selected: bool,
        disabled: bool,
        theme: &MinecraftTheme,
        expanded: Option<bool>,
    ) -> (Vec<Node>, f32, f32) {
        /* 列表负责行内间距，去掉独立选择控件为标签预留的左右内边距。 */
        let indicator_layout = Layout {
            height: Some(INDICATOR_SIZE),
            padding: Some(Insets::default()),
            ..fixed_width(INDICATOR_SIZE)
        };
        let indicator = match mode {
            MinecraftListMode::None => None,
            _ if self
                .group
                .as_ref()
                .is_none_or(|group| !group.show_indicator) =>
            {
                None
            }
            MinecraftListMode::Single => Some(Node::component(
                "indicator",
                indicator_layout,
                MinecraftRadio::indicator(selected, disabled),
            )),
            MinecraftListMode::Multiple => Some(Node::component(
                "indicator",
                indicator_layout,
                MinecraftCheckbox::indicator(selected, disabled),
            )),
        };
        let (subtitle, height) = self.subtitle_and_height();
        let icon_size = self.icon_side().min(height);
        let left = side(
            "left",
            &self.leading_nodes,
            &self.icon,
            icon_size,
            disabled,
            self.leading_trail(),
        );
        let right = if let Some(expanded) = expanded {
            Some(Node::component(
                "chevron",
                fixed_width(DEFAULT_ICON_SIZE),
                ListChevron {
                    expanded,
                    color: if disabled { DISABLED_EDGE } else { theme.text },
                },
            ))
        } else {
            side(
                "right",
                &self.trailing_nodes,
                &self.icon_right,
                icon_size,
                disabled,
                None,
            )
        };
        let side_width = |node: &Option<Node>| {
            node.as_ref()
                .and_then(|node| node.layout().width)
                .unwrap_or_default()
        };
        let end_indicator = self
            .group
            .as_ref()
            .is_some_and(|g| g.indicator_position == MinecraftIndicatorPosition::Trailing);
        let leading =
            usize::from(indicator.is_some() && !end_indicator) + usize::from(left.is_some());
        let leading_width = side_width(&left)
            + if end_indicator {
                0.
            } else {
                side_width(&indicator)
            };
        let padding = self.content_padding();
        let font = context.font_size(self.font_size);
        /* 先收紧装饰间距，保留约五个全角字的正文宽度。普通侧栏行无需额外订阅尺寸。 */
        let narrow = (right.is_some() || indicator.is_some() || self.leading_nodes.is_some())
            && context.available_width()
                < padding.left
                    + padding.right
                    + side_width(&left)
                    + side_width(&indicator)
                    + side_width(&right)
                    + (leading + usize::from(right.is_some())) as f32 * ITEM_GAP
                    + 5.0 * font;
        let ratio = if narrow { 0.5 } else { 1. };
        let inset = padding.left * ratio;
        let gap = ratio
            * (if self.resolved_density() == Density::Compact {
                8.
            } else {
                ITEM_GAP
            });
        let text_start = inset + leading_width + leading as f32 * gap;
        let mut children = Vec::with_capacity(4);
        let mut indicator = indicator;
        if !end_indicator {
            children.extend(indicator.take());
        }
        children.extend(left);
        children.push(self.labels(subtitle, theme, disabled, 2.0 * font));
        /* 将留白应用于整行，包括左右图标和操作区。分隔线另占高度。 */
        let divider = if self.divider != MinecraftListDivider::None {
            2. * BORDER_WIDTH
        } else {
            0.
        };
        let mut layout = Layout {
            margin: Insets::new(
                inset,
                0.0,
                padding.right * ratio,
                if self.footer_nodes.is_none() {
                    divider
                } else {
                    0.
                },
            ),
            padding: Some(Insets::new(0., padding.top, 0., padding.bottom)),
            min_height: Some(height),
            align: CrossAxisAlignment::Center,
            ..Layout::default()
        };
        if self.trailing_nodes.is_some() && expanded.is_none() {
            /* 左侧图文作为整体伸缩。空间不足时操作区换到行尾下方，保留子内容的节点身份。 */
            let primary = Node::row(
                "primary",
                Layout {
                    width: Some(text_start - inset + 5.0 * font),
                    flex_grow: Some(1.0),
                    align: CrossAxisAlignment::Center,
                    ..Layout::default()
                },
                gap,
                children,
            );
            layout.justify = MainAxisAlignment::End;
            layout.wrap = true;
            children = vec![primary];
        }
        children.extend(right);
        children.extend(indicator);
        let mut rows = vec![Node::row("contents", layout, gap, children)];
        if let Some(bottom) = &self.footer_nodes {
            /* 底部内容跨过图标与右侧操作，保留整行两端相同的边距。 */
            rows.push(Node::column(
                "bottom",
                Layout {
                    padding: Some(Insets::new(
                        inset,
                        0.0,
                        padding.right * ratio,
                        padding.bottom + divider,
                    )),
                    ..Layout::default()
                },
                0.0,
                vec![bottom()],
            ));
        }
        (rows, height, text_start)
    }

    /** 为标题与说明创建排版节点。 */
    fn labels(
        &self,
        subtitle: String,
        theme: &MinecraftTheme,
        disabled: bool,
        min_width: f32,
    ) -> Node {
        let layout = Layout {
            min_width: Some(min_width),
            ..Layout::default()
        };
        if let Some(content) = &self.main_nodes {
            return Node::column("custom", layout, 0.0, vec![content()]);
        }
        let mut lines = vec![Node::component(
            "title",
            Layout::default(),
            MinecraftText::new(self.label.clone())
                .font_size(self.font_size)
                .color(if disabled { DISABLED_EDGE } else { theme.text })
                .wrap(true),
        )];
        if !subtitle.is_empty() {
            lines.push(Node::component(
                "subtitle",
                Layout::default(),
                MinecraftText::new(subtitle)
                    .font_size(self.font_size * SUBTITLE_SCALE)
                    .color(if disabled {
                        DISABLED_EDGE
                    } else {
                        theme.text_secondary
                    })
                    .wrap(true),
            ));
        }
        Node::column("labels", layout, 3.0, lines)
    }

    /** 获取主图标选中时使用的动效状态。 */
    fn leading_trail(&self) -> Option<(&SharedIconTrail, &str)> {
        self.icon_trail
            .as_ref()
            .map(|trail| (trail, self.value.as_str()))
    }
}

impl Component for MinecraftListItem {
    /** 将列表项的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let Some(side_content) = &self.expanded_nodes else {
            return self.render_row(context, None);
        };
        let expanded = self
            .expanded
            .clone()
            .unwrap_or_else(|| context.state(|| Signal::new(self.default_expanded)).clone());
        let open = expanded.get();
        let mut header = self.clone();
        if open && self.resolved_style() == MinecraftListStyle::Flat {
            header.divider = self
                .group
                .as_ref()
                .map_or(MinecraftListDivider::Full, |g| g.divider);
        }
        let mut rows = vec![Node::component(
            "header",
            Layout::default(),
            ListHeader {
                item: header,
                expanded,
            },
        )];
        /* 收起时保留已挂载子项的局部选择，同时让它们退出布局、焦点和无障碍树。 */
        let density = self.resolved_density();
        let inset = if context.available_width() < 240. {
            0.
        } else {
            self.content_padding().left
        };
        let body = Node::column(
            "body",
            Layout {
                padding: Some(Insets::new(inset, 0., 0., 0.)),
                ..Layout::default()
            },
            0.,
            vec![side_content()],
        )
        .with_context(Rc::new(NestedContent))
        .with_options(NodeOptions {
            visibility: Some(
                if open {
                    Visibility::Visible
                } else {
                    Visibility::Collapsed
                }
                .into(),
            ),
            ..Default::default()
        });
        rows.push(body);
        /* 标题与选项之间的线归标题所有，相邻下一行的分隔线跟随整个展开区域。 */
        if open && self.divider != MinecraftListDivider::None {
            let theme = context.inherited::<MinecraftTheme>();
            let theme = theme.as_deref().unwrap_or(&ORE_COLORS);
            let start = if self.divider == MinecraftListDivider::Inset {
                self.content_padding().left
                    + self.leading_nodes.as_ref().map_or_else(
                        || {
                            if self.icon.is_some() {
                                self.icon_side() + ITEM_GAP
                            } else {
                                0.
                            }
                        },
                        |side_content| side_content.width + ITEM_GAP,
                    )
            } else {
                0.
            };
            for (id, color) in [("dark", theme.group_dark), ("light", theme.group_light)] {
                rows.push(MinecraftDivider::new().color(color).into_node(
                    id,
                    Layout {
                        margin: Insets::new(start, 0., 0., 0.),
                        ..Layout::default()
                    },
                ));
            }
        }
        let content =
            Node::column("row", Layout::default(), 0., rows).with_context(Rc::new(density));
        let element = Element::new(CompositeFace {
            hover: None,
            frame: None,
        })
        .with_children(0., vec![content]);
        if self.is_disabled() {
            element.with_activation(Activation::button(true.into(), |_| None))
        } else {
            element
        }
    }
}

/** 列表中不参与普通选择的标题行。 */
struct ListHeader {
    /** 当前展示的数据条目。 */
    item: MinecraftListItem,
    /** 当前的展开状态。 */
    expanded: Signal<bool>,
}

impl Component for ListHeader {
    /** 为列表标题行传入所属分组的展开状态。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        self.item.render_row(context, Some(self.expanded.clone()))
    }
}

impl MinecraftListItem {
    /** 合并行本身和所属列表的禁用状态。 */
    fn is_disabled(&self) -> bool {
        self.disabled.get() || self.group.as_ref().is_some_and(|g| g.disabled.get())
    }

    /** 根据当前宽度和样式构建列表项。 */
    fn render_row(
        &self,
        context: &mut ComponentContext<'_>,
        expanded: Option<Signal<bool>>,
    ) -> Element {
        let theme = context.inherited::<MinecraftTheme>();
        let colors = theme.as_deref().unwrap_or(&ORE_COLORS);
        let disabled = self.is_disabled();
        let selectable = self.group.as_ref().filter(|_| expanded.is_none());
        let selected = selectable.is_some_and(|group| group.selected(&self.value));
        let mode = selectable.map_or(MinecraftListMode::None, |group| group.mode);
        let style = self.resolved_style();
        let (content, height, text_start) = if self.uses_compact_icon() {
            (
                vec![self.compact_content(disabled, colors, style)],
                MIN_HEIGHT,
                0.0,
            )
        } else {
            self.full_content(
                context,
                mode,
                selected,
                disabled,
                colors,
                expanded.as_ref().map(Signal::get),
            )
        };
        let element = Element::new(RowSurface {
            theme,
            style,
            divider: self.divider,
            after_divider: self.after_divider,
            text_start,
            height,
            selected,
            disabled,
            interactive: self.interactive,
            selection_style: self
                .group
                .as_ref()
                .map_or(MinecraftListSelectionStyle::Outline, |group| {
                    group.selection_style
                }),
        })
        .with_children(0.0, content)
        .with_accessibility_label(self.label.clone());
        /* 禁用的独立行也要把禁用状态传给子树内的输入控件。 */
        if !disabled && self.group.is_none() && self.on_activate.is_none() && expanded.is_none() {
            return element;
        }
        let element = match (&expanded, mode) {
            (Some(state), _) => element.with_accessibility_checked(Some(state.get())),
            (_, MinecraftListMode::None) => element,
            _ => element.with_accessibility_checked(Some(selected)),
        };
        let role = match mode {
            MinecraftListMode::None => SemanticRole::Button,
            MinecraftListMode::Single => SemanticRole::Radio,
            MinecraftListMode::Multiple => SemanticRole::Checkbox,
        };
        let value = self.value.clone();
        let group = self.group.clone();
        let own_disabled = self.disabled.clone();
        let group_disabled = group.as_ref().map(|group| group.disabled.clone());
        let disabled = Binding::derive(move || {
            own_disabled.get() || group_disabled.as_ref().is_some_and(Binding::get)
        });
        let on_activate = self.on_activate.clone();
        element.with_activation(Activation::new(role, disabled, move |source| {
            /* 列表先提交状态，行回调读取到的是本次激活产生的新选择。 */
            if let Some(open) = &expanded {
                open.set(!open.peek());
            } else if let Some(group) = &group {
                group.activate(&value, source);
            }
            if let Some(callback) = &on_activate {
                (callback.borrow_mut())(source);
            }
            Some(Sound::Click)
        }))
    }
}

/** 绘制可展开条目的箭头。 */
struct ListChevron {
    /** 当前的展开状态。 */
    expanded: bool,
    /** 前景或表面的颜色覆盖值。 */
    color: u32,
}

impl Component for ListChevron {
    /** 结合展开状态设置列表箭头的外观。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(Self {
            expanded: self.expanded,
            color: self.color,
        })
    }
}

impl ElementExt for ListChevron {
    /** 为展开箭头预留标准图标高度。 */
    fn height(&self) -> f32 {
        DEFAULT_ICON_SIZE
    }

    /** 绘制指向当前展开方向的箭头。 */
    fn paint(&self, b: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        crate::minecraft_expansion_panel::paint_chevron(
            out,
            (b.x + b.width * 0.5, b.y + b.height * 0.5),
            if self.expanded { 1. } else { 0. },
            self.color,
        );
    }
}

/** 在紧凑布局中显示简短的图标标签。 */
struct CompactCaption {
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 前景或表面的颜色覆盖值。 */
    color: u32,
}

impl Component for CompactCaption {
    /** 生成紧凑列表项使用的小号标签。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        Label::new(
            self.text.clone(),
            context.font_size(COMPACT_LABEL_SIZE),
            self.color,
        )
        .centered()
        .into()
    }
}

/** 决定列表项一侧使用自定义内容还是图标。 */
fn side(
    id: &str,
    side_content: &Option<ItemSide>,
    icon: &Option<Icon>,
    icon_size: f32,
    disabled: bool,
    trail: Option<(&SharedIconTrail, &str)>,
) -> Option<Node> {
    if let Some(side_content) = side_content {
        return Some(side_node(id, side_content, 0.));
    }
    icon.as_ref().map(|icon| {
        item_icon_node(
            id,
            Layout {
                height: Some(icon_size),
                ..fixed_width(icon_size)
            },
            icon,
            icon_size,
            disabled,
            trail,
        )
    })
}

/** 将单侧内容放入对应的布局区域。 */
fn side_node(id: &str, side_content: &ItemSide, height: f32) -> Node {
    Node::centered_column(
        id,
        Layout {
            min_height: Some(height),
            ..fixed_width(side_content.width)
        },
        0.0,
        vec![(side_content.content)()],
    )
}

/** 构建采用列表项状态和图标尺寸的图标节点。 */
fn item_icon_node(
    id: &str,
    layout: Layout,
    icon: &Icon,
    icon_size: f32,
    disabled: bool,
    trail: Option<(&SharedIconTrail, &str)>,
) -> Node {
    if let Some((trail, key)) = trail.filter(|_| !disabled) {
        return Node::component(
            id,
            layout,
            AnimatedItemIcon {
                icon: icon.clone(),
                size: icon_size,
                trail: trail.clone(),
                key: key.into(),
            },
        );
    }
    let icon = MinecraftIcon::new(icon.set, icon.name.clone())
        .size(icon_size)
        .color(if disabled { DISABLED_EDGE } else { TEXT });
    Node::component(id, layout, icon)
}

/** 将选中状态转换为图标动效。 */
struct AnimatedItemIcon {
    /** 用于展示的图标资源。 */
    icon: Icon,
    /** 图标的逻辑尺寸。 */
    size: f32,
    /** 图标切换时沿用的轨迹状态。 */
    trail: SharedIconTrail,
    /** 用于关联数据的业务键。 */
    key: Rc<str>,
}

impl Component for AnimatedItemIcon {
    /** 将列表项的图标集和尺寸传入动画元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(AnimatedIconFace {
            set: self.icon.set,
            size: self.size,
            name: self.icon.name.get(),
            trail: self.trail.clone(),
            key: self.key.clone(),
        })
    }
}

/** 绘制当前图标和切换轨迹。 */
struct AnimatedIconFace {
    /** 当前选用的图标集。 */
    set: MinecraftIconSet,
    /** 图标的逻辑尺寸。 */
    size: f32,
    /** 供查找或显示使用的名称。 */
    name: String,
    /** 图标切换时沿用的轨迹状态。 */
    trail: SharedIconTrail,
    /** 用于关联数据的业务键。 */
    key: Rc<str>,
}

impl ElementExt for AnimatedIconFace {
    /** 使用列表图标配置的高度。 */
    fn height(&self) -> f32 {
        self.size
    }

    /** 按选择进度绘制列表项图标动画。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let available = padding.unwrap_or_default().apply(bounds);
        let side = self.size.min(available.width).min(available.height);
        if side <= 0.0 {
            return;
        }
        let side_content = Bounds {
            x: available.x + (available.width - side) * 0.5,
            y: available.y + (available.height - side) * 0.5,
            width: side,
            height: side,
        };
        paint_selection_icon_in_set(
            out,
            side_content,
            self.set,
            &self.name,
            TEXT,
            &self.trail.borrow(),
            &self.key,
        );
    }
}

/** 创建宽度不小于零的固定宽度布局。 */
fn fixed_width(width: f32) -> Layout {
    Layout {
        width: Some(width.max(0.0)),
        ..Layout::default()
    }
}

/** 绘制列表行的背景、悬停和选择状态。 */
struct RowSurface {
    /** 当前子树继承的主题颜色。 */
    theme: Option<Rc<MinecraftTheme>>,
    /** 当前使用的样式。 */
    style: MinecraftListStyle,
    /** 分隔线的绘制配置。 */
    divider: MinecraftListDivider,
    /** 是否紧随分隔线。 */
    after_divider: bool,
    /** 文字内容的起始横坐标。 */
    text_start: f32,
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
    /** 当前选中状态。 */
    selected: bool,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: bool,
    /** 是否接收用户交互。 */
    interactive: bool,
    /** 选中项的标记方式。 */
    selection_style: MinecraftListSelectionStyle,
}

impl ElementExt for RowSurface {
    /** 提供参与相邻边框合并的边缘信息。 */
    fn border_frame(&self) -> Option<BorderFrame> {
        /* 平面行只绘制分隔线和选中提示，这些线条不参与外框合并。 */
        if self.style == MinecraftListStyle::Flat {
            return None;
        }
        let theme = self.theme.as_deref().unwrap_or(&ORE_COLORS);
        Some(BorderFrame::new(self.border_color(theme), BorderEdges::ALL).explicit())
    }

    /** 判断当前交互状态是否允许子控件处理输入。 */
    fn allows_child_input(&self) -> bool {
        true
    }

    /** 从列表行配置读取表面高度。 */
    fn height(&self) -> f32 {
        self.height
    }

    /** 绘制行背景和相邻内容之间的分隔线。 */
    fn paint(&self, bounds: Bounds, _: Option<Insets>, state: VisualState, out: &mut Vec<Command>) {
        let hovered = !self.disabled && self.interactive && (state.hovered || state.focused);
        let pressed = hovered && state.press > 0.0;
        let selected = self.selected && !self.disabled;
        let theme = self.theme.as_deref().unwrap_or(&ORE_COLORS);
        let flat = self.style == MinecraftListStyle::Flat;
        let fill = selected && self.selection_style == MinecraftListSelectionStyle::Fill;
        let accent = selected && self.selection_style == MinecraftListSelectionStyle::LeadingAccent;
        let outline = selected && self.selection_style == MinecraftListSelectionStyle::Outline
            || (hovered && state.focused && !fill && !accent);
        let edge = BORDER_WIDTH
            .min(bounds.width * 0.5)
            .min(bounds.height * 0.5);
        /* 分隔线由上方行独占，背景、焦点和选中标记共用扣除分隔线后的边界。 */
        let divided = flat && self.divider != MinecraftListDivider::None;
        let bounds = if divided {
            self.paint_divider(out, bounds, edge, theme);
            Bounds {
                height: (bounds.height - 2.0 * edge).max(0.0),
                ..bounds
            }
        } else {
            bounds
        };
        if flat {
            /* 普通行共用底色，选中和悬停分别使用主题中的两档亮度。 */
            if (selected && self.selection_style != MinecraftListSelectionStyle::IndicatorOnly)
                || hovered
            {
                let color = if pressed {
                    theme.surface_pressed
                } else if hovered {
                    theme.surface_light
                } else {
                    theme.surface_selected
                };
                rect(out, bounds.x, bounds.y, bounds.width, bounds.height, color);
            }
        } else {
            let palette = self.raised_palette(
                theme,
                pressed,
                hovered,
                selected && self.selection_style != MinecraftListSelectionStyle::IndicatorOnly,
                fill,
            );
            let border = if outline || hovered {
                theme.text
            } else {
                theme.border
            };
            RectFrame::paint_framed_edges(
                out,
                bounds,
                [palette.face, palette.light, palette.shade],
                border,
                (0.0, theme.shadow),
                state.frame_edges(self.border_color(theme), border),
            );
        }

        if flat && fill {
            /* 分组标题或前一项已经绘制分隔线时，复用该边界。 */
            if !self.after_divider {
                rect(
                    out,
                    bounds.x,
                    bounds.y,
                    bounds.width,
                    edge,
                    theme.group_dark,
                );
            }
            if !divided {
                rect(
                    out,
                    bounds.x,
                    bounds.y + bounds.height - edge,
                    bounds.width,
                    edge,
                    theme.divider_light,
                );
            }
        }
        if accent {
            let inner = if flat { bounds } else { inset(bounds, edge) };
            rect(
                out,
                inner.x,
                inner.y,
                (2.0 * edge).min(inner.width),
                inner.height,
                theme.primary,
            );
        }
        if flat && outline {
            rect(out, bounds.x, bounds.y, bounds.width, edge, theme.text);
            rect(
                out,
                bounds.x,
                bounds.y + bounds.height - edge,
                bounds.width,
                edge,
                theme.text,
            );
            rect(out, bounds.x, bounds.y, edge, bounds.height, theme.text);
            rect(
                out,
                bounds.x + bounds.width - edge,
                bounds.y,
                edge,
                bounds.height,
                theme.text,
            );
        }
    }
}

impl RowSurface {
    /** 选择当前交互状态对应的边缘颜色。 */
    fn border_color(&self, theme: &MinecraftTheme) -> u32 {
        if self.selected
            && !self.disabled
            && self.selection_style == MinecraftListSelectionStyle::Outline
        {
            theme.text
        } else {
            theme.border
        }
    }

    /** 在相邻列表项之间绘制分隔线。 */
    fn paint_divider(
        &self,
        out: &mut Vec<Command>,
        bounds: Bounds,
        edge: f32,
        theme: &MinecraftTheme,
    ) {
        let start = if self.divider == MinecraftListDivider::Inset {
            self.text_start
        } else {
            0.0
        };
        let x = bounds.x + start;
        let width = bounds.width - start;
        let bottom = bounds.y + bounds.height;
        rect(out, x, bottom - 2.0 * edge, width, edge, theme.group_dark);
        rect(out, x, bottom - edge, width, edge, theme.group_light);
    }

    /** 计算立体列表项的明暗表面颜色。 */
    fn raised_palette(
        &self,
        theme: &MinecraftTheme,
        pressed: bool,
        hovered: bool,
        selected: bool,
        fill: bool,
    ) -> Bevel {
        if self.disabled {
            Bevel::flat(theme.surface)
        } else if pressed {
            Bevel {
                face: theme.surface_pressed,
                light: theme.border,
                shade: theme.surface,
            }
        } else if fill {
            Bevel::highlighted(
                if hovered {
                    theme.primary_hover
                } else {
                    theme.primary
                },
                20,
                10,
            )
        } else if hovered {
            Bevel::highlighted(theme.surface_light, 15, 4)
        } else {
            Bevel {
                face: if selected {
                    theme.surface_selected
                } else {
                    theme.surface
                },
                light: theme.surface_light,
                shade: theme.surface_pressed,
            }
        }
    }
}
