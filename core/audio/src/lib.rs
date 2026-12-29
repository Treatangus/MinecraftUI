/*! 一个逻辑窗口拥有一个短反馈音会话。平台只负责设备输出，所有系统共用 Sound。 */
use lewton::inside_ogg::OggStreamReader;
pub use minecraftui_runtime::Sound;
use std::{
    io::Cursor,
    sync::{Arc, OnceLock},
};

/** 按窗口管理音效的播放、静音和设备输出。 */
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
mod player;

/** 自定义宿主也可直接读取内置反馈音。未知的命名资源不会替换为默认音。 */
pub fn embedded(sound: Sound) -> Option<&'static [u8]> {
    match sound {
        Sound::Button => Some(include_bytes!("../../../assets/sounds/button.ogg")),
        Sound::Click => Some(include_bytes!("../../../assets/sounds/click.ogg")),
        Sound::Toast => Some(include_bytes!("../../../assets/sounds/toast.ogg")),
        Sound::Named(_) => None,
    }
}

/** 在窗口创建时获取应用的音效快照。解码与设备初始化推迟到第一次准备或播放。 */
pub struct AudioSession {
    /** 按需启动、仅服务此窗口的播放线程入口。 */
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
    worker: player::Worker,
}

impl Default for AudioSession {
    /** 只使用随框架提供的内置反馈音。 */
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl AudioSession {
    /** 建立窗口级播放会话，应用可按声音标识提供自定义音频数据。 */
    pub fn new(sounds: Vec<(Sound, Arc<[u8]>)>) -> Self {
        #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "android")))]
        let _ = sounds;
        Self {
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
            worker: player::Worker::new(sounds),
        }
    }
    /** Android 可在交互前准备音频流。 */
    #[cfg(target_os = "android")]
    pub fn prepare(&self) {
        self.worker.prepare();
    }

    /** 0 表示静音，100 为原始音量。静音只清除此窗口的待播队列与声部。 */
    pub fn play(&self, sound: Sound, volume: u8) {
        if volume == 0 {
            self.stop();
            return;
        }
        #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
        self.worker.play(sound, volume.min(100));
        #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "android")))]
        let _ = sound;
    }

    /** 清空积压的播放任务并停止当前输出，后续有效请求仍可播放。 */
    pub fn stop(&self) {
        #[cfg(any(target_os = "windows", target_os = "linux", target_os = "android"))]
        self.worker.stop();
    }
}

/** 解码后按通道交错保存的有符号十六位采样。 */
struct Pcm {
    /** 每个采样帧包含的声道数。 */
    channels: u8,
    /** 每声道每秒采样的帧数。 */
    rate: u32,
    /** 按时间和声道交错保存的采样值。 */
    samples: Vec<i16>,
}

/** 在设备回调之外解码一段音频，拒绝非法或过长的数据。 */
fn decode(encoded: &[u8]) -> Option<Pcm> {
    /** 解码短音效时允许保留的采样总量上限。 */
    const MAX_SAMPLES: usize = 256 * 1024;
    let mut stream = OggStreamReader::new(Cursor::new(encoded)).ok()?;
    let channels = stream.ident_hdr.audio_channels;
    let rate = stream.ident_hdr.audio_sample_rate;
    if !matches!(channels, 1 | 2) || !(8_000..=96_000).contains(&rate) {
        return None;
    }
    let mut samples = Vec::new();
    while let Some(packet) = stream.read_dec_packet_itl().ok()? {
        if samples.len() + packet.len() > MAX_SAMPLES {
            return None;
        }
        samples.extend(packet);
    }
    Some(Pcm {
        channels,
        rate,
        samples,
    })
}

/** 按需提供内置短音效的只读 WAV 数据，供使用系统播放器的宿主直接播放。 */
pub fn embedded_wave(sound: Sound) -> Option<&'static [u8]> {
    /** 缓存按钮音效的波形数据及解码失败结果。 */
    static BUTTON: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    /** 缓存点击音效的波形数据及解码失败结果。 */
    static CLICK: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    /** 缓存提示音效的波形数据及解码失败结果。 */
    static TOAST: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    let slot = match sound {
        Sound::Button => &BUTTON,
        Sound::Click => &CLICK,
        Sound::Toast => &TOAST,
        Sound::Named(_) => return None,
    };
    slot.get_or_init(|| wave(embedded(sound)?)).as_deref()
}

/** 与实时播放复用采样格式和容量检查，只在首次请求时写入 WAV 头。 */
fn wave(encoded: &[u8]) -> Option<Vec<u8>> {
    let Pcm {
        channels,
        rate,
        samples,
    } = decode(encoded)?;
    let channels = u16::from(channels);
    let block_align = channels * 2;
    let mut wave = Vec::with_capacity(44 + samples.len() * 2);
    wave.resize(44, 0);
    wave.extend(samples.into_iter().flat_map(i16::to_le_bytes));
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

/** 验证内置音效的波形封装和缓存。 */
#[cfg(test)]
mod tests {
    use super::*;

    /** 核对波形头与共享解码器一致且重复访问复用缓存。 */
    #[test]
    fn wave_header_matches_the_shared_decoder_and_is_cached() {
        for cue in [Sound::Button, Sound::Click, Sound::Toast] {
            let wave = embedded_wave(cue).unwrap();
            let samples = decode(embedded(cue).unwrap()).unwrap();
            assert!(std::ptr::eq(wave, embedded_wave(cue).unwrap()));
            assert_eq!(&wave[..4], b"RIFF");
            assert_eq!(&wave[8..16], b"WAVEfmt ");
            assert_eq!(&wave[22..24], &u16::from(samples.channels).to_le_bytes());
            assert_eq!(&wave[24..28], &samples.rate.to_le_bytes());
            assert_eq!(&wave[36..40], b"data");
            assert_eq!(wave.len(), 44 + samples.samples.len() * 2);
            assert_eq!(&wave[40..44], &((wave.len() - 44) as u32).to_le_bytes());
        }
        assert!(wave(b"invalid").is_none());
    }
}
