/*! 布局边界、绘制命令和控件交互接口。 */

use std::any::Any;
use std::sync::Arc;

use crate::{Component, Insets, Layout, Node, Scene};

/** 控件位置与尺寸，单位为逻辑像素。 */
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bounds {
    /** 左边界在当前坐标系中的位置。 */
    pub x: f32,
    /** 上边界在当前坐标系中的位置。 */
    pub y: f32,
    /** 沿水平方向的跨度。 */
    pub width: f32,
    /** 沿垂直方向的跨度。 */
    pub height: f32,
}
impl Bounds {
    /** 检查点是否位于有效矩形内。 */
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    /** 计算两个矩形共同覆盖的区域。 */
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

    /** 判断矩形是否没有可用面积。 */
    pub(crate) fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

/** 单个格式化文字片段的颜色和装饰。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormattedTextStyle {
    /** 片段的 ARGB 字色。 */
    pub color: u32,
    /** 是否使用粗体。 */
    pub bold: bool,
    /** 是否倾斜字形。 */
    pub italic: bool,
    /** 是否绘制下划线。 */
    pub underline: bool,
    /** 是否绘制删除线。 */
    pub strikethrough: bool,
    /** 是否按绘制阶段替换为混淆字形。 */
    pub obfuscated: bool,
}

/** 共用同一组格式的连续文字。 */
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormattedTextRun {
    /** 具有同一种样式的连续文本。 */
    pub text: Box<str>,
    /** 解析格式码后应用于本片段的样式。 */
    pub style: FormattedTextStyle,
}

/** 共享的 RGBA8 像素，颜色通道不预乘透明度。 */
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PixelTexture {
    /** 纹理的像素宽度。 */
    width: u32,
    /** 纹理的像素高度。 */
    height: u32,
    /** 按行排列、可以跨帧共享的 RGBA8 像素。 */
    pixels: Arc<[u8]>,
}

impl PixelTexture {
    /** 校验像素数及尺寸。每边允许最多 1024 像素。 */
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

    /** 返回原始像素宽度和高度。 */
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /** 借用共享的只读像素，避免每帧复制。 */
    pub fn pixels(&self) -> &Arc<[u8]> {
        &self.pixels
    }
}

/** 从纹理取矩形像素，映射到按左上、右上、右下、左下排列的四点。 */
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TexturedQuad {
    /** 取样区域的左上角坐标、宽度和高度，单位为纹理像素。 */
    pub source: [u16; 4],
    /** 从左上角开始顺时针排列的四个目标顶点。 */
    pub corners: [(f32, f32); 4],
}

/** 为图片控件持有已解码的 RGBA8。像素只读，共享帧比较不遍历图像内容。 */
#[derive(Clone)]
pub struct RasterImage {
    /** 经校验的图像像素尺寸。 */
    size: (u32, u32),
    /** 按行排列、可以跨帧共享的 RGBA8 像素。 */
    pixels: Arc<Vec<u8>>,
}

impl RasterImage {
    /** 通用图片解码后单边允许的最大像素数。 */
    pub const MAX_SIDE: u32 = 4096;

    /** 核对每边长度与四通道数据总长度，拒绝非法图像。 */
    pub fn from_rgba(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        if !(1..=Self::MAX_SIDE).contains(&width)
            || !(1..=Self::MAX_SIDE).contains(&height)
            || pixels.len() != (width * height * 4) as usize
        {
            return None;
        }
        Some(Self {
            size: (width, height),
            pixels: Arc::new(pixels),
        })
    }

    /** 返回原始像素宽度和高度。 */
    pub fn size(&self) -> (u32, u32) {
        self.size
    }
    /** 借用共享的只读像素，避免每帧复制。 */
    pub fn pixels(&self) -> &Arc<Vec<u8>> {
        &self.pixels
    }
}

