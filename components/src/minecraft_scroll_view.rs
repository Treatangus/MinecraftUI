//! 可独立滚动的控件容器和文字列表，提供滚轮、键盘和拖动操作。

use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    rc::Rc,
};

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets,
    Key, Layout, Length, Node, Pointer, ScrollInput, SemanticRole, Signal, VisualState,
};

use crate::ore_ui::{
    self, Bevel, DISABLED_EDGE, DISABLED_SHADOW, Elevation, INK, TEXT, label, rect,
};
use crate::oreui_colors::{SURFACE, SURFACE_LIGHT};
use crate::oreui_size::BORDER_WIDTH;

const GUTTER: f32 = 22.0;
const SCROLLBAR_EDGE: f32 = 8.0;
const TRACK_WIDTH: f32 = 6.0;
const THUMB_WIDTH: f32 = 12.0;
const COMPACT_THUMB_WIDTH: f32 = 4.0;
const COMPACT_INSET: f32 = 2.0;
const SCROLLBAR_HOLD_MS: u64 = 600;
const SCROLLBAR_FADE_MS: u64 = 200;
const MIN_THUMB_HEIGHT: f32 = 35.0;
const MIN_FLING_SPEED: f32 = 0.04;
const MAX_FLING_SPEED: f32 = 8.0;
const FLING_DECAY_MS: f32 = 190.0;
const VELOCITY_WINDOW_MS: u64 = 80;
const VELOCITY_CAPACITY: usize = 24;
const VELOCITY_JITTER: f32 = 0.75;
const MAX_RELEASE_PAUSE_MS: u64 = 90;
const MIN_VIEWPORT_HEIGHT: f32 = 128.0;
const DEFAULT_PADDING: Insets = Insets {
    left: 4.0,
    top: 2.0,
    right: 0.0,
    bottom: 2.0,
};

enum Drag {
    Content { last_y: f32, motion: DragMotion },
    Thumb { grab_offset: f32 },
}

struct DragMotion {
    positions: VecDeque<(u64, f32)>,
    direction: f32,
}

impl DragMotion {
    fn new(y: f32, now: u64) -> Self {
        let mut positions = VecDeque::with_capacity(VELOCITY_CAPACITY);
        positions.push_back((now, y));
        Self {
            positions,
            direction: 0.0,
        }
    }

    fn update(&mut self, y: f32, now: u64) {
        let (last_time, last_y) = *self.positions.back().expect("拖动始终有起点");
        let delta = last_y - y;
        // 微小偏移仍参与绘制，但等累计够距离才参与测速。
        if delta.abs() < VELOCITY_JITTER {
            return;
        }
        let direction = delta.signum();
        if self.direction != 0.0 && self.direction != direction {
            // 转向时只用新方向的轨迹，避免松手后向回甩。
            self.positions.clear();
            self.positions.push_back((last_time, last_y));
        }
        self.direction = direction;
        if now == last_time {
            self.positions.back_mut().expect("拖动始终有起点").1 = y;
        } else {
            if self.positions.len() == VELOCITY_CAPACITY {
                self.positions.pop_front();
            }
            self.positions.push_back((now, y));
        }
    }

    fn release(&self, now: u64, offset: f32) -> Option<Inertia> {
        let &(end, y) = self.positions.back()?;
        // 松手前停留过久视为主动停止，避免停住后仍继续滚动。
        let pause = now.saturating_sub(end);
        if pause > MAX_RELEASE_PAUSE_MS {
            return None;
        }
        let limit = end.saturating_sub(VELOCITY_WINDOW_MS);
        let &(start, from_y) = self
            .positions
            .iter()
            .find(|&&(time, _)| time >= limit && time < end)
            .or_else(|| self.positions.front())?;
        let elapsed = end.saturating_sub(start);
        if elapsed == 0 || (from_y - y).signum() != self.direction {
            return None;
        }
        let speed =
            ((from_y - y) / (elapsed + pause) as f32).clamp(-MAX_FLING_SPEED, MAX_FLING_SPEED);
        (speed.abs() >= MIN_FLING_SPEED).then_some(Inertia {
            speed,
            time: now,
            offset,
        })
    }
}

