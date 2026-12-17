//! 方角筛选标签，可分别激活主体与移除按钮。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets,
    Layout, Node, Sound, TextMetrics, VisualState,
};

use crate::ore_ui::{Bevel, label, paint_framed, rect};
use crate::oreui_colors::{DISABLED_EDGE, DISABLED_FACE, DISABLED_TEXT};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};

const HEIGHT: f32 = 30.0;
const BODY_PADDING: f32 = 12.0;
const CLOSE_WIDTH: f32 = 28.0;
const EDGE: f32 = 2.0;

type ChipCallback = Rc<RefCell<dyn FnMut()>>;

/// 带可选选中态和独立移除按钮的筛选标签。
pub struct MinecraftChip {
    text: Binding<String>,
    selected: Binding<bool>,
    disabled: Binding<bool>,
    color: Option<u32>,
    font_size: f32,
    closable: bool,
    on_click: Option<ChipCallback>,
    on_close: Option<ChipCallback>,
}

impl MinecraftChip {
    pub fn new(text: impl Into<Binding<String>>) -> Self {
        Self {
            text: text.into(),
            selected: false.into(),
            disabled: false.into(),
            color: None,
            font_size: 14.0,
            closable: false,
            on_click: None,
            on_close: None,
        }
    }

    pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
        self.text = text.into();
        self
    }

    pub fn selected(mut self, selected: impl Into<Binding<bool>>) -> Self {
        self.selected = selected.into();
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    pub fn color(mut self, color: u32) -> Self {
        self.color = Some(color);
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    pub fn on_click(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_click = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /// 登记移除回调并显示独立的移除按钮。
    pub fn on_close(mut self, callback: impl FnMut() + 'static) -> Self {
        self.on_close = Some(Rc::new(RefCell::new(callback)));
        self.closable = true;
        self
    }
}

impl Component for MinecraftChip {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let theme = cx.inherited::<MinecraftTheme>();
        let theme = theme.as_deref().unwrap_or(&ORE_COLORS);
        let font_size = cx.font_size(self.font_size);
        let text = self.text.get();
        let selected = self.selected.get();
        let disabled = self.disabled.get();
        let height = (font_size + 12.0).max(HEIGHT);
        let trailing_inset = if self.closable { 2.0 } else { BODY_PADDING };
        let metrics = cx.inherited::<TextMetrics>();
        let label_width =
            TextMetrics::measure_with(metrics.as_deref(), &text, font_size, f32::INFINITY)
                .width()
                .ceil();
        let width = label_width + BODY_PADDING + trailing_inset;
        let mut children = vec![Node::component(
            "body",
            Layout::default(),
            ChipAction {
                content: ChipContent::Label {
                    text,
                    size: font_size,
                    trailing_inset,
                },
                height,
                disabled: self.disabled.clone(),
                interactive: self.on_click.is_some(),
                callback: self.on_click.clone(),
            },
        )];
        let width = if self.closable {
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

struct ChipFace {
    width: f32,
    height: f32,
    face: u32,
    border: u32,
    shadow: u32,
    selected: bool,
    disabled: bool,
}

impl ElementExt for ChipFace {
    fn intrinsic_width(&self) -> Option<f32> {
        Some(self.width)
    }

    fn height(&self) -> f32 {
        self.height
    }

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

#[derive(Clone)]
enum ChipContent {
    Label {
        text: String,
        size: f32,
        trailing_inset: f32,
    },
    Close,
}

struct ChipAction {
    content: ChipContent,
    height: f32,
    disabled: Binding<bool>,
    interactive: bool,
    callback: Option<ChipCallback>,
}

impl Component for ChipAction {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let mut element = Element::new(ChipActionFace {
            color: cx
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
            // 主体和移除按钮各自接收指针及键盘事件。
            let callback = self.callback.clone();
            element =
                element.with_activation(Activation::button(self.disabled.clone(), move |_| {
                    if let Some(callback) = &callback {
                        (callback.borrow_mut())();
                    }
                    Some(Sound::Click)
                }));
        }
        element
    }
}

struct ChipActionFace {
    color: u32,
    content: ChipContent,
    height: f32,
    disabled: bool,
}

impl ElementExt for ChipActionFace {
    fn height(&self) -> f32 {
        self.height
    }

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
                trailing_inset,
            } => label(
                out,
                text,
                Insets::new(BODY_PADDING, 0.0, *trailing_inset, 0.0).apply(bounds),
                *size,
                color,
                false,
            ),
            ChipContent::Close => paint_close(out, bounds, color),
        }
    }
}

fn paint_close(out: &mut Vec<Command>, bounds: Bounds, color: u32) {
    let size = 10.0_f32.min(bounds.width - EDGE * 2.0).min(bounds.height);
    if size <= 0.0 {
        return;
    }
    let cell = size / 5.0;
    let x = bounds.x + (bounds.width - size) * 0.5;
    let y = bounds.y + (bounds.height - size) * 0.5;
    // 五行像素格绘制叉形，中间交点只绘制一次。
    for row in 0..5 {
        let dy = y + row as f32 * cell;
        rect(out, x + row as f32 * cell, dy, cell, cell, color);
        if row != 2 {
            rect(out, x + (4 - row) as f32 * cell, dy, cell, cell, color);
        }
    }
}
