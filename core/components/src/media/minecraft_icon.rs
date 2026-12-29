/*! 按名称查找内置图标，也可将自定义 SVG 路径转成像素图标。 */

use std::sync::Arc;

use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, VisualState,
};

use crate::{
    MinecraftTheme,
    ore_ui::rect,
    oreui_size::{DEFAULT_ICON_SIZE, valid_icon_size},
};

/** 像素图标的默认绘制尺寸。 */
const DEFAULT_PIXEL_SIZE: u16 = 24;
/** 矢量图标的默认坐标范围。 */
const DEFAULT_VIEW_BOX: Bounds = Bounds {
    x: 0.0,
    y: 0.0,
    width: 24.0,
    height: 24.0,
};
/** 打包后的内置 PNG 图标字节。 */
const PNG_BYTES: &[u8] = include_bytes!("../../../../assets/icons/icons.pngpack");

/** 普通图标可改色，按键和彩色图标保留原色。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinecraftIconSet {
    /** 使用默认的单色图标集。 */
    Normal,
    /** 使用以 mc-key- 开头的按键图标。 */
    Key,
    /** 使用彩色图标集。 */
    Color,
}

impl MinecraftIconSet {
    /** 随图标集附带的许可说明。 */
    pub const LICENSE: &str = include_str!("../../../../assets/licenses/mcui-icons-MIT.txt");

    /** 返回当前图标组支持的资源名。 */
    pub fn names(self) -> impl ExactSizeIterator<Item = &'static str> {
        self.entries().iter().map(|entry| entry.name)
    }

    /** 从参考库的命名前缀判断图标组，未带前缀时使用普通组。 */
    pub fn from_name(name: &str) -> Self {
        if name.starts_with("mc-key-") {
            Self::Key
        } else if name.starts_with("mc-x-") {
            Self::Color
        } else {
            Self::Normal
        }
    }

    /** 检查组内资源是否可用，允许与绘制时相同的命名前缀。 */
    pub fn contains(self, name: &str) -> bool {
        self.find(name.trim()).is_some()
    }

    /** 读取当前图标集的静态资源表。 */
    fn entries(self) -> &'static [IconEntry] {
        match self {
            Self::Normal => NORMAL_ICONS,
            Self::Key => KEY_ICONS,
            Self::Color => COLOR_ICONS,
        }
    }

    /** 在当前图标集中查找指定名称。 */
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

/** 一个可独立布局的静态或响应式图标。 */
pub struct MinecraftIcon {
    /** 当前选用的图标集。 */
    set: Option<MinecraftIconSet>,
    /** 是否覆盖从右到左布局下的图标镜像策略。 */
    mirror_in_rtl: Option<bool>,
    /** 供查找或显示使用的名称。 */
    name: Binding<String>,
    /** 图标的逻辑尺寸。 */
    size: f32,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<Binding<u32>>,
    /** 矢量路径数据。 */
    path: Option<Arc<str>>,
    /** 矢量图标的原始坐标范围。 */
    view_box: Bounds,
    /** 图标的原始像素尺寸。 */
    pixel_size: u16,
}

impl MinecraftIcon {
    /** 覆盖从右到左布局中的镜像策略。默认仅反转导航箭头，品牌、键位和自定义路径保持原样。 */
    pub fn mirror_in_rtl(mut self, enabled: bool) -> Self {
        self.mirror_in_rtl = Some(enabled);
        self
    }

    /** 使用资源名或参考库中带 `mc-` 前缀的名字。 */
    pub fn new(set: MinecraftIconSet, name: impl Into<Binding<String>>) -> Self {
        Self {
            set: Some(set),
            mirror_in_rtl: None,
            name: name.into(),
            size: DEFAULT_ICON_SIZE,
            color: None,
            path: None,
            view_box: DEFAULT_VIEW_BOX,
            pixel_size: DEFAULT_PIXEL_SIZE,
        }
    }

    /** 支持 `mc-`、`mc-key-`、`mc-x-` 命名前缀。 */
    pub fn named(name: impl Into<Binding<String>>) -> Self {
        Self {
            set: None,
            ..Self::new(MinecraftIconSet::Normal, name)
        }
    }

    /** 将 SVG 的 `d` 属性按指定网格光栅化。 */
    pub fn from_svg_path(path: impl Into<Arc<str>>) -> Self {
        Self::named("").path(path)
    }

