/*! 单个逻辑窗口的声明、挂载、帧调度与宿主服务。 */
use crate::{Binding, Sound};
use crate::{Bounds, Command, FrameObserver, Key, Pointer, Scene, Ui, WindowWake};
use std::rc::Rc;

/** 一个实例管理一个逻辑窗口。业务状态由传入的声明函数或应用模型持有。 */
pub struct Application {
    /** 交给当前窗口宿主的绘制策略。 */
    #[cfg(feature = "skia")]
    render_mode: crate::RenderMode,
    /** 控制当前窗口是否尝试通过交换链提交画面。 */
    #[cfg(feature = "skia")]
    presentation_mode: crate::PresentationMode,
    /** 当前窗口唯一的挂载树、输入状态和调度上下文。 */
    scene: Scene,
    /** 跟踪绘制阶段的读取，在可见状态变化时请求刷新。 */
    frame: FrameObserver,
    /** 跨帧复用的绘制命令缓冲区。 */
    draw_buffer: Vec<Command>,
    /** 页面只处理活动编辑器与模态层均未消费的返回请求。 */
    back: Option<Box<dyn FnMut() -> bool>>,
    /** 允许宿主在同步场景前推进定时逻辑，返回下次唤醒等待的毫秒数。 */
    before_frame: Option<Box<dyn FnMut(u64) -> Option<u64>>>,
    /** 应用请求的等待时间，与场景调度取较早值。 */
    wake_after: Option<u64>,
    /** 窗口的音量偏好，与场景交互设置相乘。 */
    volume: Binding<u8>,
    /** 检查构建可为每个窗口安装一个独立的只读面板。 */
    #[cfg(feature = "inspector")]
    inspector: Option<crate::Inspector>,
}

impl Application {
    /** 创建响应式根视图，按需安装默认文字度量。 */
    pub fn new(content: impl Fn(&mut Ui) + 'static) -> Self {
        let mut ui = Ui::new();
        ui.view(content);
        Self::from_ui(ui)
    }

    /** 以已检查版本的轻量界面快照重新挂载。 */
    pub fn restore(snapshot: &crate::UiSnapshot, content: impl Fn(&mut Ui) + 'static) -> Self {
        let mut ui = Ui::with_snapshot(snapshot);
        ui.view(content);
        Self::from_ui(ui)
    }

    /** 仅提取根作用域显式登记的状态。是否写盘、何时恢复由宿主决定。 */
    pub fn snapshot(&self) -> crate::UiSnapshot {
        self.scene
            .root_context::<crate::UiState>()
            .unwrap_or_default()
            .snapshot()
    }

    /** 在挂载前装配可共享的图标、字体、反馈音和图片服务。 */
    pub fn with_assets(
        assets: impl Into<Rc<crate::AssetRegistry>>,
        content: impl Fn(&mut Ui) + 'static,
    ) -> Self {
        let mut ui = Ui::new();
        ui.view(content);
        Self::from_root(ui.into_root().with_context(assets.into()))
    }

    /** 读取当前应用的资源目录。 */
    pub fn assets(&self) -> Option<Rc<crate::AssetRegistry>> {
        self.scene.root_context()
    }

    /** 返回当前窗口的文件选择通道。直接挂入自定义 Scene 时可能未提供。 */
    pub fn file_picker(&self) -> Option<Rc<crate::MinecraftFilePicker>> {
        self.scene.root_context()
    }

    /** 获取本窗口的解码服务。显式资源目录可在多个窗口间共享同一个预算。 */
    pub fn image_manager(&self) -> crate::ImageManager {
        self.assets()
            .map_or_else(crate::ImageManager::shared, |assets| {
                assets.image_manager().clone()
            })
    }

    /** 回收解码缓存，不丢弃正在显示的像素。 */
    pub fn trim_resources(&self) {
        self.image_manager().trim();
    }

    /** 为已声明的 UI 装配默认宿主。 */
    pub fn from_ui(ui: Ui) -> Self {
        Self::from_root(ui.into_root())
    }

