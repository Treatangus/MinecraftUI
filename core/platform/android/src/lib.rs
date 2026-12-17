//! 在 Activity 线程上提供 Android SurfaceView 缓冲区的写入入口。

#![cfg(target_os = "android")]

mod host;

pub use host::{AndroidApp, AndroidHost, key_from_code, pointer_from_action};

use std::ffi::c_void;
use std::ptr::{self, NonNull};

const RGBA_8888: i32 = 1;
const RGBX_8888: i32 = 2;

#[repr(C)]
#[derive(Default)]
struct NativeBuffer {
    width: i32,
    height: i32,
    stride: i32,
    format: i32,
    bits: *mut c_void,
    reserved: [u32; 6],
}

#[link(name = "android")]
unsafe extern "C" {
    fn ANativeWindow_fromSurface(env: *mut c_void, surface: *mut c_void) -> *mut c_void;
    fn ANativeWindow_release(window: *mut c_void);
    fn ANativeWindow_lock(
        window: *mut c_void,
        buffer: *mut NativeBuffer,
        dirty_bounds: *mut c_void,
    ) -> i32;
    fn ANativeWindow_unlockAndPost(window: *mut c_void) -> i32;
}

pub struct Frame<'a> {
    pub pixels: &'a mut [u8],
    pub width: usize,
    pub height: usize,
    pub row_bytes: usize,
}

/// 锁定当前表面缓冲区，在渲染完成后提交整帧。
///
/// # Safety
///
/// `env` 必须是当前线程的 JNI 环境，`surface` 必须在该线程和这次调用期间有效。
pub unsafe fn render_surface(
    env: *mut c_void,
    surface: *mut c_void,
    max_frame_bytes: usize,
    render: impl FnOnce(Frame<'_>) -> bool,
) -> bool {
    if env.is_null() || surface.is_null() {
        return false;
    }
    // SAFETY: JNI 调用期间局部引用有效，ANativeWindow 会取得独立引用。
    let Some(window) = NonNull::new(unsafe { ANativeWindow_fromSurface(env, surface) }) else {
        return false;
    };
    let window = Window(window);
    let Some(mut locked) = window.lock() else {
        return false;
    };
    let rendered = locked.frame(max_frame_bytes).is_some_and(render);
    locked.post() && rendered
}

struct Window(NonNull<c_void>);

impl Window {
    fn lock(&self) -> Option<LockedWindow<'_>> {
        let mut buffer = NativeBuffer::default();
        // Skia 会更新整个画面，因此不指定局部脏区。
        let status = unsafe { ANativeWindow_lock(self.0.as_ptr(), &mut buffer, ptr::null_mut()) };
        (status == 0).then(|| LockedWindow {
            window: self,
            buffer,
            locked: true,
        })
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // 释放 ANativeWindow_fromSurface 获取的独立引用。
        unsafe { ANativeWindow_release(self.0.as_ptr()) };
    }
}

struct LockedWindow<'a> {
    window: &'a Window,
    buffer: NativeBuffer,
    locked: bool,
}

impl LockedWindow<'_> {
    fn frame(&mut self, max_frame_bytes: usize) -> Option<Frame<'_>> {
        let buffer = &self.buffer;
        if !matches!(buffer.format, RGBA_8888 | RGBX_8888)
            || buffer.width <= 0
            || buffer.height <= 0
            || buffer.stride < buffer.width
            || buffer.bits.is_null()
        {
            return None;
        }
        let width = buffer.width as usize;
        let height = buffer.height as usize;
        let row_bytes = (buffer.stride as usize).checked_mul(4)?;
        let length = row_bytes.checked_mul(height)?;
        if length > max_frame_bytes || length > isize::MAX as usize {
            return None;
        }
        // SAFETY: 解锁前由当前线程独占像素，先初始化行尾填充，再构造 Rust 字节切片。
        let pixels = unsafe {
            let bits = buffer.bits.cast::<u8>();
            bits.write_bytes(0, length);
            std::slice::from_raw_parts_mut(bits, length)
        };
        Some(Frame {
            pixels,
            width,
            height,
            row_bytes,
        })
    }

    fn post(mut self) -> bool {
        self.locked = false;
        // 提交帧并归还 ANativeWindow_lock 锁定的缓冲区。
        unsafe { ANativeWindow_unlockAndPost(self.window.0.as_ptr()) == 0 }
    }
}

impl Drop for LockedWindow<'_> {
    fn drop(&mut self) {
        if self.locked {
            // 渲染异常退出时也要将缓冲区归还系统。
            unsafe { ANativeWindow_unlockAndPost(self.window.0.as_ptr()) };
        }
    }
}
