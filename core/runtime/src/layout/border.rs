/*! OreUI 标准外框的边线选择和相邻边合并策略。 */

use std::ops::{BitAnd, BitOr, Not};

use crate::Insets;

/** 相邻框体的合并方式。只合并紧贴、同色且能完整覆盖的标准外框。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BorderCollapse {
    /** 布局类控件自动共享边线，交互轮廓保持独立。 */
    #[default]
    Auto,
    /** 保留各自的外框，适合需要独立强调的区域。 */
    Separate,
    /** 允许主动加入合并的交互框体与相邻区域共用边线。 */
    Collapse,
}

/** 可用 `|` 组合的外框边，默认保留控件声明的全部边线。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BorderEdges(/** 按左、上、右、下排列的边线位掩码。 */ u8);

impl BorderEdges {
    /** 不绘制任何边线。 */
    pub const NONE: Self = Self(0);
    /** 仅左边线。 */
    pub const LEFT: Self = Self(1);
    /** 仅上边线。 */
    pub const TOP: Self = Self(2);
    /** 仅右边线。 */
    pub const RIGHT: Self = Self(4);
    /** 仅下边线。 */
    pub const BOTTOM: Self = Self(8);
    /** 水平方向两端，即左边和右边。 */
    pub const HORIZONTAL: Self = Self(Self::LEFT.0 | Self::RIGHT.0);
    /** 垂直方向两端，即上边和下边。 */
    pub const VERTICAL: Self = Self(Self::TOP.0 | Self::BOTTOM.0);
    /** 同时选择四条边线。 */
    pub const ALL: Self = Self(Self::HORIZONTAL.0 | Self::VERTICAL.0);

    /** 检查选择中是否包含给定的全部边线。 */
    pub const fn contains(self, edges: Self) -> bool {
        self.0 & edges.0 == edges.0
    }

    /** 从当前边框中移除指定的边，可用 `|` 一次指定多个方向。 */
    #[must_use]
    pub const fn without(self, edges: Self) -> Self {
        Self(self.0 & !edges.0)
    }

    /** 仅在保留的边上为指定线宽留出空间。 */
    pub fn insets(self, width: f32) -> Insets {
        let edge = |side| if self.contains(side) { width } else { 0.0 };
        Insets::new(
            edge(Self::LEFT),
            edge(Self::TOP),
            edge(Self::RIGHT),
            edge(Self::BOTTOM),
        )
    }
}

impl Default for BorderEdges {
    /** 默认保留四边。 */
    fn default() -> Self {
        Self::ALL
    }
}

impl BitOr for BorderEdges {
    /** 两组边线合并后的集合。 */
    type Output = Self;

    /** 合并两组选中的边线。 */
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitAnd for BorderEdges {
    /** 两组边线共有的边。 */
    type Output = Self;

    /** 保留两组共同选择的边线。 */
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

impl Not for BorderEdges {
    /** 四条可用边中尚未选中的部分。 */
    type Output = Self;

    /** 反选四条可用边线。 */
    fn not(self) -> Self {
        Self::ALL.without(self)
    }
}

/** 元素向布局器声明的外框。矩阵高光和阴影不参与合并。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BorderFrame {
    /** 参与边线合并比较的 ARGB 颜色。 */
    pub(crate) color: u32,
    /** 控件允许绘制的边线。 */
    pub(crate) edges: BorderEdges,
    /** 仅显式开启合并时才共享边线。 */
    pub(crate) explicit_only: bool,
    /** 在用户内边距之外预留边线厚度。 */
    pub(crate) add_insets: bool,
}

impl BorderFrame {
    /** 布局与绘制统一使用逻辑像素，缩放交给渲染器。 */
    pub const WIDTH: f32 = 2.0;

    /** 按颜色和可用边线声明一个允许自动合并的外框。 */
    pub const fn new(color: u32, edges: BorderEdges) -> Self {
        Self {
            color,
            edges,
            explicit_only: false,
            add_insets: false,
        }
    }

    /** 只有显式指定 `Collapse` 时才允许合并此元素。 */
    pub const fn explicit(mut self) -> Self {
        self.explicit_only = true;
        self
    }

    /** 在用户内边距之外，按实际保留的边线为内容留出空间。 */
    pub const fn with_insets(mut self) -> Self {
        self.add_insets = true;
        self
    }
}
