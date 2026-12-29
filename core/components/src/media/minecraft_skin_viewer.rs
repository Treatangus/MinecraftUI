/*! 显示由皮肤纹理展开图折叠的角色，支持拖动视角和原生动画。 */

use std::{
    cell::RefCell,
    f32::consts::TAU,
    rc::Rc,
    sync::{Arc, OnceLock},
};

use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, Layout,
    Node, PixelTexture, Pointer, RangeInput, TexturedQuad, VisualState,
};

use crate::ore_ui::rect;

/** 拖动旋转时的角度平滑时间，单位为毫秒。 */
const DRAG_SMOOTHING_MS: f32 = 24.0;
/** 需要继续更新预览的最小角度变化。 */
const MIN_ANGLE_CHANGE: f32 = 0.02;

/** 按标准 Minecraft UV 排列提供的 RGBA8 纹理。 */
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MinecraftSkinTexture(/** 已验证布局的皮肤像素纹理。 */ PixelTexture);

/** 解码或校验皮肤时发现的格式、尺寸或像素错误。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinecraftSkinError {
    /** 皮肤图片尺寸不受支持。 */
    Dimensions,
    /** 输入像素数量与宽高不匹配。 */
    Pixels,
    /** 文件超出限制，或无法作为 PNG 解码。 */
    Encoding,
}

impl std::fmt::Display for MinecraftSkinError {
    /** 将当前值写入格式化输出。 */
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Encoding => formatter.write_str("请提供不超过 2 MiB 的有效 PNG 文件"),
            Self::Dimensions => formatter.write_str("皮肤尺寸必须为 64×32、64×64 或 128×128"),
            Self::Pixels => formatter.write_str("RGBA8 字节数与皮肤尺寸不匹配"),
        }
    }
}

impl std::error::Error for MinecraftSkinError {}

impl Default for MinecraftSkinTexture {
    /** 返回首次声明使用的默认配置。 */
    fn default() -> Self {
        Self::sample()
    }
}

impl MinecraftSkinTexture {
    /** 皮肤导入允许的最大文件长度。宿主选择文件时可用同一个上限。 */
    pub const MAX_PNG_BYTES: usize = 2 * 1024 * 1024;

    /** 在分配完整像素缓冲前确认布局属于旧版、标准或高清皮肤。 */
    fn validate_size(width: u32, height: u32) -> Result<(), MinecraftSkinError> {
        if matches!((width, height), (64, 32 | 64) | (128, 128)) {
            Ok(())
        } else {
            Err(MinecraftSkinError::Dimensions)
        }
    }

    /** 从 PNG 读取皮肤。只接受旧版、标准和高清三种尺寸，不依赖宿主渲染器。 */
    pub fn from_png(bytes: &[u8]) -> Result<Self, MinecraftSkinError> {
        if bytes.len() > Self::MAX_PNG_BYTES {
            return Err(MinecraftSkinError::Encoding);
        }
        let mut input = ImageReader::with_format(std::io::Cursor::new(bytes), ImageFormat::Png);
        let mut limits = Limits::default();
        limits.max_alloc = Some(4 * 1024 * 1024);
        input.limits(limits);
        let decoder = input
            .into_decoder()
            .map_err(|_| MinecraftSkinError::Encoding)?;
        let (width, height) = decoder.dimensions();
        Self::validate_size(width, height)?;
        let image =
            DynamicImage::from_decoder(decoder).map_err(|_| MinecraftSkinError::Encoding)?;
        Self::from_rgba(width, height, image.into_rgba8().into_raw())
    }

    /** 借用原始非预乘 RGBA8 像素，便于制作缩略图或派生其他分辨率。 */
    pub fn as_rgba(&self) -> &[u8] {
        self.0.pixels()
    }

