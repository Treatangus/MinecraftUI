/*! 把桌面窗口事件、帧调度、声音和系统输入接入应用。 */
/** 访问当前窗口的系统剪贴板。 */
#[cfg(windows)]
mod clipboard;
/** 将手柄状态翻译为导航按键。 */
#[cfg(windows)]
mod gamepad;

use std::error::Error;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use minecraftui_audio::AudioSession;
use minecraftui_renderer::{FrameUpdate, PresentationMode, RenderMode, Renderer, RetainedFrame};
#[cfg(windows)]
use minecraftui_renderer::{PresentError, Swapchain};
use minecraftui_runtime::{Command, EditCommand, Key, Pointer, Sound, TextInputState};
use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle};
use winit::keyboard::{Key as NativeKey, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

/** 没有更精确期限时的连续动画帧间隔。 */
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/** 自定义桌面应用通过此接口接收逻辑坐标和输入，按帧提供与平台无关的绘制命令。
交给 [run] 后，窗口事件循环负责设备、表面和重绘调度。 */
pub trait DesktopApp {
    /** 选择当前窗口的绘制后端。 */
    fn render_mode(&self) -> RenderMode {
        RenderMode::from_env()
    }
    /** 选择当前窗口的提交方式。 */
    fn presentation_mode(&self) -> PresentationMode {
        PresentationMode::from_env()
    }

    /** 仅在开发面板可见期间启用分段计时。 */
    #[cfg(feature = "inspector")]
    fn trace_enabled(&self) -> bool {
        false
    }
    /** 接收本次成功提交后的实际渲染报告。 */
    #[cfg(feature = "inspector")]
    fn render_report(&self, _report: String) {}

    /** 在布局前报告每个逻辑像素对应的物理像素数。 */
    fn set_device_scale(&mut self, _scale: f32) {}
    /** 接收窗口内容区的逻辑宽高并重新布局。 */
    fn layout(&mut self, width: f32, height: f32);
    /** 向当前界面分发逻辑坐标中的鼠标事件。 */
    fn pointer(&mut self, event: Pointer) -> bool;
    /** 触屏沿用宿主的单调时钟，并由场景决定拖动方向。 */
    fn touch_at(&mut self, event: Pointer, _ms: u64) -> bool {
        self.pointer(event)
    }
    /** 分发导航和快捷按键，返回事件是否已处理。 */
    fn key(&mut self, event: Key) -> bool;
    /** 判断当前焦点是否需要输入法连接。 */
    fn accepts_text(&self) -> bool {
        false
    }
    /** 提交输入法确认的文字或剪贴板文字。 */
    fn input_text(&mut self, _text: &str) -> bool {
        false
    }
    /** 分发预编辑、选区、删除及撤销命令。 */
    fn edit_text(&mut self, _command: EditCommand<'_>) -> bool {
        false
    }
    /** 查询输入法当前会话及光标位置。 */
    fn text_state(&self) -> Option<TextInputState> {
        None
    }
    /** 执行由当前窗口显式触发的系统剪贴板操作。 */
    fn clipboard(
        &mut self,
        _action: minecraftui_runtime::ClipboardAction,
        _service: &mut dyn minecraftui_runtime::Clipboard,
    ) -> bool {
        false
    }

    /** 在派发本轮事件前更新单调时钟。 */
    fn set_time(&mut self, now_ms: u64);
    /** 逻辑窗口打开时获取一次应用的音效目录。 */
    fn sound_assets(&self) -> Vec<(Sound, std::sync::Arc<[u8]>)> {
        Vec::new()
    }
    /** 取走下一条尚未消费的交互音效。 */
    fn take_sound(&mut self) -> Option<Sound>;
    /** 绑定窗口的重绘回调，表面释放时传入空值。 */
    fn set_frame_waker(&self, _waker: Option<Rc<dyn Fn()>>) {}
    /** 登记可从后台线程安全唤醒事件循环的通知函数。 */
    fn set_host_waker(&mut self, _waker: Arc<dyn Fn() + Send + Sync>) {}
    /** 停止输入和主动刷新，保留应用状态。 */
    fn suspend(&mut self) {}
    /** 在表面就绪后允许继续处理输入和帧请求。 */
    fn resume(&mut self) {}
    /** 在当前窗口帧内借用命令缓冲，回调结束后交还给应用。 */
    fn with_prepared_frame<R>(
        &mut self,
        now_ms: u64,
        render: impl FnOnce(bool, &[Command]) -> R,
    ) -> R;
    /** 读取此窗口的反馈音量百分比。 */
    fn output_volume(&self) -> u8 {
        100
    }
    /** 返回下次更新前的等待毫秒数，空值表示等待外部输入。 */
    fn frame_delay(&self) -> Option<u64> {
        None
    }
}

/** 在主线程为自定义 [DesktopApp] 启动事件循环，窗口关闭后返回。
创建窗口或强制使用的渲染设备失败时将错误交还调用者。 */
pub fn run(title: &str, mut app: impl DesktopApp) -> Result<(), Box<dyn Error>> {
    let event_loop = EventLoop::new()?;
    let proxy = event_loop.create_proxy();
    /* 系统选择器等后台任务可将处理恢复到拥有界面状态的事件线程。 */
    app.set_host_waker(Arc::new(move || {
        let _ = proxy.send_event(());
    }));
    let mut desktop = Desktop {
        renderer: Renderer::with_mode(app.render_mode()),
        app,
        title: title.into(),
        window: None,
        clock: Instant::now(),
        error: None,
    };
    event_loop.run_app(&mut desktop)?;
    if let Some(error) = desktop.error {
        return Err(error);
    }
    Ok(())
}

/** 在原生表面更换时保留应用、渲染器和单调时钟的事件循环。 */
struct Desktop<A> {
    /** 与本次事件循环绑定的界面应用。 */
    app: A,
    /** 窗口首次创建和恢复时使用的标题。 */
    title: String,
    /** 系统当前提供的窗口及其表面。 */
    window: Option<FrameWindow>,
    /** 在表面切换之间保留缓存的 Skia 渲染器。 */
    renderer: Renderer,
    /** 将所有平台时间戳统一到同一单调时间轴的起点。 */
    clock: Instant,
    /** 事件循环退出后报告给启动方的错误。 */
    error: Option<Box<dyn Error>>,
}

/** 一个窗口同时只使用一种提交方式。交换链失败后才给该窗口创建软件表面。 */
enum Presentation {
    /** 首帧按真实窗口尺寸创建交换链。 */
    #[cfg(windows)]
    Direct {
        /** 先于原生窗口释放的设备和交换链。 */
        chain: Option<Box<Swapchain>>,
        /** 本轮短暂故障是否已请求重试。 */
        retried: bool,
    },
    /** 桌面缓冲区接收 CPU 光栅或 Vulkan 回读的保留帧。 */
    Buffered(/** 绑定当前窗口的像素提交表面。 */ Surface<OwnedDisplayHandle, Rc<Window>>),
}

impl Presentation {
    /** 仅在需要宿主缓冲区时初始化 Softbuffer。 */
    fn buffered(event_loop: &ActiveEventLoop, window: &Rc<Window>) -> Result<Self, Box<dyn Error>> {
        let context = Context::new(event_loop.owned_display_handle())?;
        Ok(Self::Buffered(Surface::new(&context, window.clone())?))
    }

    /** 诊断展示当前实际使用的提交方式。 */
    #[cfg(feature = "inspector")]
    fn name(&self) -> &'static str {
        match self {
            #[cfg(windows)]
            Self::Direct { .. } => "Swapchain",
            Self::Buffered(_) => "Softbuffer",
        }
    }
}

