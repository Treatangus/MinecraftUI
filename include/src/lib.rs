/*! MinecraftUI 的公开入口。普通应用可以直接导入 `minecraftui::prelude::*`。 */

/** 维护窗口生命周期和应用级输入、资源与渲染状态。 */
mod application;
#[cfg(feature = "platform")]
/** 当前编译目标可用的原生宿主。 */
pub mod platform;
/** 常用的界面声明、状态和布局类型。 */
pub mod prelude;
#[cfg(all(feature = "platform", target_os = "android"))]
pub use android::{AndroidHost, key_from_code, pointer_from_action};
pub use application::Application;
#[cfg(all(feature = "platform", target_os = "android"))]
pub use platform::android;
#[cfg(all(
    feature = "platform",
    any(windows, target_os = "linux", target_os = "macos")
))]
pub use platform::desktop::system_language;

pub use minecraftui_components as components;
pub use minecraftui_i18n as i18n;
#[cfg(feature = "skia")]
pub use minecraftui_renderer as renderer;
pub use minecraftui_runtime as runtime;

pub use minecraftui_components::*;
#[cfg(feature = "skia")]
pub use minecraftui_renderer::{
    FrameUpdate, GpuError, MAX_FRAME_BYTES, MCUI_ICON_LICENSE, NOTO_LICENSE, PresentationMode,
    RenderCacheBudget, RenderCacheStats, RenderError, RenderMode, RenderPath, RenderReport,
    Renderer, RetainedFrame, text_metrics,
};
pub use minecraftui_runtime::{
    Activation, ActivationEvent, ActivationKind, Binding, BorderCollapse, BorderEdges, BorderFrame,
    Bounds, Clipboard, ClipboardAction, ClusterBox, Column, Command, Component, ComponentContext,
    Control, CrossAxisAlignment, Dispatcher, Easing, EditBuffer, EditCommand, EditingText, Element,
    ElementExt, Floating, FloatingAlign, FloatingPosition, FloatingSide, FocusRequester,
    FontFamily, FontWeight, FrameObserver, FrameReport, FrameSchedule, FrameStatus, HitTest,
    InputSource, Insets, InteractionSettings, Key, KeyboardType, Label, LabelAlign,
    LayerController, Layout, LayoutDirection, LayoutStats, LazyColumn, LazyRow, Length, LineBox,
    MainAxisAlignment, Memo, MotionSpec, Navigator, Node, PaintStats, ParagraphMetrics, Pointer,
    RangeInput, Rect, RectFrame, Reply, Requests, Saveable, Scene, ScrollAnchor, ScrollController,
    ScrollInput, SemanticNode, SemanticRole, Signal, Sound, TextBlock, TextInput, TextInputState,
    TextMeasurement, TextMetrics, TextOverflow, TextSpan, TextUnit, UiSnapshot, UiState,
    ValueChange, Visibility, VisualState, WindowWake,
};
#[cfg(feature = "inspector")]
pub use minecraftui_runtime::{InspectNode, Inspection, UpdateReason};

pub use minecraftui_i18n::{Catalog, LanguageTag, Locale, Plural};