    /** 从非预乘透明度的 RGBA8 像素创建标准、旧版或高清皮肤。 */
    pub fn from_rgba(
        width: u32,
        height: u32,
        pixels: impl Into<Arc<[u8]>>,
    ) -> Result<Self, MinecraftSkinError> {
        Self::validate_size(width, height)?;
        PixelTexture::from_rgba(width, height, pixels)
            .map(Self)
            .ok_or(MinecraftSkinError::Pixels)
    }

    /** 返回原始皮肤像素尺寸。 */
    pub fn size(&self) -> (u32, u32) {
        self.0.size()
    }

    /** 用代码生成一张包含不同面颜色的示例皮肤。 */
    pub fn sample() -> Self {
        /** 首次访问时创建的内置皮肤纹理。 */
        static SAMPLE: OnceLock<MinecraftSkinTexture> = OnceLock::new();
        SAMPLE.get_or_init(sample_texture).clone()
    }
}

/** 用像素数据生成内置示例皮肤。 */
fn sample_texture() -> MinecraftSkinTexture {
    let mut pixels = vec![0; 64 * 64 * 4];
    for (part, color) in parts(4.0, false, false).into_iter().zip([
        [204, 149, 106],
        [112, 63, 155],
        [182, 104, 36],
        [228, 165, 67],
        [39, 86, 127],
        [52, 118, 150],
    ]) {
        for (face, uv) in part.faces().into_iter().enumerate() {
            let [x, y, w, h] = uv.source;
            for row in 0..h {
                for column in 0..w {
                    let shade = [100, 80, 86, 92, 110, 74][face];
                    let mut color = color.map(|channel| (channel * shade / 100).min(255) as u8);
                    if row == 0 || column == 0 {
                        color = color.map(|channel| channel.saturating_sub(18));
                    }
                    pixel(&mut pixels, x + column, y + row, color);
                }
            }
        }
    }
    for x in [10, 13] {
        pixel(&mut pixels, x, 11, [40, 35, 44]);
    }
    for x in 11..13 {
        pixel(&mut pixels, x, 13, [98, 53, 51]);
    }
    MinecraftSkinTexture::from_rgba(64, 64, pixels).expect("示例皮肤具有固定的尺寸")
}

/** 将一个不透明像素写入示例纹理的指定坐标。 */
fn pixel(pixels: &mut [u8], x: u16, y: u16, color: [u8; 3]) {
    let index = (64 * usize::from(y) + usize::from(x)) * 4;
    pixels[index..index + 3].copy_from_slice(&color);
    pixels[index + 3] = 255;
}

/** 角色的自动姿势。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftSkinPose {
    /** 待机姿势。 */
    #[default]
    Idle,
    /** 行走姿势。 */
    Walk,
    /** 静态显示模型。 */
    None,
}

/** 可由鼠标或触摸拖动旋转的原生皮肤预览。 */
pub struct MinecraftSkinViewer {
    /** 当前预览的皮肤纹理。 */
    skin: Binding<MinecraftSkinTexture>,
    /** 是否使用窄手臂模型。 */
    slim: Binding<bool>,
    /** 模型投影的缩放倍数。 */
    scale: f32,
    /** 是否绘制皮肤外层。 */
    show_second_layer: Binding<bool>,
    /** 模型当前采用的姿势。 */
    pose: MinecraftSkinPose,
    /** 是否按时钟自动转动模型。 */
    auto_rotate: Binding<bool>,
    /** 模型绕水平轴旋转的俯仰角。 */
    pitch: f32,
    /** 模型绕竖直轴旋转的偏航角。 */
    yaw: f32,
    /** 是否接收用户交互。 */
    interactive: Binding<bool>,
    /** 背景填充色。 */
    background: Binding<u32>,
    /** 是否跳过模型背景填充。 */
    transparent_background: Binding<bool>,
    /** 旋转角度变化后的回调。 */
    on_view_change: Option<crate::EventHandler<(f32, f32)>>,
}

