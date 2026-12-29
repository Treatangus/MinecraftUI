/*! Android 应用通过这个接口复用视口、输入转换和 Skia 表面提交。 */

use std::ffi::c_void;

use minecraftui_audio::AudioSession;
#[cfg(feature = "inspector")]
use minecraftui_renderer::RenderStage;
use minecraftui_renderer::{
    FrameUpdate, MAX_FRAME_BYTES, PresentError, PresentationMode, RenderMode, RenderPath, Renderer,
    RetainedFrame, Swapchain,
};
use minecraftui_runtime::{Command, FrameReport, FrameSchedule, Insets, Key, Pointer, Sound};

use super::surface::{Window, render_surface};

/** 应用负责生成绘制命令。宽高、安全边距和输入坐标均为逻辑像素。 */
pub trait AndroidApp {
    /** 选择当前窗口的绘制后端。 */
    fn render_mode(&self) -> RenderMode {
        RenderMode::from_env()
    }
    /** 自动模式沿用 Kotlin 宿主在新表面上的提交偏好。 */
    fn presentation_mode(&self) -> PresentationMode {
        PresentationMode::from_env()
    }

    /** 返回当前窗口的检查器。自定义宿主可以只接收文本报告。 */
    #[cfg(feature = "inspector")]
    fn render_inspector(&self) -> Option<&crate::Inspector> {
        None
    }

    /** 仅在开发面板可见期间启用分段计时。 */
    #[cfg(feature = "inspector")]
    fn trace_enabled(&self) -> bool {
        self.render_inspector()
            .is_some_and(crate::Inspector::is_open)
    }
    /** 接收本次成功提交后的实际渲染报告。 */
    #[cfg(feature = "inspector")]
    fn render_report(&self, report: String) {
        if let Some(inspector) = self.render_inspector() {
            inspector.report(report);
        }
    }

    /** 收到内存压力时同步释放可再生资源。 */
    fn trim_resources(&mut self) {}
    /** 在布局前报告每个逻辑像素对应的物理像素数。 */
    fn set_device_scale(&mut self, _scale: f32) {}
    /** 把可用窗口宽高交给应用重新布局。 */
    fn layout(&mut self, width: f32, height: f32);

    /** 宿主暂停时停止当前交互和主动刷新。 */
    fn suspend(&mut self) {}
    /** 恢复原有场景并允许处理新输入。 */
    fn resume(&mut self) {}

    /** 接收系统字体缩放和安全区域留白。 */
    fn configure(&mut self, _font_scale: f32, _safe_area: Insets) {}

    /** 按给定的单调时刻准备命令并交给宿主绘制，返回本帧处理结果。 */
    fn draw(&mut self, now_ms: u64, render: impl FnOnce(&[Command]) -> bool) -> bool;

    /** 逻辑窗口打开时获取一次应用的音效目录。 */
    fn sound_assets(&self) -> Vec<(Sound, std::sync::Arc<[u8]>)> {
        Vec::new()
    }
    /** 取走本窗口下一次待播放的有效反馈音。 */
    fn take_sound(&mut self) -> Option<Sound> {
        None
    }

    /** 0 静音，100 原始音量。 */
    fn sound_volume(&self) -> u8 {
        100
    }

    /** 0 表示下一显示帧，None 表示等待外部唤醒。 */
    fn frame_delay(&self) -> Option<u64> {
        None
    }
}

/** 一个宿主拥有一份应用状态和渲染缓存，Surface 重新创建时可以继续使用。 */
pub struct AndroidHost<A> {
    /** 随逻辑窗口保留的应用状态，表面更换时继续使用。 */
    pub app: A,
    /** 在同一窗口复用的 Skia 渲染器和资源缓存。 */
    renderer: Renderer,
    /** 用于局部重绘和重新提交的像素及上一帧记录。 */
    frame: RetainedFrame,
    /** 控制提交失败后的有限补画与暂停。 */
    schedule: FrameSchedule,
    /** 窗口生命周期是否已暂停。 */
    suspended: bool,
    /** 上次交给应用的布局宽高，用于跳过重复通知。 */
    viewport: Option<(f32, f32)>,
    /** 最近提交的字号倍率与安全区域。 */
    configuration: Option<(f32, Insets)>,
    /** 本轮窗口是否已准备好短反馈音资源。 */
    sound_ready: bool,
    /** 窗口独享的短音效播放会话。 */
    audio: AudioSession,
    /** 仅统计已交给原生窗口的帧。复用旧画面时不重复计算渲染路径。 */
    posted: PostedFrames,
    /** 仅在创建新表面时接受直接呈现请求。 */
    presentation: Presentation,
}