impl PartialEq for RasterImage {
    /** 比较尺寸和像素存储身份，避免逐像素遍历。 */
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size && Arc::ptr_eq(&self.pixels, &other.pixels)
    }
}

impl std::fmt::Debug for RasterImage {
    /** 仅报告尺寸，避免将整幅图片写入日志。 */
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RasterImage")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

/** 与渲染后端无关的绘制指令。裁剪和变换必须按栈顺序恢复。 */
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /** 结构化段落。排版服务和绘制后端使用相同的样式及可用宽度。 */
    Paragraph {
        /** 排版和绘制共用的目标区域。 */
        bounds: Bounds,
        /** 共享的文本片段及段落样式。 */
        block: Arc<crate::TextBlock>,
    },
    /** 绘制单色矩形。 */
    Rect {
        /** 矩形左边界。 */
        x: f32,
        /** 矩形上边界。 */
        y: f32,
        /** 矩形的逻辑宽度。 */
        width: f32,
        /** 矩形的逻辑高度。 */
        height: f32,
        /** 当前绘制使用的 ARGB 颜色。 */
        color: u32,
    },
    /** 圆角矩形。描边位于给定边界内，零宽度表示填充。 */
    RoundedRect {
        /** 包含描边的目标矩形。 */
        bounds: Bounds,
        /** 圆角半径，单位为逻辑像素。 */
        radius: f32,
        /** 当前绘制使用的 ARGB 颜色。 */
        color: u32,
        /** 内描边宽度，零表示填充。 */
        stroke: f32,
    },
    /** 由九个矩形组成的控件表面，相邻矩形共用逻辑坐标边界。 */
    RectMatrix {
        /** 三列共享的四条纵向分界线。 */
        x: [f32; 4],
        /** 三行共享的四条横向分界线。 */
        y: [f32; 4],
        /** 按行、列索引的九个色块。 */
        colors: [[u32; 3]; 3],
    },
    /** 使用图标原始坐标绘制像素风格的 SVG 路径。 */
    IconPath {
        /** 绘制目标在当前坐标系中的逻辑矩形。 */
        bounds: Bounds,
        /** 图标原始坐标系的宽度与高度。 */
        view_size: (u16, u16),
        /** 原始 SVG 路径数据。 */
        path: &'static str,
        /** 当前绘制使用的 ARGB 颜色。 */
        color: u32,
    },
    /** 将 SVG 路径光栅化至正方形网格，再用最近邻采样放大。 */
    IconPixels {
        /** 绘制目标在当前坐标系中的逻辑矩形。 */
        bounds: Bounds,
        /** 原始路径在图标坐标系中的取景范围。 */
        view_box: Bounds,
        /** 原始 SVG 路径数据。 */
        path: Arc<str>,
        /** 正方形像素网格每边的采样数。 */
        pixel_size: u16,
        /** 当前绘制使用的 ARGB 颜色。 */
        color: u32,
    },
    /** 使用最近邻采样绘制内置图标的原色 PNG。 */
    IconPng {
        /** 绘制目标在当前坐标系中的逻辑矩形。 */
        bounds: Bounds,
        /** 可直接交给后端解码的 PNG 字节。 */
        png: &'static [u8],
    },
    /** 居中裁切图片。解码成功时跳过紧随其后的备用绘制命令。 */
    PngImage {
        /** 绘制目标在当前坐标系中的逻辑矩形。 */
        bounds: Bounds,
        /** 可直接交给后端解码的 PNG 字节。 */
        png: &'static [u8],
        /** 解码成功时跳过的后续备用命令数量。 */
        fallback_commands: usize,
    },
    /** 已解码的通用图片，source 使用像素坐标，bounds 为目标逻辑坐标。 */
    Image {
        /** 绘制目标在当前坐标系中的逻辑矩形。 */
        bounds: Bounds,
        /** 在原始图片上截取的像素矩形。 */
        source: Bounds,
        /** 已经解码并可跨帧共享的图像。 */
        image: RasterImage,
        /** 采用线性插值，关闭后按最近像素取样。 */
        linear: bool,
        /** 可选的 ARGB 着色值。 */
        tint: Option<u32>,
    },
    /** 把同一个纹理的多块区域按顺序绘制到四边形上。 */
    TexturedQuads {
        /** 本批四边形共享的源纹理。 */
        texture: PixelTexture,
        /** 按照绘制顺序排列的取样和投影区域。 */
        quads: Box<[TexturedQuad]>,
    },
    /** 在指定文字原点绘制普通文本。 */
    Text {
        /** 文字起点的横坐标。 */
        x: f32,
        /** 文字原点的纵坐标。 */
        y: f32,
        /** 本次绘制的文字内容。 */
        text: String,
        /** 绘制时采用的逻辑字号。 */
        size: f32,
        /** 当前绘制使用的 ARGB 颜色。 */
        color: u32,
    },
    /** 使用固定字体族的文本。改变字号时保留字体选择。 */
    StyledText {
        /** 文字起点的横坐标。 */
        x: f32,
        /** 文字原点的纵坐标。 */
        y: f32,
        /** 本次绘制的文字内容。 */
        text: String,
        /** 绘制时采用的逻辑字号。 */
        size: f32,
        /** 当前绘制使用的 ARGB 颜色。 */
        color: u32,
    },
    /** 以实际字形的外接矩形为准，将单行界面文字置于给定中心。 */
    CenteredText {
        /** 文字定位使用的区域中心。 */
        center: (f32, f32),
        /** 本次绘制的文字内容。 */
        text: String,
        /** 绘制时采用的逻辑字号。 */
        size: f32,
        /** 当前绘制使用的 ARGB 颜色。 */
        color: u32,
    },
    /** 按后端的真实文字度量排版，宽度不足时显示省略号。 */
    LabelText {
        /** 绘制目标在当前坐标系中的逻辑矩形。 */
        bounds: Bounds,
        /** 本次绘制的文字内容。 */
        text: String,
        /** 绘制时采用的逻辑字号。 */
        size: f32,
        /** 当前绘制使用的 ARGB 颜色。 */
        color: u32,
        /** 标签在目标区域内的对齐方式。 */
        align: crate::LabelAlign,
        /** 字体粗细。 */
        weight: crate::FontWeight,
    },
    /** 在同一基线上顺序绘制格式不同的片段，复用已经解析的文字。 */
    FormattedText {
        /** 文字起点的横坐标。 */
        x: f32,
        /** 各片段共用的基线纵坐标。 */
        baseline: f32,
        /** 该行可使用的最大宽度。 */
        width: f32,
        /** 绘制时采用的逻辑字号。 */
        size: f32,
        /** 按文本顺序解析好的样式片段。 */
        runs: Arc<[FormattedTextRun]>,
        /** 混淆字形的当前变化阶段，空值表示静态。 */
        obfuscation_phase: Option<u8>,
    },
    /** 以矩形裁剪后续绘制。 */
    PushClip(/** 与当前可见区域相交的裁剪矩形。 */ Bounds),
    /** 裁剪后续绘制，可将该组内容作为整体应用不透明度。 */
    PushRoundedClip {
        /** 圆角裁剪区域的外接矩形。 */
        bounds: Bounds,
        /** 圆角半径，单位为逻辑像素。 */
        radius: f32,
        /** 裁剪组整体的不透明度，最大值为完全不透明。 */
        opacity: u8,
    },
    /** 结束最近一层裁剪及该层透明度处理。 */
    PopClip,
    /** 以逻辑坐标为中心旋转后续绘制，直到 `PopTransform`。 */
    PushRotation {
        /** 旋转中心的逻辑坐标。 */
        center: (f32, f32),
        /** 按角度表示的旋转量。 */
        degrees: f32,
    },
    /** 以逻辑坐标 center_x 为中线反转后续绘制，不改变布局或点击范围。 */
    PushMirrorX {
        /** 垂直镜像轴的横坐标。 */
        center_x: f32,
    },
    /** 平移后续绘制，保持原来的布局和输入边界。 */
    PushTranslation {
        /** 水平方向的逻辑位移。 */
        x: f32,
        /** 垂直方向的逻辑位移。 */
        y: f32,
    },
    /** 相对于画布原点等比缩放后续命令，使用 PopTransform 恢复。 */
    PushScale {
        /** 相对当前坐标系的等比缩放倍率。 */
        scale: f32,
    },
    /** 恢复最近一次变换之前的画布坐标。 */
    PopTransform,
}
/** 指针按压、移动、抬起、取消和滚轮输入。 */
#[derive(Clone, Copy, Debug)]
pub enum Pointer {
    /** 在指定位置开始按压。 */
    Down {
        /** 宿主视口内的横坐标。 */
        x: f32,
        /** 宿主视口内的纵坐标。 */
        y: f32,
    },
    /** 更新悬停或拖动位置。 */
    Move {
        /** 宿主视口内的横坐标。 */
        x: f32,
        /** 宿主视口内的纵坐标。 */
        y: f32,
    },
    /** 在给定坐标释放当前按压。 */
    Up {
        /** 宿主视口内的横坐标。 */
        x: f32,
        /** 宿主视口内的纵坐标。 */
        y: f32,
    },
    /** 终止本次指针序列，不补发激活。 */
    Cancel,
    /** 提交滚轮或触控板滚动增量。 */
    Scroll {
        /** 本次输入相对于上一位置的滚动距离。 */
        delta_y: f32,
    },
}
/** 由各宿主统一映射的导航和编辑按键。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /** 移动到下一个可聚焦对象。 */
    Tab,
    /** 反向遍历可聚焦对象。 */
    BackTab,
    /** 空格键，可用于激活已聚焦的按钮。 */
    Space,
    /** 确认键，激活或提交当前操作。 */
    Enter,
    /** 组合确认键，供多行编辑等场景提交。 */
    ControlEnter,
    /** 向左导航或移动光标。 */
    Left,
    /** 向右导航或移动光标。 */
    Right,
    /** 向上导航或调整数值。 */
    Up,
    /** 向下导航或调整数值。 */
    Down,
    /** 移到起始位置。 */
    Home,
    /** 移到结束位置。 */
    End,
    /** 请求取消当前交互或退出顶层浮层。 */
    Escape,
    /** 删除选区或光标前的完整字素。 */
    Backspace,
    /** 删除选区或光标后的完整字素。 */
    Delete,
}
/** 一次有效交互可请求的短音效。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    /** 应用注册的短反馈音。 */
    Named(/** 应用音频目录中的稳定名称。 */ &'static str),
    /** 主要操作的按钮音。 */
    Button,
    /** 一般点击与切换反馈。 */
    Click,
    /** 短时通知提示音。 */
    Toast,
}
/** 触发交互的设备或辅助操作来源。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputSource {
    /** 使用精确坐标的鼠标。 */
    Mouse,
    /** 带最小触摸目标及方向仲裁的手指。 */
    Touch,
    /** 触控笔或数字笔。 */
    Pen,
    /** 由键盘焦点触发。 */
    Keyboard,
    /** 通过语义树发起的辅助操作。 */
    Accessibility,
}

