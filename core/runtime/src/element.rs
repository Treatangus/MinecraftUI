//! 基础图元的布局、绘制与交互声明。

use crate::{
    Binding, Bounds, Command, Control, InputSource, Insets, Key, Node, Pointer, Sound, VisualState,
};

/// 基础图元向布局提供固有尺寸，并生成与平台无关的绘制命令。
pub trait ElementExt: 'static {
    /// 声明与元素边界重合的标准外框，由布局器决定保留哪些边。
    fn border_frame(&self) -> Option<crate::BorderFrame> {
        None
    }

    fn height(&self) -> f32;

    /// 允许文字等图元在知道可用宽度后计算换行高度。
    fn height_for_width(&self, _width: f32) -> f32 {
        self.height()
    }

    fn intrinsic_width(&self) -> Option<f32> {
        None
    }

    /// 列表行等可交互容器允许插槽内的控件单独获取焦点。
    fn allows_child_input(&self) -> bool {
        false
    }

    /// 返回显示子节点沿纵轴的绘制偏移。
    fn painted_child_offset(&self, _bounds: Bounds, _state: VisualState) -> f32 {
        0.0
    }

    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    );
}

/// 节点在界面中的交互语义。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SemanticRole {
    TextField,
    Slider,
    ScrollView,
    Group,
    Button,
    Checkbox,
    Radio,
    Switch,
    Backdrop,
    Option,
}

/// 由运行时派发的激活事件及其禁用状态。
pub struct Activation {
    pub(crate) role: SemanticRole,
    pub(crate) disabled: Binding<bool>,
    pub(crate) handler: Box<dyn FnMut(InputSource) -> Option<Sound>>,
}

impl Activation {
    /// 注册带语义的激活处理器。禁用时由运行时拦截输入。
    pub fn new(
        role: SemanticRole,
        disabled: Binding<bool>,
        handler: impl FnMut(InputSource) -> Option<Sound> + 'static,
    ) -> Self {
        Self {
            role,
            disabled,
            handler: Box::new(handler),
        }
    }

    /// 注册可由指针、Space 和 Enter 激活的按钮行为。
    pub fn button(
        disabled: Binding<bool>,
        handler: impl FnMut(InputSource) -> Option<Sound> + 'static,
    ) -> Self {
        Self::new(SemanticRole::Button, disabled, handler)
    }
}

/// 组件渲染返回的元素，包含图元、交互和可选的显示子树。
pub struct Element {
    pub(crate) accessibility_label: Option<Binding<String>>,
    pub(crate) accessibility_checked: Option<Binding<Option<bool>>>,
    pub(crate) primitive: Box<dyn ElementExt>,
    pub(crate) activation: Option<Activation>,
    pub(crate) animation: Option<Animation>,
    pub(crate) tracks_pointer: bool,
    pub(crate) range_input: Option<RangeInput>,
    pub(crate) scroll_input: Option<Box<dyn ScrollInput>>,
    pub(crate) text_input: Option<Box<dyn TextInput>>,
    pub(crate) escape: Option<Box<dyn FnMut() -> bool>>,
    pub(crate) children: Vec<Node>,
    pub(crate) gap: f32,
}

impl Element {
    pub fn new(primitive: impl ElementExt) -> Self {
        Self {
            primitive: Box::new(primitive),
            accessibility_label: None,
            accessibility_checked: None,
            activation: None,
            animation: None,
            tracks_pointer: false,
            range_input: None,
            scroll_input: None,
            text_input: None,
            escape: None,
            children: Vec::new(),
            gap: 0.0,
        }
    }

    /// 组件提供的默认可访问名称。应用可以在节点上覆盖。
    pub fn with_accessibility_label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// 从控件的真实值读取选中状态。复选框以 None 表示部分选中。
    pub fn with_accessibility_checked(mut self, checked: impl Into<Binding<Option<bool>>>) -> Self {
        self.accessibility_checked = Some(checked.into());
        self
    }

    /// 让根元素接收激活事件。显示子节点依然使用根元素的输入范围。
    pub fn with_activation(mut self, activation: Activation) -> Self {
        self.activation = Some(activation);
        self
    }

    /// 以场景单调时钟推进动画。回调返回是否仍需要下一帧。
    pub fn with_animation(self, mut advance: impl FnMut(u64) -> bool + 'static) -> Self {
        self.with_timed_animation(move |now| advance(now).then_some(0))
    }

    /// 返回下次推进前的等待毫秒数。零表示下一帧，None 表示休眠到下一次输入或信号更新。
    pub fn with_timed_animation(
        mut self,
        advance: impl FnMut(u64) -> Option<u64> + 'static,
    ) -> Self {
        self.animation = Some(Box::new(advance));
        self
    }

