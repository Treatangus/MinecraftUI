//! 按名称查找内置图标，也可将自定义 SVG 路径转成像素图标。

use std::sync::Arc;

use minecraftui_core::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, VisualState,
};

use crate::{
    MinecraftTheme,
    ore_ui::rect,
    oreui_size::{DEFAULT_ICON_SIZE, valid_icon_size},
};

const DEFAULT_PIXEL_SIZE: u16 = 24;
const DEFAULT_VIEW_BOX: Bounds = Bounds {
    x: 0.0,
    y: 0.0,
    width: 24.0,
    height: 24.0,
};
const PNG_BYTES: &[u8] = include_bytes!("../../assets/icons/icons.pngpack");

/// 普通图标可改色，按键和彩色图标保留原色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinecraftIconSet {
    Normal,
    Key,
    Color,
}

impl MinecraftIconSet {
    pub const LICENSE: &str = include_str!("../../assets/icons/LICENSE");

    /// 返回当前图标组支持的资源名。
    pub fn names(self) -> impl ExactSizeIterator<Item = &'static str> {
        self.entries().iter().map(|entry| entry.name)
    }

    /// 从参考库的命名前缀判断图标组，未带前缀时使用普通组。
    pub fn from_name(name: &str) -> Self {
        if name.starts_with("mc-key-") {
            Self::Key
        } else if name.starts_with("mc-x-") {
            Self::Color
        } else {
            Self::Normal
        }
    }

    fn entries(self) -> &'static [IconEntry] {
        match self {
            Self::Normal => NORMAL_ICONS,
            Self::Key => KEY_ICONS,
            Self::Color => COLOR_ICONS,
        }
    }

    fn find(self, name: &str) -> Option<&'static IconEntry> {
        let entries = self.entries();
        let lookup = |name: &str| {
            entries
                .binary_search_by(|entry| entry.name.cmp(name))
                .ok()
                .map(|index| &entries[index])
        };
        lookup(name).or_else(|| match self {
            Self::Normal => lookup(name.strip_prefix("mc-")?),
            Self::Key => {
                lookup(name.strip_prefix("mc-key-")?).or_else(|| lookup(name.strip_prefix("mc-")?))
            }
            Self::Color => lookup(name.strip_prefix("mc-x-")?),
        })
    }
}

/// 一个可独立布局的静态或响应式图标。
pub struct MinecraftIcon {
    set: Option<MinecraftIconSet>,
    name: Binding<String>,
    size: f32,
    color: Option<Binding<u32>>,
    path: Option<Arc<str>>,
    view_box: Bounds,
    pixel_size: u16,
}

impl MinecraftIcon {
    /// 使用资源名或参考库中带 `mc-` 前缀的名字。
    pub fn new(set: MinecraftIconSet, name: impl Into<Binding<String>>) -> Self {
        Self {
            set: Some(set),
            name: name.into(),
            size: DEFAULT_ICON_SIZE,
            color: None,
            path: None,
            view_box: DEFAULT_VIEW_BOX,
            pixel_size: DEFAULT_PIXEL_SIZE,
        }
    }

    /// 支持 `mc-`、`mc-key-`、`mc-x-` 命名前缀。
    pub fn named(name: impl Into<Binding<String>>) -> Self {
        Self {
            set: None,
            ..Self::new(MinecraftIconSet::Normal, name)
        }
    }

    /// 将 SVG 的 `d` 属性按指定网格光栅化。
    pub fn from_svg_path(path: impl Into<Arc<str>>) -> Self {
        Self::named("").path(path)
    }

    /// 设置自定义 SVG 路径。空路径恢复已声明的命名图标。
    pub fn path(mut self, path: impl Into<Arc<str>>) -> Self {
        let path = path.into();
        self.path = (!path.trim().is_empty()).then_some(path);
        self
    }

    /// 设置 SVG 的 `viewBox`。默认视口为 `0 0 24 24`。
    pub fn view_box(mut self, view_box: Bounds) -> Self {
        if view_box.x.is_finite()
            && view_box.y.is_finite()
            && view_box.width.is_finite()
            && view_box.height.is_finite()
            && view_box.width > 0.0
            && view_box.height > 0.0
        {
            self.view_box = view_box;
        }
        self
    }

    /// 设置像素网格边长，取值限制为 1 到 512。显示尺寸独立设置。
    pub fn pixel_size(mut self, pixels: u16) -> Self {
        self.pixel_size = pixels.clamp(1, 512);
        self
    }

    /// 指定容纳图标的正方形边长，图标保留原始宽高比。
    pub fn size(mut self, size: f32) -> Self {
        self.size = valid_icon_size(size).unwrap_or(self.size);
        self
    }

    /// 单色图标的白色路径使用此颜色，其他路径保留原色。
    pub fn color(mut self, color: impl Into<Binding<u32>>) -> Self {
        self.color = Some(color.into());
        self
    }
}

impl Component for MinecraftIcon {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let mut color = self.color.as_ref().map_or_else(
            || {
                cx.inherited::<MinecraftTheme>()
                    .map_or(0xffffffff, |theme| theme.text)
            },
            Binding::get,
        );
        let source = if let Some(path) = &self.path {
            IconSource::Svg {
                path: path.clone(),
                view_box: self.view_box,
                pixel_size: self.pixel_size,
            }
        } else {
            let name = self.name.get();
            let name = name.trim();
            let set = self
                .set
                .unwrap_or_else(|| MinecraftIconSet::from_name(name));
            if set != MinecraftIconSet::Normal {
                color = 0xffffffff;
            }
            match set.find(name) {
                Some(entry) => IconSource::BuiltIn(entry),
                None if name.is_empty() => IconSource::Empty,
                None => IconSource::Missing,
            }
        };
        Element::new(IconFace {
            source,
            size: self.size,
            color,
        })
    }
}

