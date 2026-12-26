/*! 声明式界面的运行时和公共交互契约。 */

mod alignment;
mod animation;
mod border;
mod component;
mod dispatcher;
pub use dispatcher::{Delivery, Dispatcher, Reply, Requests, WindowWake};
mod composition;
pub use composition::Composition;
mod editing;
pub use editing::{
    Clipboard, ClipboardAction, EditBuffer, EditCommand, EditingText, KeyboardType, TextInputState,
    TextUnit, grapheme_floor, surrounding_range, utf16_to_byte, wrap_text,
};
pub use unicode_segmentation::UnicodeSegmentation;
mod element;
mod elements;
mod floating;
mod focus;
pub use focus::FocusRequester;
mod frame;
pub use frame::{FrameReport, FrameSchedule, FrameStatus};
mod gestures;
pub use gestures::{ActivationEvent, ActivationKind, GestureHandlers};
mod layout;
mod lazy;
pub use lazy::{
    ItemWindow, LazyColumn, LazyList, LazyRow, ScrollAnchor, ScrollController, VirtualItems,
};
mod length;
mod motion;
pub use motion::{AnimatedValue, Easing, MotionSpec, PropertyMotion};
mod mounted_controls;
mod navigation;
pub use mounted_controls::LayoutStats;
pub use navigation::Navigator;
mod paragraph;
pub use paragraph::{ClusterBox, FontFamily, LineBox, ParagraphMetrics, TextBlock, TextSpan};
mod paint_cache;
pub use paint_cache::PaintStats;
mod preferences;
pub use preferences::{
    Decoration, HitTest, InteractionSettings, LayoutDirection, NodeOptions, Visibility,
};
mod reactive;
mod scene;
mod snapshot;
pub use snapshot::{Saveable, UiSnapshot, UiState};
mod text;
mod widget;

pub use alignment::{CrossAxisAlignment, MainAxisAlignment};
pub use border::{BorderCollapse, BorderEdges, BorderFrame};
pub use component::{Component, ComponentContext};
pub use element::{
    Activation, Element, ElementExt, RangeInput, ScrollInput, SemanticRole, TextInput,
};
pub use elements::{Label, Rect, RectFrame};
pub use floating::{Floating, FloatingAlign, FloatingPosition, FloatingSide, LayerController};
#[cfg(feature = "inspector")]
pub use layout::inspect::{InspectNode, Inspection, UpdateReason};
pub use layout::{Insets, Layout, Node};
pub use length::Length;
pub use reactive::{Binding, FrameObserver, Memo, Signal};
pub use scene::{Scene, SemanticNode};
pub use text::{FontWeight, LabelAlign, TextMeasurement, TextMetrics, TextOverflow};
pub use widget::{
    Bounds, Column, Command, Control, FormattedTextRun, FormattedTextStyle, InputSource, Key,
    PixelTexture, Pointer, Sound, TexturedQuad, ValueChange, VisualState,
};

pub use widget::RasterImage;
