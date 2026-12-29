/*! 响应式信号、绑定求值和窗口帧依赖。 */

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

/** 一组共享读者跟踪的变化版本。 */
type Revision = Rc<RevisionState>;
/** 被读取的信号版本及当次读取看到的修订号。 */
type Dependency = (Revision, u64);
/** 信号变化时通知观察者重新计算的回调。 */
type Listener = dyn Fn();

/** 在值变化时递增版本并通知仍然存在的读者。 */
#[derive(Default)]
struct RevisionState {
    /** 值变化后推进的版本号。 */
    number: Cell<u64>,
    /** 弱持有的订阅者，避免观察关系延长视图生命周期。 */
    listeners: RefCell<Vec<Weak<Listener>>>,
    /** 只要还有下游读取者，就保持去重派生值对上游的订阅。 */
    projection: Option<FrameObserver>,
}

impl RevisionState {
    /** 为当前版本登记一个变化监听器。 */
    fn subscribe(&self, listener: &Rc<Listener>) {
        let mut listeners = self.listeners.borrow_mut();
        listeners.retain(|entry| entry.strong_count() > 0);
        listeners.push(Rc::downgrade(listener));
    }

    /** 移除已经切换分支或不再使用的监听器。 */
    fn unsubscribe(&self, listener: &Rc<Listener>) {
        let weak = Rc::downgrade(listener);
        self.listeners
            .borrow_mut()
            .retain(|entry| !Weak::ptr_eq(entry, &weak));
    }

    /** 递增版本并在释放订阅表借用后通知仍然有效的读者。 */
    fn invalidate(&self) {
        self.number.set(self.number.get().wrapping_add(1));
        let listeners: Vec<_> = self
            .listeners
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .collect();
        /* 先结束监听列表的借用，回调才能调整订阅或写入其他信号。 */
        for listener in listeners {
            listener();
        }
    }
}

thread_local! {
    /** 每层求值独立记录依赖，内层结果会把实际读取向外层传递。 */
    static READS: RefCell<Vec<Vec<Dependency>>> = const { RefCell::new(Vec::new()) };
}

/** 向当前读取范围登记信号的最新版本。 */
fn observe(revision: &Revision) {
    observe_at(revision, revision.number.get());
}

/** 登记某次实际读取所见的版本，避免漏掉执行期间的更新。 */
fn observe_at(revision: &Revision, version: u64) {
    READS.with_borrow_mut(|stack| {
        if let Some(deps) = stack.last_mut()
            && !deps.iter().any(|(other, _)| Rc::ptr_eq(revision, other))
        {
            deps.push((revision.clone(), version));
        }
    });
}

/** 一次可嵌套的依赖收集，退出后恢复外层读取环境。 */
struct ReadScope;

impl ReadScope {
    /** 压入新的读集合，隔离内外层的依赖。 */
    fn begin() -> Self {
        READS.with_borrow_mut(|stack| stack.push(Vec::new()));
        Self
    }

    /** 返回计算结果与本层依赖，在调用者传播依赖前恢复外层读取环境。 */
    fn collect<T>(read: impl FnOnce() -> T) -> (T, Vec<Dependency>) {
        let _scope = Self::begin();
        let value = read();
        let dependencies = READS.with_borrow_mut(|stack| {
            std::mem::take(stack.last_mut().expect("本轮读取范围尚未退出"))
        });
        (value, dependencies)
    }
}

impl Drop for ReadScope {
    /** 即使计算提前退出也要移除本轮读取环境。 */
    fn drop(&mut self) {
        READS.with_borrow_mut(|stack| {
            stack.pop();
        });
    }
}

/** 在不把内部读取计入上层依赖的情况下执行操作。 */
pub(crate) fn untracked<T>(callback: impl FnOnce() -> T) -> T {
    let _scope = ReadScope::begin();
    callback()
}

/** 派生值计算期间的重入保护。 */
struct Evaluating<'a>(/** 当前派生值是否已在计算中的标记。 */ &'a Cell<bool>);