    /// 在指针于同一节点内移动时刷新视觉状态。
    pub fn track_pointer(mut self) -> Self {
        self.tracks_pointer = true;
        self
    }

    /// 为可调整图元注册数值输入。
    pub fn with_range_input(mut self, input: RangeInput) -> Self {
        self.range_input = Some(input);
        self
    }

    /// 注册独立视口的裁剪、滚动和键盘导航能力。
    pub fn with_scroll_input(mut self, input: impl ScrollInput) -> Self {
        self.scroll_input = Some(Box::new(input));
        self
    }

    /// 注册文字提交、编辑键、光标定位和焦点通知。
    pub fn with_text_input(mut self, input: impl TextInput) -> Self {
        self.text_input = Some(Box::new(input));
        self
    }

    /// 注册置顶元素的 Escape 处理器。
    pub fn on_escape(mut self, escape: impl FnMut() -> bool + 'static) -> Self {
        self.escape = Some(Box::new(escape));
        self
    }

    /// 以逻辑像素间距纵向摆放显示子节点。
    pub fn with_children(mut self, gap: f32, children: Vec<Node>) -> Self {
        self.gap = gap;
        self.children = children;
        self
    }
}

type Animation = Box<dyn FnMut(u64) -> Option<u64>>;
type RangePointer = Box<dyn FnMut(Bounds, Pointer, u64) -> (bool, Option<Sound>)>;

/// 指针拖动和方向键调整共享的数值输入能力。
pub struct RangeInput {
    disabled: Binding<bool>,
    captures_pointer: bool,
    pointer: RangePointer,
    key: Box<dyn FnMut(Key) -> bool>,
    sound: Option<Sound>,
}

impl RangeInput {
    /// 指针处理器接收扣除内边距后的边界，并返回是否处理及提示音。
    pub fn new(
        disabled: Binding<bool>,
        captures_pointer: bool,
        pointer: impl FnMut(Bounds, Pointer, u64) -> (bool, Option<Sound>) + 'static,
        key: impl FnMut(Key) -> bool + 'static,
        sound: Option<Sound>,
    ) -> Self {
        Self {
            disabled,
            captures_pointer,
            pointer: Box::new(pointer),
            key: Box::new(key),
            sound,
        }
    }
}

/// 可滚动元素在布局阶段提供子视口，在输入阶段更新滚动距离。
pub trait ScrollInput: 'static {
    fn reserved_width(&self, _width: f32, _padding: Option<Insets>) -> f32 {
        0.0
    }
    fn disabled(&self) -> bool;
    fn focusable(&self) -> bool;
    fn hit(&self, bounds: Bounds, x: f32, y: f32) -> bool;
    /// 覆盖式滑块在子控件上方接收指针，隐藏后将命中交还内容。
    fn hit_overlay(&self, _x: f32, _y: f32) -> bool {
        false
    }
    /// 在内容的裁剪和滚动变换恢复后绘制前景。
    fn paint_overlay(&self, _out: &mut Vec<Command>) {}
    fn hover(&mut self, _x: f32, _y: f32) {}
    fn child_viewport(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        content_height: f32,
    ) -> Option<(Bounds, f32)>;
    fn scrolls_children(&self) -> bool;
    fn reveal(&mut self, viewport: Bounds, child: Bounds) -> bool;
    fn scroll(&mut self, delta: f32) -> bool;
    fn key(&mut self, key: Key) -> bool;
    fn pointer(&mut self, bounds: Bounds, padding: Option<Insets>, pointer: Pointer) -> bool;
    /// 动量滚动使用宿主提供的单调指针时间。
    fn pointer_at(
        &mut self,
        bounds: Bounds,
        padding: Option<Insets>,
        pointer: Pointer,
        _now: u64,
    ) -> bool {
        self.pointer(bounds, padding, pointer)
    }
    fn stop_inertia(&mut self) {}
    fn cancel(&mut self);
}

/// 编辑元素处理宿主提交的文字和已转换为逻辑坐标的指针操作。
pub trait TextInput: 'static {
    fn disabled(&self) -> bool;
    fn accepts_text(&self) -> bool;
    fn multiline(&self) -> bool;
    fn text(&mut self, text: &str) -> bool;
    fn key(&mut self, key: Key) -> bool;
    fn focus_changed(&mut self, focused: bool);
    fn place_cursor(&mut self, bounds: Bounds, padding: Option<Insets>, x: f32, y: f32);
    /// 推进光标动画，返回下一次变化前的毫秒数。
    fn advance_caret(&mut self, _now: u64) -> Option<u64> {
        None
    }
}

