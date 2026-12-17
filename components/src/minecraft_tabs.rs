//! 与内容面板组合的选项卡，支持横向和纵向键盘导航。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt,
    InputSource, Insets, Key, Layout, Node, Pointer, RangeInput, Rect, Signal, Sound, TextMetrics,
    ValueChange, VisualState,
};

use crate::minecraft_button::button_height;
use crate::minecraft_button_tabs::{MinecraftButtonTabsStyle, paint_button_tab};
use crate::minecraft_icon_frame::{IconSelectionTrail, paint_selection_icon};
use crate::ore_ui::{Bevel, label, paint_bevel, paint_framed};
use crate::oreui_colors::{
    DISABLED_EDGE, DISABLED_FACE, DISABLED_SHADOW, DISABLED_TEXT, INK, PRIMARY, PRIMARY_ACTIVE,
    SURFACE, SURFACE_LIGHT, TEXT,
};
use crate::oreui_size::{DEFAULT_ICON_SIZE, valid_icon_size};

const TAB_GAP: f32 = 4.0;
const TAB_HEIGHT: f32 = 38.0;
const PANEL_GAP: f32 = 10.0;
const TEXT_INSET: f32 = 14.0;
const ICON_GAP: f32 = 6.0;

pub(crate) type TabChange = Rc<RefCell<dyn FnMut(ValueChange<String>)>>;
pub(crate) type TabContent = Box<dyn Fn(&str) -> Vec<Node>>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftTabsDirection {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftTabActivation {
    /// 方向键移动内部焦点后立即切换面板。
    #[default]
    Automatic,
    /// 方向键只移动内部焦点，Enter 或 Space 确认切换。
    Manual,
}

/// 两种选项卡共用的声明。`value` 在同一组选项内须唯一。
pub struct MinecraftTabItem {
    value: String,
    label: Binding<String>,
    disabled: Binding<bool>,
    color: Option<u32>,
    icon: Option<Binding<String>>,
    icon_size: Option<f32>,
}

impl MinecraftTabItem {
    pub fn new(value: impl Into<String>, label: impl Into<Binding<String>>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            disabled: false.into(),
            color: None,
            icon: None,
            icon_size: None,
        }
    }

    pub fn label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.label = label.into();
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// 按钮选项卡使用的自定义底色。
    pub fn color(mut self, color: u32) -> Self {
        self.color = Some(color);
        self
    }

    /// 为普通或按钮选项卡添加图标。按钮选项卡可另行启用图标轨迹。
    pub fn icon(mut self, name: impl Into<Binding<String>>) -> Self {
        self.icon = Some(name.into());
        self
    }

    /// 覆盖所在选项卡组的图标边长。
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).or(self.icon_size);
        self
    }
}

pub struct MinecraftTabs {
    props: TabsProps,
    direction: MinecraftTabsDirection,
    activation: MinecraftTabActivation,
    nav_width: f32,
    content: Option<TabContent>,
}

impl MinecraftTabs {
    pub fn new(items: Vec<MinecraftTabItem>) -> Self {
        Self {
            props: TabsProps::new(items),
            direction: MinecraftTabsDirection::Horizontal,
            activation: MinecraftTabActivation::Automatic,
            nav_width: 160.0,
            content: None,
        }
    }

    pub fn items(mut self, items: Vec<MinecraftTabItem>) -> Self {
        self.props.items = items;
        self
    }

    pub fn direction(mut self, direction: MinecraftTabsDirection) -> Self {
        self.direction = direction;
        self
    }

    pub fn activation(mut self, activation: MinecraftTabActivation) -> Self {
        self.activation = activation;
        self
    }

    /// 设置纵向选项栏宽度。
    pub fn nav_width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.nav_width = width;
        }
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.props.set_font_size(size);
        self
    }

    /// 设置本组选项的默认图标边长。
    pub fn icon_size(mut self, size: f32) -> Self {
        self.props.set_icon_size(size);
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.props.disabled = disabled.into();
        self
    }

    pub fn bind_selection(mut self, selection: Signal<String>) -> Self {
        self.props.selection = Some(selection);
        self
    }

    pub fn on_change(mut self, callback: impl FnMut(ValueChange<String>) + 'static) -> Self {
        self.props.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /// 只为当前选中的值建立内容区，切换后旧面板随子树卸载。
    pub fn content(mut self, compose: impl Fn(&str) -> Vec<Node> + 'static) -> Self {
        self.content = Some(Box::new(compose));
        self
    }
}

