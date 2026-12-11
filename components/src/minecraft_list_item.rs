//! 列表项的主文本、副标题、图标、选中指示器和激活行为。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt,
    InputSource, Insets, Layout, Node, SemanticRole, Sound, VisualState,
};

use crate::minecraft_checkbox::paint_checkmark;
use crate::minecraft_icon_frame::{IconSelectionTrail, paint_selection_icon_in_set};
use crate::minecraft_list::{ListGroup, MinecraftListMode, MinecraftListSelectionStyle};
use crate::ore_ui::{Bevel, inset, label, paint_bevel, paint_framed, rect};
use crate::oreui_colors::{
    DISABLED_EDGE, DISABLED_TEXT, INK, PRIMARY, SURFACE, SURFACE_LIGHT, TEXT, TEXT_MUTED,
};
use crate::{MinecraftIcon, MinecraftIconSet};

const MIN_HEIGHT: f32 = 44.0;
const CONTENT_INSET: f32 = 12.0;
const ICON_SIZE: f32 = 24.0;
const ITEM_GAP: f32 = 10.0;
const SUBTITLE_SCALE: f32 = 0.75;

type ClickHandler = Rc<RefCell<dyn FnMut(InputSource)>>;
pub(crate) type SharedIconTrail = Rc<RefCell<IconSelectionTrail>>;

#[derive(Clone)]
struct Icon {
    set: MinecraftIconSet,
    name: Binding<String>,
}

#[derive(Clone)]
struct Slot {
    width: f32,
    content: Rc<dyn Fn() -> Node>,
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
    font_size: f32,
    icon: Option<Icon>,
    icon_trail: Option<SharedIconTrail>,
    icon_right: Option<Icon>,
    left_slot: Option<Slot>,
    right_slot: Option<Slot>,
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
            font_size: 16.0,
            icon: None,
            icon_trail: None,
            icon_right: None,
            left_slot: None,
            right_slot: None,
            on_click: None,
            group: None,
        }
    }

    pub(crate) fn value(&self) -> &str {
        &self.value
    }

    pub(crate) fn compact_label(&self) -> Option<Binding<String>> {
        self.uses_compact_icon().then(|| self.label.clone())
    }

    pub(crate) fn with_group(mut self, group: Rc<ListGroup>) -> Self {
        self.group = Some(group);
        self
    }

    pub(crate) fn with_icon_trail(mut self, trail: Option<SharedIconTrail>) -> Self {
        self.icon_trail = trail;
        self
    }

    pub(crate) fn has_enabled_leading_icon(&self) -> bool {
        self.left_slot.is_none() && self.icon.is_some() && !self.disabled.get()
    }

    pub fn label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.label = label.into();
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

    pub fn on_click(mut self, callback: impl FnMut(InputSource) + 'static) -> Self {
        self.on_click = Some(Rc::new(RefCell::new(callback)));
        self
    }

    fn uses_compact_icon(&self) -> bool {
        self.compact && (self.left_slot.is_some() || self.icon.is_some())
    }

    fn compact_content(&self, disabled: bool) -> Node {
        let layout = Layout {
            height: Some(MIN_HEIGHT),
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
                    slot_node("symbol", slot, MIN_HEIGHT),
                    Node::column("end", Layout::default(), 0.0, Vec::new()),
                ],
            );
        }
        let icon = self.icon.as_ref().expect("紧凑列表项必有主图标或左侧插槽");
        item_icon_node("contents", layout, icon, disabled, self.leading_trail())
    }

    fn full_content(&self, mode: MinecraftListMode, selected: bool, disabled: bool) -> (Node, f32) {
        let has_indicator = self.group.as_ref().is_some_and(|group| {
            mode == MinecraftListMode::Multiple
                || (mode == MinecraftListMode::Single && group.show_radio)
        });
        let subtitle = self.subtitle.get();
        let subtitle_height = if subtitle.is_empty() {
            0.0
        } else {
            self.font_size * SUBTITLE_SCALE + 2.0
        };
        let height = (self.font_size + subtitle_height + 16.0).max(MIN_HEIGHT);
        let mut children = Vec::with_capacity(4);
        if has_indicator {
            children.push(Node::component(
                "indicator",
                fixed_width(ICON_SIZE),
                ListIndicator {
                    height,
                    mode,
                    selected,
                    disabled,
                },
            ));
        }
        children.extend(side(
            "left",
            &self.left_slot,
            &self.icon,
            height,
            disabled,
            self.leading_trail(),
        ));
        children.push(Node::component(
            "labels",
            Layout::default(),
            RowLabels {
                height,
                label: self.label.get().into(),
                subtitle: subtitle.into(),
                size: self.font_size,
                disabled,
            },
        ));
        children.extend(side(
            "right",
            &self.right_slot,
            &self.icon_right,
            height,
            disabled,
            None,
        ));
        let content = Node::row(
            "contents",
            Layout {
                margin: Insets::new(CONTENT_INSET, 0.0, CONTENT_INSET, 0.0),
                ..Layout::default()
            },
            ITEM_GAP,
            children,
        );
        (content, height)
    }

    fn leading_trail(&self) -> Option<(&SharedIconTrail, &str)> {
        self.icon_trail
            .as_ref()
            .map(|trail| (trail, self.value.as_str()))
    }
}

