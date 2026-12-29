/*! Android 8.0 (API 26) 的 AAudio 输出。工作线程管理流，实时回调只混音。 */
use super::{
    Bank, Command, Mailbox,
    mixer::{Mixer, Requests},
};
use std::{
    ffi::c_void,
    ptr,
    sync::{Arc, atomic::Ordering},
    time::{Duration, Instant},
};

/** 请求十六位整数采样格式。 */
const PCM_I16: i32 = 1;
/** Android 的低延迟输出模式。 */
const LOW_LATENCY: i32 = 12;
/** 采用普通输出模式的回退选项。 */
const NORMAL: i32 = 10;
/** 通知系统继续请求下一个音频缓冲区。 */
const KEEP_RUNNING: Duration = Duration::from_millis(1500);

#[link(name = "aaudio")]
unsafe extern "C" {
    /** 创建 Android 音频流配置器。 */
    fn AAudio_createStreamBuilder(builder: *mut *mut c_void) -> i32;
    /** 指定输出流的采样格式。 */
    fn AAudioStreamBuilder_setFormat(builder: *mut c_void, format: i32);
    /** 设置每个音频帧的声道数。 */
    fn AAudioStreamBuilder_setChannelCount(builder: *mut c_void, channels: i32);
    /** 指定音频流的延迟与性能偏好。 */
    fn AAudioStreamBuilder_setPerformanceMode(builder: *mut c_void, mode: i32);
    /** 注册为设备填充音频帧的数据回调。 */
    fn AAudioStreamBuilder_setDataCallback(
        builder: *mut c_void,
        callback: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, i32) -> i32,
        data: *mut c_void,
    );
    /** 注册音频流中断或失败时的错误回调。 */
    fn AAudioStreamBuilder_setErrorCallback(
        builder: *mut c_void,
        callback: unsafe extern "C" fn(*mut c_void, *mut c_void, i32),
        data: *mut c_void,
    );
    /** 根据当前配置打开输出流。 */
    fn AAudioStreamBuilder_openStream(builder: *mut c_void, stream: *mut *mut c_void) -> i32;
    /** 释放创建音频流所用的配置器。 */
    fn AAudioStreamBuilder_delete(builder: *mut c_void) -> i32;
    /** 查询设备一次处理的音频帧数。 */
    fn AAudioStream_getFramesPerBurst(stream: *mut c_void) -> i32;
    /** 按帧数调整输出流的缓冲容量。 */
    fn AAudioStream_setBufferSizeInFrames(stream: *mut c_void, frames: i32) -> i32;
    /** 读取已打开音频流的实际采样率。 */
    fn AAudioStream_getSampleRate(stream: *mut c_void) -> i32;
    /** 请求设备开始消费音频数据。 */
    fn AAudioStream_requestStart(stream: *mut c_void) -> i32;
    /** 请求停止当前音频流。 */
    fn AAudioStream_requestStop(stream: *mut c_void) -> i32;
    /** 关闭音频流并释放设备资源。 */
    fn AAudioStream_close(stream: *mut c_void) -> i32;
}

/** 在音频线程混合下一块输出，不执行文件读取或解码。 */
unsafe extern "C" fn render(
    stream: *mut c_void,
    user: *mut c_void,
    data: *mut c_void,
    frames: i32,
) -> i32 {
    if frames <= 0 || data.is_null() {
        return 1;
    }
    /* SAFETY: AAudio 保证同一流的回调不会并发。流固定为交错双声道 i16，
    Mixer 仅在此处借用，工作线程在 close 完成后才回收。
    */
    unsafe {
        let mixer = &mut *user.cast::<Mixer>();
        let output = std::slice::from_raw_parts_mut(data.cast::<i16>(), frames as usize * 2);
        mixer.render(output, AAudioStream_getSampleRate(stream).max(0) as u32);
    }
    0
}

/** 设备发生错误时标记断开，由工作线程负责恢复。 */
unsafe extern "C" fn disconnected(_stream: *mut c_void, user: *mut c_void, _error: i32) {
    /* SAFETY: 流持有 Requests 的强引用。错误回调只发信号，禁止在此关闭设备。 */
    let requests = unsafe { &*user.cast::<Requests>() };
    requests.disconnected.store(true, Ordering::Release);
}

/** 持有 Android 低延迟音频流及其回调需要的混音状态。 */
struct Stream {
    /** 在当前流存活期间有效的平台输出句柄。 */
    handle: *mut c_void,
    /** 音频回调使用的固定容量混音器。 */
    mixer: *mut Mixer,
    /** 向回调发送播放任务并接收设备断开通知的共享状态。 */
    requests: Arc<Requests>,
    /** 输出流是否已经启动。 */
    running: bool,
}