impl Component for MinecraftTabs {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let vertical = self.direction == MinecraftTabsDirection::Vertical;
        let strip = self
            .props
            .strip(cx, vertical, self.activation, TabStyle::Plain);
        let active = strip.model.active_value().map(str::to_owned);
        let mut children = vec![Node::component(
            "tablist",
            Layout {
                width: vertical.then_some(self.nav_width),
                ..Layout::default()
            },
            strip,
        )];
        if let Some(value) = active {
            let content = self
                .content
                .as_ref()
                .map_or_else(Vec::new, |compose| compose(&value));
            children.push(Node::component_with_children(
                format!("panel:{value}"),
                Layout {
                    padding: Some(16.0.into()),
                    ..Layout::default()
                },
                TabsPanel,
                0.0,
                content,
            ));
        }
        if vertical {
            children = vec![Node::row(
                "vertical",
                Layout::default(),
                PANEL_GAP,
                children,
            )];
        }
        Element::from(Rect::new(0.0)).with_children(PANEL_GAP, children)
    }
}

pub(crate) struct TabsProps {
    pub(crate) items: Vec<MinecraftTabItem>,
    pub(crate) disabled: Binding<bool>,
    pub(crate) selection: Option<Signal<String>>,
    pub(crate) on_change: Option<TabChange>,
    size: f32,
    icon_size: f32,
}

impl TabsProps {
    pub(crate) fn new(items: Vec<MinecraftTabItem>) -> Self {
        Self {
            items,
            disabled: false.into(),
            selection: None,
            on_change: None,
            size: 16.0,
            icon_size: DEFAULT_ICON_SIZE,
        }
    }

    pub(crate) fn set_font_size(&mut self, size: f32) {
        if size.is_finite() && size > 0.0 {
            self.size = size;
        }
    }

    pub(crate) fn set_icon_size(&mut self, size: f32) {
        self.icon_size = valid_icon_size(size).unwrap_or(self.icon_size);
    }

    pub(crate) fn strip(
        &self,
        cx: &mut ComponentContext<'_>,
        vertical: bool,
        activation: MinecraftTabActivation,
        style: TabStyle,
    ) -> TabStrip {
        let local = cx.state(|| Signal::new(String::new()));
        let selection = self.selection.clone().unwrap_or_else(|| local.clone());
        let current = selection.get();
        let has_button_style = matches!(style, TabStyle::Button { .. });
        let font_size = cx.font_size(self.size);
        let metrics = cx.inherited::<TextMetrics>();
        let tab_height = if has_button_style {
            button_height(font_size)
        } else {
            (font_size + 18.0).max(TAB_HEIGHT)
        };
        let items: Vec<_> = self
            .items
            .iter()
            .map(|item| {
                let label = item.label.get();
                let label_width =
                    TextMetrics::measure_with(metrics.as_deref(), &label, font_size, f32::INFINITY)
                        .width()
                        .ceil();
                let icon = item
                    .icon
                    .as_ref()
                    .map(Binding::get)
                    .filter(|name| !name.trim().is_empty());
                let icon_size = item.icon_size.unwrap_or(self.icon_size).min(tab_height);
                let icon_width = if icon.is_some() {
                    icon_size + if label.is_empty() { 0.0 } else { ICON_GAP }
                } else {
                    0.0
                };
                ResolvedTab {
                    value: item.value.clone(),
                    label,
                    disabled: item.disabled.get(),
                    color: item.color,
                    icon,
                    icon_size,
                    label_width,
                    preferred_width: (label_width + icon_width + TEXT_INSET * 2.0).max(52.0),
                }
            })
            .collect();
        let first_enabled = items.iter().position(|item| !item.disabled);
        let active = items
            .iter()
            .position(|item| !item.disabled && item.value == current)
            .or_else(|| {
                (has_button_style && current.is_empty())
                    .then_some(first_enabled)
                    .flatten()
            });
        TabStrip {
            model: Rc::new(TabModel {
                items,
                active,
                first_enabled,
                selection,
                on_change: self.on_change.clone(),
            }),
            disabled: self.disabled.clone(),
            activation,
            geometry: StripGeometry {
                vertical,
                style,
                font_size,
                tab_height,
            },
        }
    }
}

