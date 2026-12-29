/*! 桌面与 Android 的短音效共享固定声部。解码、资源替换和设备管理都留给工作线程。 */
use super::Pcm;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};
#[cfg(any(test, target_os = "android"))]
use std::time::Duration;

/** 同一窗口允许重叠混合的最大短音效数。 */
const VOICES: usize = 16;

/** 已经验证格式和长度、可供实时混音的只读音频片段。 */
#[derive(Clone)]
pub(super) struct Clip(/** 可由多个声部共享的解码样本。 */ Arc<Pcm>);

impl Clip {
    /** 校验采样率、声道数和样本长度后建立可播放片段。 */
    pub(super) fn new(pcm: Pcm) -> Option<Self> {
        (!pcm.samples.is_empty()
            && matches!(pcm.channels, 1 | 2)
            && pcm.rate > 0
            && pcm.samples.len().is_multiple_of(usize::from(pcm.channels)))
        .then(|| Self(Arc::new(pcm)))
    }

    /** 按声道数和采样率估算实际播放时长。 */
    #[cfg(any(test, target_os = "android"))]
    pub(super) fn duration(&self) -> Duration {
        let frames = self.0.samples.len() / usize::from(self.0.channels);
        Duration::from_secs_f64(frames as f64 / f64::from(self.0.rate))
    }
}

/** 每个原子槽仅存放一条启动指令。一个音频周期内收到的连击会同时开始播放。 */
#[derive(Default)]
pub(super) struct Requests {
    /** 回调线程按固定容量读取的播放请求。 */
    slots: [AtomicUsize; VOICES],
    /** 下一条播放请求的循环写入位置。 */
    next: AtomicUsize,
    /** 设备回调检测到断开时通知工作线程重建输出。 */
    pub(super) disconnected: AtomicBool,
}

impl Requests {
    /** 提交一次指定片段和音量的无阻塞播放请求。 */
    pub(super) fn play(&self, source: usize, volume: u8) {
        if volume != 0 {
            let i = self.next.fetch_add(1, Ordering::Relaxed) % VOICES;
            let request = source << 8 | usize::from(volume.min(100));
            self.slots[i].store(request, Ordering::Release);
        }
    }
}

/** 混音器中一次仍在播放的音效实例。 */
#[derive(Clone, Copy, Default)]
struct Voice {
    /** 本声部引用的片段编号。 */
    source: usize,
    /** 用于采样率换算的当前播放位置。 */
    phase: u64,
    /** 按窗口音量换算的线性增益。 */
    gain: f32,
}

/** 在固定数量的声部中混合可重叠的短音效。 */
pub(super) struct Mixer {
    /** 音频回调与工作线程共享的播放请求表。 */
    requests: Arc<Requests>,
    /** 窗口独有的只读音频样本集合。 */
    clips: Arc<[Option<Clip>]>,
    /** 固定容量的当前播放声部。 */
    voices: [Voice; VOICES],
}

impl Mixer {
    /** 使用已解码的片段库和预分配声部初始化混音器。 */
    pub(super) fn new(requests: Arc<Requests>, clips: impl Into<Arc<[Option<Clip>]>>) -> Self {
        Self {
            requests,
            clips: clips.into(),
            voices: [Voice::default(); VOICES],
        }
    }

    /** 检查是否存在待播放请求或尚未结束的声部。 */
    #[cfg(not(target_os = "android"))]
    pub(super) fn active(&self) -> bool {
        self.voices.iter().any(|v| v.gain > 0.)
            || self
                .requests
                .slots
                .iter()
                .any(|slot| slot.load(Ordering::Acquire) != 0)
    }