struct Inertia {
    speed: f32,
    time: u64,
    offset: f32,
}

/// 滚动条的可见性不影响滚轮、触摸和键盘滚动。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftScrollbarMode {
    /// 滚动或在滚动槽内移动指针时显示，空闲后淡出，内容宽度保持稳定。
    #[default]
    Auto,
    /// 始终显示轨道和滑块。
    Always,
    /// 隐藏滚动条并释放滚动槽。
    Hidden,
}

#[derive(Default)]
struct ScrollbarFade {
    previous: Option<(f32, u64)>,
    fade_at: Option<u64>,
    opacity: u8,
}

impl ScrollbarFade {
    fn advance(&mut self, now: u64, offset: f32, activity: u64, active: bool) -> Option<u64> {
        // 首次挂载或恢复位置时只记录初始值，避免闪现滚动条。
        let current = (offset, activity);
        let changed = self
            .previous
            .replace(current)
            .is_some_and(|old| old != current);
        if active {
            self.opacity = 255;
            self.fade_at = None;
            return None;
        }
        // 抬手后从松开时刻开始计时，按住不动时无需持续请求新帧。
        if changed || (self.opacity > 0 && self.fade_at.is_none()) {
            self.opacity = 255;
            self.fade_at = Some(now.saturating_add(SCROLLBAR_HOLD_MS));
        }
        let fade_at = self.fade_at?;
        if now < fade_at {
            return Some(fade_at - now);
        }
        let elapsed = now - fade_at;
        let remaining = SCROLLBAR_FADE_MS.saturating_sub(elapsed);
        self.opacity = (255 * remaining / SCROLLBAR_FADE_MS) as u8;
        if remaining == 0 {
            self.fade_at = None;
            return None;
        }
        Some(0)
    }
}

#[derive(Clone)]
pub struct MinecraftScrollView {
    disabled: Binding<bool>,
    items: Vec<Binding<String>>,
    uses_children: bool,
    offset: Option<Signal<f32>>,
    font_size: f32,
    frame: bool,
    scrollbar: MinecraftScrollbarMode,
    popup: Option<PopupSurface>,
}

#[derive(Clone)]
struct PopupSurface {
    menu: bool,
    viewport_height: Rc<Cell<f32>>,
    elevation: Elevation,
}

struct ScrollState {
    props: MinecraftScrollView,
    offset: Signal<f32>,
    children_height: Cell<f32>,
    viewport_height: Cell<f32>,
    virtual_height: Option<Signal<f32>>,
    gutter: Cell<Bounds>,
    compact: bool,
    fade: ScrollbarFade,
    drag: Option<Drag>,
    activity: Signal<u64>,
    inertia: Option<Inertia>,
}

/// 侧栏的内容和顶层滚动条共用同一份滚动距离、惯性与命中几何。
#[derive(Default)]
pub(crate) struct ScrollOverlay(Option<Rc<RefCell<ScrollState>>>);

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScrollLayer {
    Combined,
    Content,
    Bar,
}

#[derive(Clone)]
struct ScrollPart {
    state: Rc<RefCell<ScrollState>>,
    layer: ScrollLayer,
}

struct ScrollLayout {
    content: Bounds,
    gutter: Bounds,
    track: Bounds,
    thumb: Bounds,
    max_offset: f32,
}

impl ScrollLayout {
    fn thumb_travel(&self) -> f32 {
        self.track.height - self.thumb.height
    }

    fn offset_for_thumb(&self, top: f32) -> f32 {
        let travel = self.thumb_travel();
        if travel > 0.0 {
            (top - self.track.y) / travel * self.max_offset
        } else {
            0.0
        }
    }
}

impl MinecraftScrollView {
    /// 溢出时滚动条独立占用的逻辑宽度。
    pub const SCROLLBAR_GUTTER: f32 = GUTTER;

