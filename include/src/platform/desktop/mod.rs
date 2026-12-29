/*! 桌面窗口将输入、后台唤醒和系统服务接到同一份 Application。 */
/** 打开桌面系统文件选择器并返回所选路径。 */
mod file_picker;

use crate::{Application, Command, EditCommand, Key, Pointer, Sound, TextInputState};
use file_picker::DesktopFilePicker;
/** 处理桌面窗口事件和绘制调度。 */
mod window;
/** 自定义桌面宿主可复用的窗口音效会话。 */
pub use minecraftui_audio::AudioSession;
/** 随渲染器分发的内置图标及字体许可原文。 */
pub use minecraftui_renderer::{MCUI_ICON_LICENSE, NOTO_LICENSE};
use std::{rc::Rc, sync::Arc};
/** 自定义桌面应用实现的事件接口以及主线程窗口入口。 */
pub use window::{DesktopApp, run};

/** 桌面适配器仅在启动原生窗口时分配。 */
struct Desktop {
    /** 与 Android 和无窗口宿主共用的应用。 */
    app: Application,
    /** 单窗口独占的原生文件选择任务。 */
    picker: DesktopFilePicker,
}

impl Application {
    /** 在当前主线程创建桌面窗口并运行事件循环，直至窗口关闭。 */
    pub fn run(self, title: &str) -> Result<(), Box<dyn std::error::Error>> {
        window::run(
            title,
            Desktop {
                app: self,
                picker: DesktopFilePicker::default(),
            },
        )
    }
}

impl DesktopApp for Desktop {
    /** 采用应用为本窗口指定的绘制策略。 */
    fn render_mode(&self) -> crate::RenderMode {
        self.app.render_mode()
    }

    /** 采用应用为本窗口指定的提交方式。 */
    fn presentation_mode(&self) -> crate::PresentationMode {
        self.app.presentation_mode()
    }

    /** 面板关闭时不采集宿主计时。 */
    #[cfg(feature = "inspector")]
    fn trace_enabled(&self) -> bool {
        self.app.inspecting()
    }

    /** 将上一次窗口实际提交结果交给检查器。 */
    #[cfg(feature = "inspector")]
    fn render_report(&self, report: String) {
        if let Some(inspector) = self.app.inspector() {
            inspector.report(report);
        }
    }

    /** 按每逻辑像素对应的物理像素数更新资源密度。 */
    fn set_device_scale(&mut self, scale: f32) {
        self.app.scene_mut().set_device_scale(scale);
    }
    /** 接收窗口内容区的逻辑宽高并重新布局。 */
    fn layout(&mut self, width: f32, height: f32) {
        self.app.resize(width, height);
    }

    /** 向当前界面分发逻辑坐标中的鼠标事件。 */
    fn pointer(&mut self, event: Pointer) -> bool {
        self.app.pointer(event)
    }

    /** 按采样时间分发具有手指最小命中区域的触屏事件。 */
    fn touch_at(&mut self, event: Pointer, ms: u64) -> bool {
        self.app.touch_at(event, ms)
    }

    /** 分发导航和快捷按键，返回事件是否已处理。 */
    fn key(&mut self, event: Key) -> bool {
        self.app.key(event)
    }

    /** 判断当前焦点是否需要输入法连接。 */
    fn accepts_text(&self) -> bool {
        self.app.accepts_text()
    }

    /** 提交输入法确认的文字或剪贴板文字。 */
    fn input_text(&mut self, text: &str) -> bool {
        self.app.input_text(text)
    }

    /** 分发预编辑、选区、删除及撤销命令。 */
    fn edit_text(&mut self, command: EditCommand<'_>) -> bool {
        self.app.edit_text(command)
    }
    /** 查询输入法当前会话及光标位置。 */
    fn text_state(&self) -> Option<TextInputState> {
        self.app.text_state()
    }

    /** 由当前编辑器判断是否允许读取、复制或剪切选区。 */
    fn clipboard(
        &mut self,
        action: crate::ClipboardAction,
        service: &mut dyn crate::Clipboard,
    ) -> bool {
        !self.app.inspecting() && self.app.scene_mut().clipboard(action, service)
    }

    /** 在派发本轮事件前更新单调时钟。 */
    fn set_time(&mut self, now_ms: u64) {
        self.app.set_time(now_ms);
    }

    /** 打开窗口时提供一次自定义反馈音资源。 */
    fn sound_assets(&self) -> Vec<(Sound, std::sync::Arc<[u8]>)> {
        self.app.sound_assets()
    }
    /** 取走下一条尚未消费的交互音效。 */
    fn take_sound(&mut self) -> Option<Sound> {
        self.app.take_sound()
    }

    /** 绑定窗口的重绘回调，表面释放时传入空值。 */
    fn set_frame_waker(&self, waker: Option<Rc<dyn Fn()>>) {
        self.app.set_frame_waker(waker);
    }

    /** 登记可从后台线程安全唤醒事件循环的通知函数。 */
    fn set_host_waker(&mut self, waker: Arc<dyn Fn() + Send + Sync>) {
        self.app.set_dispatch_waker(Some(waker.clone()));
        self.picker.set_waker(waker);
    }

    /** 停止输入和主动刷新，保留应用状态。 */
    fn suspend(&mut self) {
        self.app.suspend();
        self.app.trim_resources();
    }
    /** 在表面就绪后允许继续处理输入和帧请求。 */
    fn resume(&mut self) {
        self.app.resume();
    }

    /** 在同一帧完成文件选择回传、绘制命令提交及新请求派发。 */
    fn with_prepared_frame<R>(
        &mut self,
        now_ms: u64,
        render: impl FnOnce(bool, &[Command]) -> R,
    ) -> R {
        if let Some(channel) = self.app.file_picker() {
            self.picker.finish(&channel);
            let result = self.app.with_prepared_frame(now_ms, render);
            self.picker.start(&channel);
            result
        } else {
            self.app.with_prepared_frame(now_ms, render)
        }
    }

    /** 读取此窗口的反馈音量百分比。 */
    fn output_volume(&self) -> u8 {
        self.app.sound_volume()
    }

    /** 返回下次更新前的等待毫秒数，空值表示等待外部输入。 */
    fn frame_delay(&self) -> Option<u64> {
        self.app.frame_delay()
    }
}

#[cfg(windows)]
/** 返回操作系统首选的界面语言标签。 */
pub fn system_language() -> Option<String> {
    use windows_sys::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};

    let mut languages = 0;
    let mut size = 0;
    /* SAFETY: 用空缓冲区查询所需长度，两个输出参数均有效。 */
    if unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut languages,
            std::ptr::null_mut(),
            &mut size,
        )
    } == 0
        || size == 0
    {
        return None;
    }
    let mut buffer = vec![0u16; size as usize];
    /* SAFETY: 缓冲区有系统要求的 UTF-16 代码单元数量。 */
    if unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut languages,
            buffer.as_mut_ptr(),
            &mut size,
        )
    } == 0
    {
        return None;
    }
    let first = buffer.split(|unit| *unit == 0).next()?;
    (!first.is_empty()).then(|| String::from_utf16_lossy(first))
}

#[cfg(not(windows))]
/** 返回操作系统首选的界面语言标签。 */
pub fn system_language() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|key| std::env::var(key).ok())
        .find(|tag| !tag.trim().is_empty())
}
