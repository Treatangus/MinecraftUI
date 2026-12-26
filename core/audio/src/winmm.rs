/*! 为每个逻辑窗口打开独立的 WaveOut 设备句柄。驱动只持有稳定地址的 10 毫秒缓冲区。 */
use std::{
    ptr, thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::Media::Audio::*;

/** 平台音频缓冲区头部的实际字节长度。 */
const HEADER_BYTES: u32 = std::mem::size_of::<WAVEHDR>() as u32;
/** 每个提交缓冲区包含的采样帧数。 */
const FRAMES: usize = 480;

/** 在解除准备之前不能移动或覆盖驱动持有的内存。 */
struct Block {
    /** 平台异步持有的采样长度和完成标记。 */
    header: WAVEHDR,
    /** 在平台归还缓冲区前保持地址稳定的采样内存。 */
    data: [i16; FRAMES * 2],
    /** 是否已向系统登记并需要在释放前撤销。 */
    prepared: bool,
}

impl Block {
    /** 分配可长期供系统引用的缓冲区和描述头。 */
    fn new() -> Box<Self> {
        let mut block = Box::new(Self {
            header: WAVEHDR::default(),
            data: [0; FRAMES * 2],
            prepared: false,
        });
        block.header.lpData = block.data.as_mut_ptr().cast();
        block.header.dwBufferLength = std::mem::size_of_val(&block.data) as u32;
        block
    }

    /** 在系统完成访问后撤销已登记的缓冲区。 */
    fn release(&mut self, handle: HWAVEOUT) -> bool {
        if !self.prepared {
            return true;
        }
        let deadline = Instant::now() + Duration::from_millis(100);
        loop {
            /* SAFETY: 句柄与头部由当前工作线程独占，底层样本在返回成功前不改动。 */
            let status = unsafe { waveOutUnprepareHeader(handle, &mut self.header, HEADER_BYTES) };
            if status == 0 {
                self.prepared = false;
                return true;
            }
            if status != WAVERR_STILLPLAYING || Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
}

/** 管理 Windows 输出设备和轮换使用的采样缓冲区。 */
pub(super) struct Stream {
    /** 在当前流存活期间有效的平台输出句柄。 */
    handle: HWAVEOUT,
    /** 轮流提交给系统的固定数量音频缓冲区。 */
    blocks: [Box<Block>; 3],
    /** 下次检查并尝试复用的缓冲区编号。 */
    next: usize,
}

impl Stream {
    /** 按当前平台的低延迟输出格式创建设备流，失败时允许静默运行。 */
    pub(super) fn open() -> Option<Self> {
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 2,
            nSamplesPerSec: 48_000,
            nAvgBytesPerSec: 48_000 * 4,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut handle = ptr::null_mut();
        /* SAFETY: 设备同步复制 PCM 格式，未注册回调。失败时没有可用句柄。 */
        if unsafe { waveOutOpen(&mut handle, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) } != 0 {
            return None;
        }
        Some(Self {
            handle,
            blocks: std::array::from_fn(|_| Block::new()),
            next: 0,
        })
    }

    /** 向当前可用的设备缓冲区写入一块混合样本。 */
    pub(super) fn write(&mut self, samples: &[i16]) -> bool {
        let count = self.blocks.len();
        let block = &mut self.blocks[self.next];
        if !block.release(self.handle) || samples.len() != block.data.len() {
            return false;
        }
        block.data.copy_from_slice(samples);
        block.header.dwFlags = 0;
        self.next = (self.next + 1) % count;
        /* SAFETY: 数据和头部由同一个 Box 持有。设备仍持有缓冲时 release 不会成功。 */
        unsafe {
            if waveOutPrepareHeader(self.handle, &mut block.header, HEADER_BYTES) != 0 {
                return false;
            }
            block.prepared = true;
            waveOutWrite(self.handle, &mut block.header, HEADER_BYTES) == 0
        }
    }
}

impl Drop for Stream {
    /** 停止输出并在相关缓冲区不再使用后释放系统句柄。 */
    fn drop(&mut self) {
        /* SAFETY: 重置会归还待播缓冲。驱动异常时保留未确认归还的块，避免悬垂指针。 */
        unsafe {
            waveOutReset(self.handle);
        }
        for buffer in &mut self.blocks {
            if !buffer.release(self.handle) {
                std::mem::forget(std::mem::replace(buffer, Block::new()));
            }
        }
        unsafe {
            waveOutClose(self.handle);
        }
    }
}