impl Drop for Evaluating<'_> {
    /** 退出计算时清除重入标记。 */
    fn drop(&mut self) {
        self.0.set(false);
    }
}

/** 把可写数据与变化通知分开保存的共享单元。 */
struct Source<T> {
    /** 界面线程持有的当前业务值。 */
    value: RefCell<T>,
    /** 供读取者订阅的版本和变化通知。 */
    revision: Revision,
}

/** 同一界面线程上可共享的状态。克隆或传入引用都保留同一个值和订阅源。 */
#[derive(Clone)]
pub struct Signal<T>(/** 多个视图可共享的值及其版本。 */ Rc<Source<T>>);

impl<T> From<&Signal<T>> for Signal<T> {
    /** 仅复制共享句柄，不读取信号或复制其内部数据。 */
    fn from(source: &Signal<T>) -> Self {
        Self(Rc::clone(&source.0))
    }
}

impl<T> Signal<T> {
    /** 用给定初值创建独立的数据来源。 */
    pub fn new(value: T) -> Self {
        Self(Rc::new(Source {
            value: RefCell::new(value),
            revision: Rc::default(),
        }))
    }

    /** 在借用期间读取值并登记依赖，避免复制整个集合。回调中不能写入同一信号。 */
    pub fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        observe(&self.0.revision);
        read(&self.0.value.borrow())
    }

    /** 只在选取结果改变时通知下游。选择函数必须是纯函数，适合复用单个字段或列表项。 */
    pub fn select<U>(&self, select: impl Fn(&T) -> U + 'static) -> Binding<U>
    where
        T: 'static,
        U: Clone + PartialEq + 'static,
    {
        let source = Signal::from(self);
        Binding::distinct(move || source.with(&select))
    }

    /** 仅用于决定能否淘汰不再被视图持有的恢复值。 */
    pub(crate) fn has_other_owners(&self) -> bool {
        Rc::strong_count(&self.0) > 1
    }

    /** 订阅后续变化。保留返回的句柄以维持订阅，释放后自动停止。 */
    pub fn watch(&self, callback: impl Fn() + 'static) -> Rc<dyn Fn()> {
        let listener: Rc<Listener> = Rc::new(callback);
        self.0.revision.subscribe(&listener);
        listener
    }

    /** 相同值的重复设置不会推进版本，关闭后立即重新打开仍是新的编辑会话。 */
    pub fn revision(&self) -> u64 {
        self.0.revision.number.get()
    }

    /** 判断两个句柄是否读写同一个信号，和当前值是否相等无关。 */
    pub fn same_source(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T: Clone> Signal<T> {
    /** 复制当前值并将本次读取登记为响应式依赖。 */
    pub fn get(&self) -> T {
        self.0.read()
    }

    /** 读取当前值而不建立依赖，用于组件初次初始化局部状态。 */
    pub fn peek(&self) -> T {
        self.0.value.borrow().clone()
    }
}

impl<T: PartialEq> Signal<T> {
    /** 仅在新旧值不同时写入并通知订阅者，返回是否发生改变。 */
    pub fn set(&self, value: T) -> bool {
        if *self.0.value.borrow() == value {
            return false;
        }
        self.0.value.replace(value);
        self.0.revision.invalidate();
        true
    }
}

/** 直接借用信号时保留原始共享对象，避免为每次声明额外分配闭包。 */
trait Reader<T> {
    /** 返回当前值并记录响应式依赖。 */
    fn read(&self) -> T;
    /** 直接信号可按共享对象比较，任意计算闭包没有可推断的业务身份。 */
    fn is_signal(&self) -> bool {
        false
    }
}

impl<T, F: Fn() -> T> Reader<T> for F {
    /** 在当前依赖收集范围内执行读取函数。 */
    fn read(&self) -> T {
        self()
    }
}

impl<T: Clone> Reader<T> for Source<T> {
    /** 与可写句柄使用完全相同的订阅来源。 */
    fn read(&self) -> T {
        observe(&self.revision);
        self.value.borrow().clone()
    }
    /** 将信号与匿名计算区分开。 */
    fn is_signal(&self) -> bool {
        true
    }
}

/** 只读数据来源。既能保存固定值，也能在读取时跟踪所依赖的信号。 */
#[derive(Clone)]
pub struct Binding<T>(/** 直接信号或按需计算的读取源。 */ Rc<dyn Reader<T>>);

impl<T> Binding<T> {
    /** 每次读取都取当前值，适合由动画时钟驱动的短小绘制属性。 */
    pub fn from_reader(read: impl Fn() -> T + 'static) -> Self {
        Self(Rc::new(read))
    }

    /** 取出当前值，保留读取函数内部形成的依赖。 */
    pub fn get(&self) -> T {
        self.0.read()
    }

    /** 直接传入的信号发生替换时返回 true。匿名计算的记录身份由调用方通过 ui.key 区分。 */
    pub fn source_changed(&self, next: &Self) -> bool {
        (self.0.is_signal() || next.0.is_signal()) && !Rc::ptr_eq(&self.0, &next.0)
    }
}

impl<T> From<&Binding<T>> for Binding<T> {
    /** 多个控件共享一次计算和同一个订阅来源。 */
    fn from(value: &Binding<T>) -> Self {
        Self(value.0.clone())
    }
}

impl<T: Clone + PartialEq + 'static> Binding<T> {
    /** 立即执行一次纯计算，后续依赖改变时重新求值，仅在输出变化时通知读取者。 */
    pub fn distinct(compute: impl Fn() -> T + 'static) -> Self {
        let observer = FrameObserver::default();
        let value = Rc::new(RefCell::new(observer.track_isolated(&compute)));
        let revision = Rc::new(RevisionState {
            projection: Some(observer.clone()),
            ..Default::default()
        });
        /* 监听器只弱持有输出版本。绑定和最后一个读取者都释放后自动取消订阅。 */
        let output = Rc::downgrade(&revision);
        let cache = value.clone();
        observer.set_waker(Some(Rc::new(move || {
            if let Some(output) = output.upgrade() {
                let next = output.projection.as_ref().unwrap().track_isolated(&compute);
                if *cache.borrow() != next {
                    cache.replace(next);
                    output.invalidate();
                }
            }
        })));
        Self::from_reader(move || {
            observe(&revision);
            value.borrow().clone()
        })
    }
}

impl<T: Clone + Default + 'static> Binding<T> {
    /** 依赖发生变化时重新求值，并重新收集当前分支读取的信号。 */
    #[track_caller]
    pub fn derive(read: impl Fn() -> T + 'static) -> Self {
        let cache: RefCell<Option<(T, Vec<Dependency>)>> = RefCell::default();
        #[cfg(debug_assertions)]
        let origin = std::panic::Location::caller();
        let evaluating = Cell::new(false);
        Self(Rc::new(move || {
            if let Some((value, deps)) = &*cache.borrow()
                && deps
                    .iter()
                    .all(|(revision, saved)| revision.number.get() == *saved)
            {
                /* 即使命中缓存，外层绑定或正在绘制的帧也要订阅这些依赖。 */
                for (revision, version) in deps {
                    observe_at(revision, *version);
                }
                return value.clone();
            }
            if evaluating.replace(true) {
                #[cfg(debug_assertions)]
                eprintln!("检测到循环依赖，绑定创建于 {origin}，本次读取使用缓存或默认值。");
                /* 递归读取时退回上一次结果，首次读取则返回默认值。 */
                return cache
                    .borrow()
                    .as_ref()
                    .map(|(v, _)| v.clone())
                    .unwrap_or_default();
            }
            let _evaluating = Evaluating(&evaluating);
            let (value, deps) = ReadScope::collect(&read);
            for (revision, version) in &deps {
                observe_at(revision, *version);
            }
            cache.replace(Some((value.clone(), deps)));
            value
        }))
    }
}

