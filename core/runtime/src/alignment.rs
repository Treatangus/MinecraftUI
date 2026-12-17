//! 行和列共用的主轴分布与交叉轴对齐。

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MainAxisAlignment {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

impl MainAxisAlignment {
    /// 返回首项偏移与附加间距，保留调用方指定的最小 gap。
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CrossAxisAlignment {
    #[default]
    Start,
    Center,
    End,
    Stretch,
}

impl CrossAxisAlignment {
    pub(crate) fn offset(self, free: f32) -> f32 {
        match self {
            Self::Start | Self::Stretch => 0.0,
            Self::Center => free.max(0.0) * 0.5,
            Self::End => free.max(0.0),
        }
    }
}
