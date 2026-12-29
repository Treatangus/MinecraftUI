/*! 为 UIKit 提供窗口创建、输入、绘制、音效和资源释放的 C 接口。 */
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::slice;

use minecraftui::{Key, MAX_FRAME_BYTES, Pointer, Renderer, Sound};
use minecraftui_gallery::Gallery;

/** 由 UIKit 主线程持有的 Gallery 窗口及 Skia 光栅器。 */
pub struct Host {
    /** 仅属于此 UIKit 视图的展示窗口与导航偏好。 */
    gallery: Gallery,
    /** 在视图各帧间复用资源的 Skia 渲染器。 */
    renderer: Renderer,
    /** 已通知框架的视口逻辑宽高。 */
    viewport: (f32, f32),
}

/** 创建由 UIKit 主线程独占的窗口。创建失败返回空指针，成功后需要调用销毁入口。 */
#[unsafe(no_mangle)]
pub extern "C" fn minecraftui_ios_create() -> *mut Host {
    catch_unwind(|| {
        Box::into_raw(Box::new(Host {
            gallery: Gallery::new(),
            renderer: Renderer::new(),
            viewport: (0.0, 0.0),
        }))
    })
    .unwrap_or(std::ptr::null_mut())
}

/** 释放 iOS 宿主和它持有的窗口资源。

# Safety
`host` 是 `minecraftui_ios_create` 返回且尚未释放的唯一句柄。销毁须在主线程执行且没有进行中的调用。
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_destroy(host: *mut Host) {
    if !host.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            /* SAFETY: 调用者拥有尚未释放的句柄。 */
            drop(unsafe { Box::from_raw(host) });
        }));
    }
}

/** 原生视图在主线程安排下一帧的回调类型。 */
type WakeFrame = extern "C" fn(*mut c_void);

/** 安装 UIKit 的帧唤醒回调，传入空回调可注销。

# Safety
主线程独占有效的 `host`。在回调替换或宿主销毁之前，调用者必须保证上下文有效。回调不可重入当前宿主。
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_set_frame_waker(
    host: *mut Host,
    callback: Option<WakeFrame>,
    context: *mut c_void,
) {
    /* SAFETY: UIKit 持有上下文，并在主线程上执行回调。 */
    unsafe {
        with_host(host, (), |host| {
            let waker = callback.map(|callback| Rc::new(move || callback(context)) as Rc<dyn Fn()>);
            host.gallery.window.set_frame_waker(waker);
        });
    }
}

/** 解析系统语言标签，忽略空标签和无效 UTF-8。

# Safety
有效宿主与语言标签的 `length` 字节在 UIKit 主线程上借用。
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_set_locale(
    host: *mut Host,
    tag: *const u8,
    length: usize,
) {
    if tag.is_null() || length == 0 || length > 1024 {
        return;
    }
    /* SAFETY: 调用方保证字节在这次同步调用期间有效。 */
    let bytes = unsafe { slice::from_raw_parts(tag, length) };
    if let Ok(tag) = std::str::from_utf8(bytes) {
        /* SAFETY: UIKit 在主线程同步借用宿主句柄。 */
        unsafe { with_host(host, (), |host| host.gallery.state.set_locale(tag)) };
    }
}

/** 应用系统字体缩放比例，仅接受有限的正数。

# Safety
调用者在 UIKit 主线程上独占借用有效的宿主句柄。
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_set_font_scale(host: *mut Host, scale: f32) {
    if scale.is_finite() && scale > 0.0 {
        /* SAFETY: 字号更新与绘制在同一线程串行执行。 */
        unsafe {
            with_host(host, (), |host| {
                host.gallery.window.scene_mut().set_font_scale(scale);
                host.viewport = (0.0, 0.0);
            });
        }
    }
}

/** 将当前命令绘制到调用方提供的 RGBA 缓冲区。

# Safety
UIKit 在主线程独占有效的 `host` 和至少 `capacity` 字节的可写 `pixels`。
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_draw(
    host: *mut Host,
    pixels: *mut u8,
    width: usize,
    height: usize,
    row_bytes: usize,
    capacity: usize,
    scale: f32,
) -> bool {
    /* SAFETY: 调用方在本次绘制期间提供有效句柄与输出缓冲区。 */
    unsafe {
        draw_host(
            host,
            pixels,
            (width, height),
            row_bytes,
            capacity,
            scale,
            None,
        )
        .0
    }
}

