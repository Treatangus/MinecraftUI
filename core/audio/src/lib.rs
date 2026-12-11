//! 为桌面演示异步播放交互音效。

#[derive(Clone, Copy, Debug)]
pub enum Cue {
    Activate,
    Toggle,
    Toast,
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
mod player;

/// 提交一条音效请求，解码和播放在后台处理。
pub fn play(cue: Cue) {
    play_at_volume(cue, 100);
}

/// 按指定音量提交音效请求。`0` 表示静音，`100` 表示原始音量。
pub fn play_at_volume(cue: Cue, volume: u8) {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    if volume == 0 {
        player::stop();
    } else {
        player::play(cue, volume.min(100));
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    let _ = (cue, volume);
}

/// 清除待播请求，并停止可中断的设备音频流。
pub fn stop() {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    player::stop();
}