    /** 从根声明创建窗口，并在启用时注入宿主文字度量。 */
    fn from_root(root: crate::Node) -> Self {
        #[cfg(feature = "skia")]
        let root = root.with_context(minecraftui_renderer::text_metrics());
        Self::from_scene(root.mount())
    }

    /** 对自带字体、设备或平台服务的宿主复用同一场景。 */
    pub fn from_scene(scene: Scene) -> Self {
        Self {
            scene,
            #[cfg(feature = "skia")]
            render_mode: crate::RenderMode::from_env(),
            #[cfg(feature = "skia")]
            presentation_mode: crate::PresentationMode::from_env(),
            frame: FrameObserver::default(),
            draw_buffer: Vec::new(),
            back: None,
            before_frame: None,
            wake_after: None,
            volume: 100.into(),
            #[cfg(feature = "inspector")]
            inspector: None,
        }
    }

    /** 设置原生宿主的绘制策略，覆盖创建窗口时读取的环境变量。 */
    #[cfg(feature = "skia")]
    pub fn with_render_mode(mut self, mode: crate::RenderMode) -> Self {
        self.render_mode = mode;
        self
    }

    /** 读取本窗口请求的绘制策略，实际执行路径由渲染报告给出。 */
    #[cfg(feature = "skia")]
    pub fn render_mode(&self) -> crate::RenderMode {
        self.render_mode
    }

    /** 选择画面提交方式。CPU 绘制始终使用宿主缓冲区。 */
    #[cfg(feature = "skia")]
    pub fn with_presentation_mode(mut self, mode: crate::PresentationMode) -> Self {
        self.presentation_mode = mode;
        self
    }

    /** 读取本窗口对交换链或宿主缓冲区的偏好。 */
    #[cfg(feature = "skia")]
    pub fn presentation_mode(&self) -> crate::PresentationMode {
        self.presentation_mode
    }

    /** 安装可选检查器。应用持有同一句柄，用自己的工具栏按钮或快捷键打开。 */
    #[cfg(feature = "inspector")]
    pub fn with_inspector(mut self, inspector: crate::Inspector) -> Self {
        self.inspector = Some(inspector);
        self
    }

    /** 取得本窗口的开发工具句柄，未安装时返回空值。 */
    #[cfg(feature = "inspector")]
    pub fn inspector(&self) -> Option<&crate::Inspector> {
        self.inspector.as_ref()
    }

    /** 面板打开期间暂停编辑、辅助操作和剪贴板写入，保留原始业务焦点。 */
    pub(crate) fn inspecting(&self) -> bool {
        #[cfg(feature = "inspector")]
        {
            self.inspector()
                .is_some_and(crate::Inspector::captures_input)
        }
        #[cfg(not(feature = "inspector"))]
        {
            false
        }
    }

    /** 处理界面未消费的返回键。返回 true 表示本次已经处理。 */
    pub fn on_back(mut self, handler: impl FnMut() -> bool + 'static) -> Self {
        self.back = Some(Box::new(handler));
        self
    }

    /** 收到帧请求时，在同步场景之前按单调毫秒时钟更新状态。
     * 返回下次唤醒前的毫秒数，None 表示本回调不需要主动唤醒。
     */
    pub fn on_frame(mut self, handler: impl FnMut(u64) -> Option<u64> + 'static) -> Self {
        self.before_frame = Some(Box::new(handler));
        self
    }

    /** 绑定当前窗口的主音量，取值为 0 到 100。 */
    pub fn volume(mut self, volume: impl Into<Binding<u8>>) -> Self {
        self.volume = volume.into();
        self
    }

    /** 取得窗口待播放的音效，同时丢弃静音阶段的反馈。 */
    pub fn take_sound(&mut self) -> Option<Sound> {
        if self.sound_volume() == 0 {
            while self.scene.take_sound().is_some() {}
            return None;
        }
        self.scene.take_sound()
    }

