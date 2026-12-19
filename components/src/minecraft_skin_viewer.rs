//! 显示由皮肤纹理展开图折叠的角色，支持拖动视角和原生动画。

use std::{
    cell::RefCell,
    f32::consts::TAU,
    rc::Rc,
    sync::{Arc, OnceLock},
};

use minecraftui_core::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, Layout,
    Node, PixelTexture, Pointer, RangeInput, TexturedQuad, VisualState,
};

use crate::ore_ui::rect;

const DRAG_SMOOTHING_MS: f32 = 24.0;
const MIN_ANGLE_CHANGE: f32 = 0.02;

/// 按标准 Minecraft UV 排列提供的 RGBA8 纹理。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MinecraftSkinTexture(PixelTexture);

/// 皮肤尺寸或像素数据长度无效。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinecraftSkinError {
    Dimensions,
    Pixels,
}

impl std::fmt::Display for MinecraftSkinError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Dimensions => formatter.write_str("皮肤尺寸必须为 64×32、64×64 或 128×128"),
            Self::Pixels => formatter.write_str("RGBA8 字节数与皮肤尺寸不匹配"),
        }
    }
}

impl std::error::Error for MinecraftSkinError {}

impl Default for MinecraftSkinTexture {
    fn default() -> Self {
        Self::sample()
    }
}

impl MinecraftSkinTexture {
    /// 从非预乘透明度的 RGBA8 像素创建标准、旧版或高清皮肤。
    pub fn from_rgba(
        width: u32,
        height: u32,
        pixels: impl Into<Arc<[u8]>>,
    ) -> Result<Self, MinecraftSkinError> {
        if !matches!((width, height), (64, 32 | 64) | (128, 128)) {
            return Err(MinecraftSkinError::Dimensions);
        }
        PixelTexture::from_rgba(width, height, pixels)
            .map(Self)
            .ok_or(MinecraftSkinError::Pixels)
    }

    /// 返回原始皮肤像素尺寸。
    pub fn size(&self) -> (u32, u32) {
        self.0.size()
    }

    /// 用代码生成一张包含不同面颜色的示例皮肤。
    pub fn sample() -> Self {
        static SAMPLE: OnceLock<MinecraftSkinTexture> = OnceLock::new();
        SAMPLE.get_or_init(sample_texture).clone()
    }
}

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

fn pixel(pixels: &mut [u8], x: u16, y: u16, color: [u8; 3]) {
    let index = (64 * usize::from(y) + usize::from(x)) * 4;
    pixels[index..index + 3].copy_from_slice(&color);
    pixels[index + 3] = 255;
}

/// 角色的自动姿势。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftSkinPose {
    #[default]
    Idle,
    Walk,
    None,
}

type ViewChange = Rc<RefCell<dyn FnMut((f32, f32))>>;

/// 可由鼠标或触摸拖动旋转的原生皮肤预览。
pub struct MinecraftSkinViewer {
    skin: Binding<MinecraftSkinTexture>,
    slim: Binding<bool>,
    scale: f32,
    show_second_layer: Binding<bool>,
    pose: MinecraftSkinPose,
    auto_rotate: Binding<bool>,
    pitch: f32,
    yaw: f32,
    interactive: Binding<bool>,
    background: Binding<u32>,
    transparent_background: Binding<bool>,
    on_view_change: Option<ViewChange>,
}

impl MinecraftSkinViewer {
    /// 创建默认角度下的预览，自动旋转已开启。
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

    pub fn skin(mut self, skin: impl Into<Binding<MinecraftSkinTexture>>) -> Self {
        self.skin = skin.into();
        self
    }

    /// 使用 3 像素宽手臂。
    pub fn slim(mut self, slim: impl Into<Binding<bool>>) -> Self {
        self.slim = slim.into();
        self
    }

    /// 设置每个皮肤像素所占逻辑像素。狭窄视口自动缩小角色。
    pub fn scale(mut self, scale: f32) -> Self {
        if scale.is_finite() && scale > 0.0 {
            self.scale = scale.min(64.0);
        }
        self
    }

    pub fn show_second_layer(mut self, show: impl Into<Binding<bool>>) -> Self {
        self.show_second_layer = show.into();
        self
    }