/** 按时间戳准备并绘制一帧，并告知宿主是否仍有动画。

# Safety
UIKit 在主线程独占有效的 `host` 和至少 `capacity` 字节的可写 `pixels`。非空的 `animated` 指向独立可写的布尔值。
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_render(
    host: *mut Host,
    pixels: *mut u8,
    width: usize,
    height: usize,
    row_bytes: usize,
    capacity: usize,
    scale: f32,
    now: u64,
    animated: *mut bool,
) -> bool {
    if animated.is_null() {
        return false;
    }
    /* SAFETY: 调用方在本帧期间提供有效句柄与输出缓冲区。 */
    let (drawn, needs_another_frame) = unsafe {
        draw_host(
            host,
            pixels,
            (width, height),
            row_bytes,
            capacity,
            scale,
            Some(now),
        )
    };
    /* SAFETY: UIKit 在整次调用中持有独立、可写的结果字段。 */
    unsafe { *animated = drawn && needs_another_frame };
    drawn
}

/** 将当前界面绘制到 iOS 宿主提供的缓冲区。 */
unsafe fn draw_host(
    host: *mut Host,
    pixels: *mut u8,
    (width, height): (usize, usize),
    row_bytes: usize,
    capacity: usize,
    scale: f32,
    now: Option<u64>,
) -> (bool, bool) {
    let Some(required) = row_bytes.checked_mul(height) else {
        return (false, false);
    };
    if required == 0
        || required > capacity
        || required > MAX_FRAME_BYTES
        || pixels.is_null()
        || !scale.is_finite()
        || scale < 1.0
    {
        return (false, false);
    }
    /* SAFETY: UIKit 保证缓冲区可写并由本次调用独占。 */
    let pixels = unsafe { slice::from_raw_parts_mut(pixels, required) };
    /* SAFETY: UIKit 在主线程同步借用宿主句柄。 */
    unsafe {
        with_host(host, (false, false), |host| {
            let view = (width as f32 / scale, height as f32 / scale);
            if view != host.viewport {
                host.gallery.window.resize(view.0, view.1);
                host.viewport = view;
            }
            let mut draw = |animated, commands: &[minecraftui::Command]| {
                let drawn = host
                    .renderer
                    .draw(commands, pixels, width, height, row_bytes, scale);
                (drawn, animated)
            };
            if let Some(now) = now {
                host.gallery.window.with_prepared_frame(now, draw)
            } else {
                draw(false, &host.gallery.window.commands())
            }
        })
    }
}

/** 转交触摸或指针事件，返回场景是否处理。

# Safety
`host` 是主线程上有效且独占借用的宿主句柄。
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_pointer(
    host: *mut Host,
    kind: u8,
    x: f32,
    y: f32,
    now: u64,
    touch: bool,
) -> bool {
    if !x.is_finite() || !y.is_finite() {
        return false;
    }
    let event = match kind {
        0 => Pointer::Down { x, y },
        1 => Pointer::Move { x, y },
        2 => Pointer::Up { x, y },
        3 => Pointer::Cancel,
        _ => return false,
    };
    /* SAFETY: UIKit 在主线程同步借用宿主句柄。 */
    unsafe {
        with_host(host, false, |host| {
            if touch {
                host.gallery.window.touch_at(event, now)
            } else {
                host.gallery.window.pointer_at(event, now)
            }
        })
    }
}

/** 转交硬件按键，忽略未知键码。

# Safety
`host` 是主线程上有效且独占借用的宿主句柄。
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_key(host: *mut Host, raw: u8, now: u64) -> bool {
    let key = match raw {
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
        _ => return false,
    };
    /* SAFETY: UIKit 在主线程同步借用宿主句柄。 */
    unsafe {
        with_host(host, false, |host| {
            host.gallery.window.set_time(now);
            host.gallery.window.key(key)
        })
    }
}

/** 查询当前焦点是否接收文字输入。

# Safety
`host` 是主线程上有效且独占借用的宿主句柄。
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_accepts_text(host: *mut Host) -> bool {
    /* SAFETY: UIKit 在主线程同步查询焦点。 */
    unsafe { with_host(host, false, |host| host.gallery.window.accepts_text()) }
}

