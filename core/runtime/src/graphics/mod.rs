/*! 与 Minecraft 控件样式解耦的基础绘制元素。 */

/** 挂载图元只保留最近一次有效的绘制结果。命中时仍把信号依赖交给外层帧。 */
pub(crate) mod cache;
/** 图形资源及独立于绘制后端的命令序列。 */
mod command;
/** 绘制和命中共用的逻辑坐标边界。 */
mod geometry;
pub use cache::PaintStats;
pub use command::{
    Command, FormattedTextRun, FormattedTextStyle, PixelTexture, RasterImage, TexturedQuad,
    VisualState,
};
pub use geometry::Bounds;

/** 描述文本标签的样式和测量信息。 */
mod label;
/** 提供矩形绘制命令和几何计算。 */
mod rect;

pub use label::Label;
pub use rect::{Rect, RectFrame};