    /** 设置自定义 SVG 路径。空路径恢复已声明的命名图标。 */
    pub fn path(mut self, path: impl Into<Arc<str>>) -> Self {
        let path = path.into();
        self.path = (!path.trim().is_empty()).then_some(path);
        self
    }

    /** 设置 SVG 的 `viewBox`。默认视口为 `0 0 24 24`。 */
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

    /** 设置像素网格边长，取值限制为 1 到 512。显示尺寸独立设置。 */
    pub fn pixel_size(mut self, pixels: u16) -> Self {
        self.pixel_size = pixels.clamp(1, 512);
        self
    }

    /** 指定容纳图标的正方形边长，图标保留原始宽高比。 */
    pub fn size(mut self, size: f32) -> Self {
        self.size = valid_icon_size(size).unwrap_or(self.size);
        self
    }

    /** 单色图标的白色路径使用此颜色，其他路径保留原色。 */
    pub fn color(mut self, color: impl Into<Binding<u32>>) -> Self {
        self.color = Some(color.into());
        self
    }
}

impl Component for MinecraftIcon {
    /** 将图标的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let mut color = self.color.as_ref().map_or_else(
            || {
                context
                    .inherited::<MinecraftTheme>()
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
                None if name.contains(':') => {
                    registered(name).map_or(IconSource::Missing, |icon| IconSource::Svg {
                        path: icon.path,
                        view_box: icon.view_box,
                        pixel_size: icon.pixel_size,
                    })
                }
                Some(entry) => IconSource::BuiltIn(entry),
                None if name.is_empty() => IconSource::Empty,
                None => IconSource::Missing,
            }
        };
        let directional = self
            .mirror_in_rtl
            .unwrap_or_else(|| matches!(&source,IconSource::BuiltIn(entry) if entry.directional()));
        Element::new(IconFace {
            directional,
            source,
            size: self.size,
            color,
        })
    }
}

/** 根据图标来源选择内置图形、矢量或缺失占位。 */
enum IconSource {
    /** 内置图标目录中的静态条目。 */
    BuiltIn(/** 生成目录中已解析的图标条目。 */ &'static IconEntry),
    /** 自定义矢量图形。 */
    Svg {
        /** 矢量路径数据。 */
        path: Arc<str>,
        /** 矢量图标的原始坐标范围。 */
        view_box: Bounds,
        /** 图标的原始像素尺寸。 */
        pixel_size: u16,
    },
    /** 查无相应名称，使用缺失图标的处理逻辑。 */
    Missing,
    /** 没有图形内容。 */
    Empty,
}

/** 应用尺寸、颜色和方向后绘制图标。 */
struct IconFace {
    /** 图标是否具有需要随布局方向翻转的方向含义。 */
    directional: bool,
    /** 当前绘制使用的数据来源。 */
    source: IconSource,
    /** 图标的逻辑尺寸。 */
    size: f32,
    /** 前景或表面的颜色覆盖值。 */
    color: u32,
}

impl ElementExt for IconFace {
    /** 测量不受父级宽度限制时的自然宽度。 */
    fn intrinsic_width(&self) -> Option<f32> {
        Some(self.size)
    }

    /** 使用图标边长作为自然高度。 */
    fn height(&self) -> f32 {
        self.size
    }