    pub fn new(items: Vec<Binding<String>>) -> Self {
        Self {
            disabled: false.into(),
            items,
            uses_children: false,
            offset: None,
            font_size: 15.0,
            frame: false,
            scrollbar: MinecraftScrollbarMode::Auto,
            popup: None,
        }
    }

    pub fn items(mut self, items: Vec<Binding<String>>) -> Self {
        self.items = items;
        self
    }

    /// 由场景布局和裁剪实际子控件，滚动视图只绘制外框和滚动条。
    pub fn with_children(mut self) -> Self {
        self.uses_children = true;
        self.items.clear();
        self
    }

    /// 下拉选项复用滚动视口，面框沿用浮层配色。
    pub(crate) fn for_popup(
        mut self,
        menu: bool,
        viewport_height: Rc<Cell<f32>>,
        elevation: Elevation,
    ) -> Self {
        self.popup = Some(PopupSurface {
            menu,
            viewport_height,
            elevation,
        });
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    /// 绑定从列表顶部量起的滚动距离，单位为逻辑像素。
    pub fn bind_offset(mut self, offset: Signal<f32>) -> Self {
        self.offset = Some(offset);
        self
    }

    /// 设置是否绘制外框，适合相邻视口共用一条分隔线。
    pub fn frame(mut self, frame: bool) -> Self {
        self.frame = frame;
        self
    }

    pub fn scrollbar(mut self, mode: MinecraftScrollbarMode) -> Self {
        self.scrollbar = mode;
        self
    }

    fn gutter_width(&self, width: f32, overflow: bool) -> f32 {
        let reserve = match self.scrollbar {
            MinecraftScrollbarMode::Hidden => false,
            MinecraftScrollbarMode::Always => true,
            MinecraftScrollbarMode::Auto => {
                overflow || (self.uses_children && self.popup.is_none())
            }
        };
        if reserve && width >= GUTTER * 2.0 {
            GUTTER
        } else {
            0.0
        }
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// 按已经摆放的滚动内容区高度声明虚拟列表的行。
    pub(crate) fn render_virtual(
        &self,
        cx: &mut ComponentContext<'_>,
        rows: impl FnOnce(f32, f32) -> Vec<Node>,
    ) -> Element {
        let state = self.state(cx);
        let (height, offset) = {
            let mut state = state.borrow_mut();
            let height = state.virtual_height.get_or_insert_with(|| {
                Signal::new(MIN_VIEWPORT_HEIGHT - DEFAULT_PADDING.top - DEFAULT_PADDING.bottom)
            });
            let height = height.get();
            (height, state.offset_at_limit(f32::MAX))
        };
        self.element(state).with_children(0.0, rows(height, offset))
    }

    fn new_state(&self) -> Rc<RefCell<ScrollState>> {
        Rc::new(RefCell::new(ScrollState {
            props: self.clone(),
            offset: self.offset.clone().unwrap_or_else(|| Signal::new(0.0)),
            children_height: Cell::new(0.0),
            viewport_height: Cell::new(0.0),
            virtual_height: None,
            gutter: Cell::new(Bounds::default()),
            compact: false,
            fade: ScrollbarFade::default(),
            drag: None,
            activity: Signal::new(0),
            inertia: None,
        }))
    }

    fn state(&self, cx: &mut ComponentContext<'_>) -> Rc<RefCell<ScrollState>> {
        let font_size = cx.font_size(self.font_size);
        let state = cx.state(|| self.new_state()).clone();
        state.borrow_mut().update(self, font_size);
        state
    }

    /// 内容在滚动条下铺满背景，文字和可操作内容自行预留滚动槽。
    pub(crate) fn overlay_node(
        &self,
        overlay: &mut ScrollOverlay,
        layout: Layout,
        rows: Vec<Node>,
        compact: bool,
    ) -> Node {
        let state = overlay.0.get_or_insert_with(|| self.new_state());
        {
            let mut scroll = state.borrow_mut();
            scroll.update(self, self.font_size);
            scroll.compact = compact;
        }
        let fill = Layout {
            padding: Some(Insets::default()),
            ..Layout::default().with_height(Length::Fill)
        };
        let content = ScrollPart {
            state: state.clone(),
            layer: ScrollLayer::Content,
        };
        let bar = ScrollPart {
            state: state.clone(),
            layer: ScrollLayer::Bar,
        };
        Node::layers(
            "pane",
            layout,
            vec![
                Node::component_with_children("viewport", fill, content, 0.0, rows),
                Node::component("scrollbar", fill, bar),
            ],
        )
    }

    fn element(&self, state: Rc<RefCell<ScrollState>>) -> Element {
        ScrollPart {
            state,
            layer: ScrollLayer::Combined,
        }
        .element()
    }
}

impl ScrollPart {
    fn element(&self) -> Element {
        let mut element = Element::new(self.clone())
            .track_pointer()
            .with_scroll_input(self.clone());
        if self.layer != ScrollLayer::Bar {
            let motion = self.state.clone();
            element = element.with_timed_animation(move |now| motion.borrow_mut().advance(now));
        }
        if self.layer == ScrollLayer::Bar || self.state.borrow().props.popup.is_some() {
            element.with_activation(Activation::new(SemanticRole::Option, false.into(), |_| {
                None
            }))
        } else {
            element
        }
    }
}

impl Component for MinecraftScrollView {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        self.element(self.state(cx))
    }
}

impl Component for ScrollPart {
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        self.element()
    }
}