impl Component for MinecraftListItem {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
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
        let (content, height) = if self.uses_compact_icon() {
            (self.compact_content(disabled), MIN_HEIGHT)
        } else {
            self.full_content(mode, selected, disabled)
        };
        let element = Element::new(RowSurface {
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
        .with_children(0.0, vec![content]);
        if self.group.is_none() && self.on_click.is_none() {
            return element;
        }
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

fn side(
    id: &str,
    slot: &Option<Slot>,
    icon: &Option<Icon>,
    height: f32,
    disabled: bool,
    trail: Option<(&SharedIconTrail, &str)>,
) -> Option<Node> {
    if let Some(slot) = slot {
        return Some(slot_node(id, slot, height));
    }
    icon.as_ref().map(|icon| {
        item_icon_node(
            id,
            Layout {
                height: Some(height),
                ..fixed_width(ICON_SIZE)
            },
            icon,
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
    disabled: bool,
    trail: Option<(&SharedIconTrail, &str)>,
) -> Node {
    if let Some((trail, key)) = trail.filter(|_| !disabled) {
        return Node::component(
            id,
            layout,
            AnimatedItemIcon {
                icon: icon.clone(),
                trail: trail.clone(),
                key: key.into(),
            },
        );
    }
    let icon = MinecraftIcon::new(icon.set, icon.name.clone())
        .size(ICON_SIZE)
        .color(if disabled { DISABLED_EDGE } else { TEXT });
    Node::component(id, layout, icon)
}

struct AnimatedItemIcon {
    icon: Icon,
    trail: SharedIconTrail,
    key: Rc<str>,
}

impl Component for AnimatedItemIcon {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(AnimatedIconFace {
            set: self.icon.set,
            name: self.icon.name.get(),
            trail: self.trail.clone(),
            key: self.key.clone(),
        })
    }
}

struct AnimatedIconFace {
    set: MinecraftIconSet,
    name: String,
    trail: SharedIconTrail,
    key: Rc<str>,
}

impl ElementExt for AnimatedIconFace {
    fn height(&self) -> f32 {
        ICON_SIZE
    }

    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let available = padding.unwrap_or_default().apply(bounds);
        let side = ICON_SIZE.min(available.width).min(available.height);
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
    height: f32,
    selected: bool,
    disabled: bool,
    interactive: bool,
    selection_style: MinecraftListSelectionStyle,
}

impl ElementExt for RowSurface {
    fn height(&self) -> f32 {
        self.height
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, state: VisualState, out: &mut Vec<Command>) {
        let hovered = !self.disabled && self.interactive && (state.hovered || state.focused);
        let pressed = hovered && state.press > 0.0;
        let selected = self.selected && !self.disabled;
        let outline = selected && self.selection_style == MinecraftListSelectionStyle::Outline;
        let border = if !self.disabled && (outline || hovered) {
            TEXT
        } else {
            SURFACE
        };
        let palette = if self.disabled {
            Bevel::flat(SURFACE)
        } else if pressed {
            Bevel {
                face: 0xff242425,
                light: 0xff1e1e1f,
                shade: 0xff353536,
            }
        } else if selected {
            match self.selection_style {
                MinecraftListSelectionStyle::Outline
                | MinecraftListSelectionStyle::LeadingAccent => Bevel {
                    face: 0xff242425,
                    light: 0xff1e1e1f,
                    shade: 0xff353536,
                },
                MinecraftListSelectionStyle::Fill => Bevel::highlighted(PRIMARY, 20, 10),
            }
        } else if hovered {
            Bevel {
                face: SURFACE_LIGHT,
                light: 0xff6c6c6e,
                shade: 0xff3f3f40,
            }
        } else {
            Bevel {
                face: SURFACE,
                light: 0xff4a4b4b,
                shade: 0xff232424,
            }
        };
        paint_framed(out, bounds, palette, border, (0.0, INK));
        if selected && self.selection_style == MinecraftListSelectionStyle::LeadingAccent {
            let inner = inset(bounds, 2.0);
            rect(
                out,
                inner.x,
                inner.y,
                3.0_f32.min(inner.width),
                inner.height,
                PRIMARY,
            );
        }
    }
}

struct RowLabels {
    height: f32,
    label: Rc<str>,
    subtitle: Rc<str>,
    size: f32,
    disabled: bool,
}

impl Component for RowLabels {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(Self {
            height: self.height,
            label: self.label.clone(),
            subtitle: self.subtitle.clone(),
            size: self.size,
            disabled: self.disabled,
        })
    }
}

impl ElementExt for RowLabels {
    fn height(&self) -> f32 {
        self.height
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        let primary = if self.disabled { DISABLED_EDGE } else { TEXT };
        if self.subtitle.is_empty() {
            label(out, &self.label, bounds, self.size, primary, false);
            return;
        }
        let secondary = if self.disabled {
            DISABLED_TEXT
        } else {
            TEXT_MUTED
        };
        let size = self.size * SUBTITLE_SCALE;
        let y = bounds.y + (bounds.height - self.size - size - 2.0).max(0.0) * 0.5;
        let label_bounds = Bounds {
            y,
            height: self.size,
            ..bounds
        };
        let subtitle_bounds = Bounds {
            y: y + self.size + 2.0,
            height: size,
            ..bounds
        };
        label(out, &self.label, label_bounds, self.size, primary, false);
        label(out, &self.subtitle, subtitle_bounds, size, secondary, false);
    }
}

#[derive(Clone, Copy)]
struct ListIndicator {
    height: f32,
    mode: MinecraftListMode,
    selected: bool,
    disabled: bool,
}

impl Component for ListIndicator {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(*self)
    }
}

impl ElementExt for ListIndicator {
    fn height(&self) -> f32 {
        self.height
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        let size = ICON_SIZE.min(bounds.width).min(bounds.height);
        let bounds = Bounds {
            x: bounds.x + (bounds.width - size) * 0.5,
            y: bounds.y + (bounds.height - size) * 0.5,
            width: size,
            height: size,
        };
        let fill = if self.disabled {
            DISABLED_TEXT
        } else if self.selected {
            PRIMARY
        } else {
            SURFACE
        };
        paint_bevel(out, bounds, Bevel::flat(fill));
        if !self.selected || size < 14.0 {
            return;
        }
        let color = if self.disabled { DISABLED_EDGE } else { TEXT };
        if self.mode == MinecraftListMode::Single {
            let mark = inset(bounds, (size - 10.0) * 0.5);
            rect(out, mark.x, mark.y, mark.width, mark.height, color);
        } else {
            paint_checkmark(out, bounds, color);
        }
    }
}