impl MinecraftSkinViewer {
    /** 创建默认角度下的预览，自动旋转已开启。 */
    pub fn new(skin: impl Into<Binding<MinecraftSkinTexture>>) -> Self {
        Self {
            skin: skin.into(),
            slim: false.into(),
            scale: 6.0,
            show_second_layer: true.into(),
            pose: MinecraftSkinPose::Idle,
            auto_rotate: true.into(),
            pitch: -12.0,
            yaw: -20.0,
            interactive: true.into(),
            background: 0.into(),
            transparent_background: false.into(),
            on_view_change: None,
        }
    }

    /** 指定预览使用的皮肤资源。 */
    pub fn skin(mut self, skin: impl Into<Binding<MinecraftSkinTexture>>) -> Self {
        self.skin = skin.into();
        self
    }

    /** 使用 3 像素宽手臂。 */
    pub fn slim(mut self, slim: impl Into<Binding<bool>>) -> Self {
        self.slim = slim.into();
        self
    }

    /** 设置每个皮肤像素所占逻辑像素。狭窄视口自动缩小角色。 */
    pub fn scale(mut self, scale: f32) -> Self {
        if scale.is_finite() && scale > 0.0 {
            self.scale = scale.min(64.0);
        }
        self
    }

    /** 显示皮肤的外层装饰。 */
    pub fn show_second_layer(mut self, show: impl Into<Binding<bool>>) -> Self {
        self.show_second_layer = show.into();
        self
    }

    /** 选择预览姿势。 */
    pub fn pose(mut self, pose: MinecraftSkinPose) -> Self {
        self.pose = pose;
        self
    }

    /** 控制预览模型是否自动旋转。 */
    pub fn auto_rotate(mut self, rotate: impl Into<Binding<bool>>) -> Self {
        self.auto_rotate = rotate.into();
        self
    }

    /** 设置初始俯仰角，单位为度。 */
    pub fn pitch(mut self, pitch: f32) -> Self {
        if pitch.is_finite() {
            self.pitch = pitch.clamp(-80.0, 80.0);
        }
        self
    }

    /** 设置初始水平旋转角，单位为度。 */
    pub fn yaw(mut self, yaw: f32) -> Self {
        if yaw.is_finite() {
            self.yaw = yaw.rem_euclid(360.0);
        }
        self
    }

    /** 允许用户拖动预览。 */
    pub fn interactive(mut self, interactive: impl Into<Binding<bool>>) -> Self {
        self.interactive = interactive.into();
        self
    }

    /** 指定预览背景。 */
    pub fn background(mut self, color: impl Into<Binding<u32>>) -> Self {
        self.background = color.into();
        self
    }

    /** 开启时透出父布局，关闭后恢复当前背景色。皮肤纹理的透明度独立处理。 */
    pub fn transparent_background(mut self, transparent: impl Into<Binding<bool>>) -> Self {
        self.transparent_background = transparent.into();
        self
    }

