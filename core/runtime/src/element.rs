/*! 基础图元的布局、绘制与交互声明。 */

use crate::{
    Binding, Bounds, Command, Control, InputSource, Insets, Key, Node, Pointer, Sound, VisualState,
};

/** 基础图元向布局提供固有尺寸，并生成与平台无关的绘制命令。 */
pub trait ElementExt: 'static {
    /** 默认复用依赖、边界和视觉状态均未变化的命令。直接读取外部时钟等未追踪数据的图元应关闭复用。 */
    fn cache_paint(&self) -> bool {
        true
    }

    /** 声明与元素边界重合的标准外框，由布局器决定保留哪些边。 */
    fn border_frame(&self) -> Option<crate::BorderFrame> {
        None
    }

    /** 返回未受父级宽度约束时的自然高度。 */
    fn height(&self) -> f32;

    /** 允许文字等图元在知道可用宽度后计算换行高度。 */
    fn height_for_width(&self, _width: f32) -> f32 {
        self.height()
    }

    /** 返回内容首选宽度，无首选值时由父布局分配。 */
    fn intrinsic_width(&self) -> Option<f32> {
        None
    }

    /** 列表行等可交互容器允许插槽内的控件单独获取焦点。 */
    fn allows_child_input(&self) -> bool {
        false
    }

    /** 返回显示子节点沿纵轴的绘制偏移。 */
    fn painted_child_offset(&self, _bounds: Bounds, _state: VisualState) -> f32 {
        0.0
    }

    /** 在指定逻辑区域追加本控件的绘制命令。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    );
}

/** 节点在界面中的交互语义。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SemanticRole {
    /** 可编辑文字区域。 */
    TextField,
    /** 可连续或分步调节的值。 */
    Slider,
    /** 支持滚动和显示目标子项的视口。 */
    ScrollView,
    /** 共享语义描述的一组内容。 */
    Group,
    /** 执行操作的按钮。 */
    Button,
    /** 可选中或部分选中的复选框。 */
    Checkbox,
    /** 互斥选项中的一个。 */
    Radio,
    /** 即时生效的二态开关。 */
    Switch,
    /** 拦截背景操作的遮罩。 */
    Backdrop,
    /** 可选择的列表条目。 */
    Option,
}

/** 由运行时派发的激活事件及其禁用状态。 */
pub struct Activation {
    /** 向辅助功能报告的动作角色。 */
    pub(crate) role: SemanticRole,
    /** 为真时直接拒绝触发动作。 */
    pub(crate) disabled: Binding<bool>,
    /** 按住时是否继续触发同一操作。 */
    pub(crate) repeat: bool,
    /** 接收真实输入来源并返回至多一次声音反馈的处理器。 */
    pub(crate) handler: Box<dyn FnMut(InputSource) -> Option<Sound>>,
}

impl Activation {
    /** 注册带语义的激活处理器。禁用时由运行时拦截输入。 */
    pub fn new(
        role: SemanticRole,
        disabled: Binding<bool>,
        handler: impl FnMut(InputSource) -> Option<Sound> + 'static,
    ) -> Self {
        Self {
            role,
            disabled,
            repeat: false,
            handler: Box::new(handler),
        }
    }

    /** 注册可由指针、Space 和 Enter 激活的按钮行为。 */
    pub fn button(
        disabled: Binding<bool>,
        handler: impl FnMut(InputSource) -> Option<Sound> + 'static,
    ) -> Self {
        Self::new(SemanticRole::Button, disabled, handler)
    }

    /** 长按时复用正常的激活路径，由场景手势控制延迟与取消。 */
    pub fn repeat(mut self, repeat: bool) -> Self {
        self.repeat = repeat;
        self
    }
}

/** 组件渲染返回的元素，包含图元、交互和可选的显示子树。 */
pub struct Element {
    /** 图元及其输入状态，挂载时整体交给场景。 */
    pub(crate) control: MountedElement,
    /** 随元素一起声明的子节点。 */
    pub(crate) children: Vec<Node>,
    /** 相邻子节点之间的逻辑间距。 */
    pub(crate) gap: f32,
}

