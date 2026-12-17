//! Windows 手柄导航。查询第一个在线的 XInput 手柄，失焦期间停止采样。

use std::time::{Duration, Instant};

use minecraftui_core::Key;

const DISCOVERY: Duration = Duration::from_secs(2);
const IDLE_POLL: Duration = Duration::from_millis(40);
const ACTIVE_POLL: Duration = Duration::from_millis(16);
const REPEAT_DELAY: Duration = Duration::from_millis(360);
const REPEAT_INTERVAL: Duration = Duration::from_millis(95);
const UP: u16 = 0x0001;
const DOWN: u16 = 0x0002;
const LEFT: u16 = 0x0004;
const RIGHT: u16 = 0x0008;
const CONFIRM: u16 = 0x1000;
const CANCEL: u16 = 0x2000;
const DIRECTIONS: u16 = UP | DOWN | LEFT | RIGHT;

#[repr(C)]
#[derive(Default)]
struct State {
    packet: u32,
    buttons: u16,
    triggers: [u8; 2],
    left_x: i16,
    left_y: i16,
    right_stick: [i16; 2],
}

#[link(name = "xinput1_4.dll", kind = "raw-dylib", modifiers = "+verbatim")]
unsafe extern "system" {
    fn XInputGetState(index: u32, state: *mut State) -> u32;
}

fn buttons(index: u32) -> Option<u16> {
    let mut state = State::default();
    // SAFETY: State 按 XINPUT_STATE 的 C 布局排列，指针仅在同步查询期间借用。
    if unsafe { XInputGetState(index, &mut state) } != 0 {
        return None;
    }
    let mut buttons = state.buttons & (CONFIRM | CANCEL | DIRECTIONS);
    let (x, y) = (i32::from(state.left_x), i32::from(state.left_y));
    // 十字键优先，摇杆超过死区后仅取偏移较大的轴。
    if buttons & DIRECTIONS == 0 && x.abs().max(y.abs()) >= 16_384 {
        buttons |= if x.abs() > y.abs() {
            if x < 0 { LEFT } else { RIGHT }
        } else if y < 0 {
            DOWN
        } else {
            UP
        };
    }
    Some(buttons)
}

#[derive(Default)]
pub(super) struct Gamepad {
    index: Option<u32>,
    held: u16,
    suppressed: u16,
    next_poll: Option<Instant>,
    repeat: Option<Instant>,
}

impl Gamepad {
    pub(super) fn poll(&mut self, now: Instant) -> (Instant, Option<Key>) {
        if let Some(due) = self.next_poll
            && now < due
        {
            return (due, None);
        }
        let sample = match self.index {
            Some(index) => buttons(index).map(|mask| (index, mask)),
            None => (0..4).find_map(|index| buttons(index).map(|mask| (index, mask))),
        };
        let Some((index, mask)) = sample else {
            *self = Self::default();
            let due = now + DISCOVERY;
            self.next_poll = Some(due);
            return (due, None);
        };
        if self.index.is_none() {
            // 连接或恢复焦点时已经按下的按钮，必须先松开再响应。
            self.index = Some(index);
            self.suppressed = mask;
        }
        self.suppressed &= mask;
        let held = mask & !self.suppressed;
        let pressed = held & !self.held;
        self.held = held;
        let due = now + if held == 0 { IDLE_POLL } else { ACTIVE_POLL };
        self.next_poll = Some(due);

        let direction = held & DIRECTIONS;
        let key = if pressed & CANCEL != 0 {
            Some(Key::Escape)
        } else if pressed & CONFIRM != 0 {
            Some(Key::Enter)
        } else if direction != 0
            && (pressed & DIRECTIONS != 0 || self.repeat.is_some_and(|at| now >= at))
        {
            let delay = if pressed & DIRECTIONS != 0 {
                REPEAT_DELAY
            } else {
                REPEAT_INTERVAL
            };
            self.repeat = Some(now + delay);
            match direction {
                UP => Some(Key::Up),
                DOWN => Some(Key::Down),
                LEFT => Some(Key::Left),
                RIGHT => Some(Key::Right),
                _ => None,
            }
        } else {
            None
        };
        if direction == 0 {
            self.repeat = None;
        }
        (due, key)
    }
}
