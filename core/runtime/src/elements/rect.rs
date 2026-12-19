//! 矩形、九宫格边缘和按压框体的绘制。

use crate::{
    Binding, BorderEdges, BorderFrame, Bounds, Command, Element, ElementExt, Insets, Label,
    VisualState,
};

/// 矩形的面色、内边高光、边框和底影。
#[derive(Clone, Copy)]
pub struct RectFrame {
    pub inset: f32,
    pub depth: f32,
    pub press: f32,
    pub face: u32,
    pub light: u32,
    pub shade: u32,
    pub border: u32,
    pub shadow: u32,
}

impl RectFrame {
    fn travel(self, body: Bounds) -> f32 {
        self.depth.min(body.height) * self.press.clamp(0.0, 1.0)
    }

    /// 绘制随按压进度下沉的矩形，返回用于前景文本的边界。
    pub fn paint(self, bounds: Bounds, out: &mut Vec<Command>) -> Option<Bounds> {
        self.paint_edges(bounds, out, BorderEdges::ALL)
    }

    fn paint_edges(
        self,
        bounds: Bounds,
        out: &mut Vec<Command>,
        edges: BorderEdges,
    ) -> Option<Bounds> {
        if bounds.width < 10.0 {
            return None;
        }
        let body = inset(bounds, self.inset);
        let depth = self.depth.min(body.height);
        let travel = self.travel(body);
        let face = Bounds {
            y: body.y + travel,
            height: body.height - travel,
            ..body
        };
        Self::paint_framed_edges(
            out,
            face,
            [self.face, self.light, self.shade],
            self.border,
            (depth - travel, self.shadow),
            edges,
        );
        Some(Bounds {
            height: body.height - depth,
            ..face
        })
    }

    /// 绘制外框、内侧矩阵和底影。颜色顺序为面、亮边、暗边。
    pub fn paint_framed(
        out: &mut Vec<Command>,
        bounds: Bounds,
        colors: [u32; 3],
        border: u32,
        shadow: (f32, u32),
    ) {
        Self::paint_framed_edges(out, bounds, colors, border, shadow, BorderEdges::ALL);
    }

    /// 按实际保留的外边框收缩矩阵，合并处仍绘制完整的内侧高光和底影。
    pub fn paint_framed_edges(
        out: &mut Vec<Command>,
        bounds: Bounds,
        colors: [u32; 3],
        border: u32,
        (depth, shadow): (f32, u32),
        edges: BorderEdges,
    ) {
        if bounds.width < 4.0 || bounds.height < 4.0 {
            return;
        }
        let insets = edges.insets(BorderFrame::WIDTH);
        let inner = insets.apply(bounds);
        let depth = depth.min(inner.height);
        // 透明表面只画边缘，否则边框底色会填满本应透明的区域。
        if edges != BorderEdges::NONE {
            if (colors[0] & colors[1] & colors[2]) >> 24 == 255
                && (depth <= 0.0 || shadow >> 24 == 255)
            {
                fill(out, bounds, border);
            } else {
                outline(out, bounds, inner, insets, border);
            }
        }
        let face = Bounds {
            height: inner.height - depth,
            ..inner
        };
        if colors[0] == colors[1] && colors[0] == colors[2] {
            fill(out, face, colors[0]);
        } else {
            Self::paint_matrix(out, face, colors);
        }
        fill(
            out,
            Bounds {
                y: face.y + face.height,
                height: depth,
                ..inner
            },
            shadow,
        );
    }

    /// 相邻单元使用相同坐标，右上和左下角叠加亮边与暗边。
    pub fn paint_matrix(out: &mut Vec<Command>, bounds: Bounds, [face, light, shade]: [u32; 3]) {
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        // 边线限制在半宽和半高内，避免窄轨道上的单元反向。
        let x_edge = 2.0_f32.min(bounds.width * 0.5);
        let y_edge = 2.0_f32.min(bounds.height * 0.5);
        let x_end = bounds.x + bounds.width;
        let y_end = bounds.y + bounds.height;
        let corner = overlap_edges(face, light, shade);
        out.push(Command::RectMatrix {
            x: [bounds.x, bounds.x + x_edge, x_end - x_edge, x_end],
            y: [bounds.y, bounds.y + y_edge, y_end - y_edge, y_end],
            colors: [
                [light, light, corner],
                [light, face, shade],
                [corner, shade, shade],
            ],
        });
    }
}

fn overlap_edges(face: u32, light: u32, shade: u32) -> u32 {
    let channel = |shift: u32| {
        let face = (face >> shift) & 0xff;
        let light = (light >> shift) & 0xff;
        let shade = (shade >> shift) & 0xff;
        // 将亮边相对于面色的混合比例应用到暗边。
        let value = if light > face {
            let range = 255 - face;
            shade + ((255 - shade) * (light - face) + range / 2) / range
        } else if light < face {
            (shade * light + face / 2) / face
        } else {
            shade
        };
        value << shift
    };
    (face & 0xff000000) | channel(16) | channel(8) | channel(0)
}

fn outline(out: &mut Vec<Command>, outer: Bounds, inner: Bounds, insets: Insets, color: u32) {
    for (y, height) in [
        (outer.y, insets.top),
        (inner.y + inner.height, insets.bottom),
    ] {
        fill(out, Bounds { y, height, ..outer }, color);
    }
    for (x, width) in [
        (outer.x, insets.left),
        (inner.x + inner.width, insets.right),
    ] {
        fill(out, Bounds { x, width, ..inner }, color);
    }
}