impl Element {
    /** 使用给定图元创建尚未附加交互的元素。 */
    pub fn new(primitive: impl ElementExt) -> Self {
        Self {
            control: MountedElement {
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
                pointer_sound: None,
            },
            children: Vec::new(),
            gap: 0.0,
        }
    }

    /** 组件提供的默认可访问名称。应用可以在节点上覆盖。 */
    pub fn with_accessibility_label(mut self, label: impl Into<Binding<String>>) -> Self {
        self.control.accessibility_label = Some(label.into());
        self
    }

    /** 从控件的真实值读取选中状态。复选框以 None 表示部分选中。 */
    pub fn with_accessibility_checked(mut self, checked: impl Into<Binding<Option<bool>>>) -> Self {
        self.control.accessibility_checked = Some(checked.into());
        self
    }

    /** 让根元素接收激活事件。显示子节点依然使用根元素的输入范围。 */
    pub fn with_activation(mut self, activation: Activation) -> Self {
        self.control.activation = Some(activation);
        self
    }

    /** 以场景单调时钟推进动画。回调返回是否仍需要下一帧。 */
    pub fn with_animation(self, mut advance: impl FnMut(u64) -> bool + 'static) -> Self {
        self.with_timed_animation(move |now| advance(now).then_some(0))
    }

    /** 返回下次推进前的等待毫秒数。零表示下一帧，None 表示休眠到下一次输入或信号更新。 */
    pub fn with_timed_animation(
        mut self,
        advance: impl FnMut(u64) -> Option<u64> + 'static,
    ) -> Self {
        self.control.animation = Some(Box::new(advance));
        self
    }

    /** 在指针于同一节点内移动时刷新视觉状态。 */
    pub fn track_pointer(mut self) -> Self {
        self.control.tracks_pointer = true;
        self
    }

    /** 为可调整图元注册数值输入。 */
    pub fn with_range_input(mut self, input: RangeInput) -> Self {
        self.control.range_input = Some(input);
        self
    }

    /** 注册独立视口的裁剪、滚动和键盘导航能力。 */
    pub fn with_scroll_input(mut self, input: impl ScrollInput) -> Self {
        self.control.scroll_input = Some(Box::new(input));
        self
    }

    /** 注册文字提交、编辑键、光标定位和焦点通知。 */
    pub fn with_text_input(mut self, input: impl TextInput) -> Self {
        self.control.text_input = Some(Box::new(input));
        self
    }

    /** 注册置顶元素的 Escape 处理器。 */
    pub fn on_escape(mut self, escape: impl FnMut() -> bool + 'static) -> Self {
        self.control.escape = Some(Box::new(escape));
        self
    }

    /** 以逻辑像素间距纵向摆放显示子节点。 */
    pub fn with_children(mut self, gap: f32, children: Vec<Node>) -> Self {
        self.gap = gap;
        self.children = children;
        self
    }
}

/** 一次控件动画采样及其下一次唤醒延迟。 */
type Animation = Box<dyn FnMut(u64) -> Option<u64>>;
/** 根据边界、内边距和输入位置修改范围值的回调。 */
type RangePointer = Box<dyn FnMut(Bounds, Pointer, u64, InputSource) -> (bool, Option<Sound>)>;

/** 指针拖动和方向键调整共享的数值输入能力。 */
pub struct RangeInput {
    /** 为真时阻止指针和键盘调节。 */
    disabled: Binding<bool>,
    /** 持续拖动期间是否锁定此目标。 */
    captures_pointer: bool,
    /** 向场景声明横向拖动优先的手势方向。 */
    horizontal_drag: bool,
    /** 把指针动作转换为值变更和可选反馈的处理器。 */
    pointer: RangePointer,
    /** 按键与输入来源对应的调节处理器。 */
    key: Box<dyn FnMut(Key, InputSource) -> bool>,
    /** 有效调节对应的短音效。 */
    sound: Option<Sound>,
}

impl RangeInput {
    /** 与垂直滚动容器共存的水平拖动控件可启用方向判定。 */
    pub fn horizontal_drag(mut self, enabled: bool) -> Self {
        self.horizontal_drag = enabled;
        self
    }

