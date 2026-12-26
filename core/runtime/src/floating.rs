/*! 锚定浮层与视口浮层的摆放和事件。 */

use std::{cell::Cell, rc::Rc};

thread_local! {
    /** 同窗口的遮罩、命中、绘制共用打开次序。普通重声明不重新置顶。 */
    static OPEN_SEQUENCE:Cell<u64>=const{Cell::new(0)};
}

/** 当前窗口内一个弹出层的锚点与开关。可绑定应用已有的开关，也可主动开启或关闭。 */
#[derive(Clone)]
pub struct LayerController {
    /** 该锚点和对应弹出层共享的实例标识。 */
    identity: Rc<()>,
    /** 控制浮层是否呈现的可写信号。 */
    open: crate::Signal<bool>,
}
impl Default for LayerController {
    /** 创建独立且初始关闭的浮层控制器。 */
    fn default() -> Self {
        Self::new()
    }
}
impl LayerController {
    /** 创建一个关闭的浮层。 */
    pub fn new() -> Self {
        Self::bind(&crate::Signal::new(false))
    }
    /** 与应用共享已有的可见性。 */
    pub fn bind(open: &crate::Signal<bool>) -> Self {
        Self {
            identity: Rc::new(()),
            open: open.clone(),
        }
    }
    /** 对已打开的层重复调用不会重复挂载。 */
    pub fn open(&self) -> bool {
        self.open.set(true)
    }
    /** 主动移除浮层。 */
    pub fn close(&self) -> bool {
        self.open.set(false)
    }
    /** 读取可见性并订阅变更。 */
    pub fn is_open(&self) -> bool {
        self.open.get()
    }
    /** 取得本次挂载的控制器标识，不能用于持久化。 */
    pub(crate) fn id(&self) -> usize {
        Rc::as_ptr(&self.identity) as usize
    }
}

use crate::{Bounds, Insets, Key, Sound};

/** 模态内容到可见区域边缘的默认留白。 */
const MODAL_MARGIN: f32 = 12.0;

/** 弹出层相对锚点的首选方向。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloatingSide {
    /** 优先显示在锚点上方。 */
    Top,
    /** 优先显示在锚点下方。 */
    Bottom,
    /** 优先显示在锚点起始侧。 */
    Start,
    /** 优先显示在锚点结束侧。 */
    End,
}

/** 弹出层沿锚点另一条轴的对齐方式。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FloatingAlign {
    /** 按交叉轴起点对齐。 */
    Start,
    /** 按交叉轴中心对齐。 */
    #[default]
    Center,
    /** 按交叉轴终点对齐。 */
    End,
}

/** 相对于锚点或根视口的摆放规则。 */
#[derive(Clone, Copy, Debug)]
pub struct FloatingPosition {
    /** 弹出层的首选方向。 */
    pub side: FloatingSide,
    /** 与锚点的交叉轴对齐方式。 */
    pub align: FloatingAlign,
    /** 弹出层和锚点之间的逻辑距离。 */
    pub gap: f32,
    /** 是否跟随锚点宽度。 */
    pub match_width: bool,
}

impl FloatingPosition {
    /** 按首选方向、对齐和间距创建定位规则。 */
    pub const fn new(side: FloatingSide, align: FloatingAlign, gap: f32) -> Self {
        Self {
            side,
            align,
            gap,
            match_width: false,
        }
    }

    /** 要求弹出内容跟随锚点宽度。 */
    pub const fn match_width(mut self) -> Self {
        self.match_width = true;
        self
    }