/** 取得 winit 拥有的 Win32 句柄，在当前事件线程创建可呈现设备。 */
#[cfg(windows)]
fn open_swapchain(window: &Window, renderer: &Renderer) -> Result<Box<Swapchain>, PresentError> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = window
        .window_handle()
        .map_err(|_| PresentError::SurfaceLost)?;
    let RawWindowHandle::Win32(native) = handle.as_raw() else {
        return Err(PresentError::Unsupported);
    };
    let instance = native.hinstance.ok_or(PresentError::Unsupported)?;
    /* SAFETY: 当前线程拥有窗口，FrameWindow 按字段顺序先释放交换链，再释放窗口。 */
    unsafe { Swapchain::open_win32(instance, native.hwnd, renderer) }.map(Box::new)
}

/** 与当前原生窗口同寿命的显示表面、输入和提交状态。 */
struct FrameWindow {
    /** 窗口独立的短音效会话。 */
    audio: AudioSession,
    /** 创建时选择提交方式，先于 window 析构。 */
    presentation: Presentation,
    /** 事件循环创建并管理的原生窗口。 */
    window: Rc<Window>,
    /** 跨帧保留的像素和命令记录。 */
    frame: RetainedFrame,
    /** 当前表面是否已经成功提交过画面。 */
    presented: bool,
    /** 操作系统是否报告窗口已被完全遮挡。 */
    occluded: bool,
    /** 本轮渲染错误是否已经报告，避免重复打印。 */
    render_error: bool,
    /** 成功、暂时失败与暂停共用的调度状态。 */
    schedule: minecraftui_runtime::FrameSchedule,
    /** 上一次提交后计算的下次期望绘制时刻。 */
    next_frame: Option<Instant>,
    /** 已应用布局的窗口逻辑尺寸。 */
    viewport: Option<LogicalSize<f32>>,
    /** 最近一次鼠标在窗口中的物理像素位置。 */
    cursor: Option<PhysicalPosition<f64>>,
    /** 当前是否处于鼠标按下和拖动期间。 */
    mouse_down: bool,
    /** 独占当前手势的触点编号。 */
    active_touch: Option<u64>,
    /** 处理键盘快捷键时使用的修饰键状态。 */
    modifiers: ModifiersState,
    /** 当前窗口是否已启用系统文字输入。 */
    text_input: bool,
    /** 本窗口的手柄采样器。 */
    #[cfg(windows)]
    gamepad: gamepad::Gamepad,
}

