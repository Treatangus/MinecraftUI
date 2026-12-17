//! 声明式尺寸。百分比以父容器去除内边距后的可用尺寸为基准。

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Length {
    #[default]
    Auto,
    Fill,
    Px(f32),
    Percent(f32),
}

impl From<f32> for Length {
    fn from(pixels: f32) -> Self {
        Self::Px(pixels)
    }
}

impl Length {
    pub(crate) fn resolve(self, available: f32) -> Option<f32> {
        match self {
            Self::Px(px) if px.is_finite() => Some(px.max(0.0)),
            Self::Percent(percent) if percent.is_finite() => {
                Some(available * (percent.clamp(0.0, 100.0) / 100.0))
            }
            _ => None,
        }
    }
}
