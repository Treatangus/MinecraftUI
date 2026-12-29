/*! 用基础矩形和标签组合 Minecraft 按钮，并提供预设配色和激活反馈。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Control, Element,
    ElementExt, InputSource, Insets, Label, LabelAlign, Rect, RectFrame, Sound, TextMetrics,
    VisualState,
};

use crate::Color;
use crate::minecraft_icon::paint_named_icon;
use crate::ore_ui::{
    self, Bevel, DISABLED_EDGE, DISABLED_FACE, DISABLED_SHADOW, DISABLED_TEXT, INK,
};
use crate::oreui_size::{DEFAULT_ICON_SIZE, valid_icon_size};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};

/** 按钮文字左右预留的内边距。 */
const LABEL_PADDING: Insets = Insets {
    left: 6.0,
    top: 0.0,
    right: 6.0,
    bottom: 0.0,
};
/** 按钮图标与标签之间的间距。 */
const ICON_GAP: f32 = 6.0;

/** 普通按钮和图标按钮共用的 Ore UI 外观预设。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftButtonVariant {
    /** 灰色按钮。 */
    #[default]
    Secondary,
    /** 绿色确认按钮。 */
    Primary,
    /** 红色警示按钮。 */
    Danger,
    /** 紫色按钮。 */
    Realms,
    /** 无额外装饰的表面。 */
    Text,
    /** 突出边缘轮廓。 */
    Outlined,
}

/** 按钮在常态、悬停和按下时使用的颜色。 */
#[derive(Clone, Copy)]
struct Palette {
    /** 表面的基础填充色。 */
    face: u32,
    /** 悬停时的外观。 */
    hovered: u32,
    /** 按下时的外观。 */
    pressed: u32,
    /** 下边缘阴影的颜色。 */
    shadow: u32,
    /** 按钮表面使用的文字颜色。 */
    text: u32,
    /** 常态下的高光强度。 */
    resting_highlight: (u8, u8),
    /** 悬停或按压时使用的高光强度。 */
    interactive_highlight: (u8, u8),
}

impl MinecraftButtonVariant {
    /** 从主题和覆盖颜色解析交互配色。 */
    fn palette(self, theme: &MinecraftTheme) -> Palette {
        match self {
            Self::Secondary => Palette {
                face: theme.secondary,
                hovered: theme.secondary_hover,
                pressed: theme.secondary_active,
                shadow: theme.surface_light,
                text: theme.on_secondary,
                resting_highlight: (60, 40),
                interactive_highlight: (80, 60),
            },
            Self::Primary => Palette {
                face: theme.primary,
                hovered: theme.primary_hover,
                pressed: theme.primary_active,
                shadow: theme.primary_active,
                text: theme.on_primary,
                resting_highlight: (20, 10),
                interactive_highlight: (40, 30),
            },
            Self::Danger => Palette {
                face: theme.error,
                hovered: theme.error_hover,
                pressed: theme.error_active,
                shadow: theme.error_active,
                text: theme.on_primary,
                resting_highlight: (20, 10),
                interactive_highlight: (50, 40),
            },
            Self::Realms => Palette {
                face: 0xff7345e5,
                hovered: 0xff5d2cc6,
                pressed: 0xff4a1cac,
                shadow: 0xff4a1cac,
                text: theme.on_primary,
                resting_highlight: (20, 10),
                interactive_highlight: (40, 30),
            },
            Self::Text | Self::Outlined => Palette {
                face: 0,
                hovered: theme.surface_light,
                pressed: theme.surface,
                shadow: 0,
                text: theme.text,
                resting_highlight: (0, 0),
                interactive_highlight: (0, 0),
            },
        }
    }

    /** 选择按钮预设对应的反馈音。 */
    fn sound(self) -> Sound {
        match self {
            Self::Primary => Sound::Button,
            _ => Sound::Click,
        }
    }
}