impl ElementExt for ScrollPart {
    fn height(&self) -> f32 {
        MIN_VIEWPORT_HEIGHT.max(self.state.borrow().row_height() * 4.0)
    }

    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        if self.layer != ScrollLayer::Content {
            self.state
                .borrow()
                .paint_view(bounds, padding.unwrap_or(DEFAULT_PADDING), state, out);
        }
    }
}

impl ScrollInput for ScrollPart {
    fn reserved_width(&self, width: f32, padding: Option<Insets>) -> f32 {
        if self.layer != ScrollLayer::Combined {
            return 0.0;
        }
        let insets = padding.unwrap_or(DEFAULT_PADDING);
        let remaining = width - insets.left - insets.right;
        let extra = if padding.is_none() {
            insets.left + insets.right
        } else {
            0.0
        };
        extra + self.state.borrow().props.gutter_width(remaining, false)
    }

    fn disabled(&self) -> bool {
        self.state.borrow().props.disabled.get()
    }

    fn focusable(&self) -> bool {
        let state = self.state.borrow();
        if self.layer == ScrollLayer::Bar || state.props.popup.is_some() {
            return false;
        }
        if state.props.uses_children {
            state.offset_limit() > 0.0
        } else {
            !state.props.items.is_empty()
        }
    }

    fn hit(&self, bounds: Bounds, x: f32, y: f32) -> bool {
        let state = self.state.borrow();
        if self.layer == ScrollLayer::Bar {
            return state.offset_limit() > 0.0 && state.gutter.get().contains(x, y);
        }
        if state.props.popup.is_some() {
            return bounds.contains(x, y);
        }
        // 实际子控件自行命中。滚动视图从滚动条槽直接捕获指针。
        let target = if state.props.uses_children {
            state.gutter.get()
        } else {
            bounds
        };
        target.contains(x, y)
    }

    fn scrolls_children(&self) -> bool {
        self.layer != ScrollLayer::Bar && self.state.borrow().props.uses_children
    }

    fn hover(&mut self, x: f32, y: f32) {
        let state = self.state.borrow();
        if state.gutter.get().contains(x, y) && state.offset_limit() > 0.0 {
            state.note_activity();
        }
    }