    /** 挂起时静音，活动时合并窗口与交互设置的音量。 */
    pub fn sound_volume(&self) -> u8 {
        ((u16::from(self.volume.get().min(100)) * u16::from(self.scene.sound_volume()) + 50) / 100)
            as u8
    }

    /** 从应用的资源目录取得反馈音。 */
    pub fn sound_assets(&self) -> Vec<(Sound, std::sync::Arc<[u8]>)> {
        self.assets()
            .map_or_else(Vec::new, |assets| assets.sounds())
    }

    /** 获取场景快照和布局查询入口。 */
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /** 将宿主事件或平台配置交给当前场景。 */
    pub fn scene_mut(&mut self) -> &mut Scene {
        &mut self.scene
    }

    /** 分配窗口的实际逻辑区域。 */
    pub fn layout(&mut self, bounds: Bounds) {
        self.scene.layout(bounds);
    }

    /** 从窗口的逻辑宽高设置原点为零的视口。 */
    pub fn resize(&mut self, width: f32, height: f32) {
        if width.is_finite() && height.is_finite() {
            self.layout(Bounds {
                width: width.max(0.),
                height: height.max(0.),
                ..Bounds::default()
            });
        }
    }

    /** 为接下来的一组输入设置事件时间，较早的采样不会让时钟倒退。 */
    pub fn set_time(&mut self, ms: u64) {
        self.scene.set_time(ms);
    }

    /** 普通指针使用与宿主相同的单调时钟。 */
    pub fn pointer(&mut self, event: Pointer) -> bool {
        self.pointer_at(event, self.scene.time_ms())
    }

    /** 在同一处拦截已安装检查器的鼠标、触摸与笔操作。 */
    #[cfg(feature = "inspector")]
    fn inspect_pointer(&self, event: Pointer, ms: u64, source: crate::InputSource) -> bool {
        !self.scene.is_suspended()
            && self
                .inspector()
                .is_some_and(|tool| tool.pointer(&self.scene, event, source, ms))
    }

    /** 保留宿主记录的鼠标事件时刻。 */
    pub fn pointer_at(&mut self, event: Pointer, ms: u64) -> bool {
        #[cfg(feature = "inspector")]
        if self.inspect_pointer(event, ms, crate::InputSource::Mouse) {
            return true;
        }
        self.scene.pointer_at(event, ms)
    }

    /** 触屏按采样时间计算拖动速度，并启用手指最小点击区域。 */
    pub fn touch_at(&mut self, event: Pointer, ms: u64) -> bool {
        #[cfg(feature = "inspector")]
        if self.inspect_pointer(event, ms, crate::InputSource::Touch) {
            return true;
        }
        self.scene.touch_at(event, ms)
    }

    /** 笔输入保留独立来源并采用精确命中。 */
    pub fn pen_at(&mut self, event: Pointer, ms: u64) -> bool {
        #[cfg(feature = "inspector")]
        if self.inspect_pointer(event, ms, crate::InputSource::Pen) {
            return true;
        }
        self.scene.pen_at(event, ms)
    }

    /** 让辅助功能按稳定路径激活当前窗口的可见控件。 */
    pub fn activate_semantic(&mut self, path: &[String]) -> bool {
        !self.inspecting() && self.scene.activate_semantic(path)
    }

    /** 通过辅助功能调整当前窗口中的范围控件。 */
    pub fn adjust_semantic(&mut self, path: &[String], forward: bool) -> bool {
        !self.inspecting() && self.scene.adjust_semantic(path, forward)
    }

    /** 是否需要建立系统输入连接。 */
    pub fn accepts_text(&self) -> bool {
        !self.inspecting() && self.scene.accepts_text()
    }

    /** 当前活动编辑框是否允许插入换行。 */
    pub fn text_multiline(&self) -> bool {
        !self.inspecting() && self.scene.text_multiline()
    }

    /** 键盘和系统返回优先发给活动模态层。 */
    pub fn key(&mut self, key: Key) -> bool {
        if self.scene.is_suspended() {
            return false;
        }
        #[cfg(feature = "inspector")]
        if self.inspector().is_some_and(|inspector| inspector.key(key)) {
            return true;
        }
        self.scene.key(key)
            || (key == Key::Escape && self.back.as_mut().is_some_and(|handler| handler()))
    }

