/*! 在保留 Ore UI 预设的基础上局部覆盖配色。 */

use std::rc::Rc;

use minecraftui_runtime::{Binding, Component, ComponentContext, Element, Layout, Node, Rect};

use crate::oreui_colors;

/** 从同一颜色表生成完整配色、局部覆盖和默认值。 */
macro_rules! theme_colors {
    ($( $(#[$info:meta])+ $name:ident: $color:expr),+ $(,)?) => {
        /** 可继承的 ARGB 颜色。未设置的字段沿用外层值。 */
        #[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
        pub struct MinecraftThemeColors {
            $( $(#[$info])+ pub $name: Option<u32>,)+
        }

        /** 已合并的主题颜色与名称，可通过组件的 `context.inherited()` 读取。 */
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct MinecraftTheme {
            /** 应用分配的主题名称。 */
            pub name: String,
            $( $(#[$info])+ pub $name: u32,)+
        }

        /** 各控件未指定主题覆盖时使用的内置色板。 */
        pub(crate) static ORE_COLORS: MinecraftTheme = MinecraftTheme {
            name: String::new(), $($name: $color,)+
        };

        impl Default for MinecraftTheme {
            /** 返回标准 Ore UI 配色。 */
            fn default() -> Self {
                Self { name: "ore".into(), ..ORE_COLORS.clone() }
            }
        }

        impl MinecraftTheme {
            /** 覆盖已经设置的颜色角色，并保留其余配色。 */
            pub fn with_colors(mut self, colors: MinecraftThemeColors) -> Self {
                /* 选中行默认与正文连成一片，单独设置过的导航色继续按祖先主题继承。 */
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
    /** 页面背景的颜色。 */
    background: oreui_colors::BACKGROUND,
    /** 控件内容表面的颜色。 */
    surface: oreui_colors::SURFACE,
    /** 选中项表面的颜色。 */
    surface_selected: oreui_colors::BACKGROUND,
    /** 按下状态的表面的颜色。 */
    surface_pressed: oreui_colors::POPUP_PRESSED,
    /** 亮色表面的颜色。 */
    surface_light: oreui_colors::SURFACE_LIGHT,
    /** 分组区域的深色面的颜色。 */
    group_dark: oreui_colors::GROUP_DARK,
    /** 分组区域的亮色面的颜色。 */
    group_light: oreui_colors::GROUP_LIGHT,
    /** 分隔线阴影的颜色。 */
    divider_dark: oreui_colors::DIVIDER_DARK,
    /** 分隔线高光的颜色。 */
    divider_light: oreui_colors::DIVIDER_LIGHT,
    /** 正文文字的颜色。 */
    text: oreui_colors::TEXT,
    /** 次要文字的颜色。 */
    text_secondary: oreui_colors::DISABLED_FACE,
    /** 空轨道的颜色。 */
    track: oreui_colors::DISABLED_EDGE,
    /** 已填充轨道的颜色。 */
    track_fill: oreui_colors::PRIMARY,
    /** 滑块表面的颜色。 */
    thumb: oreui_colors::DISABLED_FACE,
    /** 弱化文字的颜色。 */
    muted: oreui_colors::TEXT_MUTED,
    /** 常规边缘的颜色。 */
    border: oreui_colors::INK,
    /** 弱化边缘的颜色。 */
    border_muted: oreui_colors::DISABLED_EDGE,
    /** 主要操作的颜色。 */
    primary: oreui_colors::PRIMARY,
    /** 主要操作悬停时的颜色。 */
    primary_hover: oreui_colors::PRIMARY_HOVER,
    /** 主要操作按下时的颜色。 */
    primary_active: oreui_colors::PRIMARY_ACTIVE,
    /** 次要操作的颜色。 */
    secondary: oreui_colors::DISABLED_FACE,
    /** 次要操作悬停时的颜色。 */
    secondary_hover: oreui_colors::DISABLED_SHADOW,
    /** 次要操作按下时的颜色。 */
    secondary_active: oreui_colors::DISABLED_SHADOW,
    /** 错误与危险操作的颜色。 */
    error: oreui_colors::ERROR,
    /** 危险操作悬停时的颜色。 */
    error_hover: 0xffc02d2d,
    /** 危险操作按下时的颜色。 */
    error_active: oreui_colors::ERROR_ACTIVE,
    /** 警告的颜色。 */
    warning: 0xffffe866,
    /** 信息提示的颜色。 */
    info: 0xff2e6be5,
    /** 成功提示的颜色。 */
    success: oreui_colors::PRIMARY,
    /** 主要操作的文字与图标的颜色。 */
    on_primary: 0xffffffff,
    /** 次要操作的文字与图标的颜色。 */
    on_secondary: oreui_colors::INK,
    /** 警告背景上的文字与图标的颜色。 */
    on_warning: oreui_colors::INK,
    /** 阴影的颜色。 */
    shadow: 0xff000000,
    /** 模态遮罩的颜色。 */
    scrim: 0xb3000000,
}

/** 设置子树的主题颜色和名称。 */
#[derive(Default)]
pub struct OreUiTheme {
    /** 供查找或显示使用的名称。 */
    name: Option<Binding<String>>,
    /** 当前使用的配色。 */
    colors: Option<Binding<MinecraftThemeColors>>,
    /** 负责构建内部内容的声明。 */
    content: Option<crate::NodeContent>,
}

impl OreUiTheme {
    /** 创建Ore UI 主题。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 标明当前主题的名称。 */
    pub fn name(mut self, name: impl Into<Binding<String>>) -> Self {
        self.name = Some(name.into());
        self
    }

    /** 局部覆盖主题颜色，未指定的角色继承外层值。 */
    pub fn colors(mut self, colors: impl Into<Binding<MinecraftThemeColors>>) -> Self {
        self.colors = Some(colors.into());
        self
    }

    /** 用普通组合函数声明内部内容。 */
    pub fn content(mut self, content: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(content));
        self
    }
}

impl Component for OreUiTheme {
    /** 将Ore UI 主题的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let mut theme = context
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
        let theme = Rc::new(theme);
        let children = minecraftui_runtime::Composition::within(theme.clone(), || {
            self.content
                .as_ref()
                .map_or_else(Vec::new, |compose| compose())
        });
        let scope = Node::column("theme", Layout::default(), 0.0, children).with_context(theme);
        Element::new(Rect::new(0.0)).with_children(0.0, vec![scope])
    }
}