struct ResolvedTab {
    value: String,
    label: String,
    disabled: bool,
    color: Option<u32>,
    icon: Option<String>,
    icon_size: f32,
    label_width: f32,
    preferred_width: f32,
}

pub(crate) struct TabModel {
    items: Vec<ResolvedTab>,
    active: Option<usize>,
    first_enabled: Option<usize>,
    selection: Signal<String>,
    on_change: Option<TabChange>,
}

impl TabModel {
    pub(crate) fn active_value(&self) -> Option<&str> {
        self.active.map(|index| self.items[index].value.as_str())
    }

    fn cursor(&self, value: Option<&str>) -> Option<usize> {
        value
            .and_then(|value| {
                self.items
                    .iter()
                    .position(|item| !item.disabled && item.value == value)
            })
            .or(self.active)
            .or(self.first_enabled)
    }

    fn commit(&self, index: usize, source: InputSource) -> bool {
        let item = &self.items[index];
        if self.active == Some(index) || item.disabled {
            return false;
        }
        let old_value = self.selection.get();
        let new_value = item.value.clone();
        if !self.selection.set(new_value.clone()) {
            return false;
        }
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TabStyle {
    Plain,
    Button {
        style: MinecraftButtonTabsStyle,
        icon_selection_trail: bool,
    },
}

pub(crate) struct TabStrip {
    pub(crate) model: Rc<TabModel>,
    geometry: StripGeometry,
    disabled: Binding<bool>,
    activation: MinecraftTabActivation,
}

struct StripState {
    cursor: Signal<Option<String>>,
    pressed: RefCell<Option<String>>,
    icon_trail: RefCell<IconSelectionTrail>,
}

impl Component for TabStrip {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let state = cx
            .state(|| {
                Rc::new(StripState {
                    cursor: Signal::new(None),
                    pressed: RefCell::new(None),
                    icon_trail: RefCell::default(),
                })
            })
            .clone();
        let cursor = self.model.cursor(state.cursor.get().as_deref());
        let no_enabled = self.model.first_enabled.is_none();
        let is_disabled = self.disabled.get();
        let trail_enabled = matches!(
            self.geometry.style,
            TabStyle::Button {
                icon_selection_trail: true,
                ..
            }
        );
        // 静态图标仍照常绘制，只有启用动画的可用选项会注册白线动画。
        let active_icon = self
            .model
            .active
            .map(|index| &self.model.items[index])
            .filter(|item| trail_enabled && !is_disabled && item.icon.is_some());
        state
            .icon_trail
            .borrow_mut()
            .select(active_icon.map(|item| item.value.as_str()));
        let disabled = self.disabled.clone();
        let input_disabled = Binding::derive(move || no_enabled || disabled.get());
        let mut face = Element::new(StripFace {
            model: self.model.clone(),
            geometry: self.geometry,
            cursor,
            disabled: is_disabled,
            state: state.clone(),
        })
        .track_pointer();
        if let Some(index) = cursor {
            face = face
                .with_accessibility_label(self.model.items[index].label.clone())
                .with_accessibility_checked(Some(self.model.active == Some(index)));
        }
        if active_icon.is_some() {
            let state = state.clone();
            face = face.with_animation(move |now| state.icon_trail.borrow_mut().advance(now));
        }

        let activate = {
            let model = self.model.clone();
            let state = state.clone();
            Activation::button(input_disabled.clone(), move |source| {
                let target = model.cursor(state.cursor.get().as_deref())?;
                model.commit(target, source).then_some(Sound::Click)
            })
        };
        let pointer = {
            let model = self.model.clone();
            let geometry = self.geometry;
            let state = state.clone();
            move |bounds: Bounds, pointer, _| {
                let hit = |x, y| geometry.hit(&model.items, bounds, x, y);
                match pointer {
                    Pointer::Down { x, y } => {
                        let target = hit(x, y).filter(|&index| !model.items[index].disabled);
                        state
                            .pressed
                            .replace(target.map(|index| model.items[index].value.clone()));
                        (target.is_some(), None)
                    }
                    Pointer::Up { x, y } => {
                        let pressed = state.pressed.take();
                        let target = hit(x, y).filter(|&index| {
                            // 数据重排时仍按按下的值确认，避免误激活原位置上的新选项。
                            pressed.as_deref() == Some(model.items[index].value.as_str())
                        });
                        let Some(index) = target else {
                            return (false, None);
                        };
                        state.cursor.set(Some(model.items[index].value.clone()));
                        let changed = model.commit(index, InputSource::Pointer);
                        (true, changed.then_some(Sound::Click))
                    }
                    Pointer::Cancel => (state.pressed.take().is_some(), None),
                    Pointer::Move { .. } | Pointer::Scroll { .. } => (false, None),
                }
            }
        };
        let key = {
            let model = self.model.clone();
            let vertical = self.geometry.vertical;
            let activation = self.activation;
            move |key| {
                let Some(start) = model.cursor(state.cursor.get().as_deref()) else {
                    return false;
                };
                let Some(index) = next_tab(&model.items, start, vertical, key) else {
                    return false;
                };
                let moved = state.cursor.set(Some(model.items[index].value.clone()));
                if activation == MinecraftTabActivation::Automatic {
                    model.commit(index, InputSource::Keyboard)
                } else {
                    moved
                }
            }
        };
        let key_sound =
            (self.activation == MinecraftTabActivation::Automatic).then_some(Sound::Click);
        face.with_activation(activate)
            .with_range_input(RangeInput::new(
                input_disabled,
                true,
                pointer,
                key,
                key_sound,
            ))
    }
}

fn next_tab(items: &[ResolvedTab], start: usize, vertical: bool, key: Key) -> Option<usize> {
    match key {
        Key::Home => items.iter().position(|item| !item.disabled),
        Key::End => items.iter().rposition(|item| !item.disabled),
        Key::Left | Key::Right if !vertical => adjacent(items, start, key == Key::Right),
        Key::Up | Key::Down if vertical => adjacent(items, start, key == Key::Down),
        _ => None,
    }
}

fn adjacent(items: &[ResolvedTab], start: usize, forward: bool) -> Option<usize> {
    let mut index = start;
    for _ in items {
        index = if forward {
            (index + 1) % items.len()
        } else {
            (index + items.len() - 1) % items.len()
        };
        if !items[index].disabled {
            return Some(index);
        }
    }
    None
}

#[derive(Clone, Copy)]
struct StripGeometry {
    vertical: bool,
    style: TabStyle,
    font_size: f32,
    tab_height: f32,
}

impl StripGeometry {
    fn tab_bounds(
        self,
        items: &[ResolvedTab],
        bounds: Bounds,
    ) -> impl Iterator<Item = Bounds> + '_ {
        let count = items.len();
        let gap = if self.style == TabStyle::Plain {
            TAB_GAP
        } else {
            0.0
        };
        let primary = if self.vertical {
            bounds.height
        } else {
            bounds.width
        };
        let usable = (primary - gap * count.saturating_sub(1) as f32).max(0.0);
        let requested = items.iter().map(|item| item.preferred_width).sum::<f32>();
        let equal = usable / count.max(1) as f32;
        let mut start = 0.0;
        items.iter().map(move |item| {
            let extent = if self.vertical {
                self.tab_height.min(equal)
            } else if matches!(self.style, TabStyle::Button { .. }) || requested > usable {
                equal
            } else {
                item.preferred_width
            };
            let area = if self.vertical {
                Bounds {
                    y: bounds.y + start,
                    height: extent,
                    ..bounds
                }
            } else {
                Bounds {
                    x: bounds.x + start,
                    width: extent,
                    ..bounds
                }
            };
            start += extent + gap;
            area
        })
    }

