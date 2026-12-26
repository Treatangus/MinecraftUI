/*! 声明式尺寸。百分比以父容器去除内边距后的可用尺寸为基准。 */

/** 逻辑长度规则。百分比以父级扣除内边距后的可用尺寸为基准。 */
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Length {
    /** 由子内容的自然尺寸决定。 */
    #[default]
    Auto,
    /** 参与父级剩余空间的分配。 */
    Fill,
    /** 指定逻辑像素数。 */
    Px(/** 未应用设备缩放的逻辑像素。 */ f32),
    /** 指定可用空间的百分数，范围为零到一百。 */
    Percent(/** 以一百表示占满可用空间的百分数。 */ f32),
}

impl From<f32> for Length {
    /** 将裸数值解释为逻辑像素。 */
    fn from(pixels: f32) -> Self {
        Self::Px(pixels)
    }
}

impl Length {
    /** 解析有明确数值的长度，自动或填充规则交由布局器分配。 */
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