/** Minecraft 风格按钮。通过激活处理器统一响应指针和键盘。 */
pub struct MinecraftButton {
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 展示给用户的标签。 */
    label: Binding<String>,
    /** 用于展示的图标资源。 */
    icon: Option<Binding<String>>,
    /** 内容末尾的图标。 */
    trailing_icon: Option<Binding<String>>,
    /** 图标与相邻文字之间的间距。 */
    icon_gap: f32,
    /** 文本水平方向的对齐方式。 */
    text_align: LabelAlign,
    /** 图标的逻辑边长。 */
    icon_size: f32,
    /** 是否由当前元素绘制标签。 */
    draws_label: bool,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 当前使用的样式。 */
    variant: MinecraftButtonVariant,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<Color>,
    /** 文案的前景颜色。 */
    text_color: Option<Color>,
    /** 图标颜色的覆盖值。 */
    icon_color: Option<Color>,
    /** 当前是否处于加载状态。 */
    loading: Binding<bool>,
    /** 加载时显示的替代文案。 */
    loading_text: Binding<String>,
    /** 持续按住时是否重复触发。 */
    repeat: bool,
    /** 一次有效激活调用的处理函数。 */
    on_activate: Option<crate::ActivationHandler>,
}

impl MinecraftButton {
    /** 创建灰色按钮，标签可以是固定文案或响应式绑定。 */
    pub fn new(text: impl Into<Binding<String>>) -> Self {
        Self {
            disabled: false.into(),
            label: text.into(),
            icon: None,
            trailing_icon: None,
            icon_gap: ICON_GAP,
            text_align: LabelAlign::Center,
            icon_size: DEFAULT_ICON_SIZE,
            draws_label: true,
            font_size: 17.0,
            variant: MinecraftButtonVariant::default(),
            color: None,
            text_color: None,
            icon_color: None,
            loading: false.into(),
            loading_text: "…".into(),
            repeat: false,
            on_activate: None,
        }
    }

    /** 设置默认标签。文案可随绑定值更新。 */
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.label = text.into();
        self
    }

    /** 显示内置图标。图标和文字组成一个居中的整体。 */
    pub fn icon(mut self, name: impl Into<Binding<String>>) -> Self {
        self.icon = Some(name.into());
        self
    }

    /** 在内容末尾显示指定图标。 */
    pub fn trailing_icon(mut self, name: impl Into<Binding<String>>) -> Self {
        self.trailing_icon = Some(name.into());
        self
    }
    /** 设置图标和文字之间的间距。 */
    pub fn icon_gap(mut self, gap: f32) -> Self {
        if gap.is_finite() && gap >= 0.0 {
            self.icon_gap = gap;
        }
        self
    }
    /** 设置文本在可用宽度内的对齐方式。 */
    pub fn text_align(mut self, align: LabelAlign) -> Self {
        self.text_align = align;
        self
    }
    /** 设置加载状态。 */
    pub fn loading(mut self, loading: impl Into<Binding<bool>>) -> Self {
        self.loading = loading.into();
        self
    }
    /** 设置加载时显示的文案。 */
    pub fn loading_text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.loading_text = text.into();
        self
    }
    /** 控制持续按住时是否重复触发。 */
    pub fn repeat(mut self, repeat: bool) -> Self {
        self.repeat = repeat;
        self
    }

    /** 设置图标的逻辑边长。可用空间不足时自动缩小。 */
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = valid_icon_size(size).unwrap_or(self.icon_size);
        self
    }

    /** 由布局节点绘制子内容，按钮继续负责边框、状态和激活。 */
    pub fn with_children(mut self) -> Self {
        self.draws_label = false;
        self
    }

    /** 设置默认标签的逻辑字号。只接受有限正值。 */
    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    /** 选择按钮预设。默认使用灰色次要操作，禁用时仍采用禁用配色。 */
    pub fn variant(mut self, variant: MinecraftButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /** 用自定义 ARGB 面色生成悬停和按下颜色。 */
    pub fn color(mut self, color: impl Into<Color>) -> Self {
        self.color = Some(color.into());
        self
    }
    /** 覆盖标签文字颜色。 */
    pub fn text_color(mut self, color: impl Into<Color>) -> Self {
        self.text_color = Some(color.into());
        self
    }
    /** 覆盖图标颜色。 */
    pub fn icon_color(mut self, color: impl Into<Color>) -> Self {
        self.icon_color = Some(color.into());
        self
    }

    /** 禁用时保留布局，停止接收焦点和激活。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 在激活后报告事件来自指针还是键盘。 */
    pub fn on_activate(mut self, on_activate: impl FnMut(InputSource) + 'static) -> Self {
        self.on_activate = Some(Rc::new(RefCell::new(on_activate)));
        self
    }

    /** 根据内容和留白计算自然高度。 */
    fn natural_height(&self) -> f32 {
        button_height(self.font_size)
    }

    /** 从主题和覆盖颜色解析交互配色。 */
    fn palette(&self, variant: MinecraftButtonVariant, theme: &MinecraftTheme) -> Palette {
        let mut palette = if let Some(color) = &self.color {
            let face = color.resolve(theme);
            if matches!(
                variant,
                MinecraftButtonVariant::Text | MinecraftButtonVariant::Outlined
            ) {
                let mut p = variant.palette(theme);
                p.text = self.text_color.unwrap_or(*color).resolve(theme);
                return p;
            }
            let pressed = darken(face, 68);
            Palette {
                face,
                hovered: darken(face, 82),
                pressed,
                shadow: pressed,
                text: theme.on_primary,
                resting_highlight: (20, 10),
                interactive_highlight: (40, 30),
            }
        } else {
            variant.palette(theme)
        };
        if let Some(color) = self.text_color {
            palette.text = color.resolve(theme);
        }
        palette
    }

    /** 绘制控件表面和前景内容。 */
    fn paint_body(
        &self,
        bounds: Bounds,
        padding: Insets,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let disabled = self.disabled.get() || self.loading.get();
        let variant = self.variant;
        let palette = self.palette(variant, &ORE_COLORS);
        let frame = button_frame(variant, palette, INK, disabled, state);
        if let Some(label_bounds) = frame.paint(bounds, out)
            && self.draws_label
        {
            self.label_content(
                self.font_size,
                label_color(palette, disabled).into(),
                None,
                &ORE_COLORS,
            )
            .paint(label_bounds, Some(padding), state, out);
        }
    }

    /** 组织按钮标签中的图标和文字。 */
    fn label_content(
        &self,
        font_size: f32,
        color: Binding<u32>,
        metrics: Option<Rc<TextMetrics>>,
        theme: &MinecraftTheme,
    ) -> ButtonLabel {
        ButtonLabel {
            text: self.visible_text(),
            icon: self.icon.clone(),
            trailing_icon: self.trailing_icon.clone(),
            icon_gap: self.icon_gap,
            text_align: self.text_align,
            icon_color: self.icon_color.map(|c| c.resolve(theme)),
            font_size,
            icon_size: self.icon_size,
            color,
            metrics,
        }
    }
    /** 解析当前加载状态下实际显示的标签。 */
    fn visible_text(&self) -> Binding<String> {
        let (label, loading, text) = (
            self.label.clone(),
            self.loading.clone(),
            self.loading_text.clone(),
        );
        Binding::from_reader(move || {
            if loading.get() {
                text.get()
            } else {
                label.get()
            }
        })
    }
}