/** 按实际读取的信号缓存纯计算。分支变化后会替换依赖，未读取时不重新求值。 */
#[derive(Clone)]
pub struct Memo<T>(/** 跨读取缓存派生结果的绑定。 */ Binding<T>);

impl<T: Clone + Default + 'static> Memo<T> {
    /** 按需求值，递归读取返回最近缓存或默认值。 */
    #[track_caller]
    pub fn new(compute: impl Fn() -> T + 'static) -> Self {
        Self(Binding::derive(compute))
    }

    /** 读取当前值，同时让外层观察者订阅实际依赖。 */
    pub fn get(&self) -> T {
        self.0.get()
    }

    /** 将同一缓存作为只读控件属性传递。 */
    pub fn binding(&self) -> Binding<T> {
        self.0.clone()
    }
}

impl<T> From<Memo<T>> for Binding<T> {
    /** 保留派生值的缓存与依赖并作为只读来源使用。 */
    fn from(memo: Memo<T>) -> Self {
        memo.0
    }
}

/** 跟踪一段声明、测量或绘制所依赖的来源，以及下次是否需要执行。 */
struct ObservedFrame {
    /** 该工作单元是否需要重新执行。 */
    dirty: Cell<bool>,
    /** 通知所属窗口安排处理的回调。 */
    waker: RefCell<Option<Rc<Listener>>>,
    /** 当前有效的来源及其读取版本。 */
    dependencies: RefCell<Vec<Dependency>>,
    /** 在信号侧以弱引用登记的通知接收者。 */
    listener: Rc<Listener>,
}