    /** 把最终提交的纯文本交给当前焦点。 */
    pub fn input_text(&mut self, text: &str) -> bool {
        !self.inspecting() && self.scene.input_text(text)
    }

    /** 预编辑、选择和撤销仅作用于当前活动窗口。 */
    pub fn edit_text(&mut self, command: crate::EditCommand<'_>) -> bool {
        !self.inspecting() && self.scene.edit_text(command)
    }

    /** 读取当前输入连接的文本、选区和光标信息。没有有效编辑焦点时为空。 */
    pub fn text_state(&self) -> Option<crate::TextInputState> {
        if self.inspecting() {
            return None;
        }
        self.scene.text_state()
    }

    /** 绘制、声明、测量与动画共用一次界面唤醒。 */
    pub fn set_frame_waker(&self, wake: Option<Rc<dyn Fn()>>) {
        self.scene.set_frame_waker(wake.clone());
        self.frame.set_waker(wake);
    }

    /** 后台任务只唤醒此窗口，实际状态写入在下一次 UI 同步时执行。 */
    pub fn set_dispatch_waker(&self, wake: Option<WindowWake>) {
        self.scene.set_dispatch_waker(wake);
    }

    /** 释放指针捕获并丢弃旧反馈，保留已挂载的组件与编辑值。 */
    pub fn suspend(&mut self) {
        self.wake_after = None;
        #[cfg(feature = "inspector")]
        if let Some(inspector) = self.inspector() {
            inspector.close();
        }
        self.scene.suspend();
    }

    /** 表面重建后恢复窗口与最后收到的布局配置。 */
    pub fn resume(&mut self) {
        self.scene.resume();
    }

    /** 更新逻辑时钟与输入状态。暂停时不启动新帧。 */
    pub fn tick(&mut self, now_ms: u64) -> bool {
        if self.scene.is_suspended() {
            return false;
        }
        self.scene.set_time(now_ms);
        self.wake_after = self
            .before_frame
            .as_mut()
            .and_then(|handler| handler(self.scene.time_ms()));
        self.scene.tick(now_ms) || self.wake_after.is_some()
    }

    /** 距下一帧的毫秒数。空闲或挂起时由宿主等待下一条输入。 */
    pub fn frame_delay(&self) -> Option<u64> {
        if self.scene.is_suspended() {
            None
        } else {
            self.scene
                .frame_delay()
                .into_iter()
                .chain(self.wake_after)
                .min()
        }
    }

    /** 调试或截图需要持有单独的命令副本。 */
    pub fn commands(&self) -> Vec<Command> {
        let mut commands = Vec::new();
        self.paint_into(&mut commands);
        commands
    }

    /** 将场景和可选检查面板按相同顺序写入采样或宿主的绘制缓冲区。 */
    fn paint_into(&self, commands: &mut Vec<Command>) {
        self.frame.track(|| {
            self.scene.paint(commands);
            /* 只订阅开关状态，面板内部的读取留到业务帧收集结束之后。 */
            #[cfg(feature = "inspector")]
            if let Some(inspector) = self.inspector() {
                inspector.is_open();
            }
        });
        #[cfg(feature = "inspector")]
        if let Some(inspector) = self.inspector() {
            inspector.paint(&self.scene, commands);
        }
    }

    /** 以借用方式向渲染器提交命令，复用上一轮缓冲区容量。 */
    pub fn with_prepared_frame<R>(
        &mut self,
        now_ms: u64,
        render: impl FnOnce(bool, &[Command]) -> R,
    ) -> R {
        if self.scene.is_suspended() {
            return render(false, &[]);
        }
        let animated = self.tick(now_ms);
        let mut commands = std::mem::take(&mut self.draw_buffer);
        self.paint_into(&mut commands);
        let output = render(animated, &commands);
        commands.clear();
        self.draw_buffer = commands;
        output
    }
}
