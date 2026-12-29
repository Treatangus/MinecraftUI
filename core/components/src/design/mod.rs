/*! Ore 设计语义、密度与外框。 */
use crate::MinecraftTheme;
use minecraftui_runtime::ComponentContext;

/** Ore UI 控件共用的 ARGB 颜色。 */
pub(crate) mod colors;
/** Ore UI 控件共用的逻辑像素尺寸。 */
pub(crate) mod geometry;
/** Ore UI 的矩阵绘制、配色和无状态辅助函数。 */
pub(crate) mod paint;
/** 在保留 Ore UI 预设的基础上局部覆盖配色。 */
pub(crate) mod theme;
/** 影响控件高度、留白和间距的密度级别。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Density {
    /** 使用较小的占位和留白。 */
    Compact,
    /** 使用标准尺寸。 */
    #[default]
    Standard,
    /** 增加留白。 */
    Comfortable,
}

impl Density {
    /** 按显式配置、继承密度、默认值的顺序解析密度。 */
    pub fn resolve(context: &ComponentContext<'_>, explicit: Option<Self>, fallback: Self) -> Self {
        explicit
            .or_else(|| context.inherited::<Self>().as_deref().copied())
            .unwrap_or(fallback)
    }
}

/** 定义控件外框的继承和覆盖规则。 */
pub mod frame;
pub use frame::FrameMode;
/** 多个控件共用的区域度量与交互表面。 */
pub(crate) mod composite;

/** 可随当前主题变化的颜色角色。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeColor {
    /** 主操作配色。 */
    Primary,
    /** 次要操作配色。 */
    Secondary,
    /** 页面背景色。 */
    Background,
    /** 内容表面色。 */
    Surface,
    /** 正文文字色。 */
    Text,
    /** 辅助文字色。 */
    TextSecondary,
    /** 控件边缘色。 */
    Border,
    /** 主色背景上使用的内容颜色。 */
    OnPrimary,
    /** 次色背景上使用的内容颜色。 */
    OnSecondary,
    /** 错误提示。 */
    Error,
    /** 成功提示。 */
    Success,
    /** 警告提示。 */
    Warning,
    /** 一般信息提示。 */
    Info,
}

/** 显式 ARGB 颜色或可继承的主题颜色。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    /** 指定包含透明度的固定颜色。 */
    Argb(/** 按透明度、红、绿、蓝依次排列的颜色分量。 */ u32),
    /** 使用当前主题的颜色角色。 */
    Theme(/** 在当前主题中查找的语义颜色。 */ ThemeColor),
}

impl Color {
    /** 从包含透明度的 ARGB 值创建颜色。 */
    pub const fn argb(value: u32) -> Self {
        Self::Argb(value)
    }
    /** 使用不透明的红、绿、蓝通道创建颜色。 */
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::rgba(r, g, b, 255)
    }
    /** 按红、绿、蓝和透明度通道创建颜色。 */
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self::Argb(u32::from_be_bytes([a, r, g, b]))
    }
    /** 从给定主题解析实际的 ARGB 颜色。 */
    pub fn resolve(self, theme: &MinecraftTheme) -> u32 {
        use ThemeColor::*;
        match self {
            Self::Argb(value) => value,
            Self::Theme(role) => match role {
                Primary => theme.primary,
                Secondary => theme.secondary,
                Background => theme.background,
                Surface => theme.surface,
                Text => theme.text,
                TextSecondary => theme.text_secondary,
                Border => theme.border,
                OnPrimary => theme.on_primary,
                OnSecondary => theme.on_secondary,
                Error => theme.error,
                Success => theme.success,
                Warning => theme.warning,
                Info => theme.info,
            },
        }
    }
}

impl From<u32> for Color {
    /** 将输入转换为 Color，保留原值的类型语义。 */
    fn from(value: u32) -> Self {
        Self::Argb(value)
    }
}
impl From<ThemeColor> for Color {
    /** 将输入转换为 Color，保留原值的类型语义。 */
    fn from(role: ThemeColor) -> Self {
        Self::Theme(role)
    }
}

/** Ore UI 使用的动效预设。计时和插值由通用运行时提供。 */
pub struct Motion;

impl Motion {
    /** 按钮反馈或短距离淡入淡出。 */
    pub const QUICK: minecraftui_runtime::MotionSpec =
        minecraftui_runtime::MotionSpec::new(100, minecraftui_runtime::Easing::EaseOut);
    /** 尺寸、展开和收起过渡。 */
    pub const EXPAND: minecraftui_runtime::MotionSpec =
        minecraftui_runtime::MotionSpec::new(180, minecraftui_runtime::Easing::Smooth);
}

/** Ore UI 的文本层级。设置后还可以单独指定字号、字重和颜色。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Typography {
    /** 页面主标题。 */
    Title,
    /** 当前分组标题。 */
    Heading,
    /** 控件与正文的默认字号。 */
    #[default]
    Body,
    /** 说明和次级信息。 */
    Caption,
}
impl Typography {
    /** 解析排版预设的字号和文字属性。 */
    pub(crate) fn attributes(self) -> (f32, minecraftui_runtime::FontWeight, ThemeColor) {
        use minecraftui_runtime::FontWeight::{Bold, Normal};
        match self {
            Self::Title => (28., Bold, ThemeColor::Text),
            Self::Heading => (20., Bold, ThemeColor::Text),
            Self::Body => (17., Normal, ThemeColor::Text),
            Self::Caption => (14., Normal, ThemeColor::TextSecondary),
        }
    }
}
