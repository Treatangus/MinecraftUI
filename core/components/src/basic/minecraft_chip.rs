/*! 方角筛选标签，可分别激活主体与移除按钮。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets,
    Layout, Node, Sound, TextMetrics, VisualState,
};

use crate::ore_ui::{Bevel, label, paint_framed, rect};
use crate::oreui_colors::{DISABLED_EDGE, DISABLED_FACE, DISABLED_TEXT};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};

/** 标签块的标准高度。 */
const HEIGHT: f32 = 30.0;
/** 标签内容两侧的留白。 */
const BODY_PADDING: f32 = 12.0;
/** 可关闭标签给关闭按钮保留的宽度。 */
const CLOSE_WIDTH: f32 = 28.0;
/** 标签外框的边线厚度。 */
const EDGE: f32 = 2.0;

/** 带可选选中态和独立移除按钮的筛选标签。 */
pub struct MinecraftChip {
    /** 当前显示的文字。 */
    text: Binding<String>,
    /** 当前选中状态。 */
    selected: Binding<bool>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<u32>,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 是否采用紧凑布局。 */
    compact: bool,
    /** 是否只绘制标签外观并退出激活流程。 */
    display_only: bool,
    /** 是否显示关闭入口。 */
    closable: bool,
    /** 一次有效激活调用的处理函数。 */
    on_activate: Option<crate::ActivationHandler>,
    /** 界面关闭时的通知。 */
    on_close: Option<crate::ActivationHandler>,
}

impl MinecraftChip {
    /** 用可绑定的显示文本创建标签块。 */
    pub fn new(text: impl Into<Binding<String>>) -> Self {
        Self {
            text: text.into(),
            selected: false.into(),
            disabled: false.into(),
            color: None,
            font_size: 14.0,
            compact: false,
            display_only: false,
            closable: false,
            on_activate: None,
            on_close: None,
        }
    }

    /** 设置显示文案，可传入响应式绑定。 */
    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = text.into();
        self
    }

    /** 设置是否采用选中外观。 */
    pub fn selected(mut self, selected: impl Into<Binding<bool>>) -> Self {
        self.selected = selected.into();
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 设置控件的颜色。 */
    pub fn color(mut self, color: u32) -> Self {
        self.color = Some(color);
        self
    }

    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    /** 缩减内容使用的间距。 */
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }
    /** 状态标签不抢占父行的指针和键盘操作，也不生成关闭按钮。 */
    pub fn display_only(mut self, display_only: bool) -> Self {
        self.display_only = display_only;
        self
    }
    /** 控制是否显示关闭入口。 */
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /** 处理一次有效激活，回调携带输入来源。 */
    pub fn on_activate(
        mut self,
        callback: impl FnMut(minecraftui_runtime::InputSource) + 'static,
    ) -> Self {
        self.on_activate = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 登记移除回调并显示独立的移除按钮。 */
    pub fn on_close(mut self, mut callback: impl FnMut() + 'static) -> Self {
        self.on_close = Some(Rc::new(RefCell::new(move |_| callback())));
        self.closable = true;
        self
    }
}

impl Component for MinecraftChip {
    /** 将标签块的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let theme = context.inherited::<MinecraftTheme>();
        let theme = theme.as_deref().unwrap_or(&ORE_COLORS);
        let font_size = context.font_size(self.font_size);
        let text = self.text.get();
        let selected = self.selected.get();
        let disabled = self.disabled.get();
        let closable = self.closable && !self.display_only;
        let height = if self.compact {
            (font_size + 8.).max(24.)
        } else {
            (font_size + 12.).max(HEIGHT)
        };
        let inset = if self.compact { 7. } else { BODY_PADDING };
        let trailing_inset = if closable { 2. } else { inset };
        let metrics = context.inherited::<TextMetrics>();
        let label_width =
            TextMetrics::measure_with(metrics.as_deref(), &text, font_size, f32::INFINITY)
                .width()
                .ceil();
        let width = label_width + inset + trailing_inset;
        let mut children = vec![Node::component(
            "body",
            Layout::default(),
            ChipAction {
                content: ChipContent::Label {
                    text,
                    size: font_size,
                    inset,
                    trailing_inset,
                },
                height,
                disabled: self.disabled.clone(),
                interactive: !self.display_only && self.on_activate.is_some(),
                callback: self.on_activate.clone(),
            },
        )];
        let width = if closable {
            children.push(Node::component(
                "close",
                Layout {
                    width: Some(CLOSE_WIDTH),
                    ..Layout::default()
                },
                ChipAction {
                    content: ChipContent::Close,
                    height,
                    disabled: self.disabled.clone(),
                    interactive: true,
                    callback: self.on_close.clone(),
                },
            ));
            width + CLOSE_WIDTH
        } else {
            width
        };
        let row = Node::row(
            "actions",
            Layout {
                width: Some(width),
                ..Layout::default()
            },
            0.0,
            children,
        );
        Element::new(ChipFace {
            width,
            height,
            face: self.color.unwrap_or(if selected {
                theme.primary
            } else {
                theme.surface_light
            }),
            border: theme.border,
            shadow: theme.primary_active,
            selected,
            disabled,
        })
        .with_children(0.0, vec![row])
    }
}

/** 标签块的背景与边缘绘制。 */
struct ChipFace {
    /** 布局使用的逻辑宽度。 */
    width: f32,
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
    /** 表面的基础填充色。 */
    face: u32,
    /** 外框颜色。 */
    border: u32,
    /** 下边缘阴影的颜色。 */
    shadow: u32,
    /** 当前选中状态。 */
    selected: bool,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: bool,
}

impl ElementExt for ChipFace {
    /** 测量不受父级宽度限制时的自然宽度。 */
    fn intrinsic_width(&self) -> Option<f32> {
        Some(self.width)
    }

