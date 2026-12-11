//! 场景、应用状态与各平台宿主共用的 Gallery 接口。

mod locales;
mod showcase;

use std::rc::Rc;

use minecraftui::{Bounds, Command, FrameObserver, Key, Pointer, Scene, Sound};
use showcase::Preview;

pub use minecraftui::{
    MinecraftFileLocation, MinecraftFilePicker, MinecraftFilePickerRequest,
    MinecraftFilePickerResult, MinecraftSelectedFile,
};

/// 可由宿主保存并在视图重建前恢复的 Gallery 导航状态。
pub struct GalleryNavigation {
    pub page: String,
    /// 手动选择的语言标签。空字符串表示跟随当前系统语言。
    pub language: String,
    pub compact_sidebar: Option<bool>,
    pub sidebar_scroll: f32,
    pub content_scroll: f32,
    pub examples_disabled: bool,
}

/// 由桌面、Android 和 iOS 宿主共用的声明式演示页面。
pub struct Gallery {
    scene: Scene,
    frame: FrameObserver,
    draw_buffer: Vec<Command>,
    preview: Preview,
    mask_started: Option<u64>,
}

impl Default for Gallery {
    fn default() -> Self {
        Self::new()
    }
}

impl Gallery {
    pub fn new() -> Self {
        let preview = Preview::new();
        Self {
            scene: showcase::mount(&preview),
            frame: FrameObserver::default(),
            draw_buffer: Vec::new(),
            preview,
            mask_started: None,
        }
    }

    pub fn file_picker(&self) -> &MinecraftFilePicker {
        &self.preview.picker
    }

    pub fn layout(&mut self, width: f32, height: f32) {
        if !(width.is_finite() && height.is_finite()) {
            return;
        }
        let (width, height) = (width.max(0.0), height.max(0.0));
        self.preview.resize(width, height);
        self.scene.layout(Bounds {
            width,
            height,
            ..Bounds::default()
        });
    }

    pub fn commands(&self) -> Vec<Command> {
        let mut commands = Vec::new();
        self.frame.track(|| self.scene.paint(&mut commands));
        commands
    }

    pub fn prepare_frame(&mut self, now_ms: u64) -> (bool, Vec<Command>) {
        (self.tick(now_ms), self.commands())
    }

    /// 在绘制回调结束后回收命令缓冲区供下一帧使用。
    pub fn with_prepared_frame<R>(
        &mut self,
        now_ms: u64,
        render: impl FnOnce(bool, &[Command]) -> R,
    ) -> R {
        let animated = self.tick(now_ms);
        self.frame.track(|| self.scene.paint(&mut self.draw_buffer));
        let result = render(animated, &self.draw_buffer);
        self.draw_buffer.clear();
        result
    }

    pub fn set_frame_waker(&self, waker: Option<Rc<dyn Fn()>>) {
        self.scene.set_frame_waker(waker.clone());
        self.frame.set_waker(waker);
    }

    /// 最近一次绘制后距离下一帧的毫秒数。
    pub fn frame_delay(&self) -> Option<u64> {
        self.scene.frame_delay()
    }

    /// 由宿主提供当前系统语言。
    pub fn set_locale(&self, language_tag: &str) {
        self.preview.set_system_locale(language_tag);
    }

    pub fn key(&mut self, key: Key) -> bool {
        self.scene.key(key)
    }

    pub fn accepts_text(&self) -> bool {
        self.scene.accepts_text()
    }

    pub fn text_multiline(&self) -> bool {
        self.scene.text_multiline()
    }

    pub fn input_text(&mut self, text: &str) -> bool {
        self.scene.input_text(text)
    }

    pub fn pointer(&mut self, pointer: Pointer) -> bool {
        self.scene.pointer(pointer)
    }

    /// 保留平台的触摸采样时间，供拖动控件计算速度。
    pub fn pointer_at(&mut self, pointer: Pointer, event_ms: u64) -> bool {
        self.scene.pointer_at(pointer, event_ms)
    }

    pub fn set_time(&mut self, ms: u64) {
        self.scene.set_time(ms);
    }

    pub fn tick(&mut self, ms: u64) -> bool {
        if self.preview.mask_visible() {
            // 完成一次自动结束的加载演示，使宿主无需额外计时器。
            let started = *self.mask_started.get_or_insert(ms);
            if ms.saturating_sub(started) >= 1800 {
                self.preview.close_mask();
                self.mask_started = None;
            }
        }
        self.scene.tick(ms)
    }

    pub fn take_sound(&mut self) -> Option<Sound> {
        self.scene
            .take_sound()
            .filter(|_| self.preview.enabled.get())
    }

    pub fn snapshot(&self) -> (bool, u8, u32) {
        // 保留旧宿主快照的计数字段位置，按钮展示不再累加。
        (self.preview.enabled.get(), self.preview.volume.get(), 0)
    }

    pub fn restore(&mut self, enabled: bool, volume: u8, _legacy_presses: u32) {
        self.preview.enabled.set(enabled);
        self.preview.volume.set(volume.min(100));
    }

    pub fn navigation_snapshot(&self) -> GalleryNavigation {
        self.preview.navigation_snapshot()
    }

    pub fn restore_navigation(&self, state: GalleryNavigation) {
        self.preview.restore_navigation(state);
    }

    pub fn segmented_level(&self) -> u8 {
        self.preview.intensity.get()
    }

    /// 恢复应用状态时，将旧值限制在当前演示的五个档位。
    pub fn restore_segmented_level(&self, level: u8) {
        self.preview
            .intensity
            .set(((level.min(100) + 12) / 25) * 25);
    }
}
