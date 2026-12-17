//! 用户头像、命名图标和文字占位。

use std::cell::RefCell;
use std::rc::Rc;

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets,
    Label, Layout, Node, VisualState,
};

use crate::minecraft_icon::paint_named_icon;
use crate::ore_ui::{Elevation, inset, rect};
use crate::oreui_colors::INK;
use crate::oreui_size::{DEFAULT_ICON_SIZE, valid_icon_size};

const DEFAULT_BACKGROUND: u32 = 0xff242425;
const BORDER: f32 = 3.0;

/// 头像外框和表面的样式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftAvatarVariant {
    #[default]
    Elevated,
    Flat,
    Tonal,
    Outlined,
    Text,
    Plain,
}

/// 头像的逻辑像素边长预设。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftAvatarSize {
    Small,
    #[default]
    Middle,
    Large,
    XLarge,
}

impl MinecraftAvatarSize {
    fn pixels(self) -> f32 {
        match self {
            Self::Small => 32.0,
            Self::Middle => 48.0,
            Self::Large => 64.0,
            Self::XLarge => 96.0,
        }
    }
}

impl From<MinecraftAvatarSize> for (f32, f32) {
    fn from(size: MinecraftAvatarSize) -> Self {
        let edge = size.pixels();
        (edge, edge)
    }
}

type ClickHandler = Rc<RefCell<dyn FnMut()>>;

/// 优先展示图片，然后依次尝试内置图标和文字。
pub struct MinecraftAvatar {
    edge: f32,
    variant: MinecraftAvatarVariant,
    background: Binding<u32>,
    radius: f32,
    elevation: u8,
    png: Option<&'static [u8]>,
    icon: Binding<String>,
    icon_size: f32,
    text: Binding<String>,
    alt: Binding<String>,
    on_click: Option<ClickHandler>,
}

impl Default for MinecraftAvatar {
    fn default() -> Self {
        Self {
            edge: MinecraftAvatarSize::Middle.pixels(),
            variant: MinecraftAvatarVariant::default(),
            background: DEFAULT_BACKGROUND.into(),
            radius: 0.0,
            elevation: 0,
            png: None,
            icon: "".into(),
            icon_size: DEFAULT_ICON_SIZE,
            text: "".into(),
            alt: "".into(),
            on_click: None,
        }
    }
}

impl MinecraftAvatar {
    /// 创建 48 像素、直角、带内斜面的头像。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置头像的外框、底色和阴影样式。
    pub fn variant(mut self, variant: MinecraftAvatarVariant) -> Self {
        self.variant = variant;
        self
    }

    /// 为 `Elevated` 样式设置外投影级别。默认为 0，最大为 24。
    pub fn elevation(mut self, level: u8) -> Self {
        self.elevation = level;
        self
    }

    /// 设置底色，格式为 ARGB。图标和文字按底色选择黑色或白色。
    pub fn color(mut self, color: impl Into<Binding<u32>>) -> Self {
        self.background = color.into();
        self
    }

    /// 设置圆角半径，单位为逻辑像素。
    pub fn rounded(mut self, radius: f32) -> Self {
        if radius.is_finite() {
            self.radius = radius.max(0.0);
        }
        self
    }

    /// 提供本地 PNG。每边最多 1024 像素，编码内容最多 2 MiB。
    pub fn src(mut self, png: &'static [u8]) -> Self {
        self.png = Some(png);
        self
    }

    /// 设置图片不可用时显示的内置图标名。
    pub fn icon(mut self, icon: impl Into<Binding<String>>) -> Self {
        self.icon = icon.into();
        self
    }

    /// 设置占位图标的逻辑边长，图片和头像外框使用各自的尺寸。
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).unwrap_or(self.icon_size);
        self
    }

    /// 设置短文字或姓名首字母。显示时转换为大写。
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = text.into();
        self
    }

    /// 设置图片替代文案，仅在图片、图标和占位文字均不可用时显示。
    pub fn alt(mut self, alt: impl Into<Binding<String>>) -> Self {
        self.alt = alt.into();
        self
    }

    /// 注册指针或键盘激活的回调。
    pub fn on_click(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_click = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /// 将布局边长限制为正方形，使焦点和点击范围贴合头像。
    pub fn into_node(mut self, id: impl Into<String>, mut layout: Layout) -> Node {
        let edge = [layout.width, layout.height]
            .into_iter()
            .flatten()
            .filter(|value| value.is_finite())
            .reduce(f32::min)
            .unwrap_or(self.edge)
            .max(0.0);
        self.edge = edge;
        layout.width = Some(edge);
        layout.height = Some(edge);
        Node::component(id, layout, self)
    }
}

impl Component for MinecraftAvatar {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let element = Element::new(AvatarFace {
            edge: self.edge,
            variant: self.variant,
            background: self.background.clone(),
            radius: self.radius,
            elevation: Elevation::inherited(cx, self.elevation),
            png: self.png,
            icon: self.icon.clone(),
            icon_size: self.icon_size,
            text: self.text.clone(),
            alt: self.alt.clone(),
        });
        if let Some(handler) = &self.on_click {
            let handler = handler.clone();
            element.with_activation(Activation::button(false.into(), move |_| {
                handler.borrow_mut()();
                None
            }))
        } else {
            element
        }
    }
}