impl ObservedFrame {
    /** 标记工作单元待刷新，合并尚未处理的重复通知。 */
    fn invalidate(&self) {
        /* 已有待处理重绘时合并后续失效通知。 */
        if !self.dirty.replace(true) {
            self.wake();
        }
    }

    /** 通知宿主准备新帧，调用时允许宿主更新唤醒器。 */
    fn wake(&self) {
        let waker = self.waker.borrow().clone();
        if let Some(waker) = waker {
            waker();
        }
    }
}

impl Drop for ObservedFrame {
    /** 在观察者离开时解除当前所有订阅。 */
    fn drop(&mut self) {
        for (revision, _) in self.dependencies.get_mut() {
            revision.unsubscribe(&self.listener);
        }
    }
}

/** 在所属 UI 线程上追踪一个窗口的帧依赖。 */
#[derive(Clone)]
pub struct FrameObserver(/** 多个回调共享的失效标记和依赖集合。 */ Rc<ObservedFrame>);

impl Default for FrameObserver {
    /** 创建需要首次执行且尚未建立依赖的观察者。 */
    fn default() -> Self {
        Self(Rc::new_cyclic(|frame: &Weak<ObservedFrame>| {
            let owner = frame.clone();
            ObservedFrame {
                dirty: Cell::new(false),
                waker: RefCell::new(None),
                dependencies: RefCell::new(Vec::new()),
                listener: Rc::new(move || {
                    if let Some(frame) = owner.upgrade() {
                        frame.invalidate();
                    }
                }),
            }
        }))
    }
}

impl FrameObserver {
    /** 安装请求下一帧的回调，宿主应异步绘制。 */
    pub fn set_waker(&self, waker: Option<Rc<dyn Fn()>>) {
        if match (self.0.waker.borrow().as_ref(), waker.as_ref()) {
            (Some(current), Some(next)) => Rc::ptr_eq(current, next),
            (None, None) => true,
            _ => false,
        } {
            return;
        }
        self.0.waker.replace(waker);
        if self.0.dirty.get() {
            self.0.wake();
        }
    }

    /** 记录本帧读取的信号，并清除待重绘标记。 */
    pub fn track<T>(&self, render: impl FnOnce() -> T) -> T {
        self.track_reads(render, true)
    }

    /** 复用阶段结果时仍保持外层帧对实际信号的订阅。 */
    pub(crate) fn forward_reads(&self) {
        for (revision, version) in self.0.dependencies.borrow().iter() {
            observe_at(revision, *version);
        }
    }