    /** 按当前文字方向绘制图标。 */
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
        paint_directional(self.directional, square, out, |out| match &self.source {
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
        });
    }
}

/** 只反转图标本身。文字、按键、语义和点击区域仍由所在布局管理。 */
fn paint_directional<T>(
    directional: bool,
    bounds: Bounds,
    out: &mut Vec<Command>,
    paint: impl FnOnce(&mut Vec<Command>) -> T,
) -> T {
    use minecraftui_runtime::{Composition, LayoutDirection};
    let flip = directional
        && Composition::ambient::<LayoutDirection>().as_deref() == Some(&LayoutDirection::Rtl);
    if flip {
        out.push(Command::PushMirrorX {
            center_x: bounds.x + bounds.width * 0.5,
        });
    }
    let result = paint(out);
    if flip {
        out.push(Command::PopTransform);
    }
    result
}

/** 按图标原始比例计算目标区域内的绘制边界。 */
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

/** 资源缺失时绘制替代图案。 */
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

/** 在复合控件的给定区域绘制命名图标。返回是否找到了资源。 */
fn registered(name: &str) -> Option<crate::IconAsset> {
    if !name.contains(':') {
        return None;
    }
    minecraftui_runtime::Composition::ambient::<crate::AssetRegistry>()?
        .icon(name)
        .cloned()
}

/** 按名称查找应用注册的图标。 */
fn registered_icon(
    name: &str,
    size: f32,
    color: u32,
    slot: Bounds,
    out: &mut Vec<Command>,
) -> Option<Bounds> {
    let icon = registered(name)?;
    let bounds = fitted_bounds(slot, size, 1., 1.);
    out.push(Command::IconPixels {
        bounds,
        path: icon.path,
        view_box: icon.view_box,
        pixel_size: icon.pixel_size,
        color,
    });
    Some(bounds)
}

/** 解析图标名称并在给定区域内绘制。 */
pub(crate) fn paint_named_icon(
    name: &str,
    size: f32,
    color: u32,
    bounds: Bounds,
    out: &mut Vec<Command>,
) -> bool {
    let name = name.trim();
    let set = MinecraftIconSet::from_name(name);
    let Some(entry) = set.find(name) else {
        return registered_icon(name, size, color, bounds, out).is_some();
    };
    paint_directional(entry.directional(), bounds, out, |out| {
        entry.paint(size, color, bounds, out)
    });
    true
}

/** 绘制指定图标组中的素材，并返回实际贴图区域供边缘效果使用。 */
pub(crate) fn paint_named_icon_bounds(
    set: MinecraftIconSet,
    name: &str,
    color: u32,
    slot: Bounds,
    out: &mut Vec<Command>,
) -> Option<Bounds> {
    let size = slot.width.min(slot.height);
    if let Some(entry) = set.find(name.trim()) {
        paint_directional(entry.directional(), slot, out, |out| {
            entry.paint(size, color, slot, out)
        })
    } else {
        registered_icon(name.trim(), size, color, slot, out)
    }
}

/** 内置图标目录中的名称与分层数据。 */
struct IconEntry {
    /** 供查找或显示使用的名称。 */
    name: &'static str,
    /** 图标的原始像素宽高。 */
    size: (u16, u16),
    /** 按绘制顺序排列的图标图层。 */
    layers: IconLayers,
}

impl IconEntry {
    /** 判断此图标是否应跟随书写方向镜像。 */
    fn directional(&self) -> bool {
        matches!(self.name, "chevron-left" | "chevron-right")
    }

    /** 按资源类型提交图层绘制命令。 */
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
                    /* 当前颜色的透明度与各路径原有的不透明度相乘。 */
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
    /** 使用路径图层创建矢量图标条目。 */
    const fn vector(name: &'static str, size: (u16, u16), paths: &'static [PathLayer]) -> Self {
        Self {
            name,
            size,
            layers: IconLayers::Vector(paths),
        }
    }

    /** 使用像素资源创建位图图标条目。 */
    const fn bitmap(name: &'static str, size: (u16, u16), start: usize, end: usize) -> Self {
        Self {
            name,
            size,
            layers: IconLayers::Bitmap { start, end },
        }
    }
}

/** 描述同一图标的矢量路径或像素资源。 */
enum IconLayers {
    /** 按路径图层绘制的图标。 */
    Vector(/** 内置图标按绘制顺序排列的路径图层。 */ &'static [PathLayer]),
    /** 按像素纹理绘制的图标。 */
    Bitmap {
        /** 图标数据在像素包中的起始偏移。 */
        start: usize,
        /** 图标数据在像素包中的结束偏移。 */
        end: usize,
    },
}

/** 单个矢量图层的路径数据与颜色。 */
struct PathLayer {
    /** 矢量路径数据。 */
    path: &'static str,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<u32>,
    /** 绘制时使用的不透明度。 */
    opacity: u8,
}

impl PathLayer {
    /** 组合图层路径、可选颜色和透明度。 */
    const fn new(path: &'static str, color: Option<u32>, opacity: u8) -> Self {
        Self {
            path,
            color,
            opacity,
        }
    }
}

include!("../../../../assets/icons/icon_data.rs");
