/*! 按需加载 PulseAudio，并用短生命周期的播放流输出混合后的采样。 */
use std::{
    ffi::{c_char, c_int, c_void},
    ptr,
};

use libloading::Library;

/** PulseAudio 播放流方向。 */
const PA_STREAM_PLAYBACK: c_int = 1;
/** PulseAudio 有符号十六位小端采样格式。 */
const PA_SAMPLE_S16LE: c_int = 3;

/** 向 PulseAudio 声明的采样格式、频率和声道布局。 */
#[repr(C)]
struct SampleSpec {
    /** 目标设备要求的样本格式。 */
    format: c_int,
    /** 每声道的输出采样率。 */
    rate: u32,
    /** 每帧的交错声道数。 */
    channels: u8,
}

/** 运行时加载的输出流创建函数。 */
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
/** 向已打开的输出设备写入采样的函数。 */
type WriteStream = unsafe extern "C" fn(*mut c_void, *const c_void, usize, *mut c_int) -> c_int;
/** 释放平台音频流句柄的函数。 */
type CloseStream = unsafe extern "C" fn(*mut c_void);
/** 丢弃输出设备中等待播放的数据。 */
type FlushStream = unsafe extern "C" fn(*mut c_void, *mut c_int) -> c_int;

/** 保持库句柄直到音频流关闭，工作线程逐块写入双声道 PCM。 */
pub(super) struct Stream {
    /** 保留函数指针所属动态库，直到输出流完全关闭。 */
    _library: Library,
    /** 在当前流存活期间有效的平台输出句柄。 */
    handle: *mut c_void,
    /** 已经从系统音频库解析出的采样写入入口。 */
    write: WriteStream,
    /** 停止播放时丢弃积压采样的系统函数。 */
    flush: FlushStream,
    /** 销毁输出流时使用的系统释放入口。 */
    close: CloseStream,
}

impl Stream {
    /** 按当前平台的低延迟输出格式创建设备流，失败时允许静默运行。 */
    pub(super) fn open() -> Option<Self> {
        /* SAFETY: 库句柄在所有函数调用和播放流关闭期间保持有效。 */
        unsafe {
            let library = Library::new("libpulse-simple.so.0").ok()?;
            let open = *library.get::<OpenStream>(b"pa_simple_new\0").ok()?;
            let write = *library.get::<WriteStream>(b"pa_simple_write\0").ok()?;
            let flush = *library.get::<FlushStream>(b"pa_simple_flush\0").ok()?;
            let close = *library.get::<CloseStream>(b"pa_simple_free\0").ok()?;
            let format = SampleSpec {
                format: PA_SAMPLE_S16LE,
                rate: 48000,
                channels: 2,
            };
            let handle = open(
                ptr::null(),
                c"MinecraftUI".as_ptr(),
                PA_STREAM_PLAYBACK,
                ptr::null(),
                c"UI feedback".as_ptr(),
                &format,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
            );
            if handle.is_null() {
                return None;
            }
            Some(Self {
                _library: library,
                handle,
                write,
                flush,
                close,
            })
        }
    }

    /** 向当前可用的设备缓冲区写入一块混合样本。 */
    pub(super) fn write(&mut self, samples: &[i16]) -> bool {
        #[cfg(target_endian = "big")]
        let storage = samples
            .iter()
            .map(|sample| sample.to_le())
            .collect::<Vec<_>>();
        #[cfg(target_endian = "big")]
        let samples = storage.as_slice();
        /* SAFETY: pa_simple_write 返回前不会释放切片，返回后后端不再读取它。 */
        unsafe {
            (self.write)(
                self.handle,
                samples.as_ptr().cast(),
                std::mem::size_of_val(samples),
                ptr::null_mut(),
            ) >= 0
        }
    }
}

impl Drop for Stream {
    /** 停止输出并在相关缓冲区不再使用后释放系统句柄。 */
    fn drop(&mut self) {
        /* SAFETY: 每个会话只在其工作线程释放一次句柄。 */
        unsafe {
            (self.flush)(self.handle, ptr::null_mut());
            (self.close)(self.handle);
        }
    }
}
