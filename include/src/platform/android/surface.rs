/*! 在 Activity 线程上提供 Android SurfaceView 缓冲区的写入入口。 */

use std::ffi::c_void;
use std::ptr::{self, NonNull};

/** 每通道八位且保留透明度的 Android 窗口格式。 */
const RGBA_8888: i32 = 1;
/** 四字节对齐且忽略透明度的 Android 窗口格式。 */
const RGBX_8888: i32 = 2;

/** 匹配原生窗口缓冲区布局，像素只在成功锁定期间有效。 */
#[repr(C)]
#[derive(Default)]
struct NativeBuffer {
    /** 实际图像的像素宽度。 */
    width: i32,
    /** 实际图像的像素高度。 */
    height: i32,
    /** 每行占用的像素单元数，可以大于图像宽度。 */
    stride: i32,
    /** 由原生窗口返回的像素存储格式。 */
    format: i32,
    /** 本次锁定期间有效的首行像素地址。 */
    bits: *mut c_void,
    /** 按原生接口布局保留的字段，不交给渲染器解释。 */
    reserved: [u32; 6],
}

#[link(name = "android")]
unsafe extern "C" {
    /** 从 Java 绘图表面取得拥有引用的原生窗口。 */
    fn ANativeWindow_fromSurface(env: *mut c_void, surface: *mut c_void) -> *mut c_void;
    /** 释放原生窗口引用。 */
    fn ANativeWindow_release(window: *mut c_void);
    /** 读取原生窗口缓冲区的像素宽度。 */
    fn ANativeWindow_getWidth(window: *mut c_void) -> i32;
    /** 读取原生窗口缓冲区的像素高度。 */
    fn ANativeWindow_getHeight(window: *mut c_void) -> i32;
    /** 锁定窗口缓冲区以便写入像素。 */
    fn ANativeWindow_lock(
        window: *mut c_void,
        buffer: *mut NativeBuffer,
        dirty_bounds: *mut c_void,
    ) -> i32;
    /** 结束缓冲区写入并将其提交给系统。 */
    fn ANativeWindow_unlockAndPost(window: *mut c_void) -> i32;
}

/** 已校验的可写表面视图，借用期不超过当前原生窗口锁。 */
pub struct Frame<'a> {
    /** 本帧独占的可写像素字节。 */
    pub pixels: &'a mut [u8],
    /** 有效绘制区域的物理像素宽度。 */
    pub width: usize,
    /** 有效绘制区域的物理像素高度。 */
    pub height: usize,
    /** 包含平台对齐留白的实际行跨度，单位为字节。 */
    pub row_bytes: usize,
}

/** 锁定当前表面缓冲区，在渲染完成后提交整帧。

# Safety

`env` 必须是当前线程的 JNI 环境，`surface` 必须在该线程和这次调用期间有效。
*/
pub unsafe fn render_surface(
    env: *mut c_void,
    surface: *mut c_void,
    max_frame_bytes: usize,
    render: impl FnOnce(Frame<'_>) -> bool,
) -> bool {
    /* SAFETY: 入口要求 JNI 参数在本次调用内有效。 */
    let Some(window) = (unsafe { Window::from_surface(env, surface) }) else {
        return false;
    };
    let Some(mut locked) = window.lock() else {
        return false;
    };
    let rendered = locked.frame(max_frame_bytes).is_some_and(render);
    locked.post() && rendered
}

/** 持有从 Java 表面取得的一次原生窗口引用。 */
pub(super) struct Window(/** 已取得强引用的原生窗口指针。 */ pub(super) NonNull<c_void>);

impl Window {
    /** 通过 JNI 引用取得独立的窗口强引用。调用方必须保证局部引用属于当前环境。 */
    pub(super) unsafe fn from_surface(env: *mut c_void, surface: *mut c_void) -> Option<Self> {
        if env.is_null() || surface.is_null() {
            return None;
        }
        /* SAFETY: JNI 调用期间局部引用有效，窗口由 Drop 对称释放。 */
        NonNull::new(unsafe { ANativeWindow_fromSurface(env, surface) }).map(Self)
    }

    /** 直接呈现前取得有效像素尺寸，不调用 ANativeWindow_lock。 */
    pub(super) fn size(&self) -> Option<(u32, u32)> {
        /* SAFETY: 本对象持有整个调用期间的窗口引用。 */
        let (width, height) = unsafe {
            (
                ANativeWindow_getWidth(self.0.as_ptr()),
                ANativeWindow_getHeight(self.0.as_ptr()),
            )
        };
        (width > 0 && height > 0).then_some((width as u32, height as u32))
    }

    /** 请求独占可写缓冲区，失败时不尝试访问像素。 */
    fn lock(&self) -> Option<LockedWindow<'_>> {
        let mut buffer = NativeBuffer::default();
        /* Skia 会更新整个画面，因此不指定局部脏区。 */
        let status = unsafe { ANativeWindow_lock(self.0.as_ptr(), &mut buffer, ptr::null_mut()) };
        (status == 0).then(|| LockedWindow {
            window: self,
            buffer,
            locked: true,
        })
    }
}

impl Drop for Window {
    /** 释放当前持有的原生窗口引用。 */
    fn drop(&mut self) {
        /* 释放 ANativeWindow_fromSurface 获取的独立引用。 */
        unsafe { ANativeWindow_release(self.0.as_ptr()) };
    }
}

/** 成功锁定后负责且仅负责一次解锁提交的窗口缓冲区。 */
struct LockedWindow<'a> {
    /** 在缓冲区解锁前保持有效的窗口引用。 */
    window: &'a Window,
    /** 平台返回的尺寸、行跨度和内存描述。 */
    buffer: NativeBuffer,
    /** 尚未完成解锁提交时为真。 */
    locked: bool,
}

impl LockedWindow<'_> {
    /** 校验格式、指针及长度后构造受借用约束的像素切片。 */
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
        /* SAFETY: 解锁前由当前线程独占像素，先初始化行尾填充，再构造 Rust 字节切片。 */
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

    /** 解锁并向窗口提交本帧，返回系统实际提交结果。 */
    fn post(mut self) -> bool {
        self.locked = false;
        /* 提交帧并归还 ANativeWindow_lock 锁定的缓冲区。 */
        unsafe { ANativeWindow_unlockAndPost(self.window.0.as_ptr()) == 0 }
    }
}

impl Drop for LockedWindow<'_> {
    /** 在提前退出时补齐解锁操作，已提交的缓冲区不重复提交。 */
    fn drop(&mut self) {
        if self.locked {
            /* 渲染异常退出时也要将缓冲区归还系统。 */
            unsafe { ANativeWindow_unlockAndPost(self.window.0.as_ptr()) };
        }
    }
}
