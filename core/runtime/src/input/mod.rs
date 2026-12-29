/*! 设备输入、交互来源和操作反馈。 */
/** 焦点请求绑定到已挂载对象。请求句柄不会持有窗口或控件本身。 */
pub(crate) mod focus;
/** 激活手势独立于控件外观。父级只读观察已确定的动作，不能抢占控件或触发额外音效。 */
mod gestures;
pub use focus::FocusRequester;
pub use gestures::{ActivationEvent, ActivationKind, GestureHandlers};

/** 指针按压、移动、抬起、取消和滚轮输入。 */
#[derive(Clone, Copy, Debug)]
pub enum Pointer {
    /** 在指定位置开始按压。 */
    Down {
        /** 宿主视口内的横坐标。 */
        x: f32,
        /** 宿主视口内的纵坐标。 */
        y: f32,
    },
    /** 更新悬停或拖动位置。 */
    Move {
        /** 宿主视口内的横坐标。 */
        x: f32,
        /** 宿主视口内的纵坐标。 */
        y: f32,
    },
    /** 在给定坐标释放当前按压。 */
    Up {
        /** 宿主视口内的横坐标。 */
        x: f32,
        /** 宿主视口内的纵坐标。 */
        y: f32,
    },
    /** 终止本次指针序列，不补发激活。 */
    Cancel,
    /** 提交滚轮或触控板滚动增量。 */
    Scroll {
        /** 本次输入相对于上一位置的滚动距离。 */
        delta_y: f32,
    },
}
/** 由各宿主统一映射的导航和编辑按键。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /** 移动到下一个可聚焦对象。 */
    Tab,
    /** 反向遍历可聚焦对象。 */
    BackTab,
    /** 空格键，可用于激活已聚焦的按钮。 */
    Space,
    /** 确认键，激活或提交当前操作。 */
    Enter,
    /** 组合确认键，供多行编辑等场景提交。 */
    ControlEnter,
    /** 向左导航或移动光标。 */
    Left,
    /** 向右导航或移动光标。 */
    Right,
    /** 向上导航或调整数值。 */
    Up,
    /** 向下导航或调整数值。 */
    Down,
    /** 移到起始位置。 */
    Home,
    /** 移到结束位置。 */
    End,
    /** 请求取消当前交互或退出顶层浮层。 */
    Escape,
    /** 删除选区或光标前的完整字素。 */
    Backspace,
    /** 删除选区或光标后的完整字素。 */
    Delete,
}
/** 一次有效交互可请求的短音效。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    /** 应用注册的短反馈音。 */
    Named(/** 应用音频目录中的稳定名称。 */ &'static str),
    /** 主要操作的按钮音。 */
    Button,
    /** 一般点击与切换反馈。 */
    Click,
    /** 短时通知提示音。 */
    Toast,
}
/** 触发交互的设备或辅助操作来源。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputSource {
    /** 使用精确坐标的鼠标。 */
    Mouse,
    /** 带最小触摸目标及方向仲裁的手指。 */
    Touch,
    /** 触控笔或数字笔。 */
    Pen,
    /** 由键盘焦点触发。 */
    Keyboard,
    /** 通过语义树发起的辅助操作。 */
    Accessibility,
}

impl InputSource {
    /** 判断事件是否来自指向设备。 */
    pub const fn is_pointer(self) -> bool {
        matches!(self, Self::Mouse | Self::Touch | Self::Pen)
    }
}

/** 记录本次变更前后的值及真实输入来源。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValueChange<T> {
    /** 操作开始前的值。 */
    pub old_value: T,
    /** 本次操作提出的新值。 */
    pub new_value: T,
    /** 产生本次变化的输入来源。 */
    pub source: InputSource,
}
