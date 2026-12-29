/*! 按窗口分发异步结果。工作线程只持有弱投递权，不访问 UI 状态。 */
use crate::Signal;
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    rc::{Rc, Weak},
    sync::{
        Arc, Mutex, Weak as SyncWeak,
        atomic::{AtomicBool, Ordering},
    },
};

/** 宿主可选择在任意工作线程上请求一次 UI 帧。 */
pub type WindowWake = Arc<dyn Fn() + Send + Sync>;

/** 窗口与工作线程间的就绪通知队列。 */
#[derive(Default)]
struct Mailbox {
    /** 已完成或取消的接收者编号和请求编号。 */
    ready: Mutex<VecDeque<(u64, u64)>>,
    /** 是否已有通知等待界面线程处理，用于合并唤醒。 */
    pending: AtomicBool,
    /** 宿主可跨线程调用的窗口唤醒函数。 */
    wake: Mutex<Option<WindowWake>>,
}

/** 单次后台请求的令牌和待交付结果。 */
struct Pending<T> {
    /** 当前绑定在窗口内的接收者编号。 */
    receiver: u64,
    /** 同一接收者下唯一的请求编号。 */
    ticket: u64,
    /** 只在窗口仍存在时接受通知的弱引用。 */
    mailbox: SyncWeak<Mailbox>,
    /** 工作线程移交的一次性结果，取消时为空。 */
    value: Mutex<Option<T>>,
}

/** 交给工作线程的一次性投递权。丢弃句柄会取消请求，不保活窗口。 */
pub struct Reply<T>(/** 单次请求的弱引用，换绑或撤销后失效。 */ SyncWeak<Pending<T>>);

impl<T> Reply<T> {
    /** 用于在执行昂贵的后台任务前跳过已经取消或卸载的请求。投递时还会重新核验。 */
    pub fn is_pending(&self) -> bool {
        self.0.strong_count() > 0
    }

    /** 将完成或取消通知排入窗口队列，未消费的唤醒可以合并。 */
    fn deliver(&mut self, value: Option<T>) -> bool {
        let Some(target) = std::mem::take(&mut self.0).upgrade() else {
            return false;
        };
        let Some(mailbox) = target.mailbox.upgrade() else {
            return false;
        };
        *target.value.lock().expect("异步结果锁") = value;
        mailbox
            .ready
            .lock()
            .expect("窗口队列锁")
            .push_back((target.receiver, target.ticket));
        if !mailbox.pending.swap(true, Ordering::AcqRel) {
            let wake = mailbox.wake.lock().expect("唤醒器锁").clone();
            if let Some(wake) = wake {
                wake();
            }
        }
        true
    }

    /** 结果已入队后仍可被 UI 线程取消。返回值不代表业务数据已经写入。 */
    pub fn send(mut self, value: T) -> bool {
        self.deliver(Some(value))
    }
}

impl<T> Drop for Reply<T> {
    /** 释放未使用的令牌时通知接收者回收请求。 */
    fn drop(&mut self) {
        self.deliver(None);
    }
}

/** 挂载实例的投递入口。回调持有弱引用，无法延长已卸载视图的生命周期。 */
pub struct Requests<T>(/** 指向本次挂载接收者的弱引用。 */ Weak<Delivery<T>>);

impl<T> Clone for Requests<T> {
    /** 复制请求入口，不延长接收者生命周期。 */
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: Send> Requests<T> {
    /** 同一绑定只保留最后一个请求，适用于搜索和文件替换。 */
    pub fn begin(&self) -> Option<Reply<T>> {
        self.cancel();
        self.begin_independent()
    }

    /** 与已开始的请求并存，每个有效结果都按到达顺序在 UI 线程上处理。 */
    pub fn begin_independent(&self) -> Option<Reply<T>> {
        let receiver = self.0.upgrade()?;
        let dispatcher = receiver.owner.upgrade()?;
        let ticket = receiver.next.get();
        receiver.next.set(ticket.wrapping_add(1));
        let pending = Arc::new(Pending {
            receiver: receiver.id,
            ticket,
            mailbox: Arc::downgrade(&dispatcher.mailbox),
            value: Mutex::new(None),
        });
        let reply = Reply(Arc::downgrade(&pending));
        receiver.pending.borrow_mut().insert(ticket, pending);
        Some(reply)
    }

    /** 放弃本接收者尚未写入的所有结果。业务线程由应用管理。 */
    pub fn cancel(&self) {
        if let Some(receiver) = self.0.upgrade() {
            receiver.pending.borrow_mut().clear();
        }
    }
}

/** 将不同结果类型统一到按令牌交付的接收接口。 */
trait Receiver {
    /** 按请求编号核验并消费结果，返回目标值是否变化。 */
    fn drain(&self, ticket: u64) -> bool;
}

/** 投递服务与绑定之间的连接。只有界面声明保留强引用。 */
pub struct Delivery<T> {
    /** 用于在卸载时注销接收者的窗口弱引用。 */
    owner: Weak<Registry>,
    /** 该接收者在当前窗口的编号。 */
    id: u64,
    /** 分配给下次请求的编号。 */
    next: Cell<u64>,
    /** 仍允许写回此绑定的请求。 */
    pending: RefCell<HashMap<u64, Arc<Pending<T>>>>,
    /** 接收成功结果的当前信号。 */
    target: Signal<T>,
}

impl<T> Delivery<T> {
    /** 信号的当前值相同并不表示可以复用投递目标。 */
    pub fn matches(&self, target: &Signal<T>) -> bool {
        self.target.same_source(target)
    }

