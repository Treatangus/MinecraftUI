use std::{
    io::Cursor,
    sync::{Arc, Condvar, Mutex, OnceLock},
};

use lewton::inside_ogg::OggStreamReader;

use crate::Cue;

#[cfg(target_os = "linux")]
#[path = "pulse.rs"]
mod output;
#[cfg(target_os = "windows")]
#[path = "winmm.rs"]
mod output;

enum Command {
    Play(Cue, u8),
    Stop,
}

#[derive(Default)]
struct Mailbox {
    pending: Mutex<Option<Command>>,
    ready: Condvar,
}

static WORKER: OnceLock<Option<Arc<Mailbox>>> = OnceLock::new();

pub(super) fn play(cue: Cue, volume: u8) {
    let worker = WORKER.get_or_init(|| {
        let mailbox = Arc::new(Mailbox::default());
        let worker_mailbox = Arc::clone(&mailbox);
        std::thread::Builder::new()
            .name("minecraftui-audio".into())
            .spawn(move || run(&worker_mailbox))
            .ok()?;
        Some(mailbox)
    });
    if let Some(worker) = worker {
        worker.send(Command::Play(cue, volume));
    }
}

pub(super) fn stop() {
    if let Some(Some(worker)) = WORKER.get() {
        worker.send(Command::Stop);
    }
}

impl Mailbox {
    fn send(&self, command: Command) {
        if let Ok(mut pending) = self.pending.lock() {
            // 只保留最新请求，避免高频操作积压过时音效。
            *pending = Some(command);
            self.ready.notify_one();
        }
    }

    fn receive(&self) -> Option<Command> {
        let pending = self.pending.lock().ok()?;
        self.ready
            .wait_while(pending, |command| command.is_none())
            .ok()?
            .take()
    }

    fn has_pending(&self) -> bool {
        self.pending.lock().is_ok_and(|entry| entry.is_some())
    }
}

fn run(mailbox: &Mailbox) {
    static BUTTON: OnceLock<Option<output::Clip>> = OnceLock::new();
    static CLICK: OnceLock<Option<output::Clip>> = OnceLock::new();
    static TOAST: OnceLock<Option<output::Clip>> = OnceLock::new();
    let mut player = output::Player::default();
    while let Some(command) = mailbox.receive() {
        match command {
            Command::Play(cue, volume) => {
                let (cache, encoded) = match cue {
                    Cue::Activate => (
                        &BUTTON,
                        include_bytes!("../../../assets/sounds/button.ogg").as_slice(),
                    ),
                    Cue::Toggle => (
                        &CLICK,
                        include_bytes!("../../../assets/sounds/click.ogg").as_slice(),
                    ),
                    Cue::Toast => (
                        &TOAST,
                        include_bytes!("../../../assets/sounds/toast.ogg").as_slice(),
                    ),
                };
                // 第一次触发才解码，失败结果也缓存，避免重复尝试。
                let clip = cache.get_or_init(|| output::Clip::new(decode(encoded)?));
                if let Some(clip) = clip.as_ref().filter(|_| !mailbox.has_pending()) {
                    player.play(clip, volume, mailbox);
                }
            }
            Command::Stop => player.stop(),
        }
    }
}

fn append_scaled_pcm(output: &mut Vec<u8>, bytes: &[u8], volume: u8) {
    if volume == 100 {
        output.extend_from_slice(bytes);
        return;
    }
    let gain = i32::from(volume);
    output.extend(bytes.chunks_exact(2).flat_map(|sample| {
        let sample = i16::from_le_bytes([sample[0], sample[1]]);
        ((i32::from(sample) * gain / 100) as i16).to_le_bytes()
    }));
}

struct Pcm {
    channels: u8,
    rate: u32,
    samples: Vec<i16>,
}

fn decode(encoded: &[u8]) -> Option<Pcm> {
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