    /** 指针处理器接收扣除内边距后的边界，并返回是否处理及提示音。 */
    pub fn new(
        disabled: Binding<bool>,
        captures_pointer: bool,
        pointer: impl FnMut(Bounds, Pointer, u64, InputSource) -> (bool, Option<Sound>) + 'static,
        key: impl FnMut(Key, InputSource) -> bool + 'static,
        sound: Option<Sound>,
    ) -> Self {
        Self {
            disabled,
            captures_pointer,
            horizontal_drag: false,
            pointer: Box::new(pointer),
            key: Box::new(key),
            sound,
        }
    }
}

/** 可滚动元素在布局阶段提供子视口，在输入阶段更新滚动距离。 */
pub trait ScrollInput: 'static {
    /** 横向滚动与外层纵向滚动按首次越过阈值的方向协商。 */
    fn horizontal(&self) -> bool {
        false
    }
    /** 为非覆盖式滚动条等内容预留横向空间。 */
    fn reserved_width(&self, _width: f32, _padding: Option<Insets>) -> f32 {
        0.0
    }
    /** 查询当前是否暂停接受滚动输入。 */
    fn disabled(&self) -> bool;
    /** 判断视口本身能否加入键盘焦点顺序。 */
    fn focusable(&self) -> bool;
    /** 检查坐标是否落在可操作的滚动区域。 */
    fn hit(&self, bounds: Bounds, x: f32, y: f32) -> bool;
    /** 覆盖式滑块在子控件上方接收指针，隐藏后将命中交还内容。 */
    fn hit_overlay(&self, _x: f32, _y: f32) -> bool {
        false
    }
    /** 在内容的裁剪和滚动变换恢复后绘制前景。 */
    fn paint_overlay(&self, _out: &mut Vec<Command>) {}
    /** 更新滚动条的悬停状态。 */
    fn hover(&mut self, _x: f32, _y: f32) {}
    /** 按可见区域、留白和内容大小计算子项摆放区域。 */
    fn child_viewport(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        content_height: f32,
    ) -> Option<(Bounds, f32)>;
    /** 判断是否由场景统一偏移并裁剪子内容。 */
    fn scrolls_children(&self) -> bool;
    /** 调整偏移量使目标子项进入可见区域。 */
    fn reveal(&mut self, viewport: Bounds, child: Bounds) -> bool;
    /** 尝试消费主轴滚动距离，在边界处允许向外传递。 */
    fn scroll(&mut self, delta: f32) -> bool;
    /** 处理可由滚动视口消费的导航键。 */
    fn key(&mut self, key: Key) -> bool;
    /** 处理滚动条和内容区的按压及拖动。 */
    fn pointer(&mut self, bounds: Bounds, padding: Option<Insets>, pointer: Pointer) -> bool;
    /** 动量滚动使用宿主提供的单调指针时间。 */
    fn pointer_at(
        &mut self,
        bounds: Bounds,
        padding: Option<Insets>,
        pointer: Pointer,
        _now: u64,
    ) -> bool {
        self.pointer(bounds, padding, pointer)
    }
    /** 在用户重新接管滚动时中止惯性。 */
    fn stop_inertia(&mut self) {}
    /** 取消本次拖动并释放临时交互状态。 */
    fn cancel(&mut self);
}

/** 编辑元素处理宿主提交的文字和已转换为逻辑坐标的指针操作。 */
pub trait TextInput: 'static {
    /** 判断是否拦截此编辑器的交互。 */
    fn disabled(&self) -> bool;
    /** 查询当前状态是否允许输入新文字。 */
    fn accepts_text(&self) -> bool;
    /** 决定平台键盘是否应提供换行操作。 */
    fn multiline(&self) -> bool;
    /** 提交输入文字并返回是否已处理。 */
    fn text(&mut self, text: &str) -> bool;
    /** 处理选区、预编辑及编辑历史等平台命令。 */
    fn edit(&mut self, _command: crate::EditCommand<'_>) -> bool {
        false
    }
    /** 向输入法提供当前可见文本、选区和光标位置。 */
    fn state(&self) -> Option<crate::TextInputState> {
        None
    }
    /** 处理编辑器内部的导航或删除按键。 */
    fn key(&mut self, key: Key) -> bool;
    /** 在焦点切换时同步光标和待提交内容。 */
    fn focus_changed(&mut self, focused: bool);
    /** 依据绘制边界和指针位置定位到有效字符边界。 */
    fn place_cursor(&mut self, bounds: Bounds, padding: Option<Insets>, x: f32, y: f32);
    /** 推进光标动画，返回下一次变化前的毫秒数。 */
    fn advance_caret(&mut self, _now: u64) -> Option<u64> {
        None
    }
}