impl Component for MinecraftButton {
    /** 将按钮的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let variant = self.variant;
        let theme = context.inherited::<MinecraftTheme>();
        let theme = theme.as_deref().unwrap_or(&ORE_COLORS);
        let palette = self.palette(variant, theme);
        let border = theme.border;
        let font_size = context.font_size(self.font_size);
        let (off, busy) = (
            crate::minecraft_form_field::field_disabled(context, &self.disabled),
            self.loading.clone(),
        );
        let blocked = Binding::derive(move || off.get() || busy.get());
        let disabled = blocked.clone();
        let mut root = Rect::new(button_height(font_size))
            .with_frame(move |state| button_frame(variant, palette, border, disabled.get(), state));
        if self.draws_label {
            let disabled = blocked.clone();
            let color = Binding::derive(move || label_color(palette, disabled.get()));
            root = if self.icon.is_some() || self.trailing_icon.is_some() {
                root.with_foreground(
                    self.label_content(font_size, color, context.inherited::<TextMetrics>(), theme),
                    LABEL_PADDING,
                )
            } else {
                root.with_label(
                    Label::new(self.visible_text(), font_size, color)
                        .with_metrics(context.inherited::<TextMetrics>())
                        .text_align(self.text_align),
                    LABEL_PADDING,
                )
            };
        } else {
            root = root.with_moving_children();
        }
        let callback = self.on_activate.clone();
        let root: Element = root.into();
        root.with_activation(
            Activation::button(blocked, move |source| {
                Some(run_activation(variant.sound(), callback.as_ref(), source))
            })
            .repeat(self.repeat),
        )
        .with_accessibility_label(self.visible_text())
    }
}

/** 按钮标签的文字、图标和排版参数。 */
struct ButtonLabel {
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 用于展示的图标资源。 */
    icon: Option<Binding<String>>,
    /** 内容末尾的图标。 */
    trailing_icon: Option<Binding<String>>,
    /** 图标与相邻文字之间的间距。 */
    icon_gap: f32,
    /** 文本水平方向的对齐方式。 */
    text_align: LabelAlign,
    /** 图标颜色的覆盖值。 */
    icon_color: Option<u32>,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 图标的逻辑边长。 */
    icon_size: f32,
    /** 前景或表面的颜色覆盖值。 */
    color: Binding<u32>,
    /** 与绘制使用相同字体的文字度量服务。 */
    metrics: Option<Rc<TextMetrics>>,
}

impl ElementExt for ButtonLabel {
    /** 测量不受父级宽度限制时的自然宽度。 */
    fn intrinsic_width(&self) -> Option<f32> {
        let text = self.text.get();
        let width = TextMetrics::measure_with(
            self.metrics.as_deref(),
            &text,
            self.font_size,
            f32::INFINITY,
        )
        .width()
        .ceil();
        let count = [&self.icon, &self.trailing_icon]
            .into_iter()
            .filter(|v| v.as_ref().is_some_and(|name| !name.get().is_empty()))
            .count();
        let gaps = (count + usize::from(!text.is_empty())).saturating_sub(1);
        Some(width + self.icon_size * count as f32 + self.icon_gap * gaps as f32)
    }

