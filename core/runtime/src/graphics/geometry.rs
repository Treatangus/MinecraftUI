/*! 绘制和命中共用的逻辑坐标边界。 */
/** 控件位置与尺寸，单位为逻辑像素。 */
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bounds {
    /** 左边界在当前坐标系中的位置。 */
    pub x: f32,
    /** 上边界在当前坐标系中的位置。 */
    pub y: f32,
    /** 沿水平方向的跨度。 */
    pub width: f32,
    /** 沿垂直方向的跨度。 */
    pub height: f32,
}
impl Bounds {
    /** 检查点是否位于有效矩形内。 */
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    /** 计算两个矩形共同覆盖的区域。 */
    pub(crate) fn intersect(self, other: Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        Self {
            x,
            y,
            width: ((self.x + self.width).min(other.x + other.width) - x).max(0.0),
            height: ((self.y + self.height).min(other.y + other.height) - y).max(0.0),
        }
    }

    /** 判断矩形是否没有可用面积。 */
    pub(crate) fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}