    /** 拖动后发送当前偏航和俯仰角，单位为度。 */
    pub fn on_view_change(mut self, callback: impl FnMut((f32, f32)) + 'static) -> Self {
        self.on_view_change = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 将预览宽度默认限制为角色所需范围。 */
    pub fn into_node(self, id: impl Into<String>, mut layout: Layout) -> Node {
        layout.width.get_or_insert(24.0 * self.scale);
        Node::component(id, layout, self)
    }
}

/** 预览模型在当前视口内的投影参数。 */
#[derive(Default)]
struct View {
    /** 当前拖动附加的偏航角。 */
    dragged_yaw: f32,
    /** 当前拖动附加的俯仰角。 */
    dragged_pitch: f32,
    /** 平滑旋转的目标偏航角。 */
    target_yaw: f32,
    /** 平滑旋转的目标俯仰角。 */
    target_pitch: f32,
    /** 自动旋转累计的偏航角。 */
    auto_yaw: f32,
    /** 上次更新时的毫秒时间戳。 */
    time: u64,
    /** 上一帧的毫秒时间戳。 */
    last_frame: Option<u64>,
    /** 正在进行的指针拖动。 */
    drag: Option<(f32, f32)>,
}

impl View {
    /** 按单调时钟推进当前动画并报告是否需要后续帧。 */
    fn advance(&mut self, time: u64, rotating: bool, animating_pose: bool) -> bool {
        let elapsed = self
            .last_frame
            .replace(time)
            .map_or(16, |previous| time.saturating_sub(previous).min(50));
        self.time = time;
        let auto_rotation = rotating && self.drag.is_none();
        if auto_rotation {
            self.auto_yaw = (self.auto_yaw + elapsed as f32 * 0.04).rem_euclid(360.0);
        }

        /* 对输入目标做短时间插值，兼顾低频触摸事件和平滑渲染。 */
        let rate = 1.0 - (-(elapsed as f32) / DRAG_SMOOTHING_MS).exp();
        let yaw = approach_angle(self.dragged_yaw, self.target_yaw, rate);
        let pitch = approach_angle(self.dragged_pitch, self.target_pitch, rate);
        self.dragged_yaw = yaw;
        self.dragged_pitch = pitch;
        let active =
            auto_rotation || animating_pose || yaw != self.target_yaw || pitch != self.target_pitch;
        if !active {
            self.last_frame = None;
        }
        active
    }
}

/** 将当前旋转角度逐步移向目标角度。 */
fn approach_angle(current: f32, target: f32, rate: f32) -> f32 {
    let delta = target - current;
    if delta.abs() <= MIN_ANGLE_CHANGE {
        target
    } else {
        current + delta * rate
    }
}

impl Component for MinecraftSkinViewer {
    /** 将皮肤查看器的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let view = context
            .state(|| Rc::new(RefCell::new(View::default())))
            .clone();
        let texture = self.skin.get();
        let (width, height) = texture.size();
        let slim = self.slim.get();
        let parts = parts(
            if slim { 3.0 } else { 4.0 },
            width == height * 2,
            self.show_second_layer.get(),
        );
        let interactive = self.interactive.get();
        if !interactive {
            view.borrow_mut().drag = None;
        }
        let mut element = Element::new(SkinFace {
            texture,
            parts,
            scale: self.scale,
            slim,
            pose: self.pose,
            pitch: self.pitch,
            yaw: self.yaw,
            background: if self.transparent_background.get() {
                0.into()
            } else {
                self.background.clone()
            },
            view: view.clone(),
        });
        if interactive {
            let drag_view = view.clone();
            let callback = self.on_view_change.clone();
            let (yaw, pitch) = (self.yaw, self.pitch);
            element = element.with_range_input(RangeInput::new(
                false.into(),
                true,
                move |_, event, _, _| {
                    let mut view = drag_view.borrow_mut();
                    let handled = match event {
                        Pointer::Down { x, y } => {
                            view.drag = Some((x, y));
                            true
                        }
                        Pointer::Move { x, y } => {
                            let Some((old_x, old_y)) = view.drag else {
                                return (false, None);
                            };
                            view.drag = Some((x, y));
                            view.target_yaw += (x - old_x) * 0.6;
                            view.target_pitch =
                                (view.target_pitch - (y - old_y) * 0.4).clamp(-60.0, 60.0);
                            if let Some(callback) = &callback {
                                let angles = (
                                    (yaw + view.target_yaw + view.auto_yaw).rem_euclid(360.0),
                                    pitch + view.target_pitch,
                                );
                                drop(view);
                                callback.borrow_mut()(angles);
                                return (true, None);
                            }
                            true
                        }
                        Pointer::Up { .. } | Pointer::Cancel => view.drag.take().is_some(),
                        Pointer::Scroll { .. } => false,
                    };
                    (handled, None)
                },
                |_, _| false,
                None,
            ));
        }
        let rotating = self.auto_rotate.get();
        let animating_pose = self.pose != MinecraftSkinPose::None;
        if interactive || rotating || animating_pose {
            element = element.with_animation(move |time| {
                view.borrow_mut().advance(time, rotating, animating_pose)
            });
        }
        element
    }
}

/** 绘制预览模型的纹理面。 */
struct SkinFace {
    /** 身体表面使用的皮肤纹理。 */
    texture: MinecraftSkinTexture,
    /** 参与预览绘制的模型部件。 */
    parts: Vec<Part>,
    /** 模型投影的缩放倍数。 */
    scale: f32,
    /** 是否使用窄手臂模型。 */
    slim: bool,
    /** 模型当前采用的姿势。 */
    pose: MinecraftSkinPose,
    /** 模型绕水平轴旋转的俯仰角。 */
    pitch: f32,
    /** 模型绕竖直轴旋转的偏航角。 */
    yaw: f32,
    /** 背景填充色。 */
    background: Binding<u32>,
    /** 当前预览的相机状态。 */
    view: Rc<RefCell<View>>,
}

impl ElementExt for SkinFace {
    /** 按模型比例计算皮肤预览所需高度。 */
    fn height(&self) -> f32 {
        40.0 * self.scale
    }