/** 将图元、语义和交互能力组装为运行时控件。 */
pub(crate) struct MountedElement {
    /** 辅助功能朗读的动态名称。 */
    accessibility_label: Option<Binding<String>>,
    /** 选中状态绑定，允许表达未确定状态。 */
    accessibility_checked: Option<Binding<Option<bool>>>,
    /** 负责自然尺寸和绘制的底层图元。 */
    primitive: Box<dyn ElementExt>,
    /** 可选的语义角色和激活处理器。 */
    activation: Option<Activation>,
    /** 由窗口调度的动画采样函数。 */
    animation: Option<Animation>,
    /** 是否跟踪普通指针移动。 */
    tracks_pointer: bool,
    /** 处理可调节数值的输入行为。 */
    range_input: Option<RangeInput>,
    /** 负责子项裁剪和滚动的输入行为。 */
    scroll_input: Option<Box<dyn ScrollInput>>,
    /** 处理光标、选区和输入法的编辑行为。 */
    text_input: Option<Box<dyn TextInput>>,
    /** 返回键或 Escape 的局部处理器。 */
    escape: Option<Box<dyn FnMut() -> bool>>,
    /** 等待场景消费的本次指针操作反馈音。 */
    pointer_sound: Option<Sound>,
}

impl Control for MountedElement {
    /** 判断绘制结果是否可以跨帧缓存。 */
    fn cache_paint(&self) -> bool {
        self.scroll_input.is_none() && self.text_input.is_none() && self.primitive.cache_paint()
    }

    /** 判断持续按下时是否应重复激活。 */
    fn repeat_on_hold(&self) -> bool {
        self.activation.as_ref().is_some_and(|action| action.repeat)
    }

    /** 提供可与相邻节点共享的外框信息。 */
    fn border_frame(&self) -> Option<crate::BorderFrame> {
        self.primitive.border_frame()
    }

    /** 返回辅助功能使用的交互角色。 */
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

    /** 解析供朗读和语义查找的控件名称。 */
    fn accessibility_label(&self) -> Option<String> {
        self.accessibility_label.as_ref().map(Binding::get)
    }

    /** 查询开关或选项状态，未确定时返回空值。 */
    fn accessibility_checked(&self) -> Option<bool> {
        self.accessibility_checked.as_ref().and_then(Binding::get)
    }

    /** 从同类型的新声明更新已挂载配置。 */
    fn update_from(&mut self, next: &mut dyn Control) -> bool {
        let Some(next) = next.as_any_mut().downcast_mut::<Self>() else {
            return false;
        };
        std::mem::swap(self, next);
        true
    }

    /** 返回未受父级宽度约束时的自然高度。 */
    fn height(&self) -> f32 {
        self.primitive.height()
    }

    /** 按实际可用宽度计算排版高度。 */
    fn height_for_width(&self, width: f32) -> f32 {
        self.primitive.height_for_width(width)
    }

    /** 返回内容首选宽度，无首选值时由父布局分配。 */
    fn intrinsic_width(&self) -> Option<f32> {
        self.primitive.intrinsic_width()
    }

    /** 判断后代能否独立接收输入。 */
    fn allows_child_input(&self) -> bool {
        self.primitive.allows_child_input()
    }

    /** 计算滚动条等内部元素占用的布局宽度。 */
    fn reserved_width(&self, width: f32, padding: Option<Insets>) -> f32 {
        self.scroll_input
            .as_ref()
            .map_or(0.0, |input| input.reserved_width(width, padding))
    }