impl InputSource {
    /** 判断事件是否来自指向设备。 */
    pub const fn is_pointer(self) -> bool {
        matches!(self, Self::Mouse | Self::Touch | Self::Pen)
    }
}

/** 记录本次变更前后的值及真实输入来源。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValueChange<T> {
    /** 操作开始前的值。 */
    pub old_value: T,
    /** 本次操作提出的新值。 */
    pub new_value: T,
    /** 产生本次变化的输入来源。 */
    pub source: InputSource,
}

/** 场景根据指针、焦点和按压进度为绘制准备的状态。 */
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VisualState {
    /** 布局完成后实际需要绘制的外框边。 */
    pub border_edges: crate::BorderEdges,
    /** 手动选边后的原始轮廓，供悬停或焦点变色时使用。 */
    pub border_mask: crate::BorderEdges,
    /** 指针是否悬停在有效区域。 */
    pub hovered: bool,
    /** 当前是否应绘制焦点提示。 */
    pub focused: bool,
    /** 按压效果的归一化进度。 */
    pub press: f32,
    /** 指针位于控件可见区域内时的逻辑坐标。 */
    pub pointer: Option<(f32, f32)>,
}

impl VisualState {
    /** 交互轮廓变色时只恢复合并的边，手动隐藏的边继续隐藏。 */
    pub fn frame_edges(self, normal: u32, current: u32) -> crate::BorderEdges {
        if normal == current {
            self.border_edges
        } else {
            self.border_mask
        }
    }
}

