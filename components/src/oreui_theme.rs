//! 在保留 Ore UI 预设的基础上局部覆盖配色。

use std::rc::Rc;

use minecraftui_core::{Binding, Component, ComponentContext, Element, Layout, Node, Rect};

use crate::{minecraft_app::ShellSlot, oreui_colors};

// 从同一颜色表生成完整配色、局部覆盖和默认值。
macro_rules! theme_colors {
    ($($name:ident: $color:expr),+ $(,)?) => {
        /// 可继承的 ARGB 颜色。未设置的字段沿用外层值。
        #[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
        pub struct MinecraftThemeColors {
            $(pub $name: Option<u32>,)+
        }

        /// 已合并的主题颜色与名称，可通过组件的 `cx.inherited()` 读取。
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct MinecraftTheme {
            pub name: String,
            $(pub $name: u32,)+
        }

        pub(crate) static ORE_COLORS: MinecraftTheme = MinecraftTheme {
            name: String::new(), $($name: $color,)+
        };

        impl Default for MinecraftTheme {
            fn default() -> Self {
                Self { name: "ore".into(), ..ORE_COLORS.clone() }
            }
        }

        impl MinecraftTheme {
            /// 覆盖已经设置的颜色角色，并保留其余配色。
            pub fn with_colors(mut self, colors: MinecraftThemeColors) -> Self {
                // 选中行默认与正文连成一片，单独设置过的导航色继续按祖先主题继承。
                if self.surface_selected == self.background && let Some(background) = colors.background {
                    self.surface_selected = background;
                }
                $(self.$name = colors.$name.unwrap_or(self.$name);)+
                self
            }
        }
    };
}

theme_colors! {
    background: oreui_colors::BACKGROUND,
    surface: oreui_colors::SURFACE,
    surface_selected: oreui_colors::BACKGROUND,
    surface_pressed: oreui_colors::POPUP_PRESSED,
    surface_light: oreui_colors::SURFACE_LIGHT,
    group_dark: oreui_colors::GROUP_DARK,
    group_light: oreui_colors::GROUP_LIGHT,
    divider_dark: oreui_colors::DIVIDER_DARK,
    divider_light: oreui_colors::DIVIDER_LIGHT,
    text: oreui_colors::TEXT,
    text_secondary: oreui_colors::DISABLED_FACE,
    track: oreui_colors::DISABLED_EDGE,
    track_fill: oreui_colors::PRIMARY,
    thumb: oreui_colors::DISABLED_FACE,
    muted: oreui_colors::TEXT_MUTED,
    border: oreui_colors::INK,
    border_muted: oreui_colors::DISABLED_EDGE,
    primary: oreui_colors::PRIMARY,
    primary_hover: oreui_colors::PRIMARY_HOVER,
    primary_active: oreui_colors::PRIMARY_ACTIVE,
    secondary: oreui_colors::DISABLED_FACE,
    secondary_hover: oreui_colors::DISABLED_SHADOW,
    secondary_active: oreui_colors::DISABLED_SHADOW,
    error: oreui_colors::ERROR,
    error_hover: 0xffc02d2d,
    error_active: oreui_colors::ERROR_ACTIVE,
    warning: 0xffffe866,
    info: 0xff2e6be5,
    success: oreui_colors::PRIMARY,
    on_primary: 0xffffffff,
    on_secondary: oreui_colors::INK,
    on_warning: oreui_colors::INK,
    shadow: 0xff000000,
    scrim: 0xb3000000,
}

/// 设置子树的主题颜色和名称。
#[derive(Default)]
pub struct OreUiTheme {
    name: Option<Binding<String>>,
    colors: Option<Binding<MinecraftThemeColors>>,
    content: Option<ShellSlot>,
}

impl OreUiTheme {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn name(mut self, name: impl Into<Binding<String>>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn colors(mut self, colors: impl Into<Binding<MinecraftThemeColors>>) -> Self {
        self.colors = Some(colors.into());
        self
    }

    pub fn content(mut self, content: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(content));
        self
    }
}

impl Component for OreUiTheme {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let mut theme = cx
            .inherited::<MinecraftTheme>()
            .as_deref()
            .cloned()
            .unwrap_or_default();
        if let Some(name) = &self.name {
            theme.name = name.get();
        }
        if let Some(colors) = &self.colors {
            theme = theme.with_colors(colors.get());
        }
        let children = self.content.as_ref().map_or_else(Vec::new, |slot| slot());
        let scope =
            Node::column("theme", Layout::default(), 0.0, children).with_context(Rc::new(theme));
        Element::new(Rect::new(0.0)).with_children(0.0, vec![scope])
    }
}