    /** 取得按下效果等造成的子项绘制偏移。 */
    fn painted_child_offset(&self, bounds: Bounds, state: VisualState) -> f32 {
        self.primitive.painted_child_offset(bounds, state)
    }

    /** 判断控件本身是否接受键盘焦点。 */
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

    /** 查询当前禁用条件以阻止无效输入。 */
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

    /** 判断指针移动是否需要通知控件。 */
    fn tracks_pointer(&self) -> bool {
        self.tracks_pointer
    }

    /** 更新控件内部的悬停区域。 */
    fn pointer_hover(&mut self, x: f32, y: f32) {
        if let Some(input) = &mut self.scroll_input {
            input.hover(x, y);
        }
    }

    /** 判断该控件能否成为指针动作的直接目标。 */
    fn pointer_target(&self) -> bool {
        self.activation.is_some() || self.focusable()
    }

    /** 判断指针离开后是否仍需保留当前焦点。 */
    fn keeps_pointer_focus(&self) -> bool {
        self.activation
            .as_ref()
            .is_some_and(|event| event.role == SemanticRole::Option)
    }

    /** 判断确认键能否触发激活。 */
    fn keyboard_pressable(&self) -> bool {
        self.activation.is_some()
    }

    /** 按下后是否在指针移出时继续接收拖动。 */
    fn captures_pointer(&self) -> bool {
        self.scroll_input.is_some()
            || self
                .range_input
                .as_ref()
                .is_some_and(|input| input.captures_pointer)
    }

    /** 判断是否要在触摸时区分横向调节和纵向滚动。 */
    fn horizontal_drag(&self) -> bool {
        self.scroll_input
            .as_ref()
            .is_some_and(|input| input.horizontal())
            || self
                .range_input
                .as_ref()
                .is_some_and(|input| input.horizontal_drag && input.captures_pointer)
    }

    /** 根据命中坐标和当前输入设备更新范围值。 */
    fn adjust_pointer(
        &mut self,
        bounds: Bounds,
        padding: Option<Insets>,
        pointer: Pointer,
        time: u64,
        source: InputSource,
    ) -> bool {
        if let Some(input) = &mut self.scroll_input {
            return input.pointer_at(bounds, padding, pointer, time);
        }
        let Some(input) = &mut self.range_input else {
            return false;
        };
        let (changed, sound) = (input.pointer)(
            padding.unwrap_or_default().apply(bounds),
            pointer,
            time,
            source,
        );
        self.pointer_sound = sound;
        changed
    }

    /** 消费本次指针调节产生的反馈音。 */
    fn take_pointer_sound(&mut self) -> Option<Sound> {
        self.pointer_sound.take()
    }

    /** 尝试用方向键或辅助操作改变控件值。 */
    fn adjust(&mut self, key: Key, source: InputSource) -> bool {
        self.range_input
            .as_mut()
            .is_some_and(|input| (input.key)(key, source))
    }

    /** 返回键盘调节成功后的反馈音。 */
    fn adjustment_sound(&self) -> Option<Sound> {
        self.range_input.as_ref().and_then(|input| input.sound)
    }

    /** 在给定边界内检查指针是否命中可交互区域。 */
    fn hit_test(&self, bounds: Bounds, x: f32, y: f32) -> bool {
        self.scroll_input
            .as_ref()
            .map_or_else(|| bounds.contains(x, y), |input| input.hit(bounds, x, y))
    }

    /** 访问此控件的滚动输入处理器。 */
    fn scroll_input(&self) -> Option<&dyn ScrollInput> {
        self.scroll_input.as_deref()
    }

    /** 判断滚动偏移是否作用于子节点。 */
    fn scrolls_children(&self) -> bool {
        self.scroll_input
            .as_ref()
            .is_some_and(|input| input.scrolls_children())
    }

    /** 取得子内容的视口和偏移，供摆放及裁剪共用。 */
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

    /** 滚动到尽量完整显示目标子项的位置。 */
    fn scroll_to_reveal(&mut self, viewport: Bounds, child: Bounds) -> bool {
        self.scroll_input
            .as_mut()
            .is_some_and(|input| input.reveal(viewport, child))
    }