    fn child_viewport(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        children_height: f32,
    ) -> Option<(Bounds, f32)> {
        let state = self.state.borrow();
        if self.layer == ScrollLayer::Bar || !state.props.uses_children {
            return None;
        }
        state.children_height.set(children_height.max(0.0));
        let layout = state.layout(bounds, padding.unwrap_or(DEFAULT_PADDING));
        let offset = state.offset_at_limit(layout.max_offset);
        if let Some(height) = &state.virtual_height {
            height.set(layout.content.height);
            // 仅在视口真正摆放后更新外部偏移，避免按估计高度丢失滚动位置。
            state.offset.set(offset);
        }
        if let Some(popup) = &state.props.popup {
            popup.viewport_height.set(layout.content.height);
        }
        let viewport = if self.layer == ScrollLayer::Content {
            padding.unwrap_or(DEFAULT_PADDING).apply(bounds)
        } else {
            layout.content
        };
        Some((viewport, offset))
    }

    fn reveal(&mut self, viewport: Bounds, child: Bounds) -> bool {
        let mut state = self.state.borrow_mut();
        if !state.props.uses_children || state.props.disabled.get() {
            return false;
        }
        let delta = if child.y < viewport.y || child.height >= viewport.height {
            child.y - viewport.y
        } else {
            (child.y + child.height - viewport.y - viewport.height).max(0.0)
        };
        if delta != 0.0 {
            state.inertia = None;
        }
        let limit = state.offset_limit();
        state.set_offset(state.offset_at_limit(limit) + delta, limit)
    }

    fn scroll(&mut self, delta: f32) -> bool {
        self.state.borrow_mut().scroll(delta)
    }
    fn key(&mut self, key: Key) -> bool {
        self.state.borrow_mut().handle_key(key)
    }

    fn pointer(&mut self, bounds: Bounds, padding: Option<Insets>, pointer: Pointer) -> bool {
        self.pointer_at(bounds, padding, pointer, 0)
    }

    fn pointer_at(
        &mut self,
        bounds: Bounds,
        padding: Option<Insets>,
        pointer: Pointer,
        now: u64,
    ) -> bool {
        self.state.borrow_mut().drag_pointer(
            bounds,
            padding.unwrap_or(DEFAULT_PADDING),
            pointer,
            now,
        )
    }

    fn stop_inertia(&mut self) {
        self.state.borrow_mut().inertia = None;
    }

    fn cancel(&mut self) {
        let mut state = self.state.borrow_mut();
        state.replace_drag(None);
        state.inertia = None;
    }
}

impl ScrollState {
    // 内容层与覆盖层共用此信号。指针停在滚动槽内时，停止移动即可正常淡出。
    fn note_activity(&self) {
        if self.props.scrollbar == MinecraftScrollbarMode::Auto {
            self.activity.set(self.activity.peek().wrapping_add(1));
        }
    }

    fn replace_drag(&mut self, drag: Option<Drag>) -> Option<Drag> {
        if self.drag.is_some() != drag.is_some() {
            self.note_activity();
        }
        std::mem::replace(&mut self.drag, drag)
    }

    fn update(&mut self, next: &MinecraftScrollView, font_size: f32) {
        let same_source = match (&self.props.offset, &next.offset) {
            (Some(current), Some(incoming)) => current.same_source(incoming),
            (None, None) => true,
            _ => false,
        };
        if !same_source {
            self.offset = next.offset.clone().unwrap_or_else(|| Signal::new(0.0));
        }
        let changed_content = !same_source || self.props.uses_children != next.uses_children;
        if changed_content {
            // 绑定或内容模式变化后结束旧的拖动。
            self.replace_drag(None);
            self.inertia = None;
        }
        if changed_content || self.props.scrollbar != next.scrollbar {
            self.fade = ScrollbarFade::default();
        }
        self.props = next.clone();
        self.props.font_size = font_size;
    }

    fn row_height(&self) -> f32 {
        28.0_f32.max(self.props.font_size + 8.0)
    }

    fn content_height(&self) -> f32 {
        if self.props.uses_children {
            self.children_height.get()
        } else {
            self.row_height() * self.props.items.len() as f32
        }
    }

    fn offset_limit(&self) -> f32 {
        (self.content_height() - self.viewport_height.get()).max(0.0)
    }

