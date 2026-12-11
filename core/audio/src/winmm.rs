use std::ffi::c_void;

use super::{Mailbox, Pcm, append_scaled_pcm};

const SND_ASYNC: u32 = 0x0001;
const SND_NODEFAULT: u32 = 0x0002;
const SND_MEMORY: u32 = 0x0004;

#[link(name = "winmm")]
unsafe extern "system" {
    fn PlaySoundW(sound: *const u16, module: *mut c_void, flags: u32) -> i32;
}

pub(super) struct Clip(Box<[u8]>);

#[derive(Default)]
pub(super) struct Player {
    wave: Vec<u8>,
}

impl Clip {
    pub(super) fn new(pcm: Pcm) -> Option<Self> {
        let channels = u16::from(pcm.channels);
        let stride = channels * 2;
        let size = u32::try_from(pcm.samples.len() * 2).ok()?;
        let mut wav = Vec::with_capacity(44 + size as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + size).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16_u32.to_le_bytes());
        wav.extend_from_slice(&1_u16.to_le_bytes()); // WAV 的 PCM 编码标识。
        wav.extend_from_slice(&channels.to_le_bytes());
        wav.extend_from_slice(&pcm.rate.to_le_bytes());
        wav.extend_from_slice(&(pcm.rate * u32::from(stride)).to_le_bytes());
        wav.extend_from_slice(&stride.to_le_bytes());
        wav.extend_from_slice(&16_u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&size.to_le_bytes());
        for sample in pcm.samples {
            wav.extend_from_slice(&sample.to_le_bytes());
        }
        Some(Self(wav.into_boxed_slice()))
    }
}

impl Player {
    pub(super) fn play(&mut self, clip: &Clip, volume: u8, mailbox: &Mailbox) {
        if !self.stop_playback() || mailbox.has_pending() {
            return;
        }
        let (header, samples) = clip.0.split_at(44);
        self.wave.clear();
        self.wave.reserve(clip.0.len());
        self.wave.extend_from_slice(header);
        append_scaled_pcm(&mut self.wave, samples, volume);

        // SAFETY: PlaySound 停止前，临时缓冲区保持有效，内容不会改动。
        unsafe {
            PlaySoundW(
                self.wave.as_ptr().cast(),
                std::ptr::null_mut(),
                SND_ASYNC | SND_NODEFAULT | SND_MEMORY,
            );
        }
    }

    pub(super) fn stop(&mut self) {
        self.stop_playback();
    }

    fn stop_playback(&self) -> bool {
        if self.wave.is_empty() {
            return true;
        }
        // 传入空音效可停止当前的 PlaySound 播放。
        unsafe { PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0) != 0 }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        if !self.stop_playback() {
            // 驱动未确认停止时，保留缓冲区直到进程退出。
            std::mem::forget(std::mem::take(&mut self.wave));
        }
    }
}
