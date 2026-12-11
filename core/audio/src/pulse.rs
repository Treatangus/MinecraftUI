use std::{
    ffi::{c_char, c_int, c_void},
    ptr, thread,
    time::{Duration, Instant},
};

use libloading::Library;

use super::{Mailbox, Pcm, append_scaled_pcm};

const PA_STREAM_PLAYBACK: c_int = 1;
const PA_SAMPLE_S16LE: c_int = 3;

#[repr(C)]
struct SampleSpec {
    format: c_int,
    rate: u32,
    channels: u8,
}

type OpenStream = unsafe extern "C" fn(
    *const c_char,
    *const c_char,
    c_int,
    *const c_char,
    *const c_char,
    *const SampleSpec,
    *const c_void,
    *const c_void,
    *mut c_int,
) -> *mut c_void;
type WriteStream = unsafe extern "C" fn(*mut c_void, *const c_void, usize, *mut c_int) -> c_int;
type CloseStream = unsafe extern "C" fn(*mut c_void);
type FlushStream = unsafe extern "C" fn(*mut c_void, *mut c_int) -> c_int;
type StreamLatency = unsafe extern "C" fn(*mut c_void, *mut c_int) -> u64;

pub(super) struct Clip {
    spec: SampleSpec,
    bytes: Vec<u8>,
}

#[derive(Default)]
pub(super) struct Player {
    scaled: Vec<u8>,
}

impl Clip {
    pub(super) fn new(pcm: Pcm) -> Option<Self> {
        let spec = SampleSpec {
            format: PA_SAMPLE_S16LE,
            rate: pcm.rate,
            channels: pcm.channels,
        };
        let bytes = pcm.samples.into_iter().flat_map(i16::to_le_bytes).collect();
        Some(Self { spec, bytes })
    }
}

impl Player {
    pub(super) fn play(&mut self, clip: &Clip, volume: u8, mailbox: &Mailbox) {
        let bytes = if volume == 100 {
            clip.bytes.as_slice()
        } else {
            self.scaled.clear();
            self.scaled.reserve(clip.bytes.len());
            append_scaled_pcm(&mut self.scaled, &clip.bytes, volume);
            &self.scaled
        };
        // SAFETY: 整个音频流生命周期内保留动态库，函数指针始终有效。
        // PulseAudio 库或服务不可用时，静默跳过播放。
        unsafe { clip.try_play(bytes, mailbox) };
    }

    pub(super) fn stop(&mut self) {
        // 播放循环会读取等待中的命令以响应中断。
    }
}

impl Clip {
    unsafe fn try_play(&self, bytes: &[u8], mailbox: &Mailbox) -> Option<()> {
        let library = unsafe { Library::new("libpulse-simple.so.0") }.ok()?;
        let open = unsafe { library.get::<OpenStream>(b"pa_simple_new\0") }.ok()?;
        let write = unsafe { library.get::<WriteStream>(b"pa_simple_write\0") }.ok()?;
        let flush = unsafe { library.get::<FlushStream>(b"pa_simple_flush\0") }.ok()?;
        let latency = unsafe { library.get::<StreamLatency>(b"pa_simple_get_latency\0") }.ok()?;
        let close = unsafe { library.get::<CloseStream>(b"pa_simple_free\0") }.ok()?;
        let stream = unsafe {
            open(
                ptr::null(),
                c"minecraftUI".as_ptr(),
                PA_STREAM_PLAYBACK,
                ptr::null(),
                c"UI feedback".as_ptr(),
                &self.spec,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
            )
        };
        if stream.is_null() {
            return None;
        }
        if !mailbox.has_pending()
            && unsafe { write(stream, bytes.as_ptr().cast(), bytes.len(), ptr::null_mut()) } >= 0
        {
            let micros = unsafe { latency(stream, ptr::null_mut()) }.min(2_000_000);
            let end = Instant::now() + Duration::from_micros(micros);
            while !mailbox.has_pending() {
                let remaining = end.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    break;
                }
                thread::sleep(remaining.min(Duration::from_millis(10)));
            }
            if mailbox.has_pending() {
                unsafe { flush(stream, ptr::null_mut()) };
            }
        }
        unsafe { close(stream) };
        Some(())
    }
}
