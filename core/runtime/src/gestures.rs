/*! 激活手势独立于控件外观。父级只读观察已确定的动作，不能抢占控件或触发额外音效。 */
use crate::{InputSource, SemanticRole};
use std::{cell::RefCell, rc::Rc};

/** 一次操作可能被识别为以下一种动作。 */
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActivationKind {
    /** 普通按压、键盘确认或辅助操作。 */
    Activate,
    /** 按住动作。 */
    LongPress,
    /** 连续两次按压。 */
    DoubleClick,
    /** 按住连发中的一次。 */
    Repeat,
}

/** 已分发给唯一目标的激活通知。回调不返回处理结果。 */
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActivationEvent {
    /** 触发该动作的设备。 */
    pub source: InputSource,
    /** 手势识别结果。 */
    pub kind: ActivationKind,
    /** 实际命中控件的语义角色。 */
    pub role: Option<SemanticRole>,
}

/** 接收明确输入来源的附加手势回调。 */
type Action = Rc<RefCell<dyn FnMut(InputSource)>>;

/** 挂载实例的可选动作。仅声明附加手势时分配。 */
#[derive(Clone, Default)]
pub struct GestureHandlers {
    /** 长按成立后不再重复或补发单击。 */
    pub long_press: Option<Action>,
    /** 存在双击处理器时才推迟普通单击。 */
    pub double_click: Option<Action>,
    /** 当前子树的只读通知。 */
    pub observer: Option<Rc<dyn Fn(ActivationEvent)>>,
}

impl GestureHandlers {
    /** 判断是否存在可成为独立交互目标的手势，单纯观察不占用命中。 */
    pub(crate) fn interactive(&self) -> bool {
        self.long_press.is_some() || self.double_click.is_some()
    }
}
