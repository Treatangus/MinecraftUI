/*! 等宽相连的按钮选项卡，使用独立的按钮绘制样式。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, Element, Label, Layout, Node, Rect,
    Signal, ValueChange,
};

use crate::minecraft_tabs::{
    MinecraftTabActivation, MinecraftTabItem, TabContent, TabStyle, TabVisual, TabsProps,
};
use crate::ore_ui::{Bevel, paint_framed, rect};
use crate::oreui_colors::{
    BACKGROUND, DISABLED_EDGE, DISABLED_FACE, DISABLED_SHADOW, DISABLED_TEXT, INK, PRIMARY,
    PRIMARY_HOVER, SURFACE, SURFACE_LIGHT, TEXT,
};

/** 相邻按钮页签共用的边线宽度。 */
const JOIN: f32 = crate::oreui_size::BORDER_WIDTH;
/** 活动页签标记线厚度。 */
const ACTIVE_LINE: f32 = 2.0;
/** 页签外框边线宽度。 */
const FRAME_EDGE: f32 = crate::oreui_size::BORDER_WIDTH;
/** 按钮页签的立体阴影深度。 */
const TAB_DEPTH: f32 = 4.0;

/** 按钮选项卡的整组配色预设。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftButtonTabsStyle {
    /** 采用默认样式。 */
    #[default]
    Default,
    /** 黑色。 */
    Black,
}

/** 保持同一行中各标签等宽，可为选项指定颜色。 */
pub struct MinecraftButtonTabs {
    /** 此次挂载所使用的控件声明。 */
    props: TabsProps,
    /** 标题文案。 */
    title: Binding<String>,
    /** 标签焦点移动后的激活策略。 */
    activation: MinecraftTabActivation,
    /** 当前使用的样式。 */
    style: MinecraftButtonTabsStyle,
    /** 是否在选中图标变化时绘制过渡轨迹。 */
    icon_selection_trail: bool,
    /** 负责构建内部内容的声明。 */
    content: Option<TabContent>,
}

impl MinecraftButtonTabs {
    /** 按条目顺序创建按钮选项卡。 */
    pub fn new(items: Vec<MinecraftTabItem>) -> Self {
        Self {
            props: TabsProps::new(items),
            title: "".into(),
            activation: MinecraftTabActivation::Automatic,
            style: MinecraftButtonTabsStyle::default(),
            icon_selection_trail: false,
            content: None,
        }
    }

    super::minecraft_tabs::tab_properties!();

    /** 设置标题文案。 */
    pub fn title(mut self, title: impl Into<Binding<String>>) -> Self {
        self.title = title.into();
        self
    }

    /** 设置整组预设颜色。各选项仍可单独覆盖面色。 */
    pub fn style(mut self, style: MinecraftButtonTabsStyle) -> Self {
        self.style = style;
        self
    }

    /** 切换到带图标的选项时沿图标边缘播放白线动画，默认关闭。 */
    pub fn icon_selection_trail(mut self, enabled: bool) -> Self {
        self.icon_selection_trail = enabled;
        self
    }
}