/** 直接参与测量、输入和绘制的底层控件。应用组合一般使用 Ui 或 Component。 */
pub trait Control: Any {
    /** 仅在检查构建中显示静态类型名称，不读取业务内容或文本值。 */
    #[cfg(feature = "inspector")]
    fn inspection_name(&self) -> &'static str {
        std::any::type_name::<Self>()
    }

    /** 旧式可变控件默认直接绘制。可追踪全部绘制输入的控件可以启用命令复用。 */
    fn cache_paint(&self) -> bool {
        false
    }

    /** 提供可与相邻节点共享的外框信息。 */
    fn border_frame(&self) -> Option<crate::BorderFrame> {
        None
    }

    /** 返回辅助功能使用的交互角色。 */
    fn semantic_role(&self) -> Option<crate::SemanticRole> {
        None
    }
    /** 解析供朗读和语义查找的控件名称。 */
    fn accessibility_label(&self) -> Option<String> {
        None
    }
    /** 查询开关或选项状态，未确定时返回空值。 */
    fn accessibility_checked(&self) -> Option<bool> {
        None
    }
    /** 实例加入场景后执行，适合登记该实例需要的资源。 */
    fn mount(&mut self) {}
    /** 同级 ID 和类型匹配时更新声明属性，返回是否已保留原实例。 */
    fn update_from(&mut self, _new: &mut dyn Control) -> bool {
        false
    }
    /** 焦点和捕获已释放，子节点先于父节点卸载。 */
    fn unmount(&mut self) {}
    /** 布局位置或尺寸变化后通知实例。 */
    fn layout_changed(&mut self, _bounds: Bounds) {}
    /** 返回未受父级宽度约束时的自然高度。 */
    fn height(&self) -> f32;
    /** 按实际可用宽度计算排版高度。 */
    fn height_for_width(&self, _width: f32) -> f32 {
        self.height()
    }
    /** 返回内容首选宽度，无首选值时由父布局分配。 */
    fn intrinsic_width(&self) -> Option<f32> {
        None
    }
    /** 判断后代能否独立接收输入。 */
    fn allows_child_input(&self) -> bool {
        false
    }
    /** 容器为滚动条等固定装饰保留的横向空间。 */
    fn reserved_width(&self, _width: f32, _padding: Option<Insets>) -> f32 {
        0.0
    }
    /** 附加在声明高度下方的流式区域，例如展开的下拉选项。 */
    fn extra_height(&self) -> f32 {
        0.0
    }
    /** 场景通过滚动输入接口绘制并命中滚动前景。 */
    fn scroll_input(&self) -> Option<&dyn crate::ScrollInput> {
        None
    }
    /** 由控件提供子节点的滚动视口和当前偏移。 */
    fn scrolls_children(&self) -> bool {
        false
    }
    /** 取得子内容的视口和偏移，供摆放及裁剪共用。 */
    fn scroll_content(
        &self,
        _bounds: Bounds,
        _padding: Option<Insets>,
        _content_height: f32,
    ) -> Option<(Bounds, f32)> {
        None
    }
    /** 滚动子节点至可视区域，用于键盘焦点导航。 */
    fn scroll_to_reveal(&mut self, _viewport: Bounds, _child: Bounds) -> bool {
        false
    }
    /** 判断控件本身是否接受键盘焦点。 */
    fn focusable(&self) -> bool {
        false
    }
    /** 命中和 Tab 焦点可以独立配置。默认沿用焦点能力。 */
    fn pointer_target(&self) -> bool {
        self.focusable()
    }
    /** 选项等控件可接收指针激活，并保留当前键盘焦点。 */
    fn keeps_pointer_focus(&self) -> bool {
        false
    }
    /** 禁用时保留布局空间，跳过焦点和激活。 */
    fn disabled(&self) -> bool {
        false
    }
    /** 仅在控件需要按局部区域反馈指针移动时启用。 */
    fn tracks_pointer(&self) -> bool {
        false
    }
    /** 只在指针实际移动且未按下时通知命中元素。 */
    fn pointer_hover(&mut self, _x: f32, _y: f32) {}
    /** 在给定边界内检查指针是否命中可交互区域。 */
    fn hit_test(&self, bounds: Bounds, x: f32, y: f32) -> bool {
        bounds.contains(x, y)
    }
    /** 通知控件获得或失去键盘焦点。 */
    fn focus_changed(&mut self, _focused: bool) {}
    /** 判断当前焦点是否接受文本输入。 */
    fn accepts_text(&self) -> bool {
        false
    }
    /** 当宿主需要选择软键盘布局时，报告文本输入是否允许换行。 */
    fn text_multiline(&self) -> bool {
        false
    }
    /** 向焦点编辑器传递选区或输入法事件。 */
    fn edit_text(&mut self, _command: crate::EditCommand<'_>) -> bool {
        false
    }
    /** 编辑器之外的控件不暴露文本上下文。 */
    fn text_state(&self) -> Option<crate::TextInputState> {
        None
    }

    /** 将平台提交的文字交给当前编辑器。 */
    fn input_text(&mut self, _text: &str) -> bool {
        false
    }
    /** 推进可见的焦点光标，返回下一次变化前的毫秒数。 */
    fn advance_caret(&mut self, _now: u64) -> Option<u64> {
        None
    }
    /** 处理控件独有的键盘输入，返回按键是否已消费。 */
    fn handle_key(&mut self, _key: Key) -> bool {
        false
    }
    /** 查询是否注册了返回或退出处理器。 */
    fn has_escape_handler(&self) -> bool {
        false
    }
    /** 请求处理返回动作，返回是否阻止继续传递。 */
    fn escape(&mut self) -> bool {
        false
    }
    /** 返回是否滚动了内部内容。到达边界后由场景继续滚动。 */
    fn scroll(&mut self, _delta: f32) -> bool {
        false
    }
    /** 开始新的指针手势前停止当前滚动惯性。 */
    fn stop_scroll_inertia(&mut self) {}
    /** 在指定逻辑区域追加本控件的绘制命令。 */
    fn paint(&self, bounds: Bounds, state: VisualState, out: &mut Vec<Command>);
    /** 按用户内边距计算可绘制区域并追加命令。 */
    fn paint_with_padding(
        &self,
        bounds: Bounds,
        _padding: Insets,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        self.paint(bounds, state, out);
    }
    /** 只调整子内容的绘制位置，不重排布局或命中范围。 */
    fn painted_child_offset(&self, _bounds: Bounds, _state: VisualState) -> f32 {
        0.0
    }
    /** 用单调时钟推进控件动画，返回是否需要下一帧。 */
    fn advance(&mut self, _now_ms: u64) -> bool {
        false
    }
    /** 返回下次动画帧的等待毫秒数，连续动画默认按帧推进。 */
    fn advance_animation(&mut self, now_ms: u64) -> Option<u64> {
        self.advance(now_ms).then_some(0)
    }
    /** 声明控件类型是否支持动画。实际运行条件由 `wants_animation` 提供。 */
    fn has_animation(&self) -> bool {
        false
    }
    /** 读取动画依赖，并判断当前是否需要开始或继续动画。 */
    fn wants_animation(&self) -> bool {
        true
    }
    /** 判断持续按下时是否应重复激活。 */
    fn repeat_on_hold(&self) -> bool {
        false
    }
    /** 执行默认激活操作并返回可选反馈音。 */
    fn activate(&mut self) -> Option<Sound> {
        None
    }
    /** Space 和 Enter 是否交给通用按键激活路径。 */
    fn keyboard_pressable(&self) -> bool {
        true
    }
    /** 按实际设备来源触发一次有效操作。 */
    fn activate_from(&mut self, _source: InputSource) -> Option<Sound> {
        self.activate()
    }
    /** 激活时同时提供设备、落点与显式内边距，供文本输入等需要精确位置的控件使用。 */
    fn activate_pointer(
        &mut self,
        _bounds: Bounds,
        _padding: Option<Insets>,
        _x: f32,
        _y: f32,
        source: InputSource,
    ) -> Option<Sound> {
        self.activate_from(source)
    }
    /** 横向范围控件在触摸滚动区域内等待拖动方向明确。 */
    fn horizontal_drag(&self) -> bool {
        false
    }
    /** 捕获拖动手势，例如滑块或独立滚动容器。 */
    fn captures_pointer(&self) -> bool {
        false
    }
    /** 处理已捕获的指针手势，取消也走同一入口。 */
    fn adjust_pointer(
        &mut self,
        _bounds: Bounds,
        _padding: Option<Insets>,
        _pointer: Pointer,
        _now_ms: u64,
        _source: InputSource,
    ) -> bool {
        false
    }
    /** 尝试用方向键或辅助操作改变控件值。 */
    fn adjust(&mut self, _key: Key, _source: InputSource) -> bool {
        false
    }
    /** 提供值变化时的提示音。返回 `None` 表示本次调整静音。 */
    fn adjustment_sound(&self) -> Option<Sound> {
        Some(Sound::Click)
    }
    /** 取出控件在处理指针手势时请求的音效。 */
    fn take_pointer_sound(&mut self) -> Option<Sound> {
        None
    }
}

impl dyn Control {
    /** 将新的声明转换回组件类型，以更新属性并保留已挂载的局部状态。 */
    pub fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/** 自定义宿主可直接挂载的一列底层控件或组件。 */
#[derive(Default)]
pub struct Column {
    /** 按声明次序排列的子节点。 */
    children: Vec<Node>,
    /** 相邻子节点之间的非负留白。 */
    gap: f32,
}
impl Column {
    /** 创建无间距的空列。 */
    pub fn new() -> Self {
        Self::default()
    }
    /** 指定相邻子节点间的逻辑距离。 */
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.max(0.0);
        self
    }
    /** 添加一个实现底层控件协议的值。 */
    pub fn child(mut self, child: impl Control + 'static) -> Self {
        let id = self.children.len().to_string();
        self.children
            .push(Node::control(id, Layout::default(), child));
        self
    }
    /** 将独立的组件值添加到纵向容器。 */
    pub fn component(mut self, child: impl Component) -> Self {
        let id = self.children.len().to_string();
        self.children
            .push(Node::component(id, Layout::default(), child));
        self
    }
    /** 消费声明并创建可持续布局和交互的场景。 */
    pub fn mount(self) -> Scene {
        Node::column("", Layout::default(), self.gap, self.children).mount()
    }
}
