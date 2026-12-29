/*! 支持响应式文案和禁用配色的 Minecraft 文本。 */

use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, Control, Element, ElementExt,
    FontFamily, Insets, Label, LayoutDirection, TextBlock, TextMetrics, TextSpan, VisualState,
};
use std::{rc::Rc, sync::Arc};

use crate::{ore_ui::TEXT, oreui_theme::MinecraftTheme};

/** 禁用文本的默认前景色。 */
const DISABLED_TEXT: u32 = 0xffa0a1a3;

/** 按可用宽度测量的纯文本标签。 */
pub struct MinecraftText {
    /** 用于测量与绘制的文本绑定。 */
    value: Binding<String>,
    /** 具有独立样式的文本片段。 */
    spans: Option<Arc<[TextSpan]>>,
    /** 绘制与测量共用的字体族。 */
    family: Option<FontFamily>,
    /** 文本测量与绘制共用的逻辑字号。 */
    size: f32,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<crate::Color>,
    /** 所选文本字重。 */
    weight: minecraftui_runtime::FontWeight,
    /** 在可用空间中的对齐方式。 */
    align: minecraftui_runtime::LabelAlign,
    /** 超出可用区域时的文本处理方式。 */
    overflow: minecraftui_runtime::TextOverflow,
    /** 文案的最大可见行数。 */
    max_lines: usize,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 超出宽度时是否换行。 */
    wrap: bool,
}

impl MinecraftText {
    /** 使用可绑定文本创建文本。 */
    pub fn new(value: impl Into<Binding<String>>) -> Self {
        Self {
            value: value.into(),
            spans: None,
            family: None,
            size: 17.0,
            color: None,
            weight: Default::default(),
            align: minecraftui_runtime::LabelAlign::Start,
            overflow: Default::default(),
            max_lines: usize::MAX,
            disabled: false.into(),
            wrap: false,
        }
    }

    /** 片段共享文字度量、换行、颜色和语义文本。 */
    pub fn rich(spans: impl Into<Arc<[TextSpan]>>) -> Self {
        let spans = spans.into();
        let value: String = spans.iter().map(|span| span.text.as_str()).collect();
        Self {
            spans: Some(spans),
            wrap: true,
            ..Self::new(value)
        }
    }

    /** 按语义预设字号、字重和颜色。后续显式属性可覆盖预设。 */
    pub fn typography(mut self, style: crate::Typography) -> Self {
        let (size, weight, color) = style.attributes();
        self.size = size;
        self.weight = weight;
        self.color = Some(color.into());
        self
    }

    /** 局部字体优先于上级通过 Ui::provide 提供的字体。 */
    pub fn font_family(mut self, family: FontFamily) -> Self {
        self.family = Some(family);
        self
    }