struct AvatarFace {
    edge: f32,
    variant: MinecraftAvatarVariant,
    background: Binding<u32>,
    radius: f32,
    elevation: Elevation,
    png: Option<&'static [u8]>,
    icon: Binding<String>,
    icon_size: f32,
    text: Binding<String>,
    alt: Binding<String>,
}

impl ElementExt for AvatarFace {
    fn height(&self) -> f32 {
        self.edge
    }

    fn paint(
        &self,
        layout: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let edge = self.edge.min(layout.width).min(layout.height);
        if edge <= 0.0 {
            return;
        }
        let shrink = edge * 0.06 * state.press.clamp(0.0, 1.0);
        let bounds = Bounds {
            x: layout.x + shrink * 0.5,
            y: layout.y + shrink * 0.5,
            width: edge - shrink,
            height: edge - shrink,
        };
        let radius = self.radius.min(bounds.width * 0.5);
        if self.variant == MinecraftAvatarVariant::Plain {
            out.push(Command::PushRoundedClip {
                bounds,
                radius,
                opacity: 191,
            });
        }
        let background = self.background.get();
        self.paint_frame(bounds, radius, background, out);
        let border = BORDER.min(bounds.width * 0.5);
        let content = padding.unwrap_or_default().apply(inset(bounds, border));
        if content.width > 0.0 && content.height > 0.0 {
            let radius = (radius - border)
                .max(0.0)
                .min(content.width.min(content.height) * 0.5);
            out.push(Command::PushRoundedClip {
                bounds: content,
                radius,
                opacity: 255,
            });
            self.paint_content(content, edge, foreground(background), out);
            out.push(Command::PopClip);
        }
        if self.variant == MinecraftAvatarVariant::Plain {
            out.push(Command::PopClip);
        }
        if state.focused {
            rounded_rect(out, bounds, radius, 0xffffffff, 1.0);
        }
    }
}

impl AvatarFace {
    fn paint_frame(&self, bounds: Bounds, radius: f32, background: u32, out: &mut Vec<Command>) {
        use MinecraftAvatarVariant::{Elevated, Flat, Outlined, Plain, Text, Tonal};

        if self.variant == Elevated {
            self.elevation.paint_below(out, bounds, radius);
        }
        let fill = match self.variant {
            Elevated | Flat | Plain => background,
            Tonal => with_alpha(background, 31),
            Outlined | Text => 0,
        };
        rounded_rect(out, bounds, radius, fill, 0.0);
        let border = match self.variant {
            Elevated | Flat | Outlined => INK,
            Plain => with_alpha(INK, 128),
            Text | Tonal => 0,
        };
        rounded_rect(out, bounds, radius, border, BORDER);

        if self.variant == Elevated {
            let inner = inset(bounds, BORDER);
            if inner.width > 0.0 {
                let radius = (radius - BORDER).max(0.0);
                out.push(Command::PushRoundedClip {
                    bounds: inner,
                    radius,
                    opacity: 255,
                });
                paint_inner_edges(inner, out);
                out.push(Command::PopClip);
            }
        }
    }

    fn paint_content(&self, bounds: Bounds, edge: f32, color: u32, out: &mut Vec<Command>) {
        let image_index = self.png.map(|png| {
            let index = out.len();
            out.push(Command::PngImage {
                bounds,
                png,
                fallback_commands: 0,
            });
            index
        });
        if !paint_named_icon(&self.icon.get(), self.icon_size, color, bounds, out) {
            let text = self.text.get();
            let text = if text.is_empty() {
                self.alt.get()
            } else {
                text
            };
            if !text.is_empty() {
                let size = match edge {
                    edge if edge <= 32.0 => 11.0,
                    edge if edge <= 48.0 => 14.0,
                    edge if edge <= 64.0 => 18.0,
                    _ => 24.0,
                };
                Label::paint_text(
                    out,
                    &text.to_uppercase(),
                    inset(bounds, 2.0),
                    size,
                    color,
                    true,
                );
            }
        }
        if let Some(index) = image_index {
            let count = out.len() - index - 1;
            if let Command::PngImage {
                fallback_commands, ..
            } = &mut out[index]
            {
                *fallback_commands = count;
            }
        }
    }
}

fn paint_inner_edges(bounds: Bounds, out: &mut Vec<Command>) {
    let Bounds {
        x,
        y,
        width,
        height,
    } = bounds;
    let light = 0x26ffffff;
    let dark = 0x40000000;
    rect(out, x, y, width, 3.0, light);
    rect(out, x, y + 3.0, 3.0, height - 3.0, light);
    rect(out, x, y + height - 2.0, width, 2.0, dark);
    rect(out, x + width - 2.0, y, 2.0, height - 2.0, dark);
}

fn rounded_rect(out: &mut Vec<Command>, bounds: Bounds, radius: f32, color: u32, stroke: f32) {
    if color >> 24 != 0 {
        out.push(Command::RoundedRect {
            bounds,
            radius,
            color,
            stroke,
        });
    }
}

fn with_alpha(color: u32, opacity: u32) -> u32 {
    let alpha = ((color >> 24) * opacity + 127) / 255;
    (color & 0x00ffffff) | (alpha << 24)
}

fn foreground(background: u32) -> u32 {
    let red = (background >> 16) & 0xff;
    let green = (background >> 8) & 0xff;
    let blue = background & 0xff;
    let bright = red * 299 + green * 587 + blue * 114 > 153_000;
    if background >> 24 != 0 && bright {
        0xff000000
    } else {
        0xffffffff
    }
}