    /** 检查自上次求值后是否有被读取的信号变化。 */
    pub(crate) fn is_dirty(&self) -> bool {
        self.0.dirty.get()
    }

    /** 布局、子树和动画各自唤醒宿主，外层绘制无需重复订阅它们。 */
    pub(crate) fn track_isolated<T>(&self, render: impl FnOnce() -> T) -> T {
        self.track_reads(render, false)
    }

    /** 将局部测量的读取交给外层布局观察器，并报告测量是否依赖信号。 */
    pub(crate) fn track_measurement<T>(measure: impl FnOnce() -> T) -> (T, bool) {
        let (result, dependencies) = ReadScope::collect(measure);
        for (revision, version) in &dependencies {
            observe_at(revision, *version);
        }
        (result, !dependencies.is_empty())
    }

    /** 为本次执行收集依赖，并按调用方的阶段决定是否向外传递。 */
    fn track_reads<T>(&self, render: impl FnOnce() -> T, propagate: bool) -> T {
        self.0.dirty.set(false);
        let (rendered, dependencies) = ReadScope::collect(render);
        self.replace_dependencies(dependencies, propagate);
        rendered
    }

    /** 静态组件无需持有独立观察器，首次读取信号时才分配订阅。 */
    pub(crate) fn track_component<T>(observer: &mut Option<Self>, render: impl FnOnce() -> T) -> T {
        if let Some(current) = observer {
            let rendered = current.track_isolated(render);
            if current.0.dependencies.borrow().is_empty() {
                *observer = None;
            }
            return rendered;
        }
        let (rendered, next) = ReadScope::collect(render);
        if !next.is_empty() {
            let current = Self::default();
            current.replace_dependencies(next, false);
            *observer = Some(current);
        }
        rendered
    }

    /** 以本轮分支实际读取的集合替换旧订阅，复查计算期间的版本变化。 */
    fn replace_dependencies(&self, next: Vec<Dependency>, propagate: bool) {
        let previous = self.0.dependencies.replace(next);
        let next = self.0.dependencies.borrow();
        /* 当前帧可能切换条件分支，只保留仍被读取的信号订阅。 */
        for (revision, _) in &previous {
            if !next.iter().any(|(other, _)| Rc::ptr_eq(revision, other)) {
                revision.unsubscribe(&self.0.listener);
            }
        }
        for (revision, version) in next.iter() {
            if !previous
                .iter()
                .any(|(other, _)| Rc::ptr_eq(revision, other))
            {
                revision.subscribe(&self.0.listener);
            }
            if propagate {
                observe_at(revision, *version);
            }
        }
        let changed_during_frame = next
            .iter()
            .any(|(revision, saved)| revision.number.get() != *saved);
        drop(next);
        /* 求值期间发生的写入可能早于订阅注册，比较修订号可补发一帧。 */
        if changed_during_frame {
            self.0.invalidate();
        }
    }
}

/** 用借用表示只读绑定，写入能力继续由显式 bind 方法提供。 */
impl<T: Clone + 'static> From<&Signal<T>> for Binding<T> {
    /** 共享信号的读取能力，写入仍由显式绑定处理。 */
    fn from(value: &Signal<T>) -> Self {
        Self(value.0.clone())
    }
}

impl<T: Clone + 'static> From<T> for Binding<T> {
    /** 从固定值创建可重复读取的绑定。 */
    fn from(value: T) -> Self {
        Self(Rc::new(move || value.clone()))
    }
}
impl From<&str> for Binding<String> {
    /** 复制借用文字，确保声明离开调用栈后仍可读取。 */
    fn from(value: &str) -> Self {
        Self::from(value.to_owned())
    }
}

impl<T: 'static> From<Vec<T>> for Binding<Rc<[T]>> {
    /** 把固定集合转为可共享的只读切片。 */
    fn from(values: Vec<T>) -> Self {
        Self::from(Rc::<[T]>::from(values))
    }
}