    /** 取按钮文字与图标中较大的高度。 */
    fn height(&self) -> f32 {
        self.font_size.max(self.icon_size)
    }

    /** 根据图标、文字和当前按钮状态排布按钮内容。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let bounds = padding.unwrap_or(LABEL_PADDING).apply(bounds);
        let text = self.text.get();
        let color = self.color.get();
        let font_size = self.font_size;
        let leading = self
            .icon
            .as_ref()
            .map(Binding::get)
            .filter(|name| !name.is_empty());
        let trailing = self
            .trailing_icon
            .as_ref()
            .map(Binding::get)
            .filter(|name| !name.is_empty());
        let count = usize::from(leading.is_some()) + usize::from(trailing.is_some());
        if count == 0 {
            Label::paint_text(out, &text, bounds, font_size, color, true);
            return;
        }
        let has_text = !text.is_empty()
            && bounds.width >= font_size + self.icon_gap * count as f32
            && bounds.height >= font_size;
        let gaps = (count + usize::from(has_text)).saturating_sub(1);
        let gap = self.icon_gap.min(bounds.width / (count * 2) as f32);
        let icon_limit =
            ((bounds.width - gap * gaps as f32 - if has_text { font_size } else { 0.0 })
                / count as f32)
                .max(0.0);
        let icon_size = self.icon_size.min(bounds.height).min(icon_limit);
        let text_width = if has_text {
            TextMetrics::measure_with(
                self.metrics.as_deref(),
                &text,
                font_size,
                (bounds.width - icon_size * count as f32 - gap * gaps as f32).max(0.0),
            )
            .width()
        } else {
            0.0
        };
        /* 图标和文字共用计算出的中心，且保持同一个垂直对齐基准。 */
        let available =
            (bounds.width - icon_size * count as f32 - gap * gaps as f32 - text_width).max(0.0);
        let mut x = bounds.x
            + match self.text_align {
                LabelAlign::Start | LabelAlign::TopStart => 0.0,
                LabelAlign::Center => available * 0.5,
                LabelAlign::End => available,
            };
        if let Some(name) = leading {
            paint_named_icon(
                &name,
                icon_size,
                self.icon_color.unwrap_or(color),
                Bounds {
                    x,
                    width: icon_size,
                    ..bounds
                },
                out,
            );
            x += icon_size + gap;
        }
        if has_text {
            let text_bounds = Bounds {
                x,
                width: text_width,
                ..bounds
            };
            Label::paint_text(out, &text, text_bounds, font_size, color, true);
            x += text_width + gap;
        }
        if let Some(name) = trailing {
            paint_named_icon(
                &name,
                icon_size,
                self.icon_color.unwrap_or(color),
                Bounds {
                    x,
                    width: icon_size,
                    ..bounds
                },
                out,
            );
        }
    }
}