/** 将 UTF-8 文本提交给当前编辑器。

# Safety
UIKit 在主线程独占借用宿主，并保证文本缓冲区的 `length` 字节有效。
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_input_text(
    host: *mut Host,
    text: *const u8,
    length: usize,
    now: u64,
) -> bool {
    /** 宿主单次传入文本允许占用的最大字节数。 */
    const MAX_INPUT_BYTES: usize = 1024 * 1024;
    if text.is_null() || length == 0 || length > MAX_INPUT_BYTES {
        return false;
    }
    /* SAFETY: 调用方在本次同步调用期间保留 UTF-8 字节。 */
    let bytes = unsafe { slice::from_raw_parts(text, length) };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    /* SAFETY: UIKit 在主线程同步借用宿主句柄。 */
    unsafe {
        with_host(host, false, |host| {
            host.gallery.window.set_time(now);
            host.gallery.window.input_text(text)
        })
    }
}

/** 按宿主时钟推进界面状态。

# Safety
`host` 是主线程上有效且独占借用的宿主句柄。
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_tick(host: *mut Host, now: u64) -> bool {
    /* SAFETY: UIKit 在主线程同步借用宿主句柄。 */
    unsafe { with_host(host, false, |host| host.gallery.window.tick(now)) }
}

/** 返回距离下一帧的毫秒数，负数表示无需定时唤醒。

# Safety
`host` 是主线程上有效且独占借用的宿主句柄。
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_frame_delay(host: *mut Host) -> i64 {
    /* SAFETY: UIKit 在主线程同步借用宿主句柄。 */
    unsafe {
        with_host(host, -1, |host| {
            host.gallery
                .window
                .frame_delay()
                .and_then(|delay| i64::try_from(delay).ok())
                .unwrap_or(-1)
        })
    }
}

/** 取走一个待播放音效，零表示没有可播放的内置音效。

# Safety
`host` 是主线程上有效且独占借用的宿主句柄。
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_take_sound(host: *mut Host) -> u16 {
    /* SAFETY: UIKit 在主线程同步借用宿主句柄。 */
    unsafe {
        with_host(host, 0, |host| {
            let effect = match host.gallery.window.take_sound() {
                Some(Sound::Button) => 1,
                Some(Sound::Click) => 2,
                Some(Sound::Toast) => 3,
                Some(Sound::Named(_)) | None => return 0,
            };
            let volume = host.gallery.window.sound_volume();
            effect | (u16::from(volume) << 8)
        })
    }
}

/** 在系统内存紧张时回收可重建资源。

# Safety
`host` 是主线程上有效且独占借用的宿主句柄。
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_trim(host: *mut Host) {
    /* SAFETY: UIKit 在主线程同步借用宿主句柄。 */
    unsafe {
        with_host(host, (), |host| {
            host.gallery.window.trim_resources();
            host.renderer.trim();
        })
    }
}

/** 读取内置音效的 WAV 字节并写回长度。

# Safety
`length` 指向可写存储。返回的音效字节归 Rust 所有。
*/
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_sound_wave(kind: u8, length: *mut usize) -> *const u8 {
    if length.is_null() {
        return std::ptr::null();
    }
    let decoded = catch_unwind(|| {
        minecraftui_audio::embedded_wave(match kind {
            1 => Sound::Button,
            2 => Sound::Click,
            3 => Sound::Toast,
            _ => return None,
        })
    })
    .ok()
    .flatten();
    if let Some(bytes) = decoded {
        /* SAFETY: 调用方提供有效且独占的 `size_t` 存储。 */
        unsafe { *length = bytes.len() };
        bytes.as_ptr()
    } else {
        /* SAFETY: 调用方提供有效且独占的 `size_t` 存储。 */
        unsafe { *length = 0 };
        std::ptr::null()
    }
}

/** 借用 iOS 宿主执行操作，句柄无效时返回预设结果。 */
unsafe fn with_host<T>(host: *mut Host, fallback: T, apply: impl FnOnce(&mut Host) -> T) -> T {
    catch_unwind(AssertUnwindSafe(|| {
        /* SAFETY: 调用方在主线程同步借用宿主句柄。 */
        unsafe { host.as_mut() }.map(apply)
    }))
    .ok()
    .flatten()
    .unwrap_or(fallback)
}
