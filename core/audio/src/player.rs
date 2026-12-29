/*! 每个会话一个惰性后台工作线程。输入队列满时保留停止指令与最近的操作。 */
use crate::{Pcm, Sound, decode, embedded};
use std::{
    collections::VecDeque,
    sync::{Arc, Condvar, Mutex, OnceLock},
    time::Instant,
};

/** 将多个音效声部混合到设备输出缓冲区。 */
#[path = "mixer.rs"]
mod mixer;
/** 通过 PulseAudio 输出 Linux 窗口的混音数据。 */
#[cfg(target_os = "linux")]
#[path = "pulse.rs"]
mod output;
/** 通过 WinMM 输出 Windows 窗口的混音数据。 */
#[cfg(target_os = "windows")]
#[path = "winmm.rs"]
mod output;
/** 通过 AAudio 输出 Android 窗口的混音数据。 */
#[cfg(target_os = "android")]
#[path = "aaudio.rs"]
mod output;
#[cfg(target_os = "android")]
use output::run;

/** 从窗口发送到专属播放线程的控制请求。 */
enum Command {
    /** 提前准备低延迟设备和片段。 */
    #[cfg(target_os = "android")]
    Prepare,
    /** 按窗口音量播放指定片段。 */
    Play(
        /** 请求播放的声音键。 */ Sound,
        /** 播放时的音量百分比。 */ u8,
    ),
    /** 中止已有声音并清空旧任务。 */
    Stop,
    /** 设备空闲时回收不再需要的输出资源。 */
    Idle,
    /** 窗口销毁后结束播放线程。 */
    Shutdown,
}

/** 播放线程的有界等待队列，停止和关闭请求会清空旧播放。 */
#[derive(Default)]
struct Mailbox {
    /** 按到达顺序保存但尚未消费的控制命令。 */
    pending: Mutex<VecDeque<Command>>,
    /** 唤醒等待命令或空闲超时的工作线程。 */
    ready: Condvar,
}

/** 按需解码、创建设备和消费请求的播放线程入口。 */
pub(super) struct Worker {
    /** 当前窗口注册的音效及其原始字节。 */
    sources: Vec<(Sound, Arc<[u8]>)>,
    /** 首次使用时初始化的线程通信入口。 */
    queue: OnceLock<Option<Arc<Mailbox>>>,
}

impl Worker {
    /** 保存声音来源，延迟启动播放线程。 */
    pub(super) fn new(sources: Vec<(Sound, Arc<[u8]>)>) -> Self {
        Self {
            sources,
            queue: OnceLock::new(),
        }
    }
    /** 首次使用时建立工作线程并投递一个控制命令。 */
    fn send(&self, command: Command) {
        let queue = self.queue.get_or_init(|| {
            let mailbox = Arc::new(Mailbox::default());
            let receiver = mailbox.clone();
            let sources = self.sources.clone();
            std::thread::Builder::new()
                .name("minecraftui-audio".into())
                .spawn(move || {
                    let bank = Bank::decode(&sources);
                    run(&receiver, &bank);
                })
                .ok()?;
            Some(mailbox)
        });
        if let Some(queue) = queue {
            queue.send(command);
        }
    }
    /** 按声音键和有效音量提交播放命令。 */
    pub(super) fn play(&self, sound: Sound, volume: u8) {
        self.send(Command::Play(sound, volume))
    }
    /** 在首次播放前请求准备 Android 输出流。 */
    #[cfg(target_os = "android")]
    pub(super) fn prepare(&self) {
        self.send(Command::Prepare)
    }
    /** 已启动设备时才发送停止命令。 */
    pub(super) fn stop(&self) {
        if let Some(Some(queue)) = self.queue.get() {
            queue.send(Command::Stop);
        }
    }
}

impl Drop for Worker {
    /** 通知已存在的工作线程关闭并回收平台资源。 */
    fn drop(&mut self) {
        if let Some(Some(queue)) = self.queue.get() {
            queue.send(Command::Shutdown);
        }
    }
}

impl Mailbox {
    /** 限制积压数量，优先保留停止和关闭操作。 */
    fn send(&self, command: Command) {
        if let Ok(mut pending) = self.pending.lock() {
            if matches!(command, Command::Stop | Command::Shutdown) {
                pending.clear();
            } else if pending.len() >= 32 {
                if let Some(index) = pending.iter().position(|c| matches!(c, Command::Play(..))) {
                    pending.remove(index);
                } else {
                    return;
                }
            }
            pending.push_back(command);
            self.ready.notify_one();
        }
    }
    /** 等待新命令，在指定空闲截止时刻唤醒以便回收设备。 */
    fn receive(&self, idle: Option<Instant>) -> Option<Command> {
        let pending = self.pending.lock().ok()?;
        if let Some(deadline) = idle {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let (mut queue, _) = self
                .ready
                .wait_timeout_while(pending, remaining, |queue| queue.is_empty())
                .ok()?;
            return Some(queue.pop_front().unwrap_or(Command::Idle));
        }
        self.ready
            .wait_while(pending, |q| q.is_empty())
            .ok()?
            .pop_front()
    }
}

/** 音频线程拥有的不可变 PCM 快照。实时回调不分配内存、不持有互斥锁。 */
struct Bank {
    /** 片段库中的稳定声音标识。 */
    keys: Vec<Sound>,
    /** 按声音标识次序排列的解码结果，保留失败项的位置。 */
    clips: Arc<[Option<mixer::Clip>]>,
}