impl Stream {
    /** 按当前平台的低延迟输出格式创建设备流，失败时允许静默运行。 */
    fn open(bank: &Bank) -> Option<Self> {
        let requests = Arc::new(Requests::default());
        let clips = bank.clips.clone();
        let mixer = Box::into_raw(Box::new(Mixer::new(requests.clone(), clips)));
        let mut stream = Self {
            handle: ptr::null_mut(),
            mixer,
            requests,
            running: false,
        };
        /* SAFETY: Builder 和流都由此工作线程释放。回调上下文地址保持到 close 返回。 */
        unsafe {
            let mut builder = ptr::null_mut();
            if AAudio_createStreamBuilder(&mut builder) != 0 || builder.is_null() {
                return None;
            }
            AAudioStreamBuilder_setFormat(builder, PCM_I16);
            AAudioStreamBuilder_setChannelCount(builder, 2);
            AAudioStreamBuilder_setDataCallback(builder, render, mixer.cast());
            AAudioStreamBuilder_setErrorCallback(
                builder,
                disconnected,
                Arc::as_ptr(&stream.requests).cast_mut().cast(),
            );
            /* 不指定采样率和回调帧数，由设备选择原生值，避免系统额外缓冲。 */
            for mode in [LOW_LATENCY, NORMAL] {
                AAudioStreamBuilder_setPerformanceMode(builder, mode);
                let mut handle = ptr::null_mut();
                if AAudioStreamBuilder_openStream(builder, &mut handle) == 0 && !handle.is_null() {
                    stream.handle = handle;
                    break;
                }
            }
            AAudioStreamBuilder_delete(builder);
            if stream.handle.is_null() {
                return None;
            }
            let burst = AAudioStream_getFramesPerBurst(stream.handle);
            if burst > 0 {
                AAudioStream_setBufferSizeInFrames(stream.handle, burst.saturating_mul(2));
            }
        }
        Some(stream)
    }

    /** 安排片段并按需启动设备回调。 */
    fn play(&mut self, cue: usize, volume: u8) -> bool {
        if self.requests.disconnected.load(Ordering::Acquire) {
            return false;
        }
        self.requests.play(cue, volume);
        if !self.running {
            /* SAFETY: 只有工作线程可以启动此流，数据在启动前就已提交。 */
            self.running = unsafe { AAudioStream_requestStart(self.handle) == 0 };
        }
        self.running
    }

    /** 检查设备是否已具备暂停或释放条件。 */
    fn idle(&mut self) {
        if self.running {
            /* SAFETY: 保留已打开的流以便下次启动，空闲时不持续提交静音。 */
            unsafe { AAudioStream_requestStop(self.handle) };
            self.running = false;
        }
    }
}

impl Drop for Stream {
    /** 停止输出并在相关缓冲区不再使用后释放系统句柄。 */
    fn drop(&mut self) {
        self.idle();
        /* SAFETY: close 在非回调线程执行。若驱动未确认关闭，保留回调上下文，
        其中的 Arc 也让错误回调仍能安全访问 Requests。
        */
        unsafe {
            if self.handle.is_null() || AAudioStream_close(self.handle) == 0 {
                drop(Box::from_raw(self.mixer));
            }
        }
    }
}

/** 在播放线程上依次处理声音、暂停和设备空闲事件。 */
pub(super) fn run(mailbox: &Mailbox, bank: &Bank) {
    let mut stream: Option<Stream> = None;
    let mut idle = None;
    while let Some(command) = mailbox.receive(idle) {
        match command {
            Command::Shutdown => break,
            Command::Stop => {
                stream = None;
                idle = None;
            }
            Command::Idle => {
                if let Some(stream) = &mut stream {
                    stream.idle();
                }
                idle = None;
            }
            Command::Prepare | Command::Play(..) => {
                if stream
                    .as_ref()
                    .is_some_and(|s| s.requests.disconnected.load(Ordering::Acquire))
                {
                    stream = None;
                    idle = None;
                }
                if stream.is_none() {
                    stream = Stream::open(bank);
                }
                let Command::Play(cue, volume) = command else {
                    continue;
                };
                let Some(cue) = bank.index(cue) else { continue };
                let Some(clip) = bank.clips[cue].as_ref() else {
                    continue;
                };
                if stream.as_mut().is_some_and(|s| !s.play(cue, volume)) {
                    /* 耳机切换或重启失败时在工作线程重开一次，不回放此前的声音。 */
                    drop(stream.take());
                    stream = Stream::open(bank).and_then(|mut s| s.play(cue, volume).then_some(s));
                }
                if stream.is_some() {
                    let until = Instant::now() + clip.duration() + KEEP_RUNNING;
                    idle = Some(idle.map_or(until, |previous: Instant| previous.max(until)));
                }
            }
        }
    }
}
