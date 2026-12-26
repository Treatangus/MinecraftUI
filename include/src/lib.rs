/*! MinecraftUI 的公开 Rust 控件、声明式构建器和响应式数据接口。 */

mod application;
#[cfg(all(
    feature = "platform",
    any(windows, target_os = "linux", target_os = "macos")
))]
mod desktop;
#[cfg(all(
    feature = "platform",
    any(windows, target_os = "linux", target_os = "macos")
))]
pub use desktop::system_language;
#[cfg(all(feature = "platform", target_os = "android"))]
pub mod android;
pub use application::Application;
#[cfg(all(feature = "platform", target_os = "android"))]
pub use minecraftui_backend_android::{AndroidHost, key_from_code, pointer_from_action};
pub use minecraftui_controls::*;
pub use minecraftui_core::{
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
pub use minecraftui_core::{InspectNode, Inspection, UpdateReason};
#[cfg(feature = "skia")]
pub use minecraftui_skia::{
    FrameUpdate, GpuError, MAX_FRAME_BYTES, MCUI_ICON_LICENSE, NOTO_LICENSE, RenderCacheBudget,
    RenderCacheStats, RenderError, RenderMode, RenderPath, RenderReport, Renderer, RetainedFrame,
    text_metrics,
};

/** 普通应用和自定义视图的常用导入。底层能力可通过 minecraftui 或独立的核心包使用。 */
pub mod prelude {
    pub use crate::{
        Application, AssetRegistry, Binding, Bounds, Component, ComponentContext,
        CrossAxisAlignment, Density, Element, FocusRequester, FontFamily, FrameMode, HitTest,
        InputSource, Insets, IntField, LayerController, Layout, LayoutDirection, Length,
        MainAxisAlignment, Memo, Message, MessageKey, MinecraftIcons, Modifier, Motion, Navigator,
        Node, Requests, Scene, ScrollAnchor, ScrollController, SemanticRole, Signal, TextSpan,
        Typography, Ui, UiSnapshot, UiState, ValueChange, Visibility, tr,
    };
    #[cfg(feature = "inspector")]
    pub use crate::{InspectNode, Inspection, Inspector, UpdateReason};
}
pub use minecraftui_i18n::{Catalog, LanguageTag, Locale, Plural};