impl Bank {
    /** 合并内置和应用提供的声音，独立解码每个片段。 */
    fn decode(sources: &[(Sound, Arc<[u8]>)]) -> Self {
        let mut keys = vec![Sound::Button, Sound::Click, Sound::Toast];
        keys.extend(
            sources
                .iter()
                .filter(|(key, _)| matches!(key, Sound::Named(_)))
                .map(|(key, _)| *key),
        );
        let mut remaining = 16 * 1024 * 1024usize;
        let clips = keys
            .iter()
            .map(|key| {
                let bytes = sources
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, v)| v.as_ref())
                    .or_else(|| embedded(*key))?;
                let pcm = decode(bytes)?;
                remaining = remaining.checked_sub(pcm.samples.len() * 2)?;
                mixer::Clip::new(pcm)
            })
            .collect();
        Self { keys, clips }
    }
    /** 查找指定声音在当前窗口片段表中的位置。 */
    fn index(&self, key: Sound) -> Option<usize> {
        let index = self.keys.iter().position(|sound| *sound == key)?;
        self.clips[index].as_ref().map(|_| index)
    }
}

/** 桌面按 10 毫秒双声道块写入，系统队列保持有界。所有声部结束后阻塞等待下一次请求。 */
#[cfg(not(target_os = "android"))]
fn run(mailbox: &Mailbox, bank: &Bank) {
    use mixer::{Mixer, Requests};
    let mut requests = Arc::new(Requests::default());
    let mut mixer = Mixer::new(requests.clone(), bank.clips.clone());
    let mut stream: Option<output::Stream> = None;
    let mut samples = [0i16; 960];
    loop {
        let deadline = if mixer.active() {
            Some(Instant::now())
        } else {
            stream
                .as_ref()
                .map(|_| Instant::now() + std::time::Duration::from_secs(1))
        };
        match mailbox.receive(deadline) {
            None | Some(Command::Shutdown) => break,
            Some(Command::Stop) => {
                stream = None;
                requests = Arc::new(Requests::default());
                mixer = Mixer::new(requests.clone(), bank.clips.clone());
            }
            Some(Command::Play(sound, volume)) => {
                if let Some(index) = bank.index(sound) {
                    requests.play(index, volume);
                }
            }
            Some(Command::Idle) if !mixer.active() => stream = None,
            Some(Command::Idle) => {
                if stream.is_none() {
                    stream = output::Stream::open();
                }
                let Some(device) = stream.as_mut() else {
                    requests = Arc::new(Requests::default());
                    mixer = Mixer::new(requests.clone(), bank.clips.clone());
                    continue;
                };
                mixer.render(&mut samples, 48_000);
                if !device.write(&samples) {
                    stream = None;
                }
            }
        }
    }
}

/** 检查播放队列顺序、内置音效与窗口隔离。 */
#[cfg(test)]
mod tests {
    use super::*;
    /** 验证保留突发请求且停止操作先于后续点击。 */
    #[test]
    fn burst_is_preserved_and_stop_precedes_new_clicks() {
        let mailbox = Mailbox::default();
        for volume in 1..=16 {
            mailbox.send(Command::Play(Sound::Click, volume));
        }
        for volume in 1..=16 {
            assert!(
                matches!(mailbox.receive(Some(Instant::now())), Some(Command::Play(Sound::Click, v)) if v == volume)
            );
        }
        mailbox.send(Command::Play(Sound::Button, 100));
        mailbox.send(Command::Stop);
        for volume in 1..=100 {
            mailbox.send(Command::Play(Sound::Toast, volume));
        }
        assert!(matches!(mailbox.receive(None), Some(Command::Stop)));
        assert_eq!(mailbox.pending.lock().unwrap().len(), 31);
        mailbox.send(Command::Stop);
        assert!(matches!(mailbox.receive(None), Some(Command::Stop)));
        assert!(matches!(
            mailbox.receive(Some(Instant::now())),
            Some(Command::Idle)
        ));
    }

    /** 确认所有内置音效均可解码。 */
    #[test]
    fn all_embedded_effects_decode() {
        for cue in [Sound::Button, Sound::Click, Sound::Toast] {
            let pcm = decode(embedded(cue).unwrap()).expect("embedded Ogg Vorbis");
            let first_10ms = pcm.rate as usize * usize::from(pcm.channels) / 100;
            assert!(
                pcm.samples
                    .iter()
                    .take(first_10ms)
                    .any(|s| s.unsigned_abs() > 100),
                "{cue:?} should start within 10ms"
            );
            assert!(!pcm.samples.is_empty());
            assert_eq!(pcm.samples.len() % usize::from(pcm.channels), 0);
        }
        assert!(decode(b"not audio").is_none());
    }

    /** 检查音效覆盖和静音设置不会影响其他窗口。 */
    #[test]
    fn overrides_and_mute_do_not_cross_window_boundaries() {
        let key = Sound::Named("audio:test");
        let first = Bank::decode(&[
            (key, embedded(Sound::Toast).unwrap().into()),
            (Sound::Click, Arc::from([0u8; 4])),
        ]);
        let second = Bank::decode(&[]);
        assert!(first.index(key).is_some() && second.index(key).is_none());
        assert!(first.index(Sound::Click).is_none() && second.index(Sound::Click).is_some());
        let a = Mailbox::default();
        let b = Mailbox::default();
        a.send(Command::Play(Sound::Button, 80));
        b.send(Command::Play(Sound::Toast, 90));
        a.send(Command::Stop);
        assert!(matches!(a.receive(None), Some(Command::Stop)));
        assert!(matches!(
            b.receive(None),
            Some(Command::Play(Sound::Toast, 90))
        ));
    }
}