    fn hit(self, items: &[ResolvedTab], bounds: Bounds, x: f32, y: f32) -> Option<usize> {
        self.tab_bounds(items, bounds)
            .position(|slot| slot.contains(x, y))
    }
}

struct StripFace {
    model: Rc<TabModel>,
    geometry: StripGeometry,
    cursor: Option<usize>,
    disabled: bool,
    state: Rc<StripState>,
}

impl ElementExt for StripFace {
    fn height(&self) -> f32 {
        let count = self.model.items.len();
        if self.geometry.vertical {
            self.geometry.tab_height * count as f32 + TAB_GAP * count.saturating_sub(1) as f32
        } else if count == 0 {
            0.0
        } else {
            self.geometry.tab_height
        }
    }

    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let bounds = padding.unwrap_or_default().apply(bounds);
        let items = &self.model.items;
        let pressed = self.state.pressed.borrow();
        let icon_trail = self.state.icon_trail.borrow();
        for (index, (item, area)) in items
            .iter()
            .zip(self.geometry.tab_bounds(items, bounds))
            .enumerate()
        {
            let disabled = self.disabled || item.disabled;
            let visual = TabVisual {
                selected: self.model.active == Some(index),
                focused: !disabled && state.focused && self.cursor == Some(index),
                hovered: !disabled && state.pointer.is_some_and(|(x, y)| area.contains(x, y)),
                press: if pressed.as_deref() == Some(item.value.as_str())
                    || (pressed.is_none() && state.focused && self.cursor == Some(index))
                {
                    state.press
                } else {
                    0.0
                },
                disabled,
                color: item.color,
            };
            let (body, color) = match self.geometry.style {
                TabStyle::Plain => paint_plain_tab(out, area, visual),
                TabStyle::Button { style, .. } => {
                    paint_button_tab(out, area, visual, index != 0, style)
                }
            };
            let body = Insets::new(
                TEXT_INSET.min(body.width * 0.15),
                0.0,
                TEXT_INSET.min(body.width * 0.15),
                0.0,
            )
            .apply(body);
            let font_size = self.geometry.font_size;
            if let Some(icon) = &item.icon {
                paint_icon_tab(out, body, item, icon, font_size, color, &icon_trail);
            } else {
                label(out, &item.label, body, font_size, color, true);
            }
        }
    }
}