// 在迁移期复用场景的稳定槽位，图元和激活处理各自只实现所需能力。
pub(crate) struct MountedElement {
    pub(crate) accessibility_label: Option<Binding<String>>,
    pub(crate) accessibility_checked: Option<Binding<Option<bool>>>,
    pub(crate) primitive: Box<dyn ElementExt>,
    pub(crate) activation: Option<Activation>,
    pub(crate) animation: Option<Animation>,
    pub(crate) tracks_pointer: bool,
    pub(crate) range_input: Option<RangeInput>,
    pub(crate) scroll_input: Option<Box<dyn ScrollInput>>,
    pub(crate) text_input: Option<Box<dyn TextInput>>,
    pub(crate) escape: Option<Box<dyn FnMut() -> bool>>,
    pub(crate) pointer_sound: Option<Sound>,
}

impl Control for MountedElement {
    fn border_frame(&self) -> Option<crate::BorderFrame> {
        self.primitive.border_frame()
    }

    fn semantic_role(&self) -> Option<SemanticRole> {
        if self.text_input.is_some() {
            Some(SemanticRole::TextField)
        } else if self.range_input.is_some() {
            Some(SemanticRole::Slider)
        } else if self.scroll_input.is_some() {
            Some(SemanticRole::ScrollView)
        } else {
            self.activation.as_ref().map(|event| event.role)
        }
    }

    fn accessibility_label(&self) -> Option<String> {
        self.accessibility_label.as_ref().map(Binding::get)
    }

    fn accessibility_checked(&self) -> Option<bool> {
        self.accessibility_checked.as_ref().and_then(Binding::get)
    }

    fn update_from(&mut self, next: &mut dyn Control) -> bool {
        let Some(next) = next.as_any_mut().downcast_mut::<Self>() else {
            return false;
        };
        std::mem::swap(self, next);
        true
    }

    fn height(&self) -> f32 {
        self.primitive.height()
    }

    fn height_for_width(&self, width: f32) -> f32 {
        self.primitive.height_for_width(width)
    }

    fn intrinsic_width(&self) -> Option<f32> {
        self.primitive.intrinsic_width()
    }

    fn allows_child_input(&self) -> bool {
        self.primitive.allows_child_input()
    }

    fn reserved_width(&self, width: f32, padding: Option<Insets>) -> f32 {
        self.scroll_input
            .as_ref()
            .map_or(0.0, |input| input.reserved_width(width, padding))
    }

    fn painted_child_offset(&self, bounds: Bounds, state: VisualState) -> f32 {
        self.primitive.painted_child_offset(bounds, state)
    }

    fn focusable(&self) -> bool {
        self.text_input.is_some()
            || self.range_input.is_some()
            || self
                .scroll_input
                .as_ref()
                .is_some_and(|input| input.focusable())
            || self.activation.as_ref().is_some_and(|event| {
                matches!(
                    event.role,
                    SemanticRole::Button
                        | SemanticRole::Checkbox
                        | SemanticRole::Radio
                        | SemanticRole::Switch
                )
            })
    }

    fn disabled(&self) -> bool {
        self.range_input
            .as_ref()
            .is_some_and(|event| event.disabled.get())
            || self
                .activation
                .as_ref()
                .is_some_and(|event| event.disabled.get())
            || self
                .scroll_input
                .as_ref()
                .is_some_and(|input| input.disabled())
            || self
                .text_input
                .as_ref()
                .is_some_and(|input| input.disabled())
    }

    fn tracks_pointer(&self) -> bool {
        self.tracks_pointer
    }

    fn pointer_hover(&mut self, x: f32, y: f32) {
        if let Some(input) = &mut self.scroll_input {
            input.hover(x, y);
        }
    }

    fn pointer_target(&self) -> bool {
        self.activation.is_some() || self.focusable()
    }

    fn keeps_pointer_focus(&self) -> bool {
        self.activation
            .as_ref()
            .is_some_and(|event| event.role == SemanticRole::Option)
    }

    fn keyboard_pressable(&self) -> bool {
        self.activation.is_some()
    }

    fn captures_pointer(&self) -> bool {
        self.scroll_input.is_some()
            || self
                .range_input
                .as_ref()
                .is_some_and(|input| input.captures_pointer)
    }

    fn adjust_pointer(&mut self, bounds: Bounds, pointer: Pointer, time: u64) -> bool {
        if let Some(input) = &mut self.scroll_input {
            return input.pointer_at(bounds, None, pointer, time);
        }
        let Some(input) = &mut self.range_input else {
            return false;
        };
        let (changed, sound) = (input.pointer)(bounds, pointer, time);
        self.pointer_sound = sound;
        changed
    }

