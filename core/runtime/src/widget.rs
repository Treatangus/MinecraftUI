//! 布局边界、绘制命令和控件交互接口。

use std::any::Any;
use std::sync::Arc;

use crate::{Component, Insets, Layout, Node, Scene};

/// 控件位置与尺寸，单位为逻辑像素。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
impl Bounds {
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    pub(crate) fn intersect(self, other: Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        Self {
            x,
            y,
            width: ((self.x + self.width).min(other.x + other.width) - x).max(0.0),
            height: ((self.y + self.height).min(other.y + other.height) - y).max(0.0),
        }
    }

    pub(crate) fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

/// 单个格式化文字片段的颜色和装饰。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormattedTextStyle {
    pub color: u32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub obfuscated: bool,
}

/// 共用同一组格式的连续文字。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormattedTextRun {
    pub text: Box<str>,
    pub style: FormattedTextStyle,
}

/// 共享的 RGBA8 像素，颜色通道不预乘透明度。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PixelTexture {
    width: u32,
    height: u32,
    pixels: Arc<[u8]>,
}

impl PixelTexture {
    /// 校验像素数及尺寸。每边允许最多 1024 像素。
    pub fn from_rgba(width: u32, height: u32, pixels: impl Into<Arc<[u8]>>) -> Option<Self> {
        if !(1..=1024).contains(&width) || !(1..=1024).contains(&height) {
            return None;
        }
        let pixels = pixels.into();
        (pixels.len() == (width * height * 4) as usize).then_some(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn pixels(&self) -> &Arc<[u8]> {
        &self.pixels
    }
}

/// 从纹理取矩形像素，映射到按左上、右上、右下、左下排列的四点。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TexturedQuad {
    pub source: [u16; 4],
    pub corners: [(f32, f32); 4],
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Rect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: u32,
    },
    /// 圆角矩形。描边位于给定边界内，零宽度表示填充。
    RoundedRect {
        bounds: Bounds,
        radius: f32,
        color: u32,
        stroke: f32,
    },
    /// 由九个矩形组成的控件表面，相邻矩形共用逻辑坐标边界。
    RectMatrix {
        x: [f32; 4],
        y: [f32; 4],
        colors: [[u32; 3]; 3],
    },
    /// 使用图标原始坐标绘制像素风格的 SVG 路径。
    IconPath {
        bounds: Bounds,
        view_size: (u16, u16),
        path: &'static str,
        color: u32,
    },
    /// 将 SVG 路径光栅化至正方形网格，再用最近邻采样放大。
    IconPixels {
        bounds: Bounds,
        view_box: Bounds,
        path: Arc<str>,
        pixel_size: u16,
        color: u32,
    },
    /// 使用最近邻采样绘制内置图标的原色 PNG。
    IconPng {
        bounds: Bounds,
        png: &'static [u8],
    },
    /// 居中裁切图片。解码成功时跳过紧随其后的备用绘制命令。
    PngImage {
        bounds: Bounds,
        png: &'static [u8],
        fallback_commands: usize,
    },
    /// 把同一个纹理的多块区域按顺序绘制到四边形上。
    TexturedQuads {
        texture: PixelTexture,
        quads: Box<[TexturedQuad]>,
    },
    Text {
        x: f32,
        y: f32,
        text: String,
        size: f32,
        color: u32,
    },
    /// 使用固定字体族的文本。改变字号时保留字体选择。
    StyledText {
        x: f32,
        y: f32,
        text: String,
        size: f32,
        color: u32,
    },
    /// 以实际字形的外接矩形为准，将单行界面文字置于给定中心。
    CenteredText {
        center: (f32, f32),
        text: String,
        size: f32,
        color: u32,
    },
    /// 按后端的真实文字度量排版，宽度不足时显示省略号。
    LabelText {
        bounds: Bounds,
        text: String,
        size: f32,
        color: u32,
        align: crate::LabelAlign,
    },
    /// 在同一基线上顺序绘制格式不同的片段，复用已经解析的文字。
    FormattedText {
        x: f32,
        baseline: f32,
        width: f32,
        size: f32,
        runs: Arc<[FormattedTextRun]>,
        obfuscation_phase: Option<u8>,
    },
    PushClip(Bounds),
    /// 裁剪后续绘制，可将该组内容作为整体应用不透明度。
    PushRoundedClip {
        bounds: Bounds,
        radius: f32,
        opacity: u8,
    },
    PopClip,
    /// 以逻辑坐标为中心旋转后续绘制，直到 `PopTransform`。
    PushRotation {
        center: (f32, f32),
        degrees: f32,
    },
    /// 平移后续绘制，保持原来的布局和输入边界。
    PushTranslation {
        x: f32,
        y: f32,
    },
    /// 相对于画布原点等比缩放后续命令，使用 PopTransform 恢复。
    PushScale {
        scale: f32,
    },
    PopTransform,
}
#[derive(Clone, Copy, Debug)]
pub enum Pointer {
    Down { x: f32, y: f32 },
    Move { x: f32, y: f32 },
    Up { x: f32, y: f32 },
    Cancel,
    Scroll { delta_y: f32 },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Tab,
    BackTab,
    Space,
    Enter,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Escape,
    Backspace,
    Delete,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Button,
    Click,
    Toast,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputSource {
    Pointer,
    Keyboard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValueChange<T> {
    pub old_value: T,
    pub new_value: T,
    pub source: InputSource,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct VisualState {
    /// 布局完成后实际需要绘制的外框边。
    pub border_edges: crate::BorderEdges,
    /// 手动选边后的原始轮廓，供悬停或焦点变色时使用。
    pub border_mask: crate::BorderEdges,
    pub hovered: bool,
    pub focused: bool,
    pub press: f32,
    /// 指针位于控件可见区域内时的逻辑坐标。
    pub pointer: Option<(f32, f32)>,
}

impl VisualState {
    /// 交互轮廓变色时只恢复合并的边，手动隐藏的边继续隐藏。
    pub fn frame_edges(self, normal: u32, current: u32) -> crate::BorderEdges {
        if normal == current {
            self.border_edges
        } else {
            self.border_mask
        }
    }
}

pub trait Control: Any {
    fn border_frame(&self) -> Option<crate::BorderFrame> {
        None
    }

    fn semantic_role(&self) -> Option<crate::SemanticRole> {
        None
    }
    fn accessibility_label(&self) -> Option<String> {
        None
    }
    fn accessibility_checked(&self) -> Option<bool> {
        None
    }
    /// 实例加入场景后执行，适合登记该实例需要的资源。
    fn mount(&mut self) {}
    /// 同级 ID 和类型匹配时更新声明属性，返回是否已保留原实例。
    fn update_from(&mut self, _new: &mut dyn Control) -> bool {
        false
    }
    /// 焦点和捕获已释放，子节点先于父节点卸载。
    fn unmount(&mut self) {}
    /// 布局位置或尺寸变化后通知实例。
    fn layout_changed(&mut self, _bounds: Bounds) {}
    fn height(&self) -> f32;
    fn height_for_width(&self, _width: f32) -> f32 {
        self.height()
    }
    fn intrinsic_width(&self) -> Option<f32> {
        None
    }
    fn allows_child_input(&self) -> bool {
        false
    }
    /// 容器为滚动条等固定装饰保留的横向空间。
    fn reserved_width(&self, _width: f32, _padding: Option<Insets>) -> f32 {
        0.0
    }
    /// 附加在声明高度下方的流式区域，例如展开的下拉选项。
    fn extra_height(&self) -> f32 {
        0.0
    }
    /// 场景通过滚动输入接口绘制并命中滚动前景。
    fn scroll_input(&self) -> Option<&dyn crate::ScrollInput> {
        None
    }
    /// 由控件提供子节点的滚动视口和当前偏移。
    fn scrolls_children(&self) -> bool {
        false
    }
    fn scroll_content(
        &self,
        _bounds: Bounds,
        _padding: Option<Insets>,
        _content_height: f32,
    ) -> Option<(Bounds, f32)> {
        None
    }
    /// 滚动子节点至可视区域，用于键盘焦点导航。
    fn scroll_to_reveal(&mut self, _viewport: Bounds, _child: Bounds) -> bool {
        false
    }
    fn focusable(&self) -> bool {
        false
    }
    /// 命中和 Tab 焦点可以独立配置。默认沿用焦点能力。
    fn pointer_target(&self) -> bool {
        self.focusable()
    }
    /// 选项等控件可接收指针激活，并保留当前键盘焦点。
    fn keeps_pointer_focus(&self) -> bool {
        false
    }
    /// 禁用时保留布局空间，跳过焦点和激活。
    fn disabled(&self) -> bool {
        false
    }
    /// 仅在控件需要按局部区域反馈指针移动时启用。
    fn tracks_pointer(&self) -> bool {
        false
    }
    /// 只在指针实际移动且未按下时通知命中元素。
    fn pointer_hover(&mut self, _x: f32, _y: f32) {}
    fn hit_test(&self, bounds: Bounds, x: f32, y: f32) -> bool {
        bounds.contains(x, y)
    }
    fn focus_changed(&mut self, _focused: bool) {}
    fn accepts_text(&self) -> bool {
        false
    }
    /// 当宿主需要选择软键盘布局时，报告文本输入是否允许换行。
    fn text_multiline(&self) -> bool {
        false
    }
    fn input_text(&mut self, _text: &str) -> bool {
        false
    }
    /// 推进可见的焦点光标，返回下一次变化前的毫秒数。
    fn advance_caret(&mut self, _now: u64) -> Option<u64> {
        None
    }
    fn handle_key(&mut self, _key: Key) -> bool {
        false
    }
    fn has_escape_handler(&self) -> bool {
        false
    }
    fn escape(&mut self) -> bool {
        false
    }
    /// 返回是否滚动了内部内容。到达边界后由场景继续滚动。
    fn scroll(&mut self, _delta: f32) -> bool {
        false
    }
    /// 开始新的指针手势前停止当前滚动惯性。
    fn stop_scroll_inertia(&mut self) {}
    fn paint(&self, bounds: Bounds, state: VisualState, out: &mut Vec<Command>);
    fn paint_with_padding(
        &self,
        bounds: Bounds,
        _padding: Insets,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        self.paint(bounds, state, out);
    }
    /// 只调整子内容的绘制位置，不重排布局或命中范围。
    fn painted_child_offset(&self, _bounds: Bounds, _state: VisualState) -> f32 {
        0.0
    }
    /// 用单调时钟推进控件动画，返回是否需要下一帧。
    fn advance(&mut self, _now_ms: u64) -> bool {
        false
    }
    /// 返回下次动画帧的等待毫秒数，连续动画默认按帧推进。
    fn advance_animation(&mut self, now_ms: u64) -> Option<u64> {
        self.advance(now_ms).then_some(0)
    }
    /// 声明控件类型是否支持动画。实际运行条件由 `wants_animation` 提供。
    fn has_animation(&self) -> bool {
        false
    }
    /// 读取动画依赖，并判断当前是否需要开始或继续动画。
    fn wants_animation(&self) -> bool {
        true
    }
    fn activate(&mut self) -> Option<Sound> {
        None
    }
    /// Space 和 Enter 是否交给通用按键激活路径。
    fn keyboard_pressable(&self) -> bool {
        true
    }
    fn activate_from(&mut self, _source: InputSource) -> Option<Sound> {
        self.activate()
    }
    fn activate_pointer(&mut self, _bounds: Bounds, _x: f32, _y: f32) -> Option<Sound> {
        self.activate_from(InputSource::Pointer)
    }
    fn activate_pointer_with_padding(
        &mut self,
        bounds: Bounds,
        _padding: Insets,
        x: f32,
        y: f32,
    ) -> Option<Sound> {
        self.activate_pointer(bounds, x, y)
    }
    /// 捕获拖动手势，例如滑块或独立滚动容器。
    fn captures_pointer(&self) -> bool {
        false
    }
    /// 处理已捕获的指针手势，取消也走同一入口。
    fn adjust_pointer(&mut self, _bounds: Bounds, _pointer: Pointer, _now_ms: u64) -> bool {
        false
    }
    fn adjust_pointer_with_padding(
        &mut self,
        bounds: Bounds,
        _padding: Insets,
        pointer: Pointer,
        now_ms: u64,
    ) -> bool {
        self.adjust_pointer(bounds, pointer, now_ms)
    }
    fn adjust(&mut self, _key: Key) -> bool {
        false
    }
    /// 提供值变化时的提示音。返回 `None` 表示本次调整静音。
    fn adjustment_sound(&self) -> Option<Sound> {
        Some(Sound::Click)
    }
    /// 取出控件在处理指针手势时请求的音效。
    fn take_pointer_sound(&mut self) -> Option<Sound> {
        None
    }
}

impl dyn Control {
    /// 将新的声明转换回组件类型，以更新属性并保留已挂载的局部状态。
    pub fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[derive(Default)]
pub struct Column {
    children: Vec<Node>,
    gap: f32,
}
impl Column {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.max(0.0);
        self
    }
    pub fn child(mut self, child: impl Control + 'static) -> Self {
        let id = self.children.len().to_string();
        self.children
            .push(Node::control(id, Layout::default(), child));
        self
    }
    /// 将独立的组件值添加到纵向容器。
    pub fn component(mut self, child: impl Component) -> Self {
        let id = self.children.len().to_string();
        self.children
            .push(Node::component(id, Layout::default(), child));
        self
    }
    pub fn mount(self) -> Scene {
        Node::column("", Layout::default(), self.gap, self.children).mount()
    }
}
