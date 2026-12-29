/*! 底层控件的交互契约和测量入口。 */
use crate::{Bounds, Command, InputSource, Insets, Key, Pointer, Sound, VisualState};
use std::any::Any;

/** 直接参与测量、输入和绘制的底层控件。应用组合一般使用 Ui 或 Component。 */
pub trait Control: Any {
    /** 仅在检查构建中显示静态类型名称，不读取业务内容或文本值。 */
    #[cfg(feature = "inspector")]
    fn inspection_name(&self) -> &'static str {
        std::any::type_name::<Self>()
    }

    /** 旧式可变控件默认直接绘制。可追踪全部绘制输入的控件可以启用命令复用。 */
    fn cache_paint(&self) -> bool {
        false
    }

    /** 提供可与相邻节点共享的外框信息。 */
    fn border_frame(&self) -> Option<crate::BorderFrame> {
        None
    }

    /** 返回辅助功能使用的交互角色。 */
    fn semantic_role(&self) -> Option<crate::SemanticRole> {
        None
    }
    /** 解析供朗读和语义查找的控件名称。 */
    fn accessibility_label(&self) -> Option<String> {
        None
    }
    /** 查询开关或选项状态，未确定时返回空值。 */
    fn accessibility_checked(&self) -> Option<bool> {
        None
    }
    /** 实例加入场景后执行，适合登记该实例需要的资源。 */
    fn mount(&mut self) {}
    /** 同级 ID 和类型匹配时更新声明属性，返回是否已保留原实例。 */
    fn update_from(&mut self, _new: &mut dyn Control) -> bool {
        false
    }
    /** 焦点和捕获已释放，子节点先于父节点卸载。 */
    fn unmount(&mut self) {}
    /** 布局位置或尺寸变化后通知实例。 */
    fn layout_changed(&mut self, _bounds: Bounds) {}
    /** 返回未受父级宽度约束时的自然高度。 */
    fn height(&self) -> f32;
    /** 按实际可用宽度计算排版高度。 */
    fn height_for_width(&self, _width: f32) -> f32 {
        self.height()
    }
    /** 返回内容首选宽度，无首选值时由父布局分配。 */
    fn intrinsic_width(&self) -> Option<f32> {
        None
    }
    /** 判断后代能否独立接收输入。 */
    fn allows_child_input(&self) -> bool {
        false
    }
    /** 容器为滚动条等固定装饰保留的横向空间。 */
    fn reserved_width(&self, _width: f32, _padding: Option<Insets>) -> f32 {
        0.0
    }
    /** 附加在声明高度下方的流式区域，例如展开的下拉选项。 */
    fn extra_height(&self) -> f32 {
        0.0
    }
    /** 场景通过滚动输入接口绘制并命中滚动前景。 */
    fn scroll_input(&self) -> Option<&dyn crate::ScrollInput> {
        None
    }
    /** 由控件提供子节点的滚动视口和当前偏移。 */
    fn scrolls_children(&self) -> bool {
        false
    }
    /** 取得子内容的视口和偏移，供摆放及裁剪共用。 */
    fn scroll_content(
        &self,
        _bounds: Bounds,
        _padding: Option<Insets>,
        _content_height: f32,
    ) -> Option<(Bounds, f32)> {
        None
    }
    /** 滚动子节点至可视区域，用于键盘焦点导航。 */
    fn scroll_to_reveal(&mut self, _viewport: Bounds, _child: Bounds) -> bool {
        false
    }
    /** 判断控件本身是否接受键盘焦点。 */
    fn focusable(&self) -> bool {
        false
    }
    /** 命中和 Tab 焦点可以独立配置。默认沿用焦点能力。 */
    fn pointer_target(&self) -> bool {
        self.focusable()
    }
    /** 选项等控件可接收指针激活，并保留当前键盘焦点。 */
    fn keeps_pointer_focus(&self) -> bool {
        false
    }
    /** 禁用时保留布局空间，跳过焦点和激活。 */
    fn disabled(&self) -> bool {
        false
    }
    /** 仅在控件需要按局部区域反馈指针移动时启用。 */
    fn tracks_pointer(&self) -> bool {
        false
    }
    /** 只在指针实际移动且未按下时通知命中元素。 */
    fn pointer_hover(&mut self, _x: f32, _y: f32) {}
    /** 在给定边界内检查指针是否命中可交互区域。 */
    fn hit_test(&self, bounds: Bounds, x: f32, y: f32) -> bool {
        bounds.contains(x, y)
    }
    /** 通知控件获得或失去键盘焦点。 */
    fn focus_changed(&mut self, _focused: bool) {}
    /** 判断当前焦点是否接受文本输入。 */
    fn accepts_text(&self) -> bool {
        false
    }
    /** 当宿主需要选择软键盘布局时，报告文本输入是否允许换行。 */
    fn text_multiline(&self) -> bool {
        false
    }
    /** 向焦点编辑器传递选区或输入法事件。 */
    fn edit_text(&mut self, _command: crate::EditCommand<'_>) -> bool {
        false
    }
    /** 编辑器之外的控件不暴露文本上下文。 */
    fn text_state(&self) -> Option<crate::TextInputState> {
        None
    }

    /** 将平台提交的文字交给当前编辑器。 */
    fn input_text(&mut self, _text: &str) -> bool {
        false
    }
    /** 推进可见的焦点光标，返回下一次变化前的毫秒数。 */
    fn advance_caret(&mut self, _now: u64) -> Option<u64> {
        None
    }
    /** 处理控件独有的键盘输入，返回按键是否已消费。 */
    fn handle_key(&mut self, _key: Key) -> bool {
        false
    }
    /** 查询是否注册了返回或退出处理器。 */
    fn has_escape_handler(&self) -> bool {
        false
    }
    /** 请求处理返回动作，返回是否阻止继续传递。 */
    fn escape(&mut self) -> bool {
        false
    }
    /** 返回是否滚动了内部内容。到达边界后由场景继续滚动。 */
    fn scroll(&mut self, _delta: f32) -> bool {
        false
    }
    /** 开始新的指针手势前停止当前滚动惯性。 */
    fn stop_scroll_inertia(&mut self) {}
    /** 在指定逻辑区域追加本控件的绘制命令。 */
    fn paint(&self, bounds: Bounds, state: VisualState, out: &mut Vec<Command>);
    /** 按用户内边距计算可绘制区域并追加命令。 */
    fn paint_with_padding(
        &self,
        bounds: Bounds,
        _padding: Insets,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        self.paint(bounds, state, out);
    }
    /** 只调整子内容的绘制位置，不重排布局或命中范围。 */
    fn painted_child_offset(&self, _bounds: Bounds, _state: VisualState) -> f32 {
        0.0
    }
    /** 用单调时钟推进控件动画，返回是否需要下一帧。 */
    fn advance(&mut self, _now_ms: u64) -> bool {
        false
    }
    /** 返回下次动画帧的等待毫秒数，连续动画默认按帧推进。 */
    fn advance_animation(&mut self, now_ms: u64) -> Option<u64> {
        self.advance(now_ms).then_some(0)
    }
    /** 声明控件类型是否支持动画。实际运行条件由 `wants_animation` 提供。 */
    fn has_animation(&self) -> bool {
        false
    }
    /** 读取动画依赖，并判断当前是否需要开始或继续动画。 */
    fn wants_animation(&self) -> bool {
        true
    }
    /** 判断持续按下时是否应重复激活。 */
    fn repeat_on_hold(&self) -> bool {
        false
    }
    /** 执行默认激活操作并返回可选反馈音。 */
    fn activate(&mut self) -> Option<Sound> {
        None
    }
    /** Space 和 Enter 是否交给通用按键激活路径。 */
    fn keyboard_pressable(&self) -> bool {
        true
    }
    /** 按实际设备来源触发一次有效操作。 */
    fn activate_from(&mut self, _source: InputSource) -> Option<Sound> {
        self.activate()
    }
    /** 激活时同时提供设备、落点与显式内边距，供文本输入等需要精确位置的控件使用。 */
    fn activate_pointer(
        &mut self,
        _bounds: Bounds,
        _padding: Option<Insets>,
        _x: f32,
        _y: f32,
        source: InputSource,
    ) -> Option<Sound> {
        self.activate_from(source)
    }
    /** 横向范围控件在触摸滚动区域内等待拖动方向明确。 */
    fn horizontal_drag(&self) -> bool {
        false
    }
    /** 捕获拖动手势，例如滑块或独立滚动容器。 */
    fn captures_pointer(&self) -> bool {
        false
    }
    /** 处理已捕获的指针手势，取消也走同一入口。 */
    fn adjust_pointer(
        &mut self,
        _bounds: Bounds,
        _padding: Option<Insets>,
        _pointer: Pointer,
        _now_ms: u64,
        _source: InputSource,
    ) -> bool {
        false
    }
    /** 尝试用方向键或辅助操作改变控件值。 */
    fn adjust(&mut self, _key: Key, _source: InputSource) -> bool {
        false
    }
    /** 提供值变化时的提示音。返回 `None` 表示本次调整静音。 */
    fn adjustment_sound(&self) -> Option<Sound> {
        Some(Sound::Click)
    }
    /** 取出控件在处理指针手势时请求的音效。 */
    fn take_pointer_sound(&mut self) -> Option<Sound> {
        None
    }
}

impl dyn Control {
    /** 将新的声明转换回组件类型，以更新属性并保留已挂载的局部状态。 */
    pub fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