/** 按按钮样式计算整体高度。 */
pub(crate) fn button_height(font_size: f32) -> f32 {
    54.0_f32.max(font_size + 20.0)
}

/** 根据交互状态选择按钮边框和表面配色。 */
fn button_frame(
    variant: MinecraftButtonVariant,
    palette: Palette,
    border: u32,
    disabled: bool,
    state: VisualState,
) -> RectFrame {
    /* 禁用配色覆盖按钮预设，重新启用时仍使用原预设。 */
    let (bevel, border, shadow, press) = if disabled {
        (
            Bevel::flat(DISABLED_FACE),
            DISABLED_EDGE,
            DISABLED_SHADOW,
            0.0,
        )
    } else {
        let interactive = state.hovered || state.focused;
        let color = if interactive && state.press >= 0.5 {
            palette.pressed
        } else if interactive {
            palette.hovered
        } else {
            palette.face
        };
        let (light, shade) = if interactive {
            palette.interactive_highlight
        } else {
            palette.resting_highlight
        };
        (
            if light == 0 && shade == 0 {
                Bevel::flat(color)
            } else {
                Bevel::highlighted(color, light, shade)
            },
            border,
            palette.shadow,
            state.press.clamp(0.0, 1.0),
        )
    };
    let transparent = matches!(
        variant,
        MinecraftButtonVariant::Text | MinecraftButtonVariant::Outlined
    );
    let border = match variant {
        MinecraftButtonVariant::Text if !state.focused => 0,
        MinecraftButtonVariant::Text | MinecraftButtonVariant::Outlined if !disabled => {
            palette.text
        }
        _ => border,
    };
    let bevel = if transparent && disabled {
        Bevel::flat(0)
    } else {
        bevel
    };
    RectFrame {
        inset: 2.0,
        depth: if transparent || shadow >> 24 == 0 {
            0.0
        } else {
            4.0
        },
        press,
        face: bevel.face,
        light: bevel.light,
        shade: bevel.shade,
        border,
        shadow,
    }
}

/** 计算当前按钮状态下的标签颜色。 */
fn label_color(palette: Palette, disabled: bool) -> u32 {
    if disabled {
        DISABLED_TEXT
    } else {
        palette.text
    }
}

/** 按比例压暗按钮颜色。 */
fn darken(color: u32, percent: u32) -> u32 {
    let channel = |shift: u32| ((((color >> shift) & 0xff) * percent + 50) / 100) << shift;
    (color & 0xff000000) | channel(16) | channel(8) | channel(0)
}

/** 处理一次按钮激活并通知已注册的回调。 */
fn run_activation(
    cue: Sound,
    callback: Option<&crate::ActivationHandler>,
    source: InputSource,
) -> Sound {
    /* 先确定音效，再执行可能改变禁用绑定的应用回调。 */
    if let Some(callback) = callback {
        (callback.borrow_mut())(source);
    }
    cue
}

impl Control for MinecraftButton {
    /** 用新声明更新属性与事件，保留仍有效的挂载状态。 */
    fn update_from(&mut self, new: &mut dyn Control) -> bool {
        crate::replace_props(self, new)
    }

    /** 计算按钮所需的逻辑高度。 */
    fn height(&self) -> f32 {
        self.natural_height()
    }

    /** 判断此节点能否作为独立焦点目标。 */
    fn focusable(&self) -> bool {
        true
    }

    /** 返回当前是否禁止交互。 */
    fn disabled(&self) -> bool {
        self.disabled.get() || self.loading.get()
    }

    /** 按实际边界与交互状态绘制按钮。 */
    fn paint(&self, bounds: Bounds, state: VisualState, out: &mut Vec<Command>) {
        self.paint_body(bounds, LABEL_PADDING, state, out);
    }

    /** 根据分配的边界和内边距记录绘制命令。 */
    fn paint_with_padding(
        &self,
        bounds: Bounds,
        padding: Insets,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        self.paint_body(bounds, padding, state, out);
    }

    /** 处理一次激活并返回需要播放的反馈音。 */
    fn activate(&mut self) -> Option<Sound> {
        self.activate_from(InputSource::Keyboard)
    }