    fn adjust_pointer_with_padding(
        &mut self,
        bounds: Bounds,
        padding: Insets,
        pointer: Pointer,
        time: u64,
    ) -> bool {
        if let Some(input) = &mut self.scroll_input {
            return input.pointer_at(bounds, Some(padding), pointer, time);
        }
        self.adjust_pointer(padding.apply(bounds), pointer, time)
    }

    fn take_pointer_sound(&mut self) -> Option<Sound> {
        self.pointer_sound.take()
    }

    fn adjust(&mut self, key: Key) -> bool {
        self.range_input
            .as_mut()
            .is_some_and(|input| (input.key)(key))
    }

    fn adjustment_sound(&self) -> Option<Sound> {
        self.range_input.as_ref().and_then(|input| input.sound)
    }

    fn hit_test(&self, bounds: Bounds, x: f32, y: f32) -> bool {
        self.scroll_input
            .as_ref()
            .map_or_else(|| bounds.contains(x, y), |input| input.hit(bounds, x, y))
    }

    fn scroll_input(&self) -> Option<&dyn ScrollInput> {
        self.scroll_input.as_deref()
    }

    fn scrolls_children(&self) -> bool {
        self.scroll_input
            .as_ref()
            .is_some_and(|input| input.scrolls_children())
    }

    fn scroll_content(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        content_height: f32,
    ) -> Option<(Bounds, f32)> {
        self.scroll_input
            .as_ref()?
            .child_viewport(bounds, padding, content_height)
    }

    fn scroll_to_reveal(&mut self, viewport: Bounds, child: Bounds) -> bool {
        self.scroll_input
            .as_mut()
            .is_some_and(|input| input.reveal(viewport, child))
    }

    fn focus_changed(&mut self, focused: bool) {
        if let Some(input) = &mut self.text_input {
            input.focus_changed(focused);
        }
        if !focused && let Some(input) = &mut self.scroll_input {
            input.cancel();
        }
    }

    fn accepts_text(&self) -> bool {
        self.text_input
            .as_ref()
            .is_some_and(|input| input.accepts_text())
    }

    fn input_text(&mut self, text: &str) -> bool {
        self.text_input
            .as_mut()
            .is_some_and(|input| input.text(text))
    }

    fn advance_caret(&mut self, now: u64) -> Option<u64> {
        self.text_input.as_mut()?.advance_caret(now)
    }

    fn text_multiline(&self) -> bool {
        self.text_input
            .as_ref()
            .is_some_and(|input| input.multiline())
    }

    fn scroll(&mut self, delta: f32) -> bool {
        self.scroll_input
            .as_mut()
            .is_some_and(|input| input.scroll(delta))
    }

    fn stop_scroll_inertia(&mut self) {
        if let Some(input) = &mut self.scroll_input {
            input.stop_inertia();
        }
    }

    fn handle_key(&mut self, key: Key) -> bool {
        self.text_input.as_mut().is_some_and(|input| input.key(key))
            || self
                .scroll_input
                .as_mut()
                .is_some_and(|input| input.key(key))
    }

    fn has_escape_handler(&self) -> bool {
        self.escape.is_some()
    }

    fn escape(&mut self) -> bool {
        self.escape.as_mut().is_some_and(|handler| handler())
    }

    fn activate_from(&mut self, source: InputSource) -> Option<Sound> {
        let event = self.activation.as_mut()?;
        if event.disabled.get() {
            return None;
        }
        (event.handler)(source)
    }

    fn activate_pointer(&mut self, bounds: Bounds, x: f32, y: f32) -> Option<Sound> {
        if let Some(input) = &mut self.text_input {
            input.place_cursor(bounds, None, x, y);
            return None;
        }
        self.activate_from(InputSource::Pointer)
    }

    fn activate_pointer_with_padding(
        &mut self,
        bounds: Bounds,
        padding: Insets,
        x: f32,
        y: f32,
    ) -> Option<Sound> {
        if let Some(input) = &mut self.text_input {
            input.place_cursor(bounds, Some(padding), x, y);
            return None;
        }
        self.activate_from(InputSource::Pointer)
    }

    fn paint(&self, bounds: Bounds, state: VisualState, out: &mut Vec<Command>) {
        self.primitive.paint(bounds, None, state, out);
    }

    fn paint_with_padding(
        &self,
        bounds: Bounds,
        padding: Insets,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        self.primitive.paint(bounds, Some(padding), state, out);
    }

    fn has_animation(&self) -> bool {
        self.animation.is_some()
    }

    fn advance_animation(&mut self, now_ms: u64) -> Option<u64> {
        self.animation.as_mut().and_then(|advance| advance(now_ms))
    }
}