    /** 按实际可用空间计算位置，必要时翻转方向并限制范围。 */
    pub(crate) fn place(
        self,
        viewport: Bounds,
        anchor: Option<Bounds>,
        size: (f32, f32),
    ) -> Bounds {
        use FloatingSide::{Bottom, End, Start, Top};
        if viewport.is_empty() {
            return Bounds::default();
        }
        let (mut width, mut height) = (
            if self.match_width {
                anchor.map_or(size.0, |bounds| bounds.width)
            } else {
                size.0
            }
            .clamp(0.0, viewport.width),
            size.1.clamp(0.0, viewport.height),
        );
        let gap = self.gap.max(0.0);
        let right = viewport.x + viewport.width;
        let bottom = viewport.y + viewport.height;
        let (mut x, mut y);
        if let Some(anchor) = anchor {
            let (anchor_right, anchor_bottom) = (anchor.x + anchor.width, anchor.y + anchor.height);
            /* 当前边空间不足时，优先使用空间更大的对边。 */
            let before_x = anchor.x - viewport.x - gap;
            let after_x = right - anchor_right - gap;
            let before_y = anchor.y - viewport.y - gap;
            let after_y = bottom - anchor_bottom - gap;
            let side = match self.side {
                Top if before_y < height && after_y > before_y => Bottom,
                Bottom if after_y < height && before_y > after_y => Top,
                Start if before_x < width && after_x > before_x => End,
                End if after_x < width && before_x > after_x => Start,
                side => side,
            };
            /* 预留锚点空间。在窄视口中由浮层内容处理裁剪或滚动。 */
            match side {
                Top => height = height.min(before_y.max(0.0)),
                Bottom => height = height.min(after_y.max(0.0)),
                Start => width = width.min(before_x.max(0.0)),
                End => width = width.min(after_x.max(0.0)),
            }
            (x, y) = match side {
                Top => (
                    aligned(self.align, anchor.x, anchor.width, width),
                    anchor.y - gap - height,
                ),
                Bottom => (
                    aligned(self.align, anchor.x, anchor.width, width),
                    anchor_bottom + gap,
                ),
                Start => (
                    anchor.x - gap - width,
                    aligned(self.align, anchor.y, anchor.height, height),
                ),
                End => (
                    anchor_right + gap,
                    aligned(self.align, anchor.y, anchor.height, height),
                ),
            };
        } else {
            (x, y) = match self.side {
                Top => (
                    aligned(self.align, viewport.x, viewport.width, width),
                    viewport.y + gap,
                ),
                Bottom => (
                    aligned(self.align, viewport.x, viewport.width, width),
                    bottom - gap - height,
                ),
                Start => (
                    viewport.x + gap,
                    aligned(self.align, viewport.y, viewport.height, height),
                ),
                End => (
                    right - gap - width,
                    aligned(self.align, viewport.y, viewport.height, height),
                ),
            };
        }
        x = x.clamp(viewport.x, right - width);
        y = y.clamp(viewport.y, bottom - height);
        Bounds {
            x,
            y,
            width,
            height,
        }
    }
}

/** 在给定轴上按起点、中心或终点对齐弹层。 */
fn aligned(align: FloatingAlign, start: f32, extent: f32, size: f32) -> f32 {
    start
        + match align {
            FloatingAlign::Start => 0.0,
            FloatingAlign::Center => (extent - size) * 0.5,
            FloatingAlign::End => extent - size,
        }
}

/** 浮层优先处理按键并返回消费结果和反馈音的回调。 */
type KeyHandler = Rc<dyn Fn(Key) -> (bool, Option<Sound>)>;
/** 通知浮层锚点和内容区的指针及焦点变化。 */
type PresenceHandler = Rc<dyn Fn(bool, bool, bool)>;

/** 将不参与常规布局的子树放在场景上层，并监听锚点关联事件。 */
#[derive(Clone)]
pub struct Floating {
    /** 锚点与弹出内容之间的定位规则。 */
    pub(crate) position: FloatingPosition,
    /** 首次打开时分配的叠放次序。 */
    pub(crate) order: u64,
    /** 外部锚点与此浮层共用的控制器。 */
    pub(crate) anchor: Option<LayerController>,
    /** 是否阻止外部点击继续传递。 */
    pub(crate) consume_outside: bool,
    /** 声明中是否含有锚点节点。 */
    pub(crate) has_anchor: bool,
    /** 当前声明是否包含弹出内容。 */
    pub(crate) has_popup: bool,
    /** 内部交互期间是否保留原有焦点。 */
    pub(crate) retains_focus: bool,
    /** 模态遮罩色，缺省时按普通浮层处理。 */
    pub(crate) scrim: Option<u32>,
    /** 模态面板与窗口边缘的最小留白。 */
    margin: f32,
    /** 点击浮层之外时执行的请求。 */
    pub(crate) outside: Option<Rc<dyn Fn()>>,
    /** 本层独立的按键处理器。 */
    pub(crate) key: Option<KeyHandler>,
    /** 跟踪锚点和浮层的指针或焦点状态。 */
    pub(crate) presence: Option<PresenceHandler>,
    /** 长按触发浮层前的等待毫秒数。 */
    pub(crate) touch_hold: Option<u64>,
}

impl Floating {
    /** 以指定定位规则创建普通浮层。 */
    pub fn new(position: FloatingPosition) -> Self {
        Self {
            position,
            order: 0,
            anchor: None,
            consume_outside: false,
            has_anchor: false,
            has_popup: false,
            retains_focus: false,
            scrim: None,
            margin: MODAL_MARGIN,
            outside: None,
            key: None,
            presence: None,
            touch_hold: None,
        }
    }

    /** 从同一逻辑层内登记的控件读取最终可见边界，锚点消失后隐藏内容。 */
    pub fn anchored(mut self, controller: &LayerController) -> Self {
        self.anchor = Some(controller.clone());
        self
    }