    /** 处理指定输入来源的激活并返回反馈音。 */
    fn activate_from(&mut self, source: InputSource) -> Option<Sound> {
        let cue = ore_ui::activation_sound(
            self.disabled.get() || self.loading.get(),
            self.variant.sound(),
        )?;
        Some(run_activation(cue, self.on_activate.as_ref(), source))
    }
}

/** 轻量图标按钮，保留键盘、焦点和禁用行为。 */
pub struct MinecraftIconButton(/** 复用按钮的状态、命中与反馈，仅显示图标。 */ MinecraftButton);
impl Default for MinecraftIconButton {
    /** 返回图标按钮的默认配置。 */
    fn default() -> Self {
        Self::new()
    }
}
impl MinecraftIconButton {
    /** 创建图标按钮。 */
    pub fn new() -> Self {
        Self(MinecraftButton::new("").variant(MinecraftButtonVariant::Text))
    }
    /** 设置显示的图标。 */
    pub fn icon(self, name: impl Into<Binding<String>>) -> Self {
        Self(self.0.icon(name))
    }
    /** 设置图标的逻辑尺寸。 */
    pub fn icon_size(self, size: f32) -> Self {
        Self(self.0.icon_size(size))
    }
    /** 选择控件的视觉样式。 */
    pub fn variant(self, variant: MinecraftButtonVariant) -> Self {
        Self(self.0.variant(variant))
    }
    /** 设置控件的颜色。 */
    pub fn color(self, color: impl Into<Color>) -> Self {
        Self(self.0.color(color))
    }
    /** 覆盖图标颜色。 */
    pub fn icon_color(self, color: impl Into<Color>) -> Self {
        Self(self.0.icon_color(color))
    }
    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(self, value: impl Into<Binding<bool>>) -> Self {
        Self(self.0.disabled(value))
    }
    /** 设置加载状态。 */
    pub fn loading(self, value: impl Into<Binding<bool>>) -> Self {
        Self(self.0.loading(value))
    }
    /** 控制持续按住时是否重复触发。 */
    pub fn repeat(self, value: bool) -> Self {
        Self(self.0.repeat(value))
    }
    /** 处理一次有效激活，回调携带输入来源。 */
    pub fn on_activate(self, activate: impl FnMut(InputSource) + 'static) -> Self {
        Self(self.0.on_activate(activate))
    }
}
impl Component for MinecraftIconButton {
    /** 将图标按钮的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let name = self.0.icon.clone().unwrap_or_else(|| "".into());
        self.0.render(context).with_accessibility_label(name)
    }
}

/** 覆盖预设按钮的配色和反馈规则。 */
#[cfg(test)]
mod tests {
    use super::*;
    use MinecraftButtonVariant::*;

    /** 核对各预设的表面、反馈和默认值优先级。 */
    #[test]
    fn button_presets_preserve_faces_feedback_and_default_priority() {
        let theme = &ORE_COLORS;
        assert_eq!(MinecraftButton::new("").variant, Secondary);
        assert_eq!(MinecraftIconButton::new().0.variant, Text);
        let transparent = (0, theme.surface_light, theme.surface);
        for (variant, colors, sound) in [
            (
                Primary,
                (theme.primary, theme.primary_hover, theme.primary_active),
                Sound::Button,
            ),
            (
                Secondary,
                (
                    theme.secondary,
                    theme.secondary_hover,
                    theme.secondary_active,
                ),
                Sound::Click,
            ),
            (
                Danger,
                (theme.error, theme.error_hover, theme.error_active),
                Sound::Click,
            ),
            (Realms, (0xff7345e5, 0xff5d2cc6, 0xff4a1cac), Sound::Click),
            (Text, transparent, Sound::Click),
            (Outlined, transparent, Sound::Click),
        ] {
            let button = MinecraftButton::new("动作")
                .variant(Primary)
                .variant(variant);
            let palette = button.palette(button.variant, theme);
            assert_eq!((palette.face, palette.hovered, palette.pressed), colors);
            assert_eq!(
                MinecraftIconButton::new().variant(variant).0.activate(),
                Some(sound)
            );
            let mut button = button;
            assert_eq!(button.activate(), Some(sound));
            assert_eq!(button.loading(true).activate(), None);
            assert_eq!(
                MinecraftButton::new("禁用")
                    .variant(variant)
                    .disabled(true)
                    .activate(),
                None
            );
        }
    }
}