fn fill(out: &mut Vec<Command>, bounds: Bounds, color: u32) {
    if !bounds.is_empty() {
        out.push(Command::Rect {
            x: bounds.x,
            y: bounds.y,
            width: bounds.width,
            height: bounds.height,
            color,
        });
    }
}

fn inset(bounds: Bounds, amount: f32) -> Bounds {
    Insets::from(amount).apply(bounds)
}

enum Appearance {
    Empty,
    Fill(Binding<u32>),
    Frame {
        paint: Box<dyn Fn(VisualState) -> RectFrame>,
        border: Option<BorderFrame>,
    },
}

enum Foreground {
    Label(Label),
    Custom(Box<dyn ElementExt>),
}

impl Foreground {
    fn element(&self) -> &dyn ElementExt {
        match self {
            Self::Label(label) => label,
            Self::Custom(element) => element.as_ref(),
        }
    }
}

/// 带固有高度的矩形，可选纯色、矩阵框体和前景标签。
pub struct Rect {
    height: f32,
    centered_height: Option<f32>,
    appearance: Appearance,
    foreground: Option<(Foreground, Insets)>,
    moves_children: bool,
}

impl Rect {
    pub fn new(height: f32) -> Self {
        Self {
            height,
            centered_height: None,
            appearance: Appearance::Empty,
            foreground: None,
            moves_children: false,
        }
    }

    pub fn with_fill(mut self, color: impl Into<Binding<u32>>) -> Self {
        self.appearance = Appearance::Fill(color.into());
        self
    }

    /// 在分配边界内绘制指定逻辑高度的水平矩形。
    pub fn with_centered_height(mut self, height: f32) -> Self {
        self.centered_height = Some(height.max(0.0));
        self
    }

    pub fn with_frame(mut self, frame: impl Fn(VisualState) -> RectFrame + 'static) -> Self {
        self.appearance = Appearance::Frame {
            paint: Box::new(frame),
            border: None,
        };
        self
    }

    /// 仅在框体外沿与布局边界重合时声明共享边框，内缩和移动的框体使用 `with_frame`。
    pub fn with_bordered_frame(
        mut self,
        border: BorderFrame,
        frame: impl Fn(VisualState) -> RectFrame + 'static,
    ) -> Self {
        self.appearance = Appearance::Frame {
            paint: Box::new(frame),
            border: Some(border),
        };
        self
    }

    /// 附加随面板移动的标签。布局未传入内边距时使用 `padding`。
    pub fn with_label(mut self, label: Label, padding: Insets) -> Self {
        self.foreground = Some((Foreground::Label(label), padding));
        self
    }

    /// 在矩形的可见面上绘制前景，按压时使用下沉后的边界。
    pub fn with_foreground(
        mut self,
        foreground: impl ElementExt + 'static,
        padding: Insets,
    ) -> Self {
        self.foreground = Some((Foreground::Custom(Box::new(foreground)), padding));
        self
    }

    /// 让显示插槽跟随按压框体下沉。
    pub fn with_moving_children(mut self) -> Self {
        self.moves_children = true;
        self
    }
}

impl From<Rect> for Element {
    fn from(rect: Rect) -> Self {
        Self::new(rect)
    }
}

impl ElementExt for Rect {
    fn height(&self) -> f32 {
        self.height
    }

    fn border_frame(&self) -> Option<BorderFrame> {
        match &self.appearance {
            Appearance::Frame { border, .. } => *border,
            _ => None,
        }
    }

    fn intrinsic_width(&self) -> Option<f32> {
        let (foreground, padding) = self.foreground.as_ref()?;
        let width = foreground.element().intrinsic_width()?;
        let frame = match &self.appearance {
            Appearance::Frame { paint, .. } => 2.0 * paint(VisualState::default()).inset,
            _ => 0.0,
        };
        Some(width + padding.left + padding.right + frame)
    }

    fn painted_child_offset(&self, bounds: Bounds, state: VisualState) -> f32 {
        if self.moves_children
            && state.press > 0.0
            && let Appearance::Frame { paint, .. } = &self.appearance
        {
            let frame = paint(state);
            return frame.travel(inset(bounds, frame.inset));
        }
        0.0
    }

    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let content = match &self.appearance {
            Appearance::Empty => Some(bounds),
            Appearance::Fill(color) => {
                let inner = padding.unwrap_or_default().apply(bounds);
                let height = self
                    .centered_height
                    .unwrap_or(inner.height)
                    .min(inner.height);
                fill(
                    out,
                    Bounds {
                        y: inner.y + (inner.height - height) * 0.5,
                        height,
                        ..inner
                    },
                    color.get(),
                );
                Some(bounds)
            }
            Appearance::Frame { paint, border } => {
                let frame = paint(state);
                let edges = border.map_or(BorderEdges::ALL, |border| {
                    state.frame_edges(border.color, frame.border)
                });
                frame.paint_edges(bounds, out, edges)
            }
        };
        if let (Some((foreground, fallback)), Some(content)) = (&self.foreground, content) {
            foreground
                .element()
                .paint(content, Some(padding.unwrap_or(*fallback)), state, out);
        }
    }
}
