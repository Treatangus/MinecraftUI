/*! 行和列共用的主轴分布与交叉轴对齐。 */

/** 行或列扣除子项和最小间距后，沿主轴分配剩余空间的方式。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MainAxisAlignment {
    /** 从轴的起点排列。 */
    #[default]
    Start,
    /** 将剩余空间均分在两端。 */
    Center,
    /** 将剩余空间留在起点一侧。 */
    End,
    /** 把剩余空间均分在相邻项之间，单项靠起点。 */
    SpaceBetween,
    /** 两端各留相邻项额外间距的一半。 */
    SpaceAround,
    /** 两端和相邻项获得相同的额外间距。 */
    SpaceEvenly,
}

impl MainAxisAlignment {
    /** 返回首项偏移与附加间距，保留调用方指定的最小 gap。 */
    pub(crate) fn spacing(self, free: f32, count: usize) -> (f32, f32) {
        let free = free.max(0.0);
        let n = count.max(1) as f32;
        match self {
            Self::Start => (0.0, 0.0),
            Self::Center => (free * 0.5, 0.0),
            Self::End => (free, 0.0),
            Self::SpaceBetween if count > 1 => (0.0, free / (n - 1.0)),
            Self::SpaceBetween => (0.0, 0.0),
            Self::SpaceAround => (free / (2.0 * n), free / n),
            Self::SpaceEvenly => (free / (n + 1.0), free / (n + 1.0)),
        }
    }
}

/** 控制子项在垂直于排列方向的轴上的位置和拉伸方式。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CrossAxisAlignment {
    /** 从轴的起点排列。 */
    #[default]
    Start,
    /** 将剩余空间均分在两端。 */
    Center,
    /** 将剩余空间留在起点一侧。 */
    End,
    /** 允许子项尺寸延伸到交叉轴的可用边界。 */
    Stretch,
}

impl CrossAxisAlignment {
    /** 根据非负剩余空间计算距交叉轴起点的距离。 */
    pub(crate) fn offset(self, free: f32) -> f32 {
        match self {
            Self::Start | Self::Stretch => 0.0,
            Self::Center => free.max(0.0) * 0.5,
            Self::End => free.max(0.0),
        }
    }
}