    /** 双声道输出。用设备采样率作分母累计相位，避免不同采样率的音效漂移。
    回调中不分配内存、不加锁，也不释放音源。
    */
    pub(super) fn render(&mut self, output: &mut [i16], sample_rate: u32) {
        output.fill(0);
        if sample_rate == 0 || self.requests.disconnected.load(Ordering::Acquire) {
            return;
        }
        let rate = u64::from(sample_rate);
        for (voice, slot) in self.voices.iter_mut().zip(&self.requests.slots) {
            let request = slot.swap(0, Ordering::AcqRel);
            if request != 0 {
                *voice = Voice {
                    source: request >> 8,
                    phase: 0,
                    gain: (request & 0xff) as f32 * 0.01,
                };
            }
        }
        if !self.voices.iter().any(|v| v.gain > 0.0) {
            return;
        }
        /* 先在浮点缓冲中叠加，再统一限幅，避免不同声部相互抵消时提前削波。 */
        for block in output.chunks_mut(256) {
            let mut scratch = [0.0_f32; 256];
            let mixed = &mut scratch[..block.len()];
            for voice in self.voices.iter_mut().filter(|v| v.gain > 0.0) {
                let Some(clip) = self.clips.get(voice.source).and_then(Option::as_ref) else {
                    voice.gain = 0.0;
                    continue;
                };
                let pcm = &clip.0;
                let channels = usize::from(pcm.channels);
                let frames = pcm.samples.len() / channels;
                for dst in mixed.as_chunks_mut::<2>().0 {
                    let frame = (voice.phase / rate) as usize;
                    if frame >= frames {
                        voice.gain = 0.0;
                        break;
                    }
                    let fraction = (voice.phase % rate) as f32 / sample_rate as f32;
                    let next = (frame + 1).min(frames - 1);
                    for (channel, sample) in dst.iter_mut().enumerate() {
                        let c = channel.min(channels - 1);
                        let a = f32::from(pcm.samples[frame * channels + c]);
                        let b = f32::from(pcm.samples[next * channels + c]);
                        *sample += (a + (b - a) * fraction) * voice.gain;
                    }
                    voice.phase += u64::from(pcm.rate);
                }
            }
            for (sample, value) in block.iter_mut().zip(mixed) {
                *sample = *value as i16;
            }
        }
    }
}

/** 验证多路音效叠加、重采样和饱和处理。 */
#[cfg(test)]
mod tests {
    use super::*;
    /** 构造混音测试使用的短音频片段。 */
    fn clip(channels: u8, samples: &[i16]) -> Clip {
        Clip::new(Pcm {
            channels,
            rate: 24_000,
            samples: samples.to_vec(),
        })
        .unwrap()
    }

    /** 检查连续点击能叠加前一次尾音且同一缓冲内的点击不会丢失。 */
    #[test]
    fn click_overlaps_previous_tail_and_same_buffer_clicks_are_not_lost() {
        let requests = Arc::new(Requests::default());
        let click = clip(1, &[200, 160, 80]);
        assert_eq!(click.duration(), Duration::from_micros(125));
        let mut mixer = Mixer::new(requests.clone(), [Some(click), None, None]);
        requests.play(0, 100);
        let mut frame = [0; 2];
        mixer.render(&mut frame, 24_000);
        assert_eq!(frame, [200, 200]);
        requests.play(0, 100);
        requests.play(0, 50);
        let mut output = [0; 8];
        mixer.render(&mut output, 24_000);
        assert_eq!(output, [460, 460, 320, 320, 120, 120, 0, 0]);
    }

    /** 验证立体声重采样保留时长和声道平衡。 */
    #[test]
    fn stereo_resampling_preserves_duration_and_channel_balance() {
        let requests = Arc::new(Requests::default());
        let stereo = clip(2, &[20, -40, 60, -80]);
        let mut mixer = Mixer::new(requests.clone(), [None, Some(stereo), None]);
        requests.play(1, 100);
        let mut output = [0; 10];
        mixer.render(&mut output, 48_000);
        assert_eq!(output, [20, -40, 40, -60, 60, -80, 60, -80, 0, 0]);
    }

    /** 检查跨块反相音频在裁剪之前相互抵消。 */
    #[test]
    fn opposite_phase_voices_cancel_before_clipping_across_blocks() {
        let requests = Arc::new(Requests::default());
        let positive = clip(1, &[28_000; 260]);
        let negative = clip(1, &[-28_000; 260]);
        let mut mixer = Mixer::new(requests.clone(), [Some(positive), Some(negative), None]);
        requests.play(0, 100);
        requests.play(0, 100);
        requests.play(1, 100);
        let mut output = [0; 524];
        mixer.render(&mut output, 24_000);
        assert!(output[..520].iter().all(|s| *s == 28_000));
        assert_eq!(&output[520..], &[0; 4]);
    }

    /** 验证突发音效按幅度饱和且不形成播放积压。 */
    #[test]
    fn bursts_saturate_instead_of_wrapping_and_do_not_build_up_a_backlog() {
        let requests = Arc::new(Requests::default());
        let loud = clip(2, &[10_000, -10_000]);
        let mut mixer = Mixer::new(requests.clone(), [None, None, Some(loud)]);
        for _ in 0..100 {
            requests.play(2, 100);
        }
        let mut output = [0; 4];
        mixer.render(&mut output, 24_000);
        assert_eq!(output, [i16::MAX, i16::MIN, 0, 0]);
        requests.play(2, 0);
        mixer.render(&mut output, 24_000);
        assert_eq!(output, [0; 4]);
        requests.disconnected.store(true, Ordering::Release);
        requests.play(2, 100);
        mixer.render(&mut output, 24_000);
        assert_eq!(output, [0; 4]);
    }
}