    /** 创建事件回调可持有的弱句柄。 */
    pub fn requests(self: &Rc<Self>) -> Requests<T> {
        Requests(Rc::downgrade(self))
    }
}

impl<T> Drop for Delivery<T> {
    /** 移除窗口登记并释放此绑定的所有未决令牌。 */
    fn drop(&mut self) {
        if let Some(owner) = self.owner.upgrade() {
            owner.sinks.borrow_mut().remove(&self.id);
        }
    }
}

impl<T: PartialEq> Receiver for Delivery<T> {
    /** 只接受仍在登记表中的令牌，消费一次后即失效。 */
    fn drain(&self, ticket: u64) -> bool {
        let Some(pending) = self.pending.borrow_mut().remove(&ticket) else {
            return false;
        };
        let value = pending.value.lock().expect("异步结果锁").take();
        value.is_some_and(|value| self.target.set(value))
    }
}

/** 登记异步接收者并将就绪令牌分派到对应窗口。 */
#[derive(Default)]
struct Registry {
    /** 该窗口独享的跨线程消息队列。 */
    mailbox: Arc<Mailbox>,
    /** 新接收者的分配序号。 */
    next: Cell<u64>,
    /** 按接收者编号索引的弱引用，避免延长组件生命周期。 */
    sinks: RefCell<HashMap<u64, Weak<dyn Receiver>>>,
}

/** 只处理有结果的接收者。默认每个窗口创建独立队列。 */
#[derive(Default, Clone)]
pub struct Dispatcher(/** 当前窗口共享的接收者登记表。 */ Rc<Registry>);

impl Dispatcher {
    /** 注入可跨线程使用的唤醒器。宿主在帧开始时消费结果。 */
    pub fn set_waker(&self, wake: Option<WindowWake>) {
        *self.0.mailbox.wake.lock().expect("唤醒器锁") = wake.clone();
        if self.has_pending()
            && let Some(wake) = wake
        {
            wake();
        }
    }

    /** 注册一个接收者。接收者销毁时自动注销并使其所有请求失效。 */
    pub fn register<T: Clone + PartialEq + Send + 'static>(
        &self,
        target: &Signal<T>,
    ) -> Rc<Delivery<T>> {
        let id = self.0.next.get();
        self.0.next.set(id.wrapping_add(1));
        let delivery = Rc::new(Delivery {
            owner: Rc::downgrade(&self.0),
            id,
            next: Cell::new(0),
            pending: Default::default(),
            target: target.clone(),
        });
        let erased: Rc<dyn Receiver> = delivery.clone();
        self.0.sinks.borrow_mut().insert(id, Rc::downgrade(&erased));
        delivery
    }

    /** 空闲帧只需要读取一次标志位。 */
    pub fn has_pending(&self) -> bool {
        self.0.mailbox.pending.load(Ordering::Acquire)
    }

    /** 按到达顺序投递结果，每次写入后允许界面先处理换绑与卸载。 */
    pub(crate) fn drain(&self, mut synchronize: impl FnMut()) {
        if !self.0.mailbox.pending.swap(false, Ordering::AcqRel) {
            return;
        }
        let ready = std::mem::take(&mut *self.0.mailbox.ready.lock().expect("窗口队列锁"));
        for (id, ticket) in ready {
            let receiver = self.0.sinks.borrow().get(&id).and_then(Weak::upgrade);
            if receiver.is_some_and(|target| target.drain(ticket)) {
                /* 前一条结果可能刚好移除了下一条结果的接收者。 */
                synchronize();
            }
        }
    }
}
