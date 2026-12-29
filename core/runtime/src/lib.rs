/*! 声明式界面运行时。可独立挂载场景、处理输入和记录绘制命令。 */
/** 按控件实例跟踪动画依赖，只推进待启动或仍在运行的动画。 */
mod animation;
/** 组件声明与挂载实例的局部状态。 */
pub mod component;
/** 锚定浮层与视口浮层的摆放和事件。 */
mod floating;
/** 与 Minecraft 控件样式解耦的基础绘制元素。 */
pub mod graphics;
/** 设备输入、交互来源和操作反馈。 */
pub mod input;
/** 布局约束、节点声明和挂载树的共享状态。测量、摆放和绘制共用同一份几何数据。 */
pub mod layout;
/** 显式属性过渡。每个挂载实例持有自己的时间线，布局和输入共用同一采样。 */
pub mod motion;
/** 单窗口内的类型化页面栈。仅保留路由和显式保存的数据，页面内容随挂载创建。 */
mod navigation;
/** 跨节点传播交互、可见性、焦点和布局方向等配置。 */
mod preferences;
/** 单窗口场景。维护挂载实例、待办工作与共享交互偏好。 */
pub mod scene;
/** 按窗口分发的异步结果、响应式数据和可恢复状态。 */
pub mod state;
/** 供布局与渲染后端共享的单行文字度量。 */
pub mod text;

pub use component::*;
pub use floating::{Floating, FloatingAlign, FloatingPosition, FloatingSide, LayerController};
pub use graphics::*;
pub use input::*;
#[cfg(feature = "inspector")]
pub use layout::inspect::{InspectNode, Inspection, UpdateReason};
pub use layout::*;
pub use motion::{AnimatedValue, Easing, MotionSpec, PropertyMotion};
pub use navigation::Navigator;
pub use preferences::{
    Decoration, HitTest, InteractionSettings, LayoutDirection, NodeOptions, Visibility,
};
pub use scene::*;
pub use state::*;
pub use text::*;
pub use unicode_segmentation::UnicodeSegmentation;
