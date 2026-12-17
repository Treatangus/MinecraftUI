//! 锚定浮层与视口浮层的摆放和事件。

use std::rc::Rc;

use crate::{Bounds, Insets, Key, Sound};

const MODAL_MARGIN: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloatingSide {
    Top,
    Bottom,
    Start,
    End,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FloatingAlign {
    Start,
    #[default]
    Center,
    End,
}

/// 相对于锚点或根视口的摆放规则。
#[derive(Clone, Copy, Debug)]
pub struct FloatingPosition {
    pub side: FloatingSide,
    pub align: FloatingAlign,
    pub gap: f32,
    pub match_width: bool,
}

impl FloatingPosition {
    pub const fn new(side: FloatingSide, align: FloatingAlign, gap: f32) -> Self {
        Self {
            side,
            align,
            gap,
            match_width: false,
        }
    }

    pub const fn match_width(mut self) -> Self {
        self.match_width = true;
        self
    }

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
            // 当前边空间不足时，优先使用空间更大的对边。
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
            // 预留锚点空间。在窄视口中由浮层内容处理裁剪或滚动。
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

fn aligned(align: FloatingAlign, start: f32, extent: f32, size: f32) -> f32 {
    start
        + match align {
            FloatingAlign::Start => 0.0,
            FloatingAlign::Center => (extent - size) * 0.5,
            FloatingAlign::End => extent - size,
        }
}

type KeyHandler = Rc<dyn Fn(Key) -> (bool, Option<Sound>)>;
type PresenceHandler = Rc<dyn Fn(bool, bool)>;

/// 将不参与常规布局的子树放在场景上层，并监听锚点关联事件。
#[derive(Clone)]
pub struct Floating {
    pub(crate) position: FloatingPosition,
    pub(crate) has_anchor: bool,
    pub(crate) has_popup: bool,
    pub(crate) retains_focus: bool,
    pub(crate) scrim: Option<u32>,
    pub(crate) outside: Option<Rc<dyn Fn()>>,
    pub(crate) key: Option<KeyHandler>,
    pub(crate) presence: Option<PresenceHandler>,
}

impl Floating {
    pub fn new(position: FloatingPosition) -> Self {
        Self {
            position,
            has_anchor: false,
            has_popup: false,
            retains_focus: false,
            scrim: None,
            outside: None,
            key: None,
            presence: None,
        }
    }

    /// 在最上方浮层外按下时触发。普通浮层的锚点也属于内部区域。
    pub fn on_outside(mut self, handler: impl Fn() + 'static) -> Self {
        self.outside = Some(Rc::new(handler));
        self
    }

    /// 浮层内按下不移除锚点输入框的键盘焦点。
    pub fn retain_focus(mut self) -> Self {
        self.retains_focus = true;
        self
    }

    /// 居中覆盖根视口，将指针、滚动和键盘焦点限制在浮层内。
    pub fn modal(mut self, scrim: u32) -> Self {
        self.scrim = Some(scrim);
        self
    }

    /// 焦点在锚点或浮层时接收按键，可请求音效。
    pub fn on_key(mut self, handler: impl Fn(Key) -> (bool, Option<Sound>) + 'static) -> Self {
        self.key = Some(Rc::new(handler));
        self
    }

    /// 追踪锚点的指针悬浮与键盘焦点。
    pub fn on_presence(mut self, handler: impl Fn(bool, bool) + 'static) -> Self {
        self.presence = Some(Rc::new(handler));
        self
    }

    /// 模态浮层测量与摆放共用的可用区域。窄屏时按短边缩小外边距。
    pub fn available_bounds(&self, viewport: Bounds) -> Bounds {
        if self.scrim.is_none() {
            return viewport;
        }
        let margin = MODAL_MARGIN.min(viewport.width.min(viewport.height) * 0.1);
        Insets::from(margin).apply(viewport)
    }

    pub(crate) fn surface(&self, viewport: Bounds, anchor: Bounds, size: (f32, f32)) -> Bounds {
        if self.scrim.is_none() {
            return self
                .position
                .place(viewport, self.has_anchor.then_some(anchor), size);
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

pub(crate) struct FloatingEvents {
    pub spec: Floating,
    pub anchor: Bounds,
    pub surface: Bounds,
    pub modal: Option<usize>,
    pub is_modal: bool,
}

impl FloatingEvents {
    pub(crate) fn contains(&self, x: f32, y: f32) -> bool {
        self.anchor.contains(x, y) || self.surface.contains(x, y)
    }

    pub(crate) fn has_focus(&self, focus: Bounds) -> bool {
        !focus.is_empty()
            && self.contains(focus.x + focus.width * 0.5, focus.y + focus.height * 0.5)
    }
}