impl FrameWindow {
    /** 构造显示表面并初始化窗口级输入和音频资源。 */
    fn open(
        event_loop: &ActiveEventLoop,
        title: &str,
        audio: AudioSession,
        prefer_swapchain: bool,
    ) -> Result<Self, Box<dyn Error>> {
        let attributes = Window::default_attributes()
            .with_title(title)
            .with_inner_size(LogicalSize::new(920.0, 720.0))
            .with_min_inner_size(LogicalSize::new(320.0, 280.0));
        let window = Rc::new(event_loop.create_window(attributes)?);
        let presentation = match prefer_swapchain {
            #[cfg(windows)]
            true => Presentation::Direct {
                chain: None,
                retried: false,
            },
            _ => Presentation::buffered(event_loop, &window)?,
        };
        Ok(Self {
            audio,
            window,
            presentation,
            frame: RetainedFrame::default(),
            presented: false,
            occluded: false,
            render_error: false,
            schedule: minecraftui_runtime::FrameSchedule::default(),
            next_frame: None,
            viewport: None,
            cursor: None,
            mouse_down: false,
            active_touch: None,
            modifiers: ModifiersState::empty(),
            text_input: false,
            #[cfg(windows)]
            gamepad: gamepad::Gamepad::default(),
        })
    }

    /** 检查窗口是否可见且具有有效尺寸。 */
    fn drawable(&self) -> bool {
        let size = self.window.inner_size();
        !self.occluded
            && size.width != 0
            && size.height != 0
            && self.window.is_minimized() != Some(true)
    }

