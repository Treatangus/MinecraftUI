mod file_picker;

use std::{rc::Rc, sync::Arc};

use minecraftui_core::{Command, Key, Pointer, Sound};
use minecraftui_gallery::Gallery;
use minecraftui_winit::DesktopApp;

struct App(Gallery, file_picker::DesktopFilePicker);

impl DesktopApp for App {
    fn layout(&mut self, width: f32, height: f32) {
        self.0.layout(width, height);
    }

    fn commands(&self) -> Vec<Command> {
        self.0.commands()
    }

    fn pointer(&mut self, event: Pointer) -> bool {
        let changed = self.0.pointer(event);
        self.1.start(&self.0);
        changed
    }

    fn key(&mut self, event: Key) -> bool {
        let changed = self.0.key(event);
        self.1.start(&self.0);
        changed
    }

    fn accepts_text(&self) -> bool {
        self.0.accepts_text()
    }

    fn input_text(&mut self, text: &str) -> bool {
        self.0.input_text(text)
    }

    fn tick(&mut self, now_ms: u64) -> bool {
        self.0.tick(now_ms)
    }

    fn set_time(&mut self, now_ms: u64) {
        self.0.set_time(now_ms);
    }

    fn take_sound(&mut self) -> Option<Sound> {
        self.0.take_sound()
    }

    fn set_frame_waker(&self, waker: Option<Rc<dyn Fn()>>) {
        self.0.set_frame_waker(waker);
    }

    fn set_host_waker(&mut self, waker: Arc<dyn Fn() + Send + Sync>) {
        self.1.set_waker(waker);
    }

    fn host_event(&mut self) {
        self.1.finish(&self.0);
    }

    fn with_prepared_frame<R>(
        &mut self,
        now_ms: u64,
        render: impl FnOnce(bool, &[Command]) -> R,
    ) -> R {
        self.0.with_prepared_frame(now_ms, render)
    }

    fn output_volume(&self) -> u8 {
        let (enabled, volume, _) = self.0.snapshot();
        if enabled { volume } else { 0 }
    }

    fn frame_delay(&self) -> Option<u64> {
        self.0.frame_delay()
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|argument| argument == "--licenses")
    {
        print!("{}", minecraftui_winit::NOTO_LICENSE);
        println!("\n{}", minecraftui_winit::MCUI_ICON_LICENSE);
        return Ok(());
    }
    let gallery = Gallery::new();
    // 环境变量可覆盖操作系统的首选界面语言。
    let language = std::env::var("MINECRAFTUI_LANG")
        .ok()
        .filter(|tag| !tag.trim().is_empty())
        .or_else(system_language);
    if let Some(language) = language {
        gallery.set_locale(&language);
    }
    minecraftui_winit::run(
        "minecraftUI",
        App(gallery, file_picker::DesktopFilePicker::default()),
    )
}

#[cfg(windows)]
fn system_language() -> Option<String> {
    use windows_sys::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};

    let mut languages = 0;
    let mut size = 0;
    // SAFETY: 用空缓冲区查询所需长度，两个输出参数均有效。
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
    // SAFETY: 缓冲区有系统要求的 UTF-16 代码单元数量。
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
fn system_language() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|key| std::env::var(key).ok())
        .find(|tag| !tag.trim().is_empty())
}