/** 窗口累计提交量。只在诊断请求时格式化，正常帧无需分配字符串。 */
#[derive(Default)]
struct PostedFrames {
    /** 来自 Skia CPU 光栅器的提交数，包括自动回退。 */
    cpu: u64,
    /** 已接受的 Vulkan 提交总数，包含交换链和离屏回读。 */
    vulkan: u64,
    /** 直接复制保留像素的提交数。 */
    reused: u64,
    /** 队列接受的交换链呈现帧，不含离屏回读。 */
    swapchain: u64,
}

/** 一个表面只尝试一种生产者，直接路径失败后锁定为保留帧直至表面重建。 */
#[derive(Default)]
struct Presentation {
    /** 当前表面是否优先尝试交换链。 */
    requested: bool,
    /** 已建立的直接呈现窗口。 */
    direct: Option<DirectWindow>,
    /** 最近一次导致本表面回退的阶段。 */
    fallback: Option<PresentError>,
    /** 连续临时错误只允许重试一次。 */
    retried: bool,
}

/** 交换链必须先于它依赖的窗口强引用释放。 */
struct DirectWindow {
    /** 持有设备、表面和呈现信号。 */
    chain: Swapchain,
    /** 保证整个交换链生命周期内窗口有效。 */
    window: Window,
}

impl<A: AndroidApp> AndroidHost<A> {
    /** 原生表面建立或销毁时清除旧生产者。只对新表面允许首次选择交换链。 */
    pub fn surface_changed(&mut self, use_swapchain: bool) {
        #[cfg(feature = "inspector")]
        if let Some(inspector) = self.app.render_inspector() {
            inspector.reset_render_sample();
        }
        self.presentation = Presentation {
            requested: self
                .app
                .presentation_mode()
                .prefers_swapchain(self.renderer.mode(), use_swapchain),
            ..Default::default()
        };
        self.frame = RetainedFrame::default();
        self.schedule.suspend();
    }

    /** 仅原生窗口更换时重建设备，旋转或调整大小由交换链处理。 */
    fn present(&mut self, window: Window, density: f32, now_ms: u64) -> Result<(), PresentError> {
        let size = window.size().ok_or(PresentError::OutOfDate)?;
        if self
            .presentation
            .direct
            .as_ref()
            .is_none_or(|direct| direct.window.0 != window.0)
        {
            self.presentation.direct = None;
            /* SAFETY: DirectWindow 先析构交换链，再释放传入的原生窗口引用。 */
            let chain = unsafe { Swapchain::open_android(window.0, &self.renderer) }?;
            self.presentation.direct = Some(DirectWindow { chain, window });
        }
        self.app.set_device_scale(density);
        self.resize(size.0 as f32 / density, size.1 as f32 / density);
        let direct = self
            .presentation
            .direct
            .as_mut()
            .ok_or(PresentError::SurfaceLost)?;
        let mut result = Err(PresentError::Submit);
        self.app.draw(now_ms, |commands| {
            #[cfg(feature = "inspector")]
            self.renderer.stage(RenderStage::Prepare);
            result = direct
                .chain
                .draw(&mut self.renderer, commands, size, density);
            result.is_ok()
        });
        result
    }

    /** 装配当前窗口的应用、渲染状态和反馈音，不依赖已经存在的表面。 */
    pub fn new(app: A) -> Self {
        Self {
            audio: AudioSession::new(app.sound_assets()),
            renderer: Renderer::with_mode(app.render_mode()),
            app,
            frame: RetainedFrame::default(),
            posted: PostedFrames::default(),
            presentation: Presentation::default(),
            schedule: FrameSchedule::default(),
            suspended: false,
            viewport: None,
            configuration: None,
            sound_ready: false,
        }
    }

    /** 校验系统配置，仅在字体或安全区域改变时通知应用。 */
    pub fn configure(&mut self, font_scale: f32, safe_area: Insets) {
        let edges = [
            safe_area.left,
            safe_area.top,
            safe_area.right,
            safe_area.bottom,
        ];
        if !font_scale.is_finite()
            || font_scale <= 0.0
            || edges.iter().any(|edge| !edge.is_finite() || *edge < 0.0)
            || self.configuration == Some((font_scale, safe_area))
        {
            return;
        }
        self.app.configure(font_scale, safe_area);
        self.configuration = Some((font_scale, safe_area));
        /* 即使窗口大小相同，字体和安全区变化也需要重新测量。 */
        self.viewport = None;
    }