    /** 同步设备密度和窗口内容区的逻辑尺寸。 */
    fn layout(&mut self, app: &mut impl DesktopApp) {
        app.set_device_scale(self.window.scale_factor() as f32);
        let size = self
            .window
            .inner_size()
            .to_logical::<f32>(self.window.scale_factor());
        if size.width > 0.0 && size.height > 0.0 && self.viewport != Some(size) {
            app.layout(size.width, size.height);
            self.viewport = Some(size);
        }
    }

    /** 先尝试交换链，持续失败时释放 Vulkan 表面，复用同一批命令完整绘制缓冲帧。 */
    fn draw(
        &mut self,
        _event_loop: &ActiveEventLoop,
        renderer: &mut Renderer,
        commands: &[Command],
    ) -> Result<Option<FrameUpdate>, Box<dyn Error>> {
        let size = self.window.inner_size();
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return Ok(None);
        };
        let scale = self.window.scale_factor() as f32;
        #[cfg(windows)]
        if let Presentation::Direct { chain, retried } = &mut self.presentation {
            let result = (|| {
                let chain = match chain {
                    Some(chain) => chain,
                    None => chain.insert(open_swapchain(&self.window, renderer)?),
                };
                self.window.pre_present_notify();
                chain.draw(renderer, commands, (width.get(), height.get()), scale)
            })();
            match result {
                Ok(()) => {
                    *retried = false;
                    return Ok(Some(FrameUpdate::Full));
                }
                Err(error) if error.can_retry() && !*retried => {
                    if !error.can_reuse_device() {
                        *chain = None;
                    }
                    *retried = true;
                    return Err(error.into());
                }
                Err(error) => {
                    *chain = None;
                    eprintln!("{error}, switching to Softbuffer");
                    self.presentation = Presentation::buffered(_event_loop, &self.window)?;
                }
            }
        }
        let surface = match &mut self.presentation {
            Presentation::Buffered(surface) => surface,
            #[cfg(windows)]
            Presentation::Direct { .. } => unreachable!("交换链已提交或已切换到缓冲模式"),
        };
        let pixel_width = width.get() as usize;
        let pixel_height = height.get() as usize;
        let previous_presented = std::mem::take(&mut self.presented);
        let rendered = self
            .frame
            .draw(renderer, commands, pixel_width, pixel_height, scale)?;

        #[cfg(feature = "inspector")]
        if rendered == FrameUpdate::Unchanged {
            renderer.stage(minecraftui_renderer::RenderStage::Prepare);
        }
        surface.resize(width, height)?;
        let mut target = surface.buffer_mut()?;
        #[cfg(feature = "inspector")]
        renderer.stage(minecraftui_renderer::RenderStage::Acquire);
        /* 双缓冲切换、首次展示和提交失败后，目标缓冲均须重新填满。 */
        let update = if previous_presented && target.age() == 1 {
            rendered
        } else {
            FrameUpdate::Full
        };
        let pixels = self.frame.pixels();
        let mut damage = Vec::new();
        if matches!(update, FrameUpdate::Full) {
            copy_rgba(&mut target, pixels);
        }
        for rect in update.rectangles() {
            for row in rect.top..rect.bottom {
                let start = row as usize * pixel_width + rect.left as usize;
                let end = row as usize * pixel_width + rect.right as usize;
                copy_rgba(&mut target[start..end], &pixels[start * 4..end * 4]);
            }
            damage.push(softbuffer::Rect {
                x: rect.left,
                y: rect.top,
                width: NonZeroU32::new(rect.right - rect.left).expect("更新区域宽度为正"),
                height: NonZeroU32::new(rect.bottom - rect.top).expect("更新区域高度为正"),
            });
        }
        #[cfg(feature = "inspector")]
        renderer.stage(minecraftui_renderer::RenderStage::Copy);
        self.window.pre_present_notify();
        if damage.is_empty() {
            target.present()?;
        } else {
            target.present_with_damage(&damage)?;
        }
        self.presented = true;
        #[cfg(feature = "inspector")]
        renderer.stage(minecraftui_renderer::RenderStage::Present);
        Ok(Some(rendered))
    }

    /** 隐藏或关闭窗口时释放与窗口尺寸相关的资源，恢复后按新尺寸重新建立。 */
    fn release_frame(&mut self) {
        self.frame = RetainedFrame::default();
        self.presented = false;
        #[cfg(windows)]
        if let Presentation::Direct { chain, retried } = &mut self.presentation {
            *chain = None;
            *retried = false;
        }
    }

    /** 取消未完成的交互并清理本窗口的暂态输入。 */
    fn pause(&mut self, app: &mut impl DesktopApp) -> bool {
        #[cfg(windows)]
        {
            self.gamepad = gamepad::Gamepad::default();
        }
        self.cursor = None;
        self.mouse_down = false;
        self.active_touch = None;
        self.modifiers = ModifiersState::empty();
        self.next_frame = None;
        self.audio.stop();
        app.pointer(Pointer::Cancel)
    }

    /** 一次输入结束后同步音量、反馈音和重绘请求。 */
    fn finish_input(&mut self, app: &mut impl DesktopApp, previous_volume: u8, changed: bool) {
        let text_input = self.window.has_focus() && app.accepts_text();
        if self.text_input != text_input {
            self.text_input = text_input;
            self.window.set_ime_allowed(text_input);
        }
        let volume = app.output_volume();
        if previous_volume != 0 && volume == 0 {
            self.audio.stop();
        }
        play_pending_sounds(app, volume, &self.audio);
        if changed && self.drawable() {
            self.window.request_redraw();
        }
    }
}