    /** 通知控件获得或失去键盘焦点。 */
    fn focus_changed(&mut self, focused: bool) {
        if let Some(input) = &mut self.text_input {
            input.focus_changed(focused);
        }
        if !focused && let Some(input) = &mut self.scroll_input {
            input.cancel();
        }
    }

    /** 判断当前焦点是否接受文本输入。 */
    fn accepts_text(&self) -> bool {
        self.text_input
            .as_ref()
            .is_some_and(|input| input.accepts_text())
    }

    /** 将平台选区、预编辑或撤销操作交给编辑器。 */
    fn edit_text(&mut self, command: crate::EditCommand<'_>) -> bool {
        self.text_input
            .as_mut()
            .is_some_and(|input| input.edit(command))
    }
    /** 提供当前输入连接所需的文本、选区和候选窗位置。 */
    fn text_state(&self) -> Option<crate::TextInputState> {
        self.text_input.as_ref()?.state()
    }

    /** 将平台提交的文字交给当前编辑器。 */
    fn input_text(&mut self, text: &str) -> bool {
        self.text_input
            .as_mut()
            .is_some_and(|input| input.text(text))
    }

    /** 更新光标闪烁并返回需要再次刷新的延迟。 */
    fn advance_caret(&mut self, now: u64) -> Option<u64> {
        self.text_input.as_mut()?.advance_caret(now)
    }

    /** 判断输入法的换行键是否应插入新行。 */
    fn text_multiline(&self) -> bool {
        self.text_input
            .as_ref()
            .is_some_and(|input| input.multiline())
    }

    /** 消费一段滚动距离，返回可见内容是否变化。 */
    fn scroll(&mut self, delta: f32) -> bool {
        self.scroll_input
            .as_mut()
            .is_some_and(|input| input.scroll(delta))
    }

    /** 在新的交互开始前停止惯性滚动。 */
    fn stop_scroll_inertia(&mut self) {
        if let Some(input) = &mut self.scroll_input {
            input.stop_inertia();
        }
    }

    /** 处理控件独有的键盘输入，返回按键是否已消费。 */
    fn handle_key(&mut self, key: Key) -> bool {
        self.text_input.as_mut().is_some_and(|input| input.key(key))
            || self
                .scroll_input
                .as_mut()
                .is_some_and(|input| input.key(key))
    }

    /** 查询是否注册了返回或退出处理器。 */
    fn has_escape_handler(&self) -> bool {
        self.escape.is_some()
    }

    /** 请求处理返回动作，返回是否阻止继续传递。 */
    fn escape(&mut self) -> bool {
        self.escape.as_mut().is_some_and(|handler| handler())
    }

    /** 按实际设备来源触发一次有效操作。 */
    fn activate_from(&mut self, source: InputSource) -> Option<Sound> {
        let event = self.activation.as_mut()?;
        if event.disabled.get() {
            return None;
        }
        (event.handler)(source)
    }

    /** 按点击位置定位光标或分发一次激活事件。 */
    fn activate_pointer(
        &mut self,
        bounds: Bounds,
        padding: Option<Insets>,
        x: f32,
        y: f32,
        source: InputSource,
    ) -> Option<Sound> {
        if let Some(input) = &mut self.text_input {
            input.place_cursor(bounds, padding, x, y);
            return None;
        }
        self.activate_from(source)
    }

    /** 在指定逻辑区域追加本控件的绘制命令。 */
    fn paint(&self, bounds: Bounds, state: VisualState, out: &mut Vec<Command>) {
        self.primitive.paint(bounds, None, state, out);
    }

    /** 按用户内边距计算可绘制区域并追加命令。 */
    fn paint_with_padding(
        &self,
        bounds: Bounds,
        padding: Insets,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        self.primitive.paint(bounds, Some(padding), state, out);
    }

    /** 查询是否登记了动画回调。 */
    fn has_animation(&self) -> bool {
        self.animation.is_some()
    }

    /** 按窗口时钟采样并返回下次所需的刷新延迟。 */
    fn advance_animation(&mut self, now_ms: u64) -> Option<u64> {
        self.animation.as_mut().and_then(|advance| advance(now_ms))
    }
}
