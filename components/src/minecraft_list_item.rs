//! 列表项的主文本、副标题、图标、选中指示器和激活行为。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Activation, Binding, BorderEdges, BorderFrame, Bounds, Command, Component, ComponentContext,
    CrossAxisAlignment, Element, ElementExt, InputSource, Insets, Label, Layout, MainAxisAlignment,
    Node, RectFrame, SemanticRole, Sound, TextMetrics, VisualState,
};

use crate::minecraft_icon_frame::{IconSelectionTrail, paint_selection_icon_in_set};
use crate::minecraft_list::{
    ListGroup, MinecraftListDivider, MinecraftListMode, MinecraftListSelectionStyle,
    MinecraftListStyle,
};
use crate::ore_ui::{Bevel, inset, rect};
use crate::oreui_colors::{DISABLED_EDGE, TEXT};
use crate::oreui_size::{
    BORDER_WIDTH, DEFAULT_ICON_SIZE, LIST_ICON_GAP as ITEM_GAP, LIST_INSET as CONTENT_INSET,
    LIST_ROW_HEIGHT as MIN_HEIGHT, LIST_SUBTITLE_HEIGHT, valid_icon_size,
};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};
use crate::{MinecraftCheckbox, MinecraftIcon, MinecraftIconSet, MinecraftRadio, MinecraftText};

const INDICATOR_SIZE: f32 = 24.0;
const SUBTITLE_SCALE: f32 = 0.85;
const COMPACT_LABEL_SIZE: f32 = 11.0;
const COMPACT_LABEL_GAP: f32 = 2.0;

type ClickHandler = Rc<RefCell<dyn FnMut(InputSource)>>;
type SlotContent = Rc<dyn Fn() -> Node>;
pub(crate) type SharedIconTrail = Rc<RefCell<IconSelectionTrail>>;

#[derive(Clone)]
struct Icon {
    set: MinecraftIconSet,
    name: Binding<String>,
}

#[derive(Clone)]
struct Slot {
    width: f32,
    content: SlotContent,
}

/// 用稳定值标识的单个列表项，可独立声明或交给列表管理选择。
#[derive(Clone)]
pub struct MinecraftListItem {
    value: String,
    label: Binding<String>,
    subtitle: Binding<String>,
    disabled: Binding<bool>,
    interactive: bool,
    compact: bool,
    show_compact_label: bool,
    style: Option<MinecraftListStyle>,
    pub(crate) divider: MinecraftListDivider,
    pub(crate) after_divider: bool,
    font_size: f32,
    icon: Option<Icon>,
    icon_size: Option<f32>,
    icon_trail: Option<SharedIconTrail>,
    icon_right: Option<Icon>,
    left_slot: Option<Slot>,
    right_slot: Option<Slot>,
    content_slot: Option<SlotContent>,
    bottom_slot: Option<SlotContent>,
    on_click: Option<ClickHandler>,
    group: Option<Rc<ListGroup>>,
}

impl MinecraftListItem {
    /// 图标模式下单行高度，可用于计算正方形条目的首选宽度。
    pub const COMPACT_SIDE: f32 = MIN_HEIGHT;

