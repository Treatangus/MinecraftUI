/*! Windows 手柄导航。查询第一个在线的 XInput 手柄，失焦期间停止采样。 */

use std::time::{Duration, Instant};

use minecraftui_runtime::Key;

/** 没有在线手柄时，两次重新搜索之间的间隔。 */
const DISCOVERY: Duration = Duration::from_secs(2);
/** 没有按键按住时的采样间隔。 */
const IDLE_POLL: Duration = Duration::from_millis(40);
/** 手柄处于操作状态时的采样间隔。 */
const ACTIVE_POLL: Duration = Duration::from_millis(16);
/** 方向键按住后首次连发前的等待时间。 */
const REPEAT_DELAY: Duration = Duration::from_millis(360);
/** 持续按住方向键后的连发间隔。 */
const REPEAT_INTERVAL: Duration = Duration::from_millis(95);
/** 十字键向上位掩码。 */
const UP: u16 = 0x0001;
/** 十字键向下位掩码。 */
const DOWN: u16 = 0x0002;
/** 十字键向左位掩码。 */
const LEFT: u16 = 0x0004;
/** 十字键向右位掩码。 */
const RIGHT: u16 = 0x0008;
/** 手柄确认键位掩码。 */
const CONFIRM: u16 = 0x1000;
/** 手柄返回键位掩码。 */
const CANCEL: u16 = 0x2000;
/** 允许按住连发的四个方向键。 */
const DIRECTIONS: u16 = UP | DOWN | LEFT | RIGHT;

/** 按 XINPUT_STATE 原生布局接收的单次采样。 */
#[repr(C)]
#[derive(Default)]
struct State {
    /** 本次状态变更对应的数据包编号。 */
    packet: u32,
    /** 包含所有数字按键状态的位集合。 */
    buttons: u16,
    /** 左右扳机的模拟输入值。 */
    triggers: [u8; 2],
    /** 左摇杆水平偏移量。 */
    left_x: i16,
    /** 左摇杆垂直偏移量。 */
    left_y: i16,
    /** 右摇杆的水平与垂直偏移量。 */
    right_stick: [i16; 2],
}

#[link(name = "xinput1_4.dll", kind = "raw-dylib", modifiers = "+verbatim")]
unsafe extern "system" {
    /** 查询指定编号的 Windows 手柄状态。 */
    fn XInputGetState(index: u32, state: *mut State) -> u32;
}

/** 合并十字键和左摇杆方向，断开时返回空值。 */
fn buttons(index: u32) -> Option<u16> {
    let mut state = State::default();
    /* SAFETY: State 按 XINPUT_STATE 的 C 布局排列，指针仅在同步查询期间借用。 */
    if unsafe { XInputGetState(index, &mut state) } != 0 {
        return None;
    }
    let mut buttons = state.buttons & (CONFIRM | CANCEL | DIRECTIONS);
    let (x, y) = (i32::from(state.left_x), i32::from(state.left_y));
    /* 十字键优先，摇杆超过死区后仅取偏移较大的轴。 */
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

/** 当前窗口使用的手柄和按键重复计时器。 */
#[derive(Default)]
pub(super) struct Gamepad {
    /** 当前连接的第一个有效手柄编号。 */
    index: Option<u32>,
    /** 上次采样仍保持按下的有效按键。 */
    held: u16,
    /** 连接或恢复焦点时已按住，须先释放的按键。 */
    suppressed: u16,
    /** 下一次允许读取设备状态的时刻。 */
    next_poll: Option<Instant>,
    /** 最早允许重复派发方向按键的时刻。 */
    repeat: Option<Instant>,
}

impl Gamepad {
    /** 按当前采样频率读取操作，返回下次唤醒时间和至多一个导航键。 */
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
            /* 连接或恢复焦点时已经按下的按钮，必须先松开再响应。 */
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
