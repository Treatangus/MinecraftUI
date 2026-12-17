//! Android 应用通过这个接口复用视口、输入转换和 Skia 表面提交。

use std::ffi::c_void;

use minecraftui_core::{Command, Insets, Key, Pointer};
use minecraftui_skia::{MAX_FRAME_BYTES, Renderer};

use crate::render_surface;

/// 应用负责生成绘制命令。宽高、安全边距和输入坐标均为逻辑像素。
pub trait AndroidApp {
    fn layout(&mut self, width: f32, height: f32);

    fn configure(&mut self, _font_scale: f32, _safe_area: Insets) {}

    fn draw(&mut self, now_ms: u64, render: impl FnOnce(&[Command]) -> bool) -> bool;

    /// 0 表示下一显示帧，None 表示等待外部唤醒。
    fn frame_delay(&self) -> Option<u64> {
        None
    }
}

/// 一个宿主拥有一份应用状态和渲染缓存，Surface 重新创建时可以继续使用。
pub struct AndroidHost<A> {
    pub app: A,
    renderer: Renderer,
    viewport: Option<(f32, f32)>,
    configuration: Option<(f32, Insets)>,
}

impl<A: AndroidApp> AndroidHost<A> {
    pub fn new(app: A) -> Self {
        Self {
            app,
            renderer: Renderer::new(),
            viewport: None,
            configuration: None,
        }
    }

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
        // 即使窗口大小相同，字体和安全区变化也需要重新测量。
        self.viewport = None;
    }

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

    /// 暂停或收到系统内存压力通知时释放可重建的图像和字形缓存。
    pub fn trim(&mut self) {
        self.renderer.trim();
    }

    /// 用实际缓冲区尺寸纠正旋转期间可能滞后的 Surface 回调。
    ///
    /// # Safety
    ///
    /// `env` 和 `surface` 必须属于当前 JNI 调用，且在方法返回前有效。
    pub unsafe fn render(
        &mut self,
        env: *mut c_void,
        surface: *mut c_void,
        density: f32,
        now_ms: u64,
    ) -> Option<u64> {
        if !density.is_finite() || density <= 0.0 {
            return None;
        }
        // SAFETY: 当前 JNI 调用持有 Surface 引用，像素借用在解锁前结束。
        let posted = unsafe {
            render_surface(env, surface, MAX_FRAME_BYTES, |frame| {
                self.resize(frame.width as f32 / density, frame.height as f32 / density);
                self.app.draw(now_ms, |commands| {
                    self.renderer.draw(
                        commands,
                        frame.pixels,
                        frame.width,
                        frame.height,
                        frame.row_bytes,
                        density,
                    )
                })
            })
        };
        posted.then(|| self.app.frame_delay()).flatten()
    }
}

/// 解析 Kotlin 宿主传来的指针事件编号，滚轮使用纵向增量。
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

/// 键盘和手柄使用相同的语义键编号。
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