enum IconSource {
    BuiltIn(&'static IconEntry),
    Svg {
        path: Arc<str>,
        view_box: Bounds,
        pixel_size: u16,
    },
    Missing,
    Empty,
}

struct IconFace {
    source: IconSource,
    size: f32,
    color: u32,
}

impl ElementExt for IconFace {
    fn intrinsic_width(&self) -> Option<f32> {
        Some(self.size)
    }

    fn height(&self) -> f32 {
        self.size
    }

    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let available = padding.unwrap_or_default().apply(bounds);
        let square = fitted_bounds(available, self.size, 1.0, 1.0);
        if square.width <= 0.0 {
            return;
        }
        match &self.source {
            IconSource::BuiltIn(entry) => {
                entry.paint(self.size, self.color, available, out);
            }
            IconSource::Svg {
                path,
                view_box,
                pixel_size,
            } => {
                out.push(Command::IconPixels {
                    bounds: square,
                    view_box: *view_box,
                    path: path.clone(),
                    pixel_size: *pixel_size,
                    color: self.color,
                });
            }
            IconSource::Missing => paint_missing(square, self.color, out),
            IconSource::Empty => {}
        }
    }
}

pub(crate) fn fitted_bounds(available: Bounds, size: f32, width: f32, height: f32) -> Bounds {
    let factor = size.min(available.width).min(available.height) / width.max(height);
    let width = width * factor.max(0.0);
    let height = height * factor.max(0.0);
    Bounds {
        x: available.x + (available.width - width) * 0.5,
        y: available.y + (available.height - height) * 0.5,
        width,
        height,
    }
}

fn paint_missing(bounds: Bounds, color: u32, out: &mut Vec<Command>) {
    let color = (color & 0x00ffffff) | (((color >> 24) * 45 / 100) << 24);
    let line = 1.0_f32.min(bounds.width);
    let segment = bounds.width / 9.0;
    for index in [0.0, 2.0, 4.0, 6.0, 8.0] {
        let offset = segment * index;
        rect(out, bounds.x + offset, bounds.y, segment, line, color);
        rect(
            out,
            bounds.x + offset,
            bounds.y + bounds.height - line,
            segment,
            line,
            color,
        );
        rect(out, bounds.x, bounds.y + offset, line, segment, color);
        rect(
            out,
            bounds.x + bounds.width - line,
            bounds.y + offset,
            line,
            segment,
            color,
        );
    }
}

/// 在复合控件的给定区域绘制命名图标。返回是否找到了资源。
pub(crate) fn paint_named_icon(
    name: &str,
    size: f32,
    color: u32,
    bounds: Bounds,
    out: &mut Vec<Command>,
) -> bool {
    let set = MinecraftIconSet::from_name(name);
    let Some(entry) = set.find(name) else {
        return false;
    };
    entry.paint(size, color, bounds, out);
    true
}

/// 绘制指定图标组中的素材，并返回实际贴图区域供边缘效果使用。
pub(crate) fn paint_named_icon_bounds(
    set: MinecraftIconSet,
    name: &str,
    color: u32,
    slot: Bounds,
    out: &mut Vec<Command>,
) -> Option<Bounds> {
    let entry = set.find(name.trim())?;
    entry.paint(slot.width.min(slot.height), color, slot, out)
}

struct IconEntry {
    name: &'static str,
    size: (u16, u16),
    layers: IconLayers,
}

impl IconEntry {
    fn paint(
        &self,
        size: f32,
        color: u32,
        available: Bounds,
        out: &mut Vec<Command>,
    ) -> Option<Bounds> {
        let (w, h) = self.size;
        let bounds = fitted_bounds(available, size, f32::from(w), f32::from(h));
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return None;
        }
        match self.layers {
            IconLayers::Vector(layers) => {
                for layer in layers {
                    // 当前颜色的透明度与各路径原有的不透明度相乘。
                    let fill = layer.color.unwrap_or(color);
                    let alpha = ((fill >> 24) * u32::from(layer.opacity) + 127) / 255;
                    out.push(Command::IconPath {
                        bounds,
                        view_size: self.size,
                        path: layer.path,
                        color: (alpha << 24) | (fill & 0x00ffffff),
                    });
                }
            }
            IconLayers::Bitmap { start, end } => out.push(Command::IconPng {
                bounds,
                png: &PNG_BYTES[start..end],
            }),
        }
        Some(bounds)
    }
    const fn vector(name: &'static str, size: (u16, u16), paths: &'static [PathLayer]) -> Self {
        Self {
            name,
            size,
            layers: IconLayers::Vector(paths),
        }
    }

    const fn bitmap(name: &'static str, size: (u16, u16), start: usize, end: usize) -> Self {
        Self {
            name,
            size,
            layers: IconLayers::Bitmap { start, end },
        }
    }
}

enum IconLayers {
    Vector(&'static [PathLayer]),
    Bitmap { start: usize, end: usize },
}

struct PathLayer {
    path: &'static str,
    color: Option<u32>,
    opacity: u8,
}

impl PathLayer {
    const fn new(path: &'static str, color: Option<u32>, opacity: u8) -> Self {
        Self {
            path,
            color,
            opacity,
        }
    }
}

include!("../../assets/icons/icon_data.rs");