    fn offset_at_limit(&self, max: f32) -> f32 {
        let offset = self.offset.get();
        if offset.is_finite() {
            offset.clamp(0.0, max)
        } else {
            0.0
        }
    }

    fn set_offset(&self, offset: f32, max: f32) -> bool {
        let next = offset.clamp(0.0, max);
        next != self.offset_at_limit(max) && self.offset.set(next)
    }

    fn layout(&self, bounds: Bounds, padding: Insets) -> ScrollLayout {
        let inner = padding.apply(bounds);
        let full_height = self.content_height();
        let max_offset = (full_height - inner.height).max(0.0);
        // 槽位独立于外框，键盘缩短画布时内容宽度保持稳定。
        let gutter_width = if self.compact {
            0.0
        } else {
            self.props.gutter_width(inner.width, max_offset > 0.0)
        };
        let content = Bounds {
            width: inner.width - gutter_width,
            ..inner
        };
        let mut gutter = Bounds {
            x: content.x + content.width,
            width: gutter_width,
            ..inner
        };
        self.viewport_height.set(content.height);

        let mut track = Bounds::default();
        let mut thumb = Bounds::default();
        let visible = max_offset > 0.0 || self.props.scrollbar == MinecraftScrollbarMode::Always;
        let (edge, track_width, thumb_width) = if self.compact {
            (COMPACT_INSET, COMPACT_THUMB_WIDTH, COMPACT_THUMB_WIDTH)
        } else {
            (SCROLLBAR_EDGE, TRACK_WIDTH, THUMB_WIDTH)
        };
        let fits = if self.compact {
            self.props.scrollbar != MinecraftScrollbarMode::Hidden
                && inner.width >= edge * 2.0 + thumb_width
        } else {
            gutter_width > 0.0
        };
        if visible && fits && inner.height > edge * 2.0 {
            track = Bounds {
                x: inner.x + inner.width - edge - track_width,
                y: inner.y + edge,
                width: track_width,
                height: inner.height - edge * 2.0,
            };
            let proportional_height =
                track.height * content.height / full_height.max(content.height);
            let min_height = MIN_THUMB_HEIGHT.min(track.height * 0.75);
            let thumb_height = proportional_height.clamp(min_height, track.height);
            let progress = if max_offset > 0.0 {
                self.offset_at_limit(max_offset) / max_offset
            } else {
                0.0
            };
            thumb = Bounds {
                x: track.x + (track.width - thumb_width) * 0.5,
                y: track.y + (track.height - thumb_height) * progress,
                width: thumb_width,
                height: thumb_height,
            };
            // 折叠侧栏只让可见滑块接收拖动，其余区域交给下方的导航项。
            if self.compact
                && (self.fade.opacity > 0 || self.props.scrollbar == MinecraftScrollbarMode::Always)
            {
                gutter = Bounds {
                    x: thumb.x - edge,
                    width: thumb.width + edge * 2.0,
                    ..thumb
                };
            }
        }
        self.gutter.set(gutter);
        ScrollLayout {
            content,
            gutter,
            track,
            thumb,
            max_offset,
        }
    }