    /** 在预览区域按当前角度显示皮肤。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let bounds = padding.unwrap_or_default().apply(bounds);
        let background = self.background.get();
        if background >> 24 != 0 {
            rect(
                out,
                bounds.x,
                bounds.y,
                bounds.width,
                bounds.height,
                background,
            );
        }
        let base_width = if self.slim { 22.0 } else { 24.0 };
        let scale = self
            .scale
            .min(bounds.width / base_width)
            .min(bounds.height / 40.0);
        if scale <= 0.0 {
            return;
        }
        let view = self.view.borrow();
        let camera = Camera {
            center: (
                bounds.x + bounds.width * 0.5,
                bounds.y + bounds.height * 0.5,
            ),
            scale,
            rotation: Rotation::new(
                self.yaw + view.dragged_yaw + view.auto_yaw,
                self.pitch + view.dragged_pitch,
            ),
        };
        let float = if self.pose == MinecraftSkinPose::Idle {
            (1.0 - (view.time as f32 % 3_600.0 / 3_600.0 * TAU).cos()) / scale
        } else {
            0.0
        };
        let swing = if self.pose == MinecraftSkinPose::Walk {
            30.0 * (view.time as f32 % 1_000.0 / 1_000.0 * TAU).cos()
        } else {
            0.0
        };
        let pixels = (self.texture.size().0 / 64) as u16;
        let mut visible = Vec::with_capacity(self.parts.len() * 3);
        for part in &self.parts {
            let expand = if part.second_layer {
                1.0 + 0.5 / scale.max(1.0)
            } else {
                1.0
            };
            let rotation = Rotation::new(0.0, part.swing * swing);
            for (face, uv) in part.corners(expand).into_iter().zip(part.faces()) {
                let vertices = face.map(|[x, y, z]| {
                    let [x, y, z] = rotation.apply([x, y + part.offset, z]);
                    camera
                        .rotation
                        .apply([x + part.x, y + part.pivot + float - 16.0, z])
                });
                let mut corners = vertices.map(|point| camera.project(point));
                /* 被视线背向的面不参与绘制。镜像旧版 UV 不影响可见性。 */
                let [(x0, y0), (x1, y1), _, (x3, y3)] = corners;
                if (x1 - x0) * (y3 - y0) - (y1 - y0) * (x3 - x0) <= 0.001 {
                    continue;
                }
                if uv.mirror {
                    corners.swap(0, 1);
                    corners.swap(2, 3);
                }
                let depth = vertices.iter().map(|point| point[2]).sum::<f32>() * 0.25;
                visible.push((
                    depth,
                    TexturedQuad {
                        source: uv.source.map(|coordinate| coordinate * pixels),
                        corners,
                    },
                ));
            }
        }
        visible.sort_by(|left, right| left.0.total_cmp(&right.0));
        out.push(Command::PushClip(bounds));
        out.push(Command::TexturedQuads {
            texture: self.texture.0.clone(),
            quads: visible.into_iter().map(|(_, quad)| quad).collect(),
        });
        out.push(Command::PopClip);
    }
}

