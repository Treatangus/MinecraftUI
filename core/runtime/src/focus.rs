/*! 焦点请求绑定到已挂载对象。请求句柄不会持有窗口或控件本身。 */
use crate::Signal;
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

thread_local! {
    /** 多次请求合并到一次摆放时，最后一次请求获胜。 */
    static SEQUENCE:Cell<u64>=const{Cell::new(0)};
}

/** 为本界面线程的新焦点请求分配递增序号。 */
fn next_request() -> u64 {
    SEQUENCE.with(|sequence| {
        let id = sequence.get().saturating_add(1);
        sequence.set(id);
        id
    })
}

/** 在事件中请求键盘焦点。使用 ui.remember(FocusRequester::new) 跨声明保留句柄。 */
#[derive(Clone, Default)]
pub struct FocusRequester(
    /** 当前绑定目标的弱引用，目标卸载后请求自动失效。 */ Rc<RefCell<Weak<Signal<u64>>>>,
);

impl FocusRequester {
    /** 创建未绑定的焦点请求句柄。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 排队请求一次焦点。返回值表示目标仍挂载，实际焦点还需通过可见性、禁用与模态检查。 */
    pub fn request_focus(&self) -> bool {
        let Some(target) = self.0.borrow().upgrade() else {
            return false;
        };
        target.set(next_request())
    }
}

/** 挂载实例持有唯一强引用。卸载后旧回调无法操作复用同一内部索引的其他对象。 */
pub(crate) struct FocusRegistration {
    /** 仅挂载实例持有的焦点请求序号信号。 */
    target: Rc<Signal<u64>>,
    /** 用于核对重声明前后是否仍绑定同一句柄。 */
    requester: Option<FocusRequester>,
}

impl FocusRegistration {
    /** 绑定弱引用，并在需要初始焦点时登记一次请求。 */
    pub(crate) fn attach(requester: Option<&FocusRequester>, initial: bool) -> Option<Self> {
        if requester.is_none() && !initial {
            return None;
        }
        let target = Rc::new(Signal::new(if initial { next_request() } else { 0 }));
        if let Some(handle) = requester {
            handle.0.replace(Rc::downgrade(&target));
        }
        Some(Self {
            target,
            requester: requester.cloned(),
        })
    }

    /** 同一句柄随属性刷新时保留尚未处理的请求。初始焦点仅在首次挂载时申请。 */
    pub(crate) fn update(slot: &mut Option<Self>, requester: Option<&FocusRequester>) {
        let same = match (
            slot.as_ref().and_then(|entry| entry.requester.as_ref()),
            requester,
        ) {
            (Some(previous), Some(current)) => Rc::ptr_eq(&previous.0, &current.0),
            (None, None) => true,
            _ => false,
        };
        if !same {
            *slot = Self::attach(requester, false);
        }
    }

    /** 读取本实例最近一次请求的序号。 */
    pub(crate) fn pending(&self) -> u64 {
        self.target.get()
    }
}
