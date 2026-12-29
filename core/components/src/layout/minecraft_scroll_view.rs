/*! 可独立滚动的控件容器和文字列表，提供滚轮、键盘和拖动操作。 */

use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    rc::Rc,
};

use minecraftui_runtime::{
    Activation, Binding, BorderEdges, BorderFrame, Bounds, Command, Component, ComponentContext,
    Element, ElementExt, Insets, Key, Layout, Length, Node, Pointer, RectFrame, ScrollInput,
    SemanticRole, Signal, VisualState,
};

use crate::ore_ui::{
    self, Bevel, DISABLED_EDGE, DISABLED_SHADOW, Elevation, INK, TEXT, label, rect,
};
use crate::oreui_colors::{SURFACE, SURFACE_LIGHT};
use crate::oreui_size::BORDER_WIDTH;

/** 布局时为常驻滚动条预留的宽度。 */
const GUTTER: f32 = 22.0;
/** 滚动条与视口边缘的间距。 */
const SCROLLBAR_EDGE: f32 = 8.0;
/** 常驻滚动轨道的宽度。 */
const TRACK_WIDTH: f32 = 6.0;
/** 常驻滚动条滑块的宽度。 */
const THUMB_WIDTH: f32 = 12.0;
/** 浮动滚动条滑块的宽度。 */
const OVERLAY_THUMB_WIDTH: f32 = 4.0;
/** 浮动滚动条与视口边缘的距离。 */
const OVERLAY_INSET: f32 = 2.0;
/** 停止滚动后保持滑块可见的毫秒数。 */
const SCROLLBAR_HOLD_MS: u64 = 600;
/** 滚动条淡出过程持续的毫秒数。 */
const SCROLLBAR_FADE_MS: u64 = 200;
/** 滚动条滑块能缩小到的最小高度。 */
const MIN_THUMB_HEIGHT: f32 = 35.0;
/** 释放拖动时启动惯性滚动的最低速度。 */
const MIN_FLING_SPEED: f32 = 0.04;
/** 限制快速轻扫时的惯性初速度。 */
const MAX_FLING_SPEED: f32 = 8.0;
/** 惯性速度随时间衰减的毫秒尺度。 */
const FLING_DECAY_MS: f32 = 190.0;
/** 估算释放速度所用的最近采样时长，单位为毫秒。 */
const VELOCITY_WINDOW_MS: u64 = 80;
/** 估算滚动速度时最多保留的采样数。 */
const VELOCITY_CAPACITY: usize = 24;
/** 估算滚动速度时忽略的微小抖动。 */
const VELOCITY_JITTER: f32 = 0.75;
/** 松开前允许继续触发惯性滚动的最大停顿毫秒数。 */
const MAX_RELEASE_PAUSE_MS: u64 = 90;
/** 可滚动视口的最小高度。 */
const MIN_VIEWPORT_HEIGHT: f32 = 128.0;
/** 滚动内容与视口边缘之间的默认留白。 */
const DEFAULT_PADDING: Insets = Insets {
    left: 4.0,
    top: 2.0,
    right: 0.0,
    bottom: 2.0,
};

/** 区分拖动正文和拖动滚动条滑块。 */
enum Drag {
    /** 拖动正文改变滚动偏移。 */
    Content {
        /** 上次拖动事件的纵坐标。 */
        last_y: f32,
        /** 在相邻帧之间保留的运动状态。 */
        motion: DragMotion,
    },
    /** 拖动滑块按轨道比例换算滚动偏移。 */
    Thumb {
        /** 按下点到滑块参考位置的距离。 */
        grab_offset: f32,
    },
}

/** 跟踪拖动位置、时间和惯性初速度。 */
struct DragMotion {
    /** 用于估算拖动速度的近期位置样本。 */
    positions: VecDeque<(u64, f32)>,
    /** 内容排列方向。 */
    direction: f32,
}

impl DragMotion {
    /** 记录拖动开始的坐标与时刻。 */
    fn new(y: f32, now: u64) -> Self {
        let mut positions = VecDeque::with_capacity(VELOCITY_CAPACITY);
        positions.push_back((now, y));
        Self {
            positions,
            direction: 0.0,
        }
    }

