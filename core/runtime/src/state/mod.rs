/*! 按窗口分发的异步结果、响应式数据和可恢复状态。 */
/** 按窗口分发异步结果。工作线程只持有弱投递权，不访问 UI 状态。 */
mod dispatcher;
/** 响应式信号、绑定求值和窗口帧依赖。 */
pub(crate) mod reactive;
/** 仅保存应用显式标记的轻量界面值。快照交给宿主，不读写磁盘。 */
pub(crate) mod snapshot;
pub use dispatcher::{Delivery, Dispatcher, Reply, Requests, WindowWake};
pub use reactive::{Binding, FrameObserver, Memo, Signal};
pub use snapshot::{Saveable, UiSnapshot, UiState};
