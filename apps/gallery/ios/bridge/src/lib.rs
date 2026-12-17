use std::ffi::c_void;
use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::slice;
use std::sync::OnceLock;

use lewton::inside_ogg::OggStreamReader;
use minecraftui_core::{Key, Pointer, Sound};
use minecraftui_gallery::Gallery;
use minecraftui_skia::{MAX_FRAME_BYTES, Renderer};

pub struct Host {
    gallery: Gallery,
    renderer: Renderer,
    viewport: (f32, f32),
}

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

/// SAFETY: `host` 是 `minecraftui_ios_create` 返回且尚未释放的唯一句柄。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_destroy(host: *mut Host) {
    if !host.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: 调用者拥有尚未释放的句柄。
            drop(unsafe { Box::from_raw(host) });
        }));
    }
}

type WakeFrame = extern "C" fn(*mut c_void);

/// SAFETY: 在回调替换或宿主销毁之前，调用者必须保证上下文有效。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_set_frame_waker(
    host: *mut Host,
    callback: Option<WakeFrame>,
    context: *mut c_void,
) {
    // SAFETY: UIKit 持有上下文，并在主线程上执行回调。
    unsafe {
        with_host(host, (), |host| {
            let waker = callback.map(|callback| Rc::new(move || callback(context)) as Rc<dyn Fn()>);
            host.gallery.set_frame_waker(waker);
        });
    }
}

/// SAFETY: 有效宿主与语言标签的 `length` 字节在 UIKit 主线程上借用。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_set_locale(
    host: *mut Host,
    tag: *const u8,
    length: usize,
) {
    if tag.is_null() || length == 0 || length > 1024 {
        return;
    }
    // SAFETY: 调用方保证字节在这次同步调用期间有效。
    let bytes = unsafe { slice::from_raw_parts(tag, length) };
    if let Ok(tag) = std::str::from_utf8(bytes) {
        // SAFETY: UIKit 在主线程同步借用宿主句柄。
        unsafe { with_host(host, (), |host| host.gallery.set_locale(tag)) };
    }
}

/// SAFETY: 调用者在 UIKit 主线程上独占借用有效的宿主句柄。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_set_font_scale(host: *mut Host, scale: f32) {
    if scale.is_finite() && scale > 0.0 {
        // SAFETY: 字号更新与绘制在同一线程串行执行。
        unsafe {
            with_host(host, (), |host| {
                host.gallery.set_font_scale(scale);
                host.viewport = (0.0, 0.0);
            });
        }
    }
}

/// SAFETY: UIKit 独占借用有效的宿主句柄与输出缓冲区。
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
    // SAFETY: 调用方在本次绘制期间提供有效句柄与输出缓冲区。
    unsafe {
        draw_host(
            host, pixels, width, height, row_bytes, capacity, scale, None,
        )
        .0
    }
}

/// SAFETY: UIKit 独占借用有效的宿主句柄、输出缓冲区和动画结果指针。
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
    // SAFETY: 调用方在本帧期间提供有效句柄与输出缓冲区。
    let (drawn, needs_another_frame) = unsafe {
        draw_host(
            host,
            pixels,
            width,
            height,
            row_bytes,
            capacity,
            scale,
            Some(now),
        )
    };
    // SAFETY: UIKit 在整次调用中持有独立、可写的结果字段。
    unsafe { *animated = drawn && needs_another_frame };
    drawn
}

unsafe fn draw_host(
    host: *mut Host,
    pixels: *mut u8,
    width: usize,
    height: usize,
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
    // SAFETY: UIKit 保证缓冲区可写并由本次调用独占。
    let pixels = unsafe { slice::from_raw_parts_mut(pixels, required) };
    // SAFETY: UIKit 在主线程同步借用宿主句柄。
    unsafe {
        with_host(host, (false, false), |host| {
            let view = (width as f32 / scale, height as f32 / scale);
            if view != host.viewport {
                host.gallery.layout(view.0, view.1);
                host.viewport = view;
            }
            let mut draw = |animated, commands: &[minecraftui_core::Command]| {
                let drawn = host
                    .renderer
                    .draw(commands, pixels, width, height, row_bytes, scale);
                (drawn, animated)
            };
            if let Some(now) = now {
                host.gallery.with_prepared_frame(now, draw)
            } else {
                draw(false, &host.gallery.commands())
            }
        })
    }
}

/// SAFETY: `host` 是主线程上有效且独占借用的宿主句柄。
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
    // SAFETY: UIKit 在主线程同步借用宿主句柄。
    unsafe {
        with_host(host, false, |host| {
            if touch {
                host.gallery.touch_at(event, now)
            } else {
                host.gallery.pointer_at(event, now)
            }
        })
    }
}

/// SAFETY: `host` 是主线程上有效且独占借用的宿主句柄。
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
    // SAFETY: UIKit 在主线程同步借用宿主句柄。
    unsafe {
        with_host(host, false, |host| {
            host.gallery.set_time(now);
            host.gallery.key(key)
        })
    }
}

/// SAFETY: `host` 是主线程上有效且独占借用的宿主句柄。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_accepts_text(host: *mut Host) -> bool {
    // SAFETY: UIKit 在主线程同步查询焦点。
    unsafe { with_host(host, false, |host| host.gallery.accepts_text()) }
}