/** 按绘制顺序将 RGBA 像素转换为桌面表面接受的 RGB 整数。 */
fn copy_rgba(target: &mut [u32], pixels: &[u8]) {
    for (target, source) in target.iter_mut().zip(pixels.as_chunks::<4>().0) {
        /* Softbuffer 接收 0x00RRGGBB，Skia 按 RGBA 字节顺序写入。 */
        *target = u32::from_be_bytes([0, source[0], source[1], source[2]]);
    }
}

impl<A: DesktopApp> ApplicationHandler for Desktop<A> {
    /** 后台结果到达后请求一帧，由应用统一处理回传。 */
    fn user_event(&mut self, _: &ActiveEventLoop, _: ()) {
        if let Some(window) = self.window.as_ref().filter(|window| window.drawable()) {
            window.window.request_redraw();
        }
    }

    /** 创建原生表面并绑定当前窗口的弱引用唤醒器。 */
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        match FrameWindow::open(
            event_loop,
            &self.title,
            AudioSession::new(self.app.sound_assets()),
            self.app
                .presentation_mode()
                .prefers_swapchain(self.renderer.mode(), cfg!(windows)),
        ) {
            Ok(mut window) => {
                self.app.resume();
                /* 重绘回调仅持有弱引用，窗口关闭后可以释放。 */
                let weak_window = Rc::downgrade(&window.window);
                self.app.set_frame_waker(Some(Rc::new(move || {
                    if let Some(window) = weak_window.upgrade() {
                        window.request_redraw();
                    }
                })));
                window.layout(&mut self.app);
                window.window.request_redraw();
                self.window = Some(window);
            }
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    /** 解除重绘回调并归还临时渲染资源。 */
    fn suspended(&mut self, _: &ActiveEventLoop) {
        if let Some(mut window) = self.window.take() {
            self.app.set_frame_waker(None);
            self.app.set_time(self.clock.elapsed().as_millis() as u64);
            window.pause(&mut self.app);
            self.app.suspend();
            self.renderer.trim();
        }
    }

    /** 从动画和手柄采样期限中选择最早的一次唤醒。 */
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        /* 只在动画或手柄采样到期时唤醒，手柄轮询本身不触发重绘。 */
        let next_frame = self
            .window
            .as_mut()
            .filter(|window| window.drawable())
            .and_then(|window| {
                let due = window.next_frame?;
                if Instant::now() < due {
                    return Some(due);
                }
                window.next_frame = None;
                window.window.request_redraw();
                None
            });
        #[cfg(windows)]
        let next_frame = if let Some(window) = self.window.as_mut()
            && window.window.has_focus()
            && window.drawable()
        {
            let (due, key) = window.gamepad.poll(Instant::now());
            if let Some(key) = key {
                self.app.set_time(self.clock.elapsed().as_millis() as u64);
                let volume = self.app.output_volume();
                let changed = self.app.key(key);
                window.finish_input(&mut self.app, volume, changed);
            }
            Some(next_frame.map_or(due, |frame| frame.min(due)))
        } else {
            next_frame
        };
        event_loop.set_control_flow(next_frame.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    /** 只处理当前窗口的焦点、输入、布局和绘制事件。 */
    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = self
            .window
            .as_mut()
            .filter(|window| window.window.id() == window_id)
        else {
            return;
        };
        let now = self.clock.elapsed().as_millis() as u64;
        self.app.set_time(now);
        let previous_volume = self.app.output_volume();
        let mut changed = false;
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                self.app.set_frame_waker(None);
                window.release_frame();
                window.pause(&mut self.app);
                self.app.suspend();
                event_loop.exit();
                return;
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                if window.drawable() {
                    self.app.resume();
                    window.layout(&mut self.app);
                    changed = true;
                } else {
                    window.pause(&mut self.app);
                    window.schedule.suspend();
                    self.app.suspend();
                    window.release_frame();
                }
            }
            WindowEvent::Occluded(occluded) => {
                window.occluded = occluded;
                if occluded {
                    window.pause(&mut self.app);
                    window.schedule.suspend();
                    self.app.suspend();
                    window.release_frame();
                    self.renderer.trim();
                } else {
                    self.app.resume();
                    window.layout(&mut self.app);
                    changed = true;
                }
            }
            WindowEvent::RedrawRequested => {
                window.next_frame = None;
                if window.drawable() {
                    let frame_start = Instant::now();
                    #[cfg(feature = "inspector")]
                    self.renderer.start_trace(self.app.trace_enabled());
                    window.layout(&mut self.app);
                    let (animation, result) =
                        self.app.with_prepared_frame(now, |animation, commands| {
                            #[cfg(feature = "inspector")]
                            self.renderer
                                .stage(minecraftui_renderer::RenderStage::Prepare);
                            (
                                animation,
                                window.draw(event_loop, &mut self.renderer, commands),
                            )
                        });
                    match result {
                        Ok(_update) => {
                            #[cfg(feature = "inspector")]
                            if let Some(update) = _update
                                && let Some(report) = self
                                    .renderer
                                    .finish_trace(update, window.presentation.name())
                            {
                                self.app.render_report(report);
                            }
                            window.render_error = false;
                            let report = window
                                .schedule
                                .presented(self.app.frame_delay().or(animation.then_some(0)));
                            window.next_frame = report.next_frame_ms.and_then(|delay| {
                                frame_start
                                    .checked_add(Duration::from_millis(delay).max(FRAME_INTERVAL))
                            });
                            let text_input = window.window.has_focus() && self.app.accepts_text();
                            if window.text_input != text_input {
                                window.text_input = text_input;
                                window.window.set_ime_allowed(text_input);
                            }
                            if text_input
                                && let Some(caret) =
                                    self.app.text_state().and_then(|state| state.caret_bounds)
                            {
                                window.window.set_ime_cursor_area(
                                    LogicalPosition::new(caret.x, caret.y),
                                    LogicalSize::new(caret.width, caret.height),
                                );
                            }
                            let volume = self.app.output_volume();
                            play_pending_sounds(&mut self.app, volume, &window.audio);
                        }
                        Err(error) => {
                            if matches!(
                                error.downcast_ref::<minecraftui_renderer::RenderError>(),
                                Some(minecraftui_renderer::RenderError::Gpu(_))
                            ) {
                                self.error = Some(error);
                                event_loop.exit();
                                return;
                            }
                            let temporary = error
                                .downcast_ref::<minecraftui_renderer::RenderError>()
                                .is_none();
                            let report = window.schedule.failed(temporary);
                            window.next_frame = report.next_frame_ms.and_then(|delay| {
                                frame_start.checked_add(Duration::from_millis(delay))
                            });
                            /* 同一轮连续绘制失败只记录一次，成功后重新允许记录。 */
                            if !window.render_error {
                                eprintln!("{error}");
                                window.render_error = true;
                            }
                        }
                    }
                }
                return;
            }
            WindowEvent::Focused(false) => changed = window.pause(&mut self.app),
            WindowEvent::Ime(Ime::Preedit(text, cursor)) => {
                changed = self.app.edit_text(EditCommand::Preedit {
                    text: &text,
                    cursor: cursor.map(|range| range.1),
                });
            }
            WindowEvent::Ime(Ime::Disabled) => {
                changed = self.app.edit_text(EditCommand::CancelPreedit)
            }
            WindowEvent::Ime(Ime::Commit(text)) => changed = self.app.input_text(&text),
            WindowEvent::ModifiersChanged(modifiers) => window.modifiers = modifiers.state(),
            WindowEvent::CursorLeft { .. } if window.active_touch.is_none() => {
                window.cursor = None;
                if !window.mouse_down {
                    changed = self.app.pointer(Pointer::Cancel);
                }
            }
            WindowEvent::CursorMoved { position, .. } if window.active_touch.is_none() => {
                window.cursor = Some(position);
                let position = position.to_logical::<f32>(window.window.scale_factor());
                changed = self.app.pointer(Pointer::Move {
                    x: position.x,
                    y: position.y,
                });
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } if window.active_touch.is_none() => {
                window.mouse_down = state == ElementState::Pressed;
                if let Some(position) = window.cursor {
                    let position = position.to_logical::<f32>(window.window.scale_factor());
                    let x = position.x;
                    let y = position.y;
                    let pointer = match state {
                        ElementState::Pressed => Pointer::Down { x, y },
                        ElementState::Released => Pointer::Up { x, y },
                    };
                    changed = self.app.pointer(pointer);
                } else if state == ElementState::Released {
                    changed = self.app.pointer(Pointer::Cancel);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let delta_y = match delta {
                    MouseScrollDelta::LineDelta(_, distance) => 40.0 * distance,
                    MouseScrollDelta::PixelDelta(distance) => {
                        distance.to_logical::<f32>(window.window.scale_factor()).y
                    }
                };
                changed = self.app.pointer(Pointer::Scroll { delta_y });
            }
            WindowEvent::Touch(touch) => {
                /* 运行时只有一条指针流，只转发生效触点的后续事件。 */
                let position = touch
                    .location
                    .to_logical::<f32>(window.window.scale_factor());
                let x = position.x;
                let y = position.y;
                let pointer = match touch.phase {
                    TouchPhase::Started if window.active_touch.is_none() && !window.mouse_down => {
                        window.active_touch = Some(touch.id);
                        Pointer::Down { x, y }
                    }
                    TouchPhase::Moved if window.active_touch == Some(touch.id) => {
                        Pointer::Move { x, y }
                    }
                    TouchPhase::Ended if window.active_touch == Some(touch.id) => {
                        window.active_touch = None;
                        Pointer::Up { x, y }
                    }
                    TouchPhase::Cancelled if window.active_touch == Some(touch.id) => {
                        window.active_touch = None;
                        Pointer::Cancel
                    }
                    _ => return,
                };
                changed = self
                    .app
                    .touch_at(pointer, self.clock.elapsed().as_millis() as u64);
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed => {
                let accepts_text = self.app.accepts_text();
                #[cfg(windows)]
                if accepts_text
                    && let Some(action) = clipboard::shortcut(&event.logical_key, window.modifiers)
                {
                    if !event.repeat
                        && let Some(mut clipboard) =
                            clipboard::SystemClipboard::for_window(&window.window)
                    {
                        changed = self.app.clipboard(action, &mut clipboard);
                    }
                    window.finish_input(&mut self.app, previous_volume, changed);
                    return;
                }
                let text = event.text.as_deref().filter(|text| {
                    accepts_text
                        && text.chars().any(|character| !character.is_control())
                        && (matches!(event.logical_key, NativeKey::Character(_))
                            || event.logical_key == NativeKey::Named(NamedKey::Space))
                        && !window.modifiers.super_key()
                        && (!window.modifiers.control_key() || window.modifiers.alt_key())
                });
                let edit = accepts_text
                    .then(|| editing_key(&event.logical_key, window.modifiers))
                    .flatten();
                if let Some(edit) = edit {
                    changed = self.app.edit_text(edit);
                } else if let Some(text) = text {
                    changed = self.app.input_text(text);
                } else if let Some(key) = key_event(event.logical_key, window.modifiers) {
                    let single_press =
                        matches!(key, Key::Enter | Key::Space | Key::Tab | Key::BackTab);
                    if !event.repeat || !single_press {
                        changed = self.app.key(key);
                    }
                }
            }
            _ => {}
        }
        window.finish_input(&mut self.app, previous_volume, changed);
    }
}

/** 用窗口当前的交互音量依序消费反馈请求。 */
fn play_pending_sounds(app: &mut impl DesktopApp, volume: u8, session: &AudioSession) {
    while let Some(sound) = app.take_sound() {
        if volume > 0 {
            session.play(sound, volume);
        }
    }
}

/** 将带修饰键的系统按键转换为选区、撤销及重做动作。 */
fn editing_key(key: &NativeKey, modifiers: ModifiersState) -> Option<EditCommand<'static>> {
    if modifiers.alt_key() {
        return None;
    }
    if (modifiers.control_key() || modifiers.super_key())
        && let NativeKey::Character(text) = key
    {
        return match text.to_lowercase().as_str() {
            "a" => Some(EditCommand::SelectAll),
            "z" if modifiers.shift_key() => Some(EditCommand::Redo),
            "z" => Some(EditCommand::Undo),
            "y" => Some(EditCommand::Redo),
            _ => None,
        };
    }
    if modifiers.shift_key()
        && let Some(direction) = key_event(key.clone(), modifiers)
        && matches!(
            direction,
            Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End
        )
    {
        return Some(EditCommand::Extend(direction));
    }
    None
}