    /** 按连续指针事件估算当前位置与速度。 */
    fn update(&mut self, y: f32, now: u64) {
        let (last_time, last_y) = *self.positions.back().expect("拖动始终有起点");
        let delta = last_y - y;
        /* 微小偏移仍参与绘制，但等累计够距离才参与测速。 */
        if delta.abs() < VELOCITY_JITTER {
            return;
        }
        let direction = delta.signum();
        if self.direction != 0.0 && self.direction != direction {
            /* 转向时只用新方向的轨迹，避免松手后向回甩。 */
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

    /** 根据抬起时间和最近速度决定是否开始惯性滚动。 */
    fn release(&self, now: u64, offset: f32) -> Option<Inertia> {
        let &(end, y) = self.positions.back()?;
        /* 松手前停留过久视为主动停止，避免停住后仍继续滚动。 */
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

/** 松手后按时间推进的惯性滚动。 */
struct Inertia {
    /** 旋转动画的速度配置。 */
    speed: f32,
    /** 上次更新时的毫秒时间戳。 */
    time: u64,
    /** 沿当前主轴的逻辑偏移。 */
    offset: f32,
}

/** 滚动条的可见性不影响滚轮、触摸和键盘滚动。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftScrollbarMode {
    /** 滚动或在滚动槽内移动指针时显示，空闲后淡出，内容宽度保持稳定。 */
    #[default]
    Auto,
    /** 始终显示轨道和滑块。 */
    Always,
    /** 隐藏滚动条并释放滚动槽。 */
    Hidden,
}

/** 滚动条的放置方式独立于可见性。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftScrollbarPlacement {
    /** 在内容右侧留出独立的轨道和滑块空间。 */
    #[default]
    Reserved,
    /** 在内容上方绘制细滑块，内容使用完整视口宽度。 */
    Overlay,
    /** 在内容上方绘制与 Reserved 相同的轨道和立体滑块，保留完整内容宽度。 */
    OverlayWithTrack,
}

impl MinecraftScrollbarPlacement {
    /** 判断滚动条是否覆盖在正文上方。 */
    fn is_overlay(self) -> bool {
        self != Self::Reserved
    }
}

/** 保存滚动条活动后的淡出进度。 */
#[derive(Default)]
struct ScrollbarFade {
    /** 最近一次更新前保存的状态。 */
    previous: Option<(f32, u64)>,
    /** 滚动条开始淡出的时刻。 */
    fade_at: Option<u64>,
    /** 绘制时使用的不透明度。 */
    opacity: u8,
}

impl ScrollbarFade {
    /** 按单调时钟推进当前动画并报告是否需要后续帧。 */
    fn advance(&mut self, now: u64, offset: f32, activity: u64, active: bool) -> Option<u64> {
        /* 首次挂载或恢复位置时只记录初始值，避免闪现滚动条。 */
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
        /* 抬手后从松开时刻开始计时，按住不动时无需持续请求新帧。 */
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

/** 在有限视口内显示可滚动的内容。 */
#[derive(Clone)]
pub struct MinecraftScrollView {
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 按声明顺序排列的项目。 */
    items: Vec<Binding<String>>,
    /** 是否以子节点代替内置文本行。 */
    uses_children: bool,
    /** 可由外部读写的逻辑滚动偏移。 */
    offset: Option<Signal<f32>>,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 是否绘制滚动区域外框。 */
    frame: bool,
    /** 滚动条的可见性设置。 */
    scrollbar: MinecraftScrollbarMode,
    /** 相对锚点的首选位置。 */
    placement: MinecraftScrollbarPlacement,
    /** 滚动视口的浮层表面设置。 */
    popup: Option<PopupSurface>,
}

/** 滚动内容内部浮层使用的背景。 */
#[derive(Clone)]
struct PopupSurface {
    /** 选项菜单的展示配置。 */
    menu: bool,
    /** 视口的逻辑高度。 */
    viewport_height: Rc<Cell<f32>>,
    /** 表面的立体边缘高度。 */
    elevation: Elevation,
}

/** 保存当前滚动偏移、拖动、惯性和滚动条状态。 */
struct ScrollState {
    /** 此次挂载所使用的控件声明。 */
    props: MinecraftScrollView,
    /** 可由外部读写的逻辑滚动偏移。 */
    offset: Signal<f32>,
    /** 子节点提供的实际内容高度。 */
    children_height: Cell<f32>,
    /** 虚拟列表中包括离屏条目的总高度。 */
    virtual_height: Option<Signal<f32>>,
    /* 视口、轨道和滑块共用最近一次布局，前景绘制与指针命中使用相同坐标。 */
    /** 最近一次完成的视口布局，供命中测试复用。 */
    last_layout: Cell<ScrollLayout>,
    /** 指针是否停在滚动条滑块上。 */
    thumb_hovered: Cell<bool>,
    /** 滚动条淡出状态。 */
    fade: ScrollbarFade,
    /** 正在进行的指针拖动。 */
    drag: Option<Drag>,
    /** 最近一次滚动交互的时刻。 */
    activity: Signal<u64>,
    /** 松手后仍在进行的惯性滚动。 */
    inertia: Option<Inertia>,
}

/** 滚动条命中检测使用的交互区域。 */
#[derive(Clone)]
struct ScrollPart {
    /** 挂载期间保留的交互状态。 */
    state: Rc<RefCell<ScrollState>>,
    /** 没有外部高度限制时的内容高度。 */
    natural_height: f32,
}

/** 将视口、正文和偏移换算为滚动条几何。 */
#[derive(Clone, Copy, Default)]
struct ScrollLayout {
    /** 参与滚动与裁剪的内容边界。 */
    content: Bounds,
    /** 滚动条完整的命中区域。 */
    bar_bounds: Bounds,
    /** 滑块可移动的轨道区域。 */
    track: Bounds,
    /** 当前滚动条滑块的逻辑矩形。 */
    thumb: Bounds,
    /** 滚动到内容末尾时的偏移上限。 */
    max_offset: f32,
}

impl ScrollLayout {
    /** 返回滑块在轨道上的可用行程。 */
    fn thumb_travel(&self) -> f32 {
        self.track.height - self.thumb.height
    }

    /** 将滚动条滑块位置映射为正文偏移。 */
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
    /** 溢出时滚动条独立占用的逻辑宽度。 */
    pub const SCROLLBAR_GUTTER: f32 = GUTTER;

    /** 按条目顺序创建滚动视图。 */
    pub fn new(items: Vec<Binding<String>>) -> Self {
        Self {
            disabled: false.into(),
            items,
            uses_children: false,
            offset: None,
            font_size: 15.0,
            frame: false,
            scrollbar: MinecraftScrollbarMode::Auto,
            placement: MinecraftScrollbarPlacement::Reserved,
            popup: None,
        }
    }

    /** 提供按显示顺序排列的条目。 */
    pub fn items(mut self, items: Vec<Binding<String>>) -> Self {
        self.items = items;
        self
    }

    /** 由场景布局和裁剪实际子控件，滚动视图只绘制外框和滚动条。 */
    pub fn with_children(mut self) -> Self {
        self.uses_children = true;
        self.items.clear();
        self
    }

    /** 下拉选项复用滚动视口，面框沿用浮层配色。 */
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

    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    /** 绑定从列表顶部量起的滚动距离，单位为逻辑像素。 */
    pub fn bind_offset(mut self, offset: impl Into<Signal<f32>>) -> Self {
        self.offset = Some(offset.into());
        self
    }

    /** 设置是否绘制外框，适合相邻视口共用一条分隔线。 */
    pub fn frame(mut self, frame: bool) -> Self {
        self.frame = frame;
        self
    }

    /** 设置滚动条的可见策略。 */
    pub fn scrollbar(mut self, mode: MinecraftScrollbarMode) -> Self {
        self.scrollbar = mode;
        self
    }

    /** 设置滚动条叠放或预留空间的方式。 */
    pub fn scrollbar_placement(mut self, placement: MinecraftScrollbarPlacement) -> Self {
        self.placement = placement;
        self
    }

    /** 计算滚动条应为自身预留的宽度。 */
    fn gutter_width(&self, width: f32, overflow: bool) -> f32 {
        if self.placement.is_overlay() {
            return 0.0;
        }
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

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 按已经摆放的滚动内容区高度声明虚拟列表的行。 */
    pub(crate) fn render_virtual(
        &self,
        context: &mut ComponentContext<'_>,
        rows: impl FnOnce(f32) -> Vec<Node>,
    ) -> Element {
        let state = self.state(context);
        /* 首次摆放前不猜测视口大小，避免提前截断靠近末尾的恢复请求。 */
        let height = state
            .borrow_mut()
            .virtual_height
            .get_or_insert_with(|| Signal::new(0.))
            .get();
        self.element(state, context.layout())
            .with_children(0.0, rows(height))
    }

    /** 初始化视口滚动、输入与动画状态。 */
    fn new_state(&self) -> Rc<RefCell<ScrollState>> {
        Rc::new(RefCell::new(ScrollState {
            props: self.clone(),
            offset: self.offset.clone().unwrap_or_else(|| Signal::new(0.0)),
            children_height: Cell::new(0.0),
            virtual_height: None,
            last_layout: Cell::default(),
            thumb_hovered: Cell::default(),
            fade: ScrollbarFade::default(),
            drag: None,
            activity: Signal::new(0),
            inertia: None,
        }))
    }

    /** 取得同一挂载中的滚动状态。 */
    fn state(&self, context: &mut ComponentContext<'_>) -> Rc<RefCell<ScrollState>> {
        let font_size = context.font_size(self.font_size);
        let state = context.state(|| self.new_state()).clone();
        state.borrow_mut().update(self, font_size);
        state
    }

    /** 使用当前滚动状态构建可参与输入的视口。 */
    fn element(&self, state: Rc<RefCell<ScrollState>>, layout: Layout) -> Element {
        /* 文字列表由视口自行绘制，显式 Auto 时按实际行数计算高度。 */
        let natural_height = if !self.uses_children && layout.height_rule == Some(Length::Auto) {
            let padding = if layout.padding.is_none() {
                DEFAULT_PADDING.top + DEFAULT_PADDING.bottom
            } else {
                0.0
            };
            state.borrow().content_height() + padding
        } else {
            MIN_VIEWPORT_HEIGHT.max(state.borrow().row_height() * 4.0)
        };
        let part = ScrollPart {
            state: state.clone(),
            natural_height,
        };
        let element = Element::new(part.clone())
            .track_pointer()
            .with_scroll_input(part)
            .with_timed_animation(move |now| state.borrow_mut().advance(now));
        if self.popup.is_some() {
            element.with_activation(Activation::new(SemanticRole::Option, false.into(), |_| {
                None
            }))
        } else {
            element
        }
    }
}

impl Component for MinecraftScrollView {
    /** 将滚动视图的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        self.element(self.state(context), context.layout())
    }
}

impl ElementExt for ScrollPart {
    /** 提供参与相邻边框合并的边缘信息。 */
    fn border_frame(&self) -> Option<BorderFrame> {
        let state = self.state.borrow();
        /* 浮层菜单自行处理阴影和外框，嵌套视口只在显式要求时合并。 */
        (state.props.frame && state.props.popup.is_none())
            .then(|| BorderFrame::new(INK, BorderEdges::ALL).explicit())
    }

    /** 读取滚动部件预先计算的自然高度。 */
    fn height(&self) -> f32 {
        self.natural_height
    }

    /** 按当前滚动位置绘制视口与滑块。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        self.state
            .borrow()
            .paint_view(bounds, padding.unwrap_or(DEFAULT_PADDING), state, out);
    }
}

impl ScrollInput for ScrollPart {
    /** 返回滚动条需从内容区域扣除的宽度。 */
    fn reserved_width(&self, width: f32, padding: Option<Insets>) -> f32 {
        let insets = padding.unwrap_or(DEFAULT_PADDING);
        let remaining = width - insets.left - insets.right;
        let extra = if padding.is_none() {
            insets.left + insets.right
        } else {
            0.0
        };
        extra + self.state.borrow().props.gutter_width(remaining, false)
    }

    /** 返回当前是否禁止交互。 */
    fn disabled(&self) -> bool {
        self.state.borrow().props.disabled.get()
    }

    /** 判断此节点能否作为独立焦点目标。 */
    fn focusable(&self) -> bool {
        let state = self.state.borrow();
        if state.props.popup.is_some() {
            return false;
        }
        if state.props.uses_children {
            state.offset_limit() > 0.0
        } else {
            !state.props.items.is_empty()
        }
    }

    /** 在控件局部区域执行命中测试。 */
    fn hit(&self, bounds: Bounds, x: f32, y: f32) -> bool {
        let state = self.state.borrow();
        if state.props.popup.is_some() {
            return bounds.contains(x, y);
        }
        /* 实际子控件自行命中。滚动视图从滚动条槽直接捕获指针。 */
        if state.props.uses_children {
            state.hit_scrollbar(x, y)
        } else {
            bounds.contains(x, y)
        }
    }

    /** 判断子树是否跟随当前滚动偏移。 */
    fn scrolls_children(&self) -> bool {
        self.state.borrow().props.uses_children
    }

    /** 测试指针是否落在上层操作区域。 */
    fn hit_overlay(&self, x: f32, y: f32) -> bool {
        let state = self.state.borrow();
        state.props.placement.is_overlay() && state.hit_scrollbar(x, y)
    }

    /** 在子内容绘制后记录上层装饰命令。 */
    fn paint_overlay(&self, out: &mut Vec<Command>) {
        let state = self.state.borrow();
        if state.props.uses_children && state.props.placement.is_overlay() {
            state.paint_scrollbar(state.last_layout.get(), state.thumb_hovered.get(), out);
        }
    }

    /** 同步当前指针的悬停状态。 */
    fn hover(&mut self, x: f32, y: f32) {
        let state = self.state.borrow();
        if state.hit_scrollbar(x, y) && state.offset_limit() > 0.0 {
            state.note_activity();
        }
    }

    /** 返回子内容的可见区域。 */
    fn child_viewport(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        children_height: f32,
    ) -> Option<(Bounds, f32)> {
        let state = self.state.borrow();
        let padding = padding.unwrap_or(DEFAULT_PADDING);
        state.children_height.set(children_height.max(0.0));
        let layout = state.layout(bounds, padding);
        if !state.props.uses_children {
            return None;
        }
        let offset = state.offset_at_limit(layout.max_offset);
        if let Some(height) = &state.virtual_height {
            height.set(layout.content.height);
            /* 仅在视口真正摆放后更新外部偏移，避免按估计高度丢失滚动位置。 */
            state.offset.set(offset);
        }
        if let Some(popup) = &state.props.popup {
            popup.viewport_height.set(layout.content.height);
        }
        Some((layout.content, offset))
    }

    /** 调整滚动偏移，让目标区域进入视口。 */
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

    /** 消费滚动增量并报告是否实际移动。 */
    fn scroll(&mut self, delta: f32) -> bool {
        self.state.borrow_mut().scroll(delta)
    }
    /** 处理键盘输入，返回事件是否被消费。 */
    fn key(&mut self, key: Key) -> bool {
        self.state.borrow_mut().handle_key(key)
    }

    /** 处理指针按下、移动、抬起与取消事件。 */
    fn pointer(&mut self, bounds: Bounds, padding: Option<Insets>, pointer: Pointer) -> bool {
        self.pointer_at(bounds, padding, pointer, 0)
    }

    /** 使用事件时间戳处理指针输入。 */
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

    /** 停止剩余的惯性滚动。 */
    fn stop_inertia(&mut self) {
        self.state.borrow_mut().inertia = None;
    }

    /** 终止本次手势并释放临时状态。 */
    fn cancel(&mut self) {
        let mut state = self.state.borrow_mut();
        state.replace_drag(None);
        state.inertia = None;
    }
}

impl ScrollState {
    /* 指针停在滚动槽内时，停止移动即可正常淡出。 */
    /** 记录最近交互时间，并让滚动条重新可见。 */
    fn note_activity(&self) {
        if self.props.scrollbar == MinecraftScrollbarMode::Auto {
            self.activity.set(self.activity.peek().wrapping_add(1));
        }
    }

    /** 更新当前拖动方式和关联数据。 */
    fn replace_drag(&mut self, drag: Option<Drag>) -> Option<Drag> {
        if self.drag.is_some() != drag.is_some() {
            self.note_activity();
        }
        std::mem::replace(&mut self.drag, drag)
    }

    /** 同步滚动配置，保留仍处于合法范围的偏移。 */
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
        let changed_bar =
            self.props.scrollbar != next.scrollbar || self.props.placement != next.placement;
        if changed_content || changed_bar {
            /* 绑定或布局模式变化后，旧滑块的抓取位置已失效。 */
            self.replace_drag(None);
            self.inertia = None;
            self.fade = ScrollbarFade::default();
            self.last_layout.set(ScrollLayout::default());
            self.thumb_hovered.set(false);
        }
        self.props = next.clone();
        self.props.font_size = font_size;
    }

    /** 从文字大小和留白计算普通文本行的高度。 */
    fn row_height(&self) -> f32 {
        28.0_f32.max(self.props.font_size + 8.0)
    }

    /** 计算滚动内容的实际总高度。 */
    fn content_height(&self) -> f32 {
        if self.props.uses_children {
            self.children_height.get()
        } else {
            self.row_height() * self.props.items.len() as f32
        }
    }

    /** 根据内容和视口高度确定最大滚动偏移。 */
    fn offset_limit(&self) -> f32 {
        self.last_layout.get().max_offset
    }

    /** 在给定上限内读取合法滚动位置。 */
    fn offset_at_limit(&self, max: f32) -> f32 {
        let offset = self.offset.get();
        if offset.is_finite() {
            offset.clamp(0.0, max)
        } else {
            0.0
        }
    }

    /** 更新有效偏移，并向外部同步变化。 */
    fn set_offset(&self, offset: f32, max: f32) -> bool {
        let next = offset.clamp(0.0, max);
        next != self.offset_at_limit(max) && self.offset.set(next)
    }

    /** 根据容器边界和当前偏移计算轨道与滑块区域。 */
    fn layout(&self, bounds: Bounds, padding: Insets) -> ScrollLayout {
        let inner = padding.apply(bounds);
        let full_height = self.content_height();
        let max_offset = (full_height - inner.height).max(0.0);
        let gutter_width = self.props.gutter_width(inner.width, max_offset > 0.0);
        let content = Bounds {
            width: inner.width - gutter_width,
            ..inner
        };
        /* 覆盖模式只分配绘制区域。完整滑块恰好放进 Gallery 已有的右侧页边距。 */
        let (bar_width, edge, track_width, thumb_width) = match self.props.placement {
            MinecraftScrollbarPlacement::Reserved => {
                (gutter_width, SCROLLBAR_EDGE, TRACK_WIDTH, THUMB_WIDTH)
            }
            MinecraftScrollbarPlacement::OverlayWithTrack => {
                (THUMB_WIDTH, SCROLLBAR_EDGE, TRACK_WIDTH, THUMB_WIDTH)
            }
            MinecraftScrollbarPlacement::Overlay => (
                OVERLAY_THUMB_WIDTH + 2.0 * OVERLAY_INSET,
                OVERLAY_INSET,
                OVERLAY_THUMB_WIDTH,
                OVERLAY_THUMB_WIDTH,
            ),
        };
        let bar_bounds = Bounds {
            x: inner.x + inner.width - bar_width,
            width: bar_width,
            ..inner
        };

        let mut track = Bounds::default();
        let mut thumb = Bounds::default();
        let visible = max_offset > 0.0 || self.props.scrollbar == MinecraftScrollbarMode::Always;
        let fits = bar_width > 0.0 && inner.width >= bar_width && inner.height > edge * 2.0;
        if visible && fits && self.props.scrollbar != MinecraftScrollbarMode::Hidden {
            track = Bounds {
                x: bar_bounds.x + (bar_width - track_width) * 0.5,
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
        }
        let layout = ScrollLayout {
            content,
            bar_bounds,
            track,
            thumb,
            max_offset,
        };
        self.last_layout.set(layout);
        layout
    }

    /** 判断指针命中的是滑块、空轨道还是正文。 */
    fn hit_scrollbar(&self, x: f32, y: f32) -> bool {
        let layout = self.last_layout.get();
        if !self.props.placement.is_overlay() {
            return layout.bar_bounds.contains(x, y);
        }
        /* 覆盖内容时，只在可见且可滚动的轨道和滑块上拦截输入。 */
        if self.opacity() == 0 || layout.max_offset <= 0.0 {
            return false;
        }
        if self.props.placement == MinecraftScrollbarPlacement::Overlay {
            let target = Bounds {
                x: layout.bar_bounds.x,
                width: layout.bar_bounds.width,
                ..layout.thumb
            };
            return target.contains(x, y);
        }
        layout.thumb.contains(x, y) || layout.track.contains(x, y)
    }

    /** 只为进入可见范围的文本行记录命令。 */
    fn paint_rows(&self, content: Bounds, offset: f32, disabled: bool, out: &mut Vec<Command>) {
        let row_height = self.row_height();
        let visible_start = (offset / row_height).floor() as usize;
        let visible_end = ((offset + content.height) / row_height).ceil() as usize;
        out.push(Command::PushClip(content));
        /* 只读取可见项的文案绑定，长列表无需逐项绘制。 */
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
    /** 绘制视口内的内容并应用裁剪。 */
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
            RectFrame::paint_framed_edges(
                out,
                bounds,
                [SURFACE; 3],
                interior,
                (0.0, INK),
                state.frame_edges(INK, interior),
            );
        }
        let layout = if self.props.uses_children {
            self.last_layout.get()
        } else {
            self.layout(bounds, padding)
        };
        let hovered = state
            .pointer
            .is_some_and(|(x, y)| layout.thumb.contains(x, y));
        if self.props.placement.is_overlay() && self.props.uses_children {
            /* 子控件绘制完成后再画滚动条，确保它位于列表行和面板上方。 */
            self.thumb_hovered.set(hovered);
            return;
        }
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

        self.paint_scrollbar(layout, hovered, out);
    }

    /** 按滚动布局绘制轨道和滑块。 */
    fn paint_scrollbar(&self, layout: ScrollLayout, hovered: bool, out: &mut Vec<Command>) {
        let track = layout.track;
        if track.width <= 0.0 || track.height <= 0.0 {
            return;
        }
        let opacity = self.opacity();
        if opacity == 0 {
            return;
        }
        let disabled = self.props.disabled.get();
        if self.props.placement == MinecraftScrollbarPlacement::Overlay {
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
        /* 轨道、黑边和滑块作为一组淡出，避免下层轨道透过滑块。 */
        if opacity < 255 {
            out.push(Command::PushRoundedClip {
                bounds: layout.bar_bounds,
                radius: 0.0,
                opacity,
            });
        }
        rect(out, track.x, track.y, track.width, track.height, 0xff58585a);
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

    /** 根据滚动活动和淡出状态计算透明度。 */
    fn opacity(&self) -> u8 {
        match self.props.scrollbar {
            MinecraftScrollbarMode::Always => 255,
            MinecraftScrollbarMode::Hidden => 0,
            MinecraftScrollbarMode::Auto if self.drag.is_some() => 255,
            MinecraftScrollbarMode::Auto => self.fade.opacity,
        }
    }

    /** 对当前滚动范围应用增量。 */
    fn scroll(&mut self, delta: f32) -> bool {
        if self.props.disabled.get() || !delta.is_finite() {
            return false;
        }
        self.inertia = None;
        let limit = self.offset_limit();
        /* 到达边界时返回 false，让外层场景继续处理滚轮。 */
        self.set_offset(self.offset_at_limit(limit) - delta, limit)
    }

    /** 处理方向键、翻页和跳转到首尾的请求。 */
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

    /** 按单调时钟推进当前动画并报告是否需要后续帧。 */
    fn advance(&mut self, now: u64) -> Option<u64> {
        let moving = self.advance_inertia(now);
        if self.props.scrollbar != MinecraftScrollbarMode::Auto {
            return moving.then_some(0);
        }
        /* 订阅偏移信号，滚轮、键盘、外部绑定和惯性共用同一条淡出时间线。 */
        let offset = self.offset_at_limit(f32::MAX);
        let delay = self.fade.advance(
            now,
            offset,
            self.activity.get(),
            self.drag.is_some() || moving,
        );
        if moving { Some(0) } else { delay }
    }

    /** 依据经过的时间更新速度与偏移，到达边缘后停止。 */
    fn advance_inertia(&mut self, now: u64) -> bool {
        let Some(mut motion) = self.inertia.take() else {
            return false;
        };
        let limit = self.offset_limit();
        let offset = self.offset.peek().clamp(0.0, limit);
        if self.props.disabled.get() || motion.offset != offset {
            /* 禁用、导航重置滚动信号或尺寸变化之后停止旧的动量。 */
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

    /** 根据当前拖动种类更新正文位置或滚动条。 */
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
                if self.hit_scrollbar(x, y) && layout.thumb_travel() > 0.0 {
                    let grab_offset = if self.props.placement
                        == MinecraftScrollbarPlacement::Overlay
                        || layout.thumb.contains(x, y)
                    {
                        y - layout.thumb.y
                    } else {
                        let half = layout.thumb.height * 0.5;
                        self.set_offset(layout.offset_for_thumb(y - half), layout.max_offset);
                        half
                    };
                    self.replace_drag(Some(Drag::Thumb { grab_offset }));
                    true
                } else if layout.content.contains(x, y) {
                    /* 组合视图的内容区拖动由场景确认方向后才交给这里。 */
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
                        /* 每次只应用新位移，边界外的拖动不会积累，也不会还原旧位置。 */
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
                        /* 抬手坐标可能轻微偏移，保留最后一次拖动的位置和速度。 */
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