/** 维护模型的两个旋转角和目标角度。 */
#[derive(Clone, Copy)]
struct Rotation {
    /** 模型绕竖直轴旋转的偏航角。 */
    yaw: (f32, f32),
    /** 模型绕水平轴旋转的俯仰角。 */
    pitch: (f32, f32),
}

impl Rotation {
    /** 用当前偏航角和俯仰角初始化预览方向。 */
    fn new(yaw: f32, pitch: f32) -> Self {
        Self {
            yaw: yaw.to_radians().sin_cos(),
            pitch: pitch.to_radians().sin_cos(),
        }
    }

    /** 将预览方向应用到三维坐标。 */
    fn apply(self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let (yaw_sin, yaw_cos) = self.yaw;
        let (pitch_sin, pitch_cos) = self.pitch;
        let (x, z) = (x * yaw_cos + z * yaw_sin, z * yaw_cos - x * yaw_sin);
        [
            x,
            y * pitch_cos - z * pitch_sin,
            y * pitch_sin + z * pitch_cos,
        ]
    }
}

/** 将三维顶点投影到预览区域。 */
struct Camera {
    /** 滑块中心的逻辑坐标。 */
    center: (f32, f32),
    /** 模型投影的缩放倍数。 */
    scale: f32,
    /** 模型旋转变换。 */
    rotation: Rotation,
}

impl Camera {
    /** 把预览模型的三维点投影到屏幕。 */
    fn project(&self, [x, y, z]: [f32; 3]) -> (f32, f32) {
        let zoom = self.scale * 120.0 / (120.0 - z);
        (self.center.0 + x * zoom, self.center.1 - y * zoom)
    }
}

/** 预览模型中独立变换的身体部件。 */
#[derive(Clone, Copy)]
struct Part {
    /** 模型部件在三维空间中的长宽高。 */
    size: [f32; 3],
    /** 水平方向的坐标。 */
    x: f32,
    /** 部件在模型空间中的旋转中心。 */
    pivot: f32,
    /** 部件相对原点的位移。 */
    offset: f32,
    /** 行走时部件相对枢轴的摆动量。 */
    swing: f32,
    /** 各面在皮肤贴图中的纹理坐标。 */
    uv: [u16; 2],
    /** 是否沿水平方向翻转。 */
    mirror: bool,
    /** 是否属于皮肤外层。 */
    second_layer: bool,
}

/** 模型一个表面对应的纹理范围。 */
struct FaceUv {
    /** 当前绘制使用的数据来源。 */
    source: [u16; 4],
    /** 是否沿水平方向翻转。 */
    mirror: bool,
}

impl Part {
    /** 取得模型部件的可绘制纹理面。 */
    fn faces(self) -> [FaceUv; 6] {
        let [w, h, d] = self.size.map(|value| value as u16);
        let [x, y] = self.uv;
        let mut uv = [
            [x + d, y + d, w, h],
            [x + 2 * d + w, y + d, w, h],
            [x, y + d, d, h],
            [x + d + w, y + d, d, h],
            [x + d, y, w, d],
            [x + d + w, y, w, d],
        ];
        if self.mirror {
            uv.swap(2, 3);
        }
        uv.map(|source| FaceUv {
            source,
            mirror: self.mirror,
        })
    }