/** 把原生导航键与修饰键映射为框架按键。 */
fn key_event(key: NativeKey, modifiers: ModifiersState) -> Option<Key> {
    if modifiers.control_key() && matches!(key, NativeKey::Named(NamedKey::Enter)) {
        return Some(Key::ControlEnter);
    }
    if modifiers.control_key() || modifiers.super_key() || modifiers.alt_key() {
        return None;
    }
    Some(match key {
        NativeKey::Named(NamedKey::Tab) if modifiers.shift_key() => Key::BackTab,
        NativeKey::Named(NamedKey::Tab) => Key::Tab,
        NativeKey::Named(NamedKey::Enter) => Key::Enter,
        NativeKey::Named(NamedKey::Space) => Key::Space,
        NativeKey::Character(text) if text == " " => Key::Space,
        NativeKey::Named(NamedKey::ArrowLeft) => Key::Left,
        NativeKey::Named(NamedKey::ArrowRight) => Key::Right,
        NativeKey::Named(NamedKey::ArrowUp) => Key::Up,
        NativeKey::Named(NamedKey::ArrowDown) => Key::Down,
        NativeKey::Named(NamedKey::Home) => Key::Home,
        NativeKey::Named(NamedKey::End) => Key::End,
        NativeKey::Named(NamedKey::Escape) => Key::Escape,
        NativeKey::Named(NamedKey::Backspace) => Key::Backspace,
        NativeKey::Named(NamedKey::Delete) => Key::Delete,
        _ => return None,
    })
}