    /** 设置显示文案，可传入响应式绑定。 */
    pub fn text(mut self, value: impl Into<Binding<String>>) -> Self {
        self.spans = None;
        self.value = value.into();
        self
    }

    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.size = size;
        }
        self
    }

    /** 设置控件的颜色。 */
    pub fn color(mut self, color: impl Into<crate::Color>) -> Self {
        self.color = Some(color.into());
        self
    }

    /** 限制可见行数，溢出时应用指定的截断策略。 */
    pub fn max_lines(mut self, count: usize) -> Self {
        self.max_lines = count.max(1);
        self.wrap = self.max_lines > 1;
        self
    }
    /** 指定文字超出可用区域时的处理方式。 */
    pub fn overflow(mut self, mode: minecraftui_runtime::TextOverflow) -> Self {
        self.overflow = mode;
        self
    }
    /** 指定文本字重。 */
    pub fn font_weight(mut self, weight: minecraftui_runtime::FontWeight) -> Self {
        self.weight = weight;
        self
    }
    /** 设置文本在可用宽度内的对齐方式。 */
    pub fn text_align(mut self, align: minecraftui_runtime::LabelAlign) -> Self {
        self.align = align;
        self
    }

    /** 使用父布局分配的宽度自动断行，高度随内容增加。 */
    pub fn wrap(mut self, enabled: bool) -> Self {
        self.wrap = enabled;
        self
    }

    /** 控制是否使用禁用状态的文字颜色。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
}

impl Component for MinecraftText {
    /** 将文本的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let disabled = self.disabled.clone();
        let theme = context.inherited::<MinecraftTheme>();
        let theme = theme.as_deref().unwrap_or(&crate::oreui_theme::ORE_COLORS);
        let color = self.color.map_or(theme.text, |color| color.resolve(theme));
        let direction = context
            .inherited::<LayoutDirection>()
            .as_deref()
            .copied()
            .unwrap_or_default();
        let family = self
            .family
            .clone()
            .or_else(|| context.inherited::<FontFamily>().as_deref().cloned());
        if self.spans.is_some() || family.is_some() || direction == LayoutDirection::Rtl {
            let mut spans = self
                .spans
                .clone()
                .unwrap_or_else(|| Arc::from([TextSpan::new(self.value.get())]));
            let disabled = disabled.get();
            if disabled || spans.iter().any(|span| span.size.is_some()) {
                for span in Arc::make_mut(&mut spans) {
                    span.size = span.size.map(|size| context.font_size(size));
                    if disabled {
                        span.color = None;
                    }
                }
            }
            let mut block = TextBlock::new(spans, context.font_size(self.size));
            block.direction = direction;
            block.family = family;
            block.color = if disabled { DISABLED_TEXT } else { color };
            block.align = self.align;
            block.weight = self.weight;
            block.overflow = self.overflow;
            block.max_lines = if self.wrap { self.max_lines } else { 1 };
            return Element::new(ParagraphElement {
                block: Arc::new(block),
                metrics: context.inherited::<TextMetrics>().unwrap_or_default(),
            })
            .with_accessibility_label(self.value.clone());
        }
        let label = Label::new(
            self.value.clone(),
            context.font_size(self.size),
            Binding::derive(move || if disabled.get() { DISABLED_TEXT } else { color }),
        )
        .with_metrics(context.inherited::<TextMetrics>())
        .max_lines(self.max_lines)
        .overflow(self.overflow)
        .text_align(self.align)
        .font_weight(self.weight)
        .wrap(self.wrap);
        Element::from(label).with_accessibility_label(self.value.clone())
    }
}

impl Control for MinecraftText {
    /** 用新声明更新属性与事件，保留仍有效的挂载状态。 */
    fn update_from(&mut self, new: &mut dyn Control) -> bool {
        crate::replace_props(self, new)
    }

    /** 计算文本所需的逻辑高度。 */
    fn height(&self) -> f32 {
        self.size + 7.0
    }

    /** 返回当前是否禁止交互。 */
    fn disabled(&self) -> bool {
        self.disabled.get()
    }

    /** 按实际边界与交互状态绘制文本。 */
    fn paint(&self, bounds: Bounds, _: VisualState, out: &mut Vec<Command>) {
        let color = if self.disabled() {
            DISABLED_TEXT
        } else {
            self.color
                .map_or(TEXT, |color| color.resolve(&crate::oreui_theme::ORE_COLORS))
        };
        Label::paint_text(out, &self.value.get(), bounds, self.size, color, false);
    }

    /** 根据分配的边界和内边距记录绘制命令。 */
    fn paint_with_padding(
        &self,
        bounds: Bounds,
        padding: Insets,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        self.paint(padding.apply(bounds), state, out);
    }
}

/** 按已分配宽度请求段落高度，绘制时复用同一段落描述。 */
struct ParagraphElement {
    /** 保留样式片段的结构化文本。 */
    block: Arc<TextBlock>,
    /** 与绘制使用相同字体的文字度量服务。 */
    metrics: Rc<TextMetrics>,
}

impl ElementExt for ParagraphElement {
    /** 在无宽度约束时测量文本段落的高度。 */
    fn height(&self) -> f32 {
        self.height_for_width(f32::INFINITY)
    }
    /** 根据给定宽度测量排版后的逻辑高度。 */
    fn height_for_width(&self, width: f32) -> f32 {
        self.metrics
            .paragraph(&self.block, width)
            .height
            .max(self.block.line_height)
            .ceil()
    }
    /** 测量不受父级宽度限制时的自然宽度。 */
    fn intrinsic_width(&self) -> Option<f32> {
        Some(
            self.metrics
                .paragraph(&self.block, f32::INFINITY)
                .intrinsic_width
                .ceil(),
        )
    }
    /** 将排版后的段落提交给文本渲染器。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let bounds = padding.unwrap_or_default().apply(bounds);
        out.push(Command::Paragraph {
            bounds,
            block: self.block.clone(),
        });
    }
}