    /** 生成部件在三维空间中的八个角点。 */
    fn corners(self, expand: f32) -> [[[f32; 3]; 4]; 6] {
        let [x, y, z] = self.size.map(|value| value * expand * 0.5);
        [
            [[-x, y, z], [x, y, z], [x, -y, z], [-x, -y, z]],
            [[x, y, -z], [-x, y, -z], [-x, -y, -z], [x, -y, -z]],
            [[-x, y, -z], [-x, y, z], [-x, -y, z], [-x, -y, -z]],
            [[x, y, z], [x, y, -z], [x, -y, -z], [x, -y, z]],
            [[-x, y, -z], [x, y, -z], [x, y, z], [-x, y, z]],
            [[-x, -y, z], [x, -y, z], [x, -y, -z], [-x, -y, -z]],
        ]
    }
}

/** 按皮肤布局生成身体各部位的纹理信息。 */
fn parts(arm_width: f32, legacy: bool, outer: bool) -> Vec<Part> {
    let arm_center = 4.0 + arm_width * 0.5;
    let define = |size, x, pivot, offset, swing, uv, mirror| Part {
        size,
        x,
        pivot,
        offset,
        swing,
        uv,
        mirror,
        second_layer: false,
    };
    let mut parts = vec![
        define([8.0, 8.0, 8.0], 0.0, 24.0, 4.0, 0.0, [0, 0], false),
        define([8.0, 12.0, 4.0], 0.0, 24.0, -6.0, 0.0, [16, 16], false),
        define(
            [arm_width, 12.0, 4.0],
            -arm_center,
            24.0,
            -6.0,
            1.0,
            [40, 16],
            false,
        ),
        define(
            [arm_width, 12.0, 4.0],
            arm_center,
            24.0,
            -6.0,
            -1.0,
            if legacy { [40, 16] } else { [32, 48] },
            legacy,
        ),
        define([4.0, 12.0, 4.0], -2.0, 12.0, -6.0, -1.0, [0, 16], false),
        define(
            [4.0, 12.0, 4.0],
            2.0,
            12.0,
            -6.0,
            1.0,
            if legacy { [0, 16] } else { [16, 48] },
            legacy,
        ),
    ];
    if outer {
        let uvs = [[32, 0], [16, 32], [40, 32], [48, 48], [0, 32], [0, 48]];
        let count = if legacy { 1 } else { uvs.len() };
        for index in 0..count {
            parts.push(Part {
                uv: uvs[index],
                second_layer: true,
                ..parts[index]
            });
        }
    }
    parts
}

/** 验证皮肤图像尺寸和透明度处理。 */
#[cfg(test)]
mod tests {
    use super::*;

    /** 构造用于验证皮肤布局的 PNG 文件。 */
    fn png(width: u32, height: u32) -> Vec<u8> {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([90, 50, 40, 127]));
        let mut data = std::io::Cursor::new(Vec::new());
        image.write_to(&mut data, ImageFormat::Png).unwrap();
        data.into_inner()
    }

    /** 核对只解码合法皮肤布局且保留未预乘的透明通道。 */
    #[test]
    fn decodes_only_valid_skin_layouts_without_premultiplying_alpha() {
        for (width, height) in [(64, 32), (64, 64), (128, 128)] {
            let skin = MinecraftSkinTexture::from_png(&png(width, height)).unwrap();
            assert_eq!(skin.size(), (width, height));
            assert_eq!(&skin.as_rgba()[..4], &[90, 50, 40, 127]);
        }
        assert_eq!(
            MinecraftSkinTexture::from_png(&png(64, 48)),
            Err(MinecraftSkinError::Dimensions)
        );
        for invalid in [
            b"invalid".to_vec(),
            png(64, 64)[..34].to_vec(),
            vec![0; MinecraftSkinTexture::MAX_PNG_BYTES + 1],
        ] {
            assert_eq!(
                MinecraftSkinTexture::from_png(&invalid),
                Err(MinecraftSkinError::Encoding)
            );
        }
    }
}