impl Component for MinecraftButtonTabs {
    /** 将按钮选项卡的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let strip = self.props.strip(
            context,
            false,
            self.activation,
            TabStyle::Button {
                style: self.style,
                icon_selection_trail: self.icon_selection_trail,
            },
        );
        let active = strip.model.active_value().unwrap_or("");
        let panel = self.content.as_ref().map(|compose| {
            Node::column(
                format!("panel:{active}"),
                Layout {
                    margin: minecraftui_runtime::Insets::new(0.0, 10.0, 0.0, 0.0),
                    ..Layout::default()
                },
                0.0,
                compose(active),
            )
        });
        let title = self.title.get();
        let mut children = Vec::with_capacity(3);
        if !title.is_empty() {
            children.push(Node::component(
                "title",
                Layout::default(),
                ButtonTabsTitle(title.into()),
            ));
        }
        children.push(Node::component("tablist", Layout::default(), strip));
        children.extend(panel);
        Element::from(Rect::new(0.0)).with_children(6.0, children)
    }
}

/** 按钮选项卡组的标题。 */
struct ButtonTabsTitle(/** 按钮标签页的可见标题。 */ Rc<str>);

impl Component for ButtonTabsTitle {
    /** 用当前字体缩放比例构建按钮页签的标题。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        Label::new(self.0.to_string(), context.font_size(14.0), TEXT).into()
    }
}

/** 绘制单个按钮页签的表面和选中提示。 */
pub(crate) fn paint_button_tab(
    out: &mut Vec<Command>,
    bounds: Bounds,
    visual: TabVisual,
    joined_left: bool,
    style: MinecraftButtonTabsStyle,
) -> (Bounds, u32) {
    let down = visual.press > 0.5;
    let depressed = visual.selected || down;
    let black = style == MinecraftButtonTabsStyle::Black;
    /* 黑色预设的选中项向下凹入，底边仍与可用项对齐。 */
    let top = if black && depressed {
        TAB_DEPTH.min((bounds.height - 2.0 * FRAME_EDGE).max(0.0))
    } else {
        0.0
    };
    let join = if joined_left { JOIN } else { 0.0 };
    /* 左边绘框向前覆盖两像素，连续选项间只显示一条共用边框。 */
    let frame = Bounds {
        x: bounds.x - join,
        y: bounds.y + top,
        width: bounds.width + join,
        height: bounds.height - top,
    };
    let (bevel, shadow, border, text) = if visual.disabled {
        (
            Bevel::flat(DISABLED_FACE),
            DISABLED_SHADOW,
            DISABLED_EDGE,
            DISABLED_TEXT,
        )
    } else if let Some(tint) = visual.color {
        let face = if visual.hovered || down {
            darken(tint)
        } else {
            tint
        };
        (
            Bevel::highlighted(face, 40, 30),
            darken(face),
            INK,
            text_contrast(face),
        )
    } else if black {
        let bevel = if depressed {
            Bevel {
                face: SURFACE,
                light: 0xff5a5b5c,
                shade: 0xff454647,
            }
        } else {
            Bevel {
                face: if visual.hovered {
                    0xff525355
                } else {
                    BACKGROUND
                },
                light: 0xff6d6d6e,
                shade: 0xff5a5b5c,
            }
        };
        (bevel, SURFACE, INK, 0xffffffff)
    } else {
        let (face, text) = if visual.selected {
            let face = if visual.hovered {
                PRIMARY_HOVER
            } else {
                PRIMARY
            };
            (face, TEXT)
        } else if visual.hovered || down {
            (0xffb1b2b5, INK)
        } else {
            (0xffd0d1d4, INK)
        };
        (Bevel::highlighted(face, 40, 30), SURFACE_LIGHT, INK, text)
    };
    let depth = if depressed { 0.0 } else { TAB_DEPTH };
    paint_framed(
        out,
        frame,
        bevel,
        if visual.focused { TEXT } else { border },
        (depth, shadow),
    );
    if visual.selected {
        let width = if black {
            48.0_f32.min(bounds.width / 3.0)
        } else {
            bounds.width / 3.0
        };
        let line_height = ACTIVE_LINE.min((frame.height - 2.0 * FRAME_EDGE).max(0.0));
        /* 白色线段贴着内框底边，外侧黑框仍完整可见。 */
        rect(
            out,
            bounds.x + (bounds.width - width) * 0.5,
            bounds.y + (bounds.height - FRAME_EDGE - line_height).max(0.0),
            width,
            line_height,
            if visual.disabled {
                DISABLED_EDGE
            } else if black {
                0xffffffff
            } else {
                TEXT
            },
        );
    }
    (
        Bounds {
            y: frame.y,
            height: (frame.height - depth).max(0.0),
            ..bounds
        },
        text,
    )
}

/** 按比例压暗页签底色。 */
fn darken(color: u32) -> u32 {
    let [a, r, g, b] = color.to_be_bytes();
    let scale = |value: u8| (u16::from(value) * 4 / 5) as u8;
    u32::from_be_bytes([a, scale(r), scale(g), scale(b)])
}

/** 根据页签表面选择对比清晰的文字颜色。 */
fn text_contrast(color: u32) -> u32 {
    let [_, r, g, b] = color.to_be_bytes();
    let luminance = u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114;
    if luminance >= 150_000 { INK } else { TEXT }
}
