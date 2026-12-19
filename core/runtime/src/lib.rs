//! 声明式界面的运行时和公共交互契约。

mod alignment;
mod animation;
mod border;
mod component;
mod element;
mod elements;
mod floating;
mod layout;
mod length;
mod mounted_controls;
mod reactive;
mod scene;
mod text;
mod widget;

pub use alignment::{CrossAxisAlignment, MainAxisAlignment};
pub use border::{BorderCollapse, BorderEdges, BorderFrame};
pub use component::{Component, ComponentContext};
pub use element::{
    Activation, Element, ElementExt, RangeInput, ScrollInput, SemanticRole, TextInput,
};
pub use elements::{Label, Rect, RectFrame};
pub use floating::{Floating, FloatingAlign, FloatingPosition, FloatingSide};
pub use layout::{Insets, Layout, Node};
pub use length::Length;
pub use reactive::{Binding, FrameObserver, Signal};
pub use scene::{Scene, SemanticNode};
pub use text::{LabelAlign, TextMeasurement, TextMetrics};
pub use widget::{
    Bounds, Column, Command, Control, FormattedTextRun, FormattedTextStyle, InputSource, Key,
    PixelTexture, Pointer, Sound, TexturedQuad, ValueChange, VisualState,
};