    /** 仅在有效视口发生变化时重新布局。 */
    pub fn resize(&mut self, width: f32, height: f32) {
        if width.is_finite()
            && height.is_finite()
            && width > 0.0
            && height > 0.0
            && self.viewport != Some((width, height))
        {
            self.app.layout(width, height);
            self.viewport = Some((width, height));
        }
    }

    /** 宿主在渲染后自动调用。需要更低延迟时也可在输入事件后调用。 */
    pub fn play_pending_sounds(&mut self) {
        let volume = self.app.sound_volume();
        if volume == 0 {
            while self.app.take_sound().is_some() {}
            if self.sound_ready {
                self.audio.stop();
                self.sound_ready = false;
            }
            return;
        }
        if !self.sound_ready {
            self.audio.prepare();
            self.sound_ready = true;
        }
        while let Some(sound) = self.app.take_sound() {
            self.audio.play(sound, volume);
        }
    }

    /** Activity 暂停时丢弃待播音效，终止播放并释放重建成本低的缓存。 */
    pub fn pause(&mut self) {
        self.suspended = true;
        self.schedule.suspend();
        self.app.suspend();
        while self.app.take_sound().is_some() {}
        self.audio.stop();
        self.sound_ready = false;
        self.trim();
    }

    /** 恢复界面时保留已挂载的控件。新表面首次提交完整画面。 */
    pub fn resume(&mut self) {
        if self.suspended {
            self.suspended = false;
            self.app.resume();
        }
    }

    /** 暂停或收到系统内存压力通知时释放可重建的图像和字形缓存。 */
    pub fn trim(&mut self) {
        self.presentation.direct = None;
        self.app.trim_resources();
        self.frame = RetainedFrame::default();
        self.renderer.trim();
    }

    /** 查询执行策略、实际提交计数、最近一次错误或回退原因及 Vulkan 设备。 */
    pub fn render_status(&self) -> String {
        let direct = self.presentation.direct.as_ref();
        let presentation = if direct.is_some() {
            "swapchain"
        } else {
            "buffer"
        };
        let adapter = direct
            .map(|p| p.chain.adapter())
            .or_else(|| self.renderer.vulkan_adapter());
        let direct_issue = self
            .presentation
            .fallback
            .map(|reason| format!("{reason:?}"))
            .unwrap_or_else(|| "none".into());
        let issue = match self.renderer.last_render() {
            Some(Ok(report)) => report.fallback.map(|error| format!("fallback:{error:?}")),
            Some(Err(error)) => Some(format!("error:{error:?}")),
            None => None,
        };
        format!(
            "mode={:?} presentation={presentation} swapchain={} direct_issue={direct_issue} cpu={} vulkan={} reused={} issue={} adapter={}",
            self.renderer.mode(),
            self.posted.swapchain,
            self.posted.cpu,
            self.posted.vulkan,
            self.posted.reused,
            issue.as_deref().unwrap_or("none"),
            adapter.unwrap_or("none")
        )
    }

    /** 只统计已成功交给窗口的帧。实时页和悬浮监测使用系统下一次显示回调。 */
    fn submitted(&mut self, update: FrameUpdate, direct: bool) -> FrameReport {
        if direct {
            self.posted.swapchain += 1;
            self.posted.vulkan += 1;
        } else if update == FrameUpdate::Unchanged {
            self.posted.reused += 1;
        } else if let Some(Ok(report)) = self.renderer.last_render() {
            match report.path {
                RenderPath::Cpu => self.posted.cpu += 1,
                RenderPath::Vulkan => self.posted.vulkan += 1,
            }
        }
        #[cfg(feature = "inspector")]
        if let Some((end, elapsed)) = self.renderer.submission_timing() {
            let inspector = self.app.render_inspector();
            if let Some(tool) = inspector
                && let Some(Ok(report)) = self.renderer.last_render()
            {
                tool.record_submission(end, elapsed, report.path == RenderPath::Vulkan, direct);
            }
            let target = if direct { "Swapchain" } else { "ANativeWindow" };
            /* 悬浮时只更新数值，不逐帧拼接隐藏的详细报告。 */
            if !inspector.is_some_and(crate::Inspector::floating)
                && let Some(mut report) = self.renderer.finish_trace(update, target)
            {
                if direct {
                    report.push_str(&format!("\nSwapchain frames  {}", self.posted.swapchain));
                } else if let Some(error) = self.presentation.fallback {
                    report.push_str(&format!("\nSwapchain fallback  {error:?}"));
                }
                self.app.render_report(report);
            }
            if inspector.is_some_and(crate::Inspector::monitoring) {
                return self.schedule.presented(Some(0));
            }
        }
        self.schedule.presented(self.app.frame_delay())
    }