fn paint_icon_tab(
    out: &mut Vec<Command>,
    bounds: Bounds,
    item: &ResolvedTab,
    icon: &str,
    font_size: f32,
    color: u32,
    trail: &IconSelectionTrail,
) {
    let side = item.icon_size.min(bounds.width).min(bounds.height);
    if side <= 0.0 {
        return;
    }
    let label_width = item.label_width.min(bounds.width - side - ICON_GAP);
    let (label_width, gap) = if label_width >= font_size * 0.5 {
        (label_width, ICON_GAP)
    } else {
        (0.0, 0.0)
    };
    // 将图标和文字作为一组居中，窄选项仍留出完整图标的位置。
    let icon_bounds = Bounds {
        x: bounds.x + (bounds.width - side - gap - label_width) * 0.5,
        y: bounds.y + (bounds.height - side) * 0.5,
        width: side,
        height: side,
    };
    paint_selection_icon(out, icon_bounds, icon, color, trail, &item.value);
    let label_bounds = Bounds {
        x: icon_bounds.x + side + gap,
        width: label_width,
        ..bounds
    };
    label(out, &item.label, label_bounds, font_size, color, false);
}

#[derive(Clone, Copy)]
pub(crate) struct TabVisual {
    pub(crate) selected: bool,
    pub(crate) focused: bool,
    pub(crate) hovered: bool,
    pub(crate) press: f32,
    pub(crate) disabled: bool,
    pub(crate) color: Option<u32>,
}

fn paint_plain_tab(out: &mut Vec<Command>, bounds: Bounds, visual: TabVisual) -> (Bounds, u32) {
    let depth = if visual.press > 0.5 { 0.0 } else { 4.0 };
    let (face, shadow, border, text) = if visual.disabled {
        (DISABLED_FACE, DISABLED_SHADOW, DISABLED_EDGE, DISABLED_TEXT)
    } else if visual.selected {
        (PRIMARY, PRIMARY_ACTIVE, INK, TEXT)
    } else if visual.press > 0.5 {
        (SURFACE, SURFACE, INK, TEXT)
    } else if visual.hovered {
        (0xff8c8d90, SURFACE, INK, TEXT)
    } else {
        (SURFACE_LIGHT, SURFACE, INK, TEXT)
    };
    let bevel = if visual.disabled {
        Bevel::flat(face)
    } else {
        Bevel::highlighted(face, 20, 10)
    };
    paint_framed(
        out,
        bounds,
        bevel,
        if visual.focused { TEXT } else { border },
        (depth, shadow),
    );
    (
        Bounds {
            height: (bounds.height - depth).max(0.0),
            ..bounds
        },
        text,
    )
}

struct TabsPanel;

impl Component for TabsPanel {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(TabsPanel)
    }
}

impl ElementExt for TabsPanel {
    fn height(&self) -> f32 {
        80.0
    }

    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        paint_bevel(out, bounds, Bevel::flat(SURFACE));
    }
}