    fn paint_rows(&self, content: Bounds, offset: f32, disabled: bool, out: &mut Vec<Command>) {
        let row_height = self.row_height();
        let visible_start = (offset / row_height).floor() as usize;
        let visible_end = ((offset + content.height) / row_height).ceil() as usize;
        out.push(Command::PushClip(content));
        // 只读取可见项的文案绑定，长列表无需逐项绘制。
        for index in visible_start..visible_end.min(self.props.items.len()) {
            let row = Bounds {
                y: content.y + index as f32 * row_height - offset,
                height: row_height,
                ..content
            };
            rect(
                out,
                row.x,
                row.y + row.height - BORDER_WIDTH,
                row.width,
                BORDER_WIDTH,
                0xff48494a,
            );
            label(
                out,
                &self.props.items[index].get(),
                Insets::from(4.0).apply(row),
                self.props.font_size,
                if disabled { DISABLED_SHADOW } else { TEXT },
                false,
            );
        }
        out.push(Command::PopClip);
    }
    fn paint_view(
        &self,
        bounds: Bounds,
        padding: Insets,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let disabled = self.props.disabled.get();
        let interior = if !disabled && state.focused {
            0xff48494a
        } else {
            INK
        };
        if let Some(popup) = &self.props.popup {
            if self.props.frame {
                popup.elevation.paint(out, bounds);
                ore_ui::paint_bevel(
                    out,
                    bounds,
                    Bevel {
                        face: if popup.menu { SURFACE } else { SURFACE_LIGHT },
                        light: DISABLED_EDGE,
                        shade: DISABLED_EDGE,
                    },
                );
            }
        } else if self.props.frame {
            ore_ui::paint_framed(out, bounds, Bevel::flat(SURFACE), interior, (0.0, INK));
        }
        let layout = self.layout(bounds, padding);
        let content = layout.content;
        if content.width <= 0.0 || content.height <= 0.0 {
            return;
        }

        if !self.props.uses_children {
            self.paint_rows(
                content,
                self.offset_at_limit(layout.max_offset),
                disabled,
                out,
            );
        }

        let track = layout.track;
        if track.width <= 0.0 || track.height <= 0.0 {
            return;
        }
        let opacity = match self.props.scrollbar {
            MinecraftScrollbarMode::Always => 255,
            MinecraftScrollbarMode::Hidden => return,
            MinecraftScrollbarMode::Auto if self.drag.is_some() => 255,
            MinecraftScrollbarMode::Auto => self.fade.opacity,
        };
        if opacity == 0 {
            return;
        }
        if self.compact {
            let thumb = layout.thumb;
            let color = if disabled { DISABLED_SHADOW } else { TEXT };
            rect(
                out,
                thumb.x,
                thumb.y,
                thumb.width,
                thumb.height,
                (color & 0x00ff_ffff) | (u32::from(opacity) << 24),
            );
            return;
        }
        // 轨道、黑边和滑块作为一组淡出，避免下层轨道透过滑块。
        if opacity < 255 {
            out.push(Command::PushRoundedClip {
                bounds: layout.gutter,
                radius: 0.0,
                opacity,
            });
        }
        rect(out, track.x, track.y, track.width, track.height, 0xff58585a);
        let hovered = state
            .pointer
            .is_some_and(|(x, y)| layout.thumb.contains(x, y));
        let (palette, border, shadow) = if disabled {
            (Bevel::flat(DISABLED_SHADOW), DISABLED_EDGE, 0xff8c8d90)
        } else {
            (
                Bevel {
                    face: if hovered { 0xfff9fafa } else { 0xffe6e8eb },
                    light: 0xfff9fafa,
                    shade: 0xfff9fafa,
                },
                0xff000000,
                0xff58585a,
            )
        };
        ore_ui::paint_framed(out, layout.thumb, palette, border, (4.0, shadow));
        if opacity < 255 {
            out.push(Command::PopClip);
        }
    }

    fn scroll(&mut self, delta: f32) -> bool {
        if self.props.disabled.get() || !delta.is_finite() {
            return false;
        }
        self.inertia = None;
        let limit = self.offset_limit();
        // 到达边界时返回 false，让外层场景继续处理滚轮。
        self.set_offset(self.offset_at_limit(limit) - delta, limit)
    }

    fn handle_key(&mut self, key: Key) -> bool {
        if self.props.disabled.get() {
            return false;
        }
        let limit = self.offset_limit();
        let current = self.offset_at_limit(limit);
        let next = match key {
            Key::Up => current - self.row_height(),
            Key::Down => current + self.row_height(),
            Key::Home => 0.0,
            Key::End => limit,
            _ => return false,
        };
        self.inertia = None;
        self.set_offset(next, limit)
    }