    /** 用实际缓冲区尺寸纠正旋转期间可能滞后的 Surface 回调。

    # Safety

    `env` 和 `surface` 必须属于当前 JNI 调用，且在方法返回前有效。
    */
    pub unsafe fn render(
        &mut self,
        env: *mut c_void,
        surface: *mut c_void,
        density: f32,
        now_ms: u64,
    ) -> FrameReport {
        if self.suspended {
            return self.schedule.suspend();
        }
        if !density.is_finite() || density <= 0.0 {
            return self.schedule.failed(false);
        }
        #[cfg(feature = "inspector")]
        self.renderer.start_trace(self.app.trace_enabled());
        if self.presentation.requested && self.presentation.fallback.is_none() {
            /* SAFETY: 在任何 CPU 窗口锁之前独立取得引用，表面销毁回调负责释放。 */
            let Some(window) = (unsafe { Window::from_surface(env, surface) }) else {
                return self.schedule.failed(true);
            };
            let result = self.present(window, density, now_ms);
            self.play_pending_sounds();
            return match result {
                Ok(()) => {
                    self.presentation.retried = false;
                    self.submitted(FrameUpdate::Full, true)
                }
                Err(error) => {
                    if error.can_retry() && !self.presentation.retried {
                        if !error.can_reuse_device() {
                            self.presentation.direct = None;
                        }
                        self.presentation.retried = true;
                    } else {
                        /* 必须先释放 Vulkan 生产者，再允许下一帧走软件窗口锁。 */
                        self.presentation.direct = None;
                        self.presentation.fallback = Some(error);
                        self.frame = RetainedFrame::default();
                    }
                    self.schedule.failed(true)
                }
            };
        }
        let mut draw_failed = false;
        let mut painted = FrameUpdate::Unchanged;
        /* SAFETY: 当前 JNI 调用持有 Surface 引用，像素借用在解锁前结束。 */
        let posted = unsafe {
            render_surface(env, surface, MAX_FRAME_BYTES, |frame| {
                #[cfg(feature = "inspector")]
                self.renderer.stage(RenderStage::Acquire);
                self.app.set_device_scale(density);
                self.resize(frame.width as f32 / density, frame.height as f32 / density);
                self.app.draw(now_ms, |commands| {
                    #[cfg(feature = "inspector")]
                    self.renderer.stage(RenderStage::Prepare);
                    match self.frame.draw(
                        &mut self.renderer,
                        commands,
                        frame.width,
                        frame.height,
                        density,
                    ) {
                        Ok(update) => {
                            painted = update;
                            #[cfg(feature = "inspector")]
                            if update == FrameUpdate::Unchanged {
                                self.renderer.stage(RenderStage::Prepare);
                            }
                            /* 原生交换缓冲没有可靠的帧龄。共用局部重绘，提交时仍完整复制所有有效行。 */
                            let width = frame.width * 4;
                            for (line, source) in frame
                                .pixels
                                .chunks_exact_mut(frame.row_bytes)
                                .zip(self.frame.pixels().chunks_exact(width))
                            {
                                line[..width].copy_from_slice(source);
                            }
                            #[cfg(feature = "inspector")]
                            self.renderer.stage(RenderStage::Copy);
                            true
                        }
                        Err(error) => {
                            draw_failed = true;
                            eprintln!("Android Skia render failed: {error}");
                            false
                        }
                    }
                })
            })
        };
        #[cfg(feature = "inspector")]
        self.renderer.stage(RenderStage::Present);
        self.play_pending_sounds();
        if posted {
            self.submitted(painted, false)
        } else {
            self.schedule.failed(!draw_failed)
        }
    }
}

/** 解析 Kotlin 宿主传来的指针事件编号，滚轮使用纵向增量。 */
pub fn pointer_from_action(action: i32, x: f32, y: f32) -> Option<Pointer> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    Some(match action {
        0 => Pointer::Move { x, y },
        1 => Pointer::Down { x, y },
        2 => Pointer::Up { x, y },
        3 => Pointer::Cancel,
        4 => Pointer::Scroll { delta_y: y },
        _ => return None,
    })
}

/** 键盘和手柄使用相同的语义键编号。 */
pub fn key_from_code(code: i32) -> Option<Key> {
    Some(match code {
        0 => Key::Tab,
        1 => Key::BackTab,
        2 => Key::Enter,
        3 => Key::Space,
        4 => Key::Left,
        5 => Key::Right,
        6 => Key::Up,
        7 => Key::Down,
        8 => Key::Home,
        9 => Key::End,
        10 => Key::Escape,
        11 => Key::Backspace,
        12 => Key::Delete,
        _ => return None,
    })
}