/// SAFETY: UIKit 在主线程独占借用宿主，并保证文本缓冲区的 `length` 字节有效。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_input_text(
    host: *mut Host,
    text: *const u8,
    length: usize,
    now: u64,
) -> bool {
    const MAX_INPUT_BYTES: usize = 1024 * 1024;
    if text.is_null() || length == 0 || length > MAX_INPUT_BYTES {
        return false;
    }
    // SAFETY: 调用方在本次同步调用期间保留 UTF-8 字节。
    let bytes = unsafe { slice::from_raw_parts(text, length) };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    // SAFETY: UIKit 在主线程同步借用宿主句柄。
    unsafe {
        with_host(host, false, |host| {
            host.gallery.set_time(now);
            host.gallery.input_text(text)
        })
    }
}

/// SAFETY: `host` 是主线程上有效且独占借用的宿主句柄。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_tick(host: *mut Host, now: u64) -> bool {
    // SAFETY: UIKit 在主线程同步借用宿主句柄。
    unsafe { with_host(host, false, |host| host.gallery.tick(now)) }
}

/// SAFETY: `host` 是主线程上有效且独占借用的宿主句柄。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_frame_delay(host: *mut Host) -> i64 {
    // SAFETY: UIKit 在主线程同步借用宿主句柄。
    unsafe {
        with_host(host, -1, |host| {
            host.gallery
                .frame_delay()
                .and_then(|delay| i64::try_from(delay).ok())
                .unwrap_or(-1)
        })
    }
}

/// SAFETY: `host` 是主线程上有效且独占借用的宿主句柄。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_take_sound(host: *mut Host) -> u16 {
    // SAFETY: UIKit 在主线程同步借用宿主句柄。
    unsafe {
        with_host(host, 0, |host| {
            let effect = match host.gallery.take_sound() {
                Some(Sound::Button) => 1,
                Some(Sound::Click) => 2,
                Some(Sound::Toast) => 3,
                None => return 0,
            };
            let (_, volume, _) = host.gallery.snapshot();
            effect | (u16::from(volume) << 8)
        })
    }
}

/// SAFETY: `host` 是主线程上有效且独占借用的宿主句柄。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_trim(host: *mut Host) {
    // SAFETY: UIKit 在主线程同步借用宿主句柄。
    unsafe { with_host(host, (), |host| host.renderer.trim()) }
}

static BUTTON_WAVE: OnceLock<Option<Vec<u8>>> = OnceLock::new();
static CLICK_WAVE: OnceLock<Option<Vec<u8>>> = OnceLock::new();
static TOAST_WAVE: OnceLock<Option<Vec<u8>>> = OnceLock::new();

/// SAFETY: `length` 指向可写存储。返回的音效字节归 Rust 所有。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn minecraftui_ios_sound_wave(kind: u8, length: *mut usize) -> *const u8 {
    if length.is_null() {
        return std::ptr::null();
    }
    let decoded = catch_unwind(|| {
        match kind {
            1 => BUTTON_WAVE.get_or_init(|| {
                decode_wave(include_bytes!("../../../../../assets/sounds/button.ogg"))
            }),
            2 => CLICK_WAVE.get_or_init(|| {
                decode_wave(include_bytes!("../../../../../assets/sounds/click.ogg"))
            }),
            3 => TOAST_WAVE.get_or_init(|| {
                decode_wave(include_bytes!("../../../../../assets/sounds/toast.ogg"))
            }),
            _ => return None,
        }
        .as_deref()
    })
    .ok()
    .flatten();
    if let Some(bytes) = decoded {
        // SAFETY: 调用方提供有效且独占的 `size_t` 存储。
        unsafe { *length = bytes.len() };
        bytes.as_ptr()
    } else {
        // SAFETY: 调用方提供有效且独占的 `size_t` 存储。
        unsafe { *length = 0 };
        std::ptr::null()
    }
}

unsafe fn with_host<T>(host: *mut Host, fallback: T, apply: impl FnOnce(&mut Host) -> T) -> T {
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: 调用方在主线程同步借用宿主句柄。
        unsafe { host.as_mut() }.map(apply)
    }))
    .ok()
    .flatten()
    .unwrap_or(fallback)
}

fn decode_wave(ogg: &[u8]) -> Option<Vec<u8>> {
    const MAX_PCM_BYTES: usize = 256 * 1024;
    let mut stream = OggStreamReader::new(Cursor::new(ogg)).ok()?;
    let channels = u16::from(stream.ident_hdr.audio_channels);
    let rate = stream.ident_hdr.audio_sample_rate;
    if !matches!(channels, 1 | 2) || !(8_000..=96_000).contains(&rate) {
        return None;
    }
    let block_align = channels * 2;
    let mut wave = Vec::from([0; 44]);
    while let Some(packet) = stream.read_dec_packet_itl().ok()? {
        if wave.len() + packet.len() * 2 > MAX_PCM_BYTES {
            return None;
        }
        wave.extend(packet.into_iter().flat_map(i16::to_le_bytes));
    }

    let data_len = (wave.len() - 44) as u32;
    wave[0..4].copy_from_slice(b"RIFF");
    wave[4..8].copy_from_slice(&(data_len + 36).to_le_bytes());
    wave[8..16].copy_from_slice(b"WAVEfmt ");
    wave[16..20].copy_from_slice(&16_u32.to_le_bytes());
    wave[20..22].copy_from_slice(&1_u16.to_le_bytes());
    wave[22..24].copy_from_slice(&channels.to_le_bytes());
    wave[24..28].copy_from_slice(&rate.to_le_bytes());
    wave[28..32].copy_from_slice(&(rate * u32::from(block_align)).to_le_bytes());
    wave[32..34].copy_from_slice(&block_align.to_le_bytes());
    wave[34..36].copy_from_slice(&16_u16.to_le_bytes());
    wave[36..40].copy_from_slice(b"data");
    wave[40..44].copy_from_slice(&data_len.to_le_bytes());
    Some(wave)
}