    /** 采用标签块配置的表面高度。 */
    fn height(&self) -> f32 {
        self.height
    }

    /** 绘制标签块的底色、边框和当前状态。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: VisualState,
        out: &mut Vec<Command>,
    ) {
        let bounds = padding.unwrap_or_default().apply(bounds);
        let bounds = Bounds {
            width: self.width.min(bounds.width),
            height: self.height.min(bounds.height),
            ..bounds
        };
        let (palette, border, depth) = if self.disabled {
            (Bevel::flat(DISABLED_FACE), DISABLED_EDGE, 0.0)
        } else if self.selected {
            (Bevel::highlighted(self.face, 20, 0), self.border, 3.0)
        } else {
            (Bevel::highlighted(self.face, 15, 10), self.border, 0.0)
        };
        paint_framed(out, bounds, palette, border, (depth, self.shadow));
    }
}

/** 标签块上的主标签或独立关闭操作。 */
#[derive(Clone)]
enum ChipContent {
    /** 负责文字与装饰的主区域。 */
    Label {
        /** 当前显示的文字。 */
        text: String,
        /** 文本测量与绘制共用的逻辑字号。 */
        size: f32,
        /** 起始端缩进。 */
        inset: f32,
        /** 末尾侧缩进。 */
        trailing_inset: f32,
    },
    /** 独立处理移除请求的关闭区域。 */
    Close,
}

/** 标签块中可以单独获得焦点和激活的操作。 */
struct ChipAction {
    /** 负责构建内部内容的声明。 */
    content: ChipContent,
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 是否接收用户交互。 */
    interactive: bool,
    /** 完成当前操作时调用的处理函数。 */
    callback: Option<crate::ActivationHandler>,
}

impl Component for ChipAction {
    /** 将标签的次级操作构造成独立的交互元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let mut element = Element::new(ChipActionFace {
            color: context
                .inherited::<MinecraftTheme>()
                .map_or(ORE_COLORS.text, |theme| theme.text),
            content: self.content.clone(),
            height: self.height,
            disabled: self.disabled.get(),
        });
        if let ChipContent::Label { text, .. } = &self.content {
            element = element.with_accessibility_label(text.clone());
        }
        if self.interactive {
            /* 主体和移除按钮各自接收指针及键盘事件。 */
            let callback = self.callback.clone();
            element =
                element.with_activation(Activation::button(self.disabled.clone(), move |source| {
                    if let Some(callback) = &callback {
                        (callback.borrow_mut())(source);
                    }
                    Some(Sound::Click)
                }));
        }
        element
    }
}

/** 标签操作的文字与关闭图形。 */
struct ChipActionFace {
    /** 前景或表面的颜色覆盖值。 */
    color: u32,
    /** 负责构建内部内容的声明。 */
    content: ChipContent,
    /** 逻辑高度，供测量与绘制使用。 */
    height: f32,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: bool,
}

impl ElementExt for ChipActionFace {
    /** 让次级操作使用与标签主体一致的高度。 */
    fn height(&self) -> f32 {
        self.height
    }

    /** 绘制标签尾部的操作标记。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let bounds = padding.unwrap_or_default().apply(bounds);
        let color = if self.disabled {
            DISABLED_TEXT
        } else {
            self.color
        };
        if !self.disabled && (state.hovered || state.focused || state.press > 0.0) {
            let surface = Insets::new(EDGE, EDGE, EDGE, EDGE).apply(bounds);
            let overlay = if state.press > 0.0 {
                0x22000000
            } else {
                0x20ffffff
            };
            rect(
                out,
                surface.x,
                surface.y,
                surface.width,
                surface.height,
                overlay,
            );
        }
        match &self.content {
            ChipContent::Label {
                text,
                size,
                inset,
                trailing_inset,
            } => label(
                out,
                text,
                Insets::new(*inset, 0.0, *trailing_inset, 0.0).apply(bounds),
                *size,
                color,
                false,
            ),
            ChipContent::Close => paint_close(out, bounds, color),
        }
    }
}

/** 在标签尾部绘制关闭标记。 */
fn paint_close(out: &mut Vec<Command>, bounds: Bounds, color: u32) {
    let size = 10.0_f32.min(bounds.width - EDGE * 2.0).min(bounds.height);
    if size <= 0.0 {
        return;
    }
    let cell = size / 5.0;
    let x = bounds.x + (bounds.width - size) * 0.5;
    let y = bounds.y + (bounds.height - size) * 0.5;
    /* 五行像素格绘制叉形，中间交点只绘制一次。 */
    for row in 0..5 {
        let dy = y + row as f32 * cell;
        rect(out, x + row as f32 * cell, dy, cell, cell, color);
        if row != 2 {
            rect(out, x + (4 - row) as f32 * cell, dy, cell, cell, color);
        }
    }
}