    pub fn pose(mut self, pose: MinecraftSkinPose) -> Self {
        self.pose = pose;
        self
    }

    pub fn auto_rotate(mut self, rotate: impl Into<Binding<bool>>) -> Self {
        self.auto_rotate = rotate.into();
        self
    }

    /// 设置初始俯仰角，单位为度。
    pub fn pitch(mut self, pitch: f32) -> Self {
        if pitch.is_finite() {
            self.pitch = pitch.clamp(-80.0, 80.0);
        }
        self
    }

    /// 设置初始水平旋转角，单位为度。
    pub fn yaw(mut self, yaw: f32) -> Self {
        if yaw.is_finite() {
            self.yaw = yaw.rem_euclid(360.0);
        }
        self
    }

    pub fn interactive(mut self, interactive: impl Into<Binding<bool>>) -> Self {
        self.interactive = interactive.into();
        self
    }

    pub fn background(mut self, color: impl Into<Binding<u32>>) -> Self {
        self.background = color.into();
        self
    }

    /// 开启时透出父布局，关闭后恢复当前背景色。皮肤纹理的透明度独立处理。
    pub fn transparent_background(mut self, transparent: impl Into<Binding<bool>>) -> Self {
        self.transparent_background = transparent.into();
        self
    }

    /// 拖动后发送当前偏航和俯仰角，单位为度。
    pub fn on_view_change(mut self, callback: impl FnMut((f32, f32)) + 'static) -> Self {
        self.on_view_change = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /// 将预览宽度默认限制为角色所需范围。
    pub fn into_node(self, id: impl Into<String>, mut layout: Layout) -> Node {
        layout.width.get_or_insert(24.0 * self.scale);
        Node::component(id, layout, self)
    }
}

#[derive(Default)]
struct View {
    dragged_yaw: f32,
    dragged_pitch: f32,
    target_yaw: f32,
    target_pitch: f32,
    auto_yaw: f32,
    time: u64,
    last_frame: Option<u64>,
    drag: Option<(f32, f32)>,
}

impl View {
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

        // 对输入目标做短时间插值，兼顾低频触摸事件和平滑渲染。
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

fn approach_angle(current: f32, target: f32, rate: f32) -> f32 {
    let delta = target - current;
    if delta.abs() <= MIN_ANGLE_CHANGE {
        target
    } else {
        current + delta * rate
    }
}

impl Component for MinecraftSkinViewer {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let view = cx.state(|| Rc::new(RefCell::new(View::default()))).clone();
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
                move |_, event, _| {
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
                |_| false,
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

struct SkinFace {
    texture: MinecraftSkinTexture,
    parts: Vec<Part>,
    scale: f32,
    slim: bool,
    pose: MinecraftSkinPose,
    pitch: f32,
    yaw: f32,
    background: Binding<u32>,
    view: Rc<RefCell<View>>,
}

impl ElementExt for SkinFace {
    fn height(&self) -> f32 {
        40.0 * self.scale
    }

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
                // 被视线背向的面不参与绘制。镜像旧版 UV 不影响可见性。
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

#[derive(Clone, Copy)]
struct Rotation {
    yaw: (f32, f32),
    pitch: (f32, f32),
}

impl Rotation {
    fn new(yaw: f32, pitch: f32) -> Self {
        Self {
            yaw: yaw.to_radians().sin_cos(),
            pitch: pitch.to_radians().sin_cos(),
        }
    }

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

struct Camera {
    center: (f32, f32),
    scale: f32,
    rotation: Rotation,
}

impl Camera {
    fn project(&self, [x, y, z]: [f32; 3]) -> (f32, f32) {
        let zoom = self.scale * 120.0 / (120.0 - z);
        (self.center.0 + x * zoom, self.center.1 - y * zoom)
    }
}

#[derive(Clone, Copy)]
struct Part {
    size: [f32; 3],
    x: f32,
    pivot: f32,
    offset: f32,
    swing: f32,
    uv: [u16; 2],
    mirror: bool,
    second_layer: bool,
}

struct FaceUv {
    source: [u16; 4],
    mirror: bool,
}

impl Part {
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