    fn advance(&mut self, now: u64) -> Option<u64> {
        let moving = self.advance_inertia(now);
        if self.props.scrollbar != MinecraftScrollbarMode::Auto {
            return moving.then_some(0);
        }
        // 订阅偏移信号，滚轮、键盘、外部绑定和惯性共用同一条淡出时间线。
        let offset = self.offset_at_limit(f32::MAX);
        let delay = self.fade.advance(
            now,
            offset,
            self.activity.get(),
            self.drag.is_some() || moving,
        );
        if moving { Some(0) } else { delay }
    }

    fn advance_inertia(&mut self, now: u64) -> bool {
        let Some(mut motion) = self.inertia.take() else {
            return false;
        };
        let limit = self.offset_limit();
        let offset = self.offset.peek().clamp(0.0, limit);
        if self.props.disabled.get() || motion.offset != offset {
            // 禁用、导航重置滚动信号或尺寸变化之后停止旧的动量。
            return false;
        }
        let decay = (-(now.saturating_sub(motion.time) as f32) / FLING_DECAY_MS).exp();
        let next = (offset + motion.speed * FLING_DECAY_MS * (1.0 - decay)).clamp(0.0, limit);
        if next != offset {
            self.offset.set(next);
        }
        motion.speed *= decay;
        let reached_edge =
            (next == 0.0 && motion.speed < 0.0) || (next == limit && motion.speed > 0.0);
        if reached_edge || motion.speed.abs() < MIN_FLING_SPEED {
            return false;
        }
        motion.time = now;
        motion.offset = next;
        self.inertia = Some(motion);
        true
    }

    fn drag_pointer(
        &mut self,
        bounds: Bounds,
        padding: Insets,
        pointer: Pointer,
        now: u64,
    ) -> bool {
        if self.props.disabled.get() || matches!(pointer, Pointer::Cancel) {
            self.inertia = None;
            return self.replace_drag(None).is_some();
        }
        let layout = self.layout(bounds, padding);
        match pointer {
            Pointer::Down { x, y } if layout.max_offset > 0.0 => {
                self.inertia = None;
                if layout.gutter.contains(x, y) && layout.thumb_travel() > 0.0 {
                    let grab_offset = if self.compact || layout.thumb.contains(x, y) {
                        y - layout.thumb.y
                    } else {
                        let half = layout.thumb.height * 0.5;
                        self.set_offset(layout.offset_for_thumb(y - half), layout.max_offset);
                        half
                    };
                    self.replace_drag(Some(Drag::Thumb { grab_offset }));
                    true
                } else if layout.content.contains(x, y) {
                    // 组合视图的内容区拖动由场景确认方向后才交给这里。
                    self.replace_drag(Some(Drag::Content {
                        last_y: y,
                        motion: DragMotion::new(y, now),
                    }));
                    true
                } else {
                    false
                }
            }
            Pointer::Move { y, .. } if y.is_finite() => {
                let offset = self.offset_at_limit(layout.max_offset);
                let next = match &mut self.drag {
                    Some(Drag::Content { last_y, motion }) => {
                        // 每次只应用新位移，边界外的拖动不会积累，也不会还原旧位置。
                        let next = offset + *last_y - y;
                        *last_y = y;
                        motion.update(y, now);
                        next
                    }
                    Some(Drag::Thumb { grab_offset }) => layout.offset_for_thumb(y - *grab_offset),
                    None => return false,
                };
                self.set_offset(next, layout.max_offset)
            }
            Pointer::Up { y, .. } => {
                match self.replace_drag(None) {
                    Some(Drag::Content { motion, .. }) => {
                        // 抬手坐标可能轻微偏移，保留最后一次拖动的位置和速度。
                        self.inertia = motion.release(now, self.offset_at_limit(layout.max_offset));
                    }
                    Some(Drag::Thumb { grab_offset }) if y.is_finite() => {
                        self.set_offset(
                            layout.offset_for_thumb(y - grab_offset),
                            layout.max_offset,
                        );
                    }
                    Some(Drag::Thumb { .. }) => {}
                    None => return false,
                }
                true
            }
            _ => false,
        }
    }
}