    /** 在表面外关闭时同时消费这次点击。 */
    pub fn consume_outside(mut self, consume: bool) -> Self {
        self.consume_outside = consume;
        self
    }

    /** 重声明时保持已打开层的顺序，为新打开的层分配次序。 */
    pub(crate) fn mounted(&mut self, previous: Option<&Self>) {
        if !self.has_popup {
            return;
        }
        self.order = previous.filter(|p| p.has_popup).map_or_else(
            || {
                OPEN_SEQUENCE.with(|sequence| {
                    let number = sequence.get().saturating_add(1);
                    sequence.set(number);
                    number
                })
            },
            |p| p.order,
        );
    }

    /** 在最上方浮层外按下时触发。普通浮层的锚点也属于内部区域。 */
    pub fn on_outside(mut self, handler: impl Fn() + 'static) -> Self {
        self.outside = Some(Rc::new(handler));
        self
    }

    /** 浮层内按下不移除锚点输入框的键盘焦点。 */
    pub fn retain_focus(mut self) -> Self {
        self.retains_focus = true;
        self
    }

    /** 居中覆盖根视口，将指针、滚动和键盘焦点限制在浮层内。 */
    pub fn modal(mut self, scrim: u32) -> Self {
        self.scrim = Some(scrim);
        self
    }

    /** 由外部面板自行约束尺寸时可将安全边距设置为零。 */
    pub fn modal_margin(mut self, margin: f32) -> Self {
        self.margin = margin.max(0.);
        self
    }

    /** 焦点在锚点或浮层时接收按键，可请求音效。 */
    pub fn on_key(mut self, handler: impl Fn(Key) -> (bool, Option<Sound>) + 'static) -> Self {
        self.key = Some(Rc::new(handler));
        self
    }

    /** 追踪锚点的指针悬浮与键盘焦点。 */
    pub fn on_presence(mut self, handler: impl Fn(bool, bool) + 'static) -> Self {
        self.presence = Some(Rc::new(move |hover, focus, _| handler(hover, focus)));
        self
    }

    /** 同时观察悬停、键盘聚焦和触摸长按。触摸达到阈值后，松手不再执行按钮操作。 */
    pub fn on_touch_hold(
        mut self,
        delay: Option<u64>,
        handler: impl Fn(bool, bool, bool) + 'static,
    ) -> Self {
        self.touch_hold = delay;
        self.presence = Some(Rc::new(handler));
        self
    }

    /** 模态浮层测量与摆放共用的可用区域。窄屏时按短边缩小外边距。 */
    pub fn available_bounds(&self, viewport: Bounds) -> Bounds {
        if self.scrim.is_none() {
            return viewport;
        }
        let margin = self.margin.min(viewport.width.min(viewport.height) * 0.1);
        Insets::from(margin).apply(viewport)
    }

    /** 按弹出规则或模态居中规则求出实际面板范围。 */
    pub(crate) fn surface(&self, viewport: Bounds, anchor: Bounds, size: (f32, f32)) -> Bounds {
        if self.scrim.is_none() {
            return self.position.place(
                viewport,
                (self.has_anchor || self.anchor.is_some()).then_some(anchor),
                size,
            );
        }
        if viewport.is_empty() {
            return Bounds::default();
        }

        let available = self.available_bounds(viewport);
        let width = size.0.min(available.width);
        let height = size.1.min(available.height);
        Bounds {
            x: available.x + (available.width - width) * 0.5,
            y: available.y + (available.height - height) * 0.5,
            width,
            height,
        }
    }
}

/** 按摆放结果保存浮层事件要使用的实际区域。 */
pub(crate) struct FloatingEvents {
    /** 本轮声明的浮层配置和处理器。 */
    pub spec: Floating,
    /** 触发区域的实际边界。 */
    pub anchor: Bounds,
    /** 弹出内容参与交互的实际边界。 */
    pub surface: Bounds,
    /** 归属的模态层编号。 */
    pub modal: Option<usize>,
    /** 当前层自身是否建立模态输入范围。 */
    pub is_modal: bool,
}

impl FloatingEvents {
    /** 检查位置是否落在触发区域或面板中。 */
    pub(crate) fn contains(&self, x: f32, y: f32) -> bool {
        self.anchor.contains(x, y) || self.surface.contains(x, y)
    }

    /** 根据有效焦点矩形中心判断焦点是否仍位于本层。 */
    pub(crate) fn has_focus(&self, focus: Bounds) -> bool {
        !focus.is_empty()
            && self.contains(focus.x + focus.width * 0.5, focus.y + focus.height * 0.5)
    }
}