    /// `value` 在同一列表中须唯一，列表重排时据此保留节点身份。
    pub fn new(value: impl Into<String>, label: impl Into<Binding<String>>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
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
            left_slot: None,
            right_slot: None,
            content_slot: None,
            bottom_slot: None,
            on_click: None,
            group: None,
        }
    }

    pub(crate) fn value(&self) -> &str {
        &self.value
    }

    pub(crate) fn surface_style(&self, inherited: MinecraftListStyle) -> MinecraftListStyle {
        self.style.unwrap_or(inherited)
    }

    /// 展开侧栏按实际标题、左右插槽和图标计算首选宽度，边框由外层统一计入。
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
        // 右侧操作插槽和主内容同排时，主内容至少需要五个全角字的空间。
        if self.right_slot.is_some() {
            width = width.max(5.0 * font);
        }
        let icon_side = self.icon_size.unwrap_or(icon_size).min(height);
        let side_width = |slot: &Option<Slot>, icon: &Option<Icon>| match (slot, icon) {
            (Some(slot), _) => slot.width.max(0.0) + ITEM_GAP,
            (None, Some(_)) => icon_side + ITEM_GAP,
            (None, None) => 0.0,
        };
        2.0 * CONTENT_INSET
            + side_width(&self.left_slot, &self.icon)
            + width
            + side_width(&self.right_slot, &self.icon_right)
    }

    /// 紧凑侧栏的外部布局与实际图文共用行高，避免字号变化后裁剪文字。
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

    fn compact_padding(raised: bool) -> Insets {
        if raised {
            // 先让出黑框和斜面，再给图文各留 4 像素的上下间距。
            let frame = 2.0 * BORDER_WIDTH;
            Insets::new(frame, frame + 4.0, frame, frame + 4.0)
        } else {
            Insets::new(3.0, BORDER_WIDTH, 3.0, BORDER_WIDTH)
        }
    }

    pub(crate) fn compact_label(&self) -> Option<Binding<String>> {
        self.uses_compact_icon().then(|| self.label.clone())
    }

    pub(crate) fn with_group(mut self, group: Rc<ListGroup>) -> Self {
        self.group = Some(group);
        self
    }

    pub(crate) fn with_sidebar_options(
        mut self,
        trail: Option<SharedIconTrail>,
        show_compact_label: bool,
    ) -> Self {
        self.icon_trail = trail;
        self.show_compact_label = show_compact_label;
        self
    }

    pub(crate) fn has_enabled_leading_icon(&self) -> bool {
        self.left_slot.is_none() && self.icon.is_some() && !self.disabled.get()
    }

    pub fn label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.label = label.into();
        self
    }

    /// 单独指定行表面时覆盖列表的默认值。
    pub fn style(mut self, style: MinecraftListStyle) -> Self {
        self.style = Some(style);
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<Binding<String>>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// 仅控制悬浮、按下和焦点视觉反馈。
    pub fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    /// 将主图标或左侧插槽居中显示；未配置时沿用文字布局。
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    /// 左右图标共用该边长，独立声明优先于所属列表或侧栏。
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).or(self.icon_size);
        self
    }

    fn icon_side(&self) -> f32 {
        self.icon_size
            .or_else(|| self.group.as_ref().map(|group| group.icon_size))
            .unwrap_or(DEFAULT_ICON_SIZE)
    }

    pub fn icon(mut self, set: MinecraftIconSet, name: impl Into<Binding<String>>) -> Self {
        self.icon = Some(Icon {
            set,
            name: name.into(),
        });
        self
    }

    pub fn icon_right(mut self, set: MinecraftIconSet, name: impl Into<Binding<String>>) -> Self {
        self.icon_right = Some(Icon {
            set,
            name: name.into(),
        });
        self
    }

    /// 用自定义显示节点替换左侧图标。
    pub fn left_slot(mut self, width: f32, content: impl Fn() -> Node + 'static) -> Self {
        self.left_slot = Some(Slot {
            width,
            content: Rc::new(content),
        });
        self
    }

    /// 用自定义显示节点替换右侧图标。
    pub fn right_slot(mut self, width: f32, content: impl Fn() -> Node + 'static) -> Self {
        self.right_slot = Some(Slot {
            width,
            content: Rc::new(content),
        });
        self
    }

    /// 替换标题和副标题区域，保留原标签作为整行的无障碍名称。
    pub fn content_slot(mut self, content: impl Fn() -> Node + 'static) -> Self {
        self.content_slot = Some(Rc::new(content));
        self
    }

    /// 在图文下方放置通栏内容，适合滑块、进度条等独立控件。
    pub fn bottom_slot(mut self, content: impl Fn() -> Node + 'static) -> Self {
        self.bottom_slot = Some(Rc::new(content));
        self
    }

    pub fn on_click(mut self, callback: impl FnMut(InputSource) + 'static) -> Self {
        self.on_click = Some(Rc::new(RefCell::new(callback)));
        self
    }

    fn uses_compact_icon(&self) -> bool {
        self.compact && (self.left_slot.is_some() || self.icon.is_some())
    }

    fn subtitle_and_height(&self) -> (String, f32) {
        // 自定义正文自行决定高度，无需订阅被替换的副标题。
        if self.content_slot.is_none() {
            let subtitle = self.subtitle.get();
            if !subtitle.is_empty() {
                return (subtitle, LIST_SUBTITLE_HEIGHT);
            }
        }
        (String::new(), MIN_HEIGHT)
    }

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
                text: self.label.clone(),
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

    fn compact_symbol(&self, disabled: bool, height: f32) -> Node {
        let layout = Layout {
            height: Some(height),
            ..Layout::default()
        };
        if let Some(slot) = &self.left_slot {
            // 两侧弹性列均分插槽以外的空间，保留自定义图标宽度。
            return Node::row(
                "contents",
                layout,
                0.0,
                vec![
                    Node::column("start", Layout::default(), 0.0, Vec::new()),
                    slot_node("symbol", slot, height),
                    Node::column("end", Layout::default(), 0.0, Vec::new()),
                ],
            );
        }
        let icon = self.icon.as_ref().expect("紧凑列表项必有主图标或左侧插槽");
        item_icon_node(
            "contents",
            layout,
            icon,
            self.icon_side().min(MIN_HEIGHT),
            disabled,
            self.leading_trail(),
        )
    }

    fn full_content(
        &self,
        cx: &mut ComponentContext<'_>,
        mode: MinecraftListMode,
        selected: bool,
        disabled: bool,
        theme: &MinecraftTheme,
    ) -> (Vec<Node>, f32, f32) {
        // 列表负责行内间距，去掉独立选择控件为标签预留的左右内边距。
        let indicator_layout = Layout {
            height: Some(INDICATOR_SIZE),
            padding: Some(Insets::default()),
            ..fixed_width(INDICATOR_SIZE)
        };
        let indicator = match mode {
            MinecraftListMode::Single
                if self.group.as_ref().is_some_and(|group| group.show_radio) =>
            {
                Some(Node::component(
                    "indicator",
                    indicator_layout,
                    MinecraftRadio::indicator(selected, disabled),
                ))
            }
            MinecraftListMode::Multiple => Some(Node::component(
                "indicator",
                indicator_layout,
                MinecraftCheckbox::indicator(selected, disabled),
            )),
            _ => None,
        };
        let (subtitle, height) = self.subtitle_and_height();
        let icon_size = self.icon_side().min(height);
        let left = side(
            "left",
            &self.left_slot,
            &self.icon,
            icon_size,
            height,
            disabled,
            self.leading_trail(),
        );
        let right = side(
            "right",
            &self.right_slot,
            &self.icon_right,
            icon_size,
            height,
            disabled,
            None,
        );
        let side_width = |node: &Option<Node>| {
            node.as_ref()
                .and_then(|node| node.layout().width)
                .unwrap_or_default()
        };
        let leading = usize::from(indicator.is_some()) + usize::from(left.is_some());
        let leading_width = side_width(&left) + side_width(&indicator);
        let font = cx.font_size(self.font_size);
        // 先收紧装饰间距，保留约五个全角字的正文宽度。普通侧栏行无需额外订阅尺寸。
        let narrow = (right.is_some() || indicator.is_some() || self.left_slot.is_some())
            && cx.available_width()
                < 2.0 * CONTENT_INSET
                    + leading_width
                    + side_width(&right)
                    + (leading + usize::from(right.is_some())) as f32 * ITEM_GAP
                    + 5.0 * font;
        let (inset, gap) = if narrow {
            (CONTENT_INSET * 0.5, ITEM_GAP * 0.5)
        } else {
            (CONTENT_INSET, ITEM_GAP)
        };
        let text_start = inset + leading_width + leading as f32 * gap;
        let mut children = Vec::with_capacity(4);
        children.extend(indicator);
        children.extend(left);
        children.push(self.labels(subtitle, theme, disabled, 2.0 * font));
        let mut layout = Layout {
            margin: Insets::new(inset, 0.0, inset, 0.0),
            min_height: Some(height),
            align: CrossAxisAlignment::Center,
            ..Layout::default()
        };
        if self.right_slot.is_some() {
            // 左侧图文作为整体伸缩。空间不足时操作区换到行尾下方，保留插槽的节点身份。
            let primary = Node::row(
                "primary",
                Layout {
                    width: Some(text_start - inset + 5.0 * font),
                    flex_grow: Some(1.0),
                    min_height: Some(height),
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
        let mut rows = vec![Node::row("contents", layout, gap, children)];
        if let Some(bottom) = &self.bottom_slot {
            // 底部插槽跨过图标与右侧操作，保留整行两端相同的边距。
            rows.push(Node::column(
                "bottom",
                Layout {
                    padding: Some(Insets::new(inset, 0.0, inset, 10.0)),
                    ..Layout::default()
                },
                0.0,
                vec![bottom()],
            ));
        }
        (rows, height, text_start)
    }

    fn labels(
        &self,
        subtitle: String,
        theme: &MinecraftTheme,
        disabled: bool,
        min_width: f32,
    ) -> Node {
        let layout = Layout {
            min_width: Some(min_width),
            padding: Some(Insets::new(0.0, 9.0, 0.0, 9.0)),
            ..Layout::default()
        };
        if let Some(content) = &self.content_slot {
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

    fn leading_trail(&self) -> Option<(&SharedIconTrail, &str)> {
        self.icon_trail
            .as_ref()
            .map(|trail| (trail, self.value.as_str()))
    }
}

impl Component for MinecraftListItem {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let theme = cx.inherited::<MinecraftTheme>();
        let colors = theme.as_deref().unwrap_or(&ORE_COLORS);
        let disabled = self.disabled.get()
            || self
                .group
                .as_ref()
                .is_some_and(|group| group.disabled.get());
        let selected = self
            .group
            .as_ref()
            .is_some_and(|group| group.selected(&self.value));
        let mode = self
            .group
            .as_ref()
            .map_or(MinecraftListMode::None, |group| group.mode);
        let style = self.surface_style(
            self.group
                .as_ref()
                .map(|group| group.style)
                .unwrap_or_default(),
        );
        let (content, height, text_start) = if self.uses_compact_icon() {
            (
                vec![self.compact_content(disabled, colors, style)],
                MIN_HEIGHT,
                0.0,
            )
        } else {
            self.full_content(cx, mode, selected, disabled, colors)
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
        // 禁用的独立行也要把禁用状态传给插槽内的输入控件。
        if !disabled && self.group.is_none() && self.on_click.is_none() {
            return element;
        }
        let element = match mode {
            MinecraftListMode::None => element,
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
        let on_click = self.on_click.clone();
        element.with_activation(Activation::new(role, disabled, move |source| {
            // 列表先提交状态，行回调读取到的是本次激活产生的新选择。
            if let Some(group) = &group {
                group.activate(&value, source);
            }
            if let Some(callback) = &on_click {
                (callback.borrow_mut())(source);
            }
            Some(Sound::Click)
        }))
    }
}

struct CompactCaption {
    text: Binding<String>,
    color: u32,
}

impl Component for CompactCaption {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        Label::new(
            self.text.clone(),
            cx.font_size(COMPACT_LABEL_SIZE),
            self.color,
        )
        .centered()
        .into()
    }
}

fn side(
    id: &str,
    slot: &Option<Slot>,
    icon: &Option<Icon>,
    icon_size: f32,
    height: f32,
    disabled: bool,
    trail: Option<(&SharedIconTrail, &str)>,
) -> Option<Node> {
    if let Some(slot) = slot {
        return Some(slot_node(id, slot, MIN_HEIGHT));
    }
    icon.as_ref().map(|icon| {
        item_icon_node(
            id,
            Layout {
                height: Some(height),
                ..fixed_width(icon_size)
            },
            icon,
            icon_size,
            disabled,
            trail,
        )
    })
}

fn slot_node(id: &str, slot: &Slot, height: f32) -> Node {
    Node::centered_column(
        id,
        Layout {
            min_height: Some(height),
            ..fixed_width(slot.width)
        },
        0.0,
        vec![(slot.content)()],
    )
}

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

struct AnimatedItemIcon {
    icon: Icon,
    size: f32,
    trail: SharedIconTrail,
    key: Rc<str>,
}

impl Component for AnimatedItemIcon {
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

struct AnimatedIconFace {
    set: MinecraftIconSet,
    size: f32,
    name: String,
    trail: SharedIconTrail,
    key: Rc<str>,
}

impl ElementExt for AnimatedIconFace {
    fn height(&self) -> f32 {
        self.size
    }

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
        let slot = Bounds {
            x: available.x + (available.width - side) * 0.5,
            y: available.y + (available.height - side) * 0.5,
            width: side,
            height: side,
        };
        paint_selection_icon_in_set(
            out,
            slot,
            self.set,
            &self.name,
            TEXT,
            &self.trail.borrow(),
            &self.key,
        );
    }
}

fn fixed_width(width: f32) -> Layout {
    Layout {
        width: Some(width.max(0.0)),
        ..Layout::default()
    }
}

struct RowSurface {
    theme: Option<Rc<MinecraftTheme>>,
    style: MinecraftListStyle,
    divider: MinecraftListDivider,
    after_divider: bool,
    text_start: f32,
    height: f32,
    selected: bool,
    disabled: bool,
    interactive: bool,
    selection_style: MinecraftListSelectionStyle,
}

impl ElementExt for RowSurface {
    fn border_frame(&self) -> Option<BorderFrame> {
        // 平面行只绘制分隔线和选中提示，这些线条不参与外框合并。
        if self.style == MinecraftListStyle::Flat {
            return None;
        }
        let theme = self.theme.as_deref().unwrap_or(&ORE_COLORS);
        Some(BorderFrame::new(self.border_color(theme), BorderEdges::ALL).explicit())
    }

    fn allows_child_input(&self) -> bool {
        true
    }

    fn height(&self) -> f32 {
        self.height
    }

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
        // 分隔线由上方行独占，背景、焦点和选中标记共用扣除分隔线后的边界。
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
            // 普通行共用底色，选中和悬停分别使用主题中的两档亮度。
            if selected || hovered {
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
            let palette = self.raised_palette(theme, pressed, hovered, selected, fill);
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
            // 分组标题或前一项已经绘制分隔线时，复用该边界。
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
