//! 响应式信号、绑定求值和窗口帧依赖。

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

type Revision = Rc<RevisionState>;
type Dependency = (Revision, u64);
type Listener = dyn Fn();

#[derive(Default)]
struct RevisionState {
    number: Cell<u64>,
    listeners: RefCell<Vec<Weak<Listener>>>,
}

impl RevisionState {
    fn subscribe(&self, listener: &Rc<Listener>) {
        let mut listeners = self.listeners.borrow_mut();
        listeners.retain(|entry| entry.strong_count() > 0);
        listeners.push(Rc::downgrade(listener));
    }

    fn unsubscribe(&self, listener: &Rc<Listener>) {
        let weak = Rc::downgrade(listener);
        self.listeners
            .borrow_mut()
            .retain(|entry| !Weak::ptr_eq(entry, &weak));
    }

    fn invalidate(&self) {
        self.number.set(self.number.get().wrapping_add(1));
        let listeners: Vec<_> = self
            .listeners
            .borrow()
            .iter()
            .filter_map(Weak::upgrade)
            .collect();
        // 先结束监听列表的借用，回调才能调整订阅或写入其他信号。
        for listener in listeners {
            listener();
        }
    }
}

thread_local! {
    // 每层求值独立记录依赖，内层结果会把实际读取向外层传递。
    static READS: RefCell<Vec<Vec<Dependency>>> = const { RefCell::new(Vec::new()) };
}

fn observe(revision: &Revision) {
    observe_at(revision, revision.number.get());
}

fn observe_at(revision: &Revision, version: u64) {
    READS.with_borrow_mut(|stack| {
        if let Some(deps) = stack.last_mut() {
            if !deps.iter().any(|(other, _)| Rc::ptr_eq(revision, other)) {
                deps.push((revision.clone(), version));
            }
        }
    });
}

struct ReadScope;

impl ReadScope {
    fn begin() -> Self {
        READS.with_borrow_mut(|stack| stack.push(Vec::new()));
        Self
    }

    fn finish(self) -> Vec<Dependency> {
        READS.with_borrow_mut(|stack| std::mem::take(stack.last_mut().unwrap()))
    }
}

impl Drop for ReadScope {
    fn drop(&mut self) {
        READS.with_borrow_mut(|stack| {
            stack.pop();
        });
    }
}

pub(crate) fn untracked<T>(callback: impl FnOnce() -> T) -> T {
    let _scope = ReadScope::begin();
    callback()
}

struct Evaluating<'a>(&'a Cell<bool>);

impl Drop for Evaluating<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

struct Source<T> {
    value: RefCell<T>,
    revision: Revision,
}

/// UI 线程内共享的状态。保留 `watch` 返回的句柄才能保持订阅。
#[derive(Clone)]
pub struct Signal<T>(Rc<Source<T>>);

impl<T> Signal<T> {
    pub fn new(value: T) -> Self {
        Self(Rc::new(Source {
            value: RefCell::new(value),
            revision: Rc::default(),
        }))
    }

    pub fn watch(&self, callback: impl Fn() + 'static) -> Rc<dyn Fn()> {
        let listener: Rc<Listener> = Rc::new(callback);
        self.0.revision.subscribe(&listener);
        listener
    }

    /// 判断两个句柄是否读写同一个信号，和当前值是否相等无关。
    pub fn same_source(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T: Clone> Signal<T> {
    pub fn get(&self) -> T {
        observe(&self.0.revision);
        self.0.value.borrow().clone()
    }

    /// 读取当前值而不建立依赖，用于组件初次初始化局部状态。
    pub fn peek(&self) -> T {
        self.0.value.borrow().clone()
    }
}

impl<T: PartialEq> Signal<T> {
    pub fn set(&self, value: T) -> bool {
        if *self.0.value.borrow() == value {
            return false;
        }
        self.0.value.replace(value);
        self.0.revision.invalidate();
        true
    }
}

#[derive(Clone)]
pub struct Binding<T>(Rc<dyn Fn() -> T>);

impl<T> Binding<T> {
    /// 每次读取都取当前值，适合由动画时钟驱动的短小绘制属性。
    pub fn from_reader(read: impl Fn() -> T + 'static) -> Self {
        Self(Rc::new(read))
    }

    pub fn get(&self) -> T {
        (self.0)()
    }
}

impl<T: Clone + Default + 'static> Binding<T> {
    /// 依赖发生变化时重新求值，并重新收集当前分支读取的信号。
    pub fn derive(read: impl Fn() -> T + 'static) -> Self {
        let cache: RefCell<Option<(T, Vec<Dependency>)>> = RefCell::default();
        let evaluating = Cell::new(false);
        Self(Rc::new(move || {
            if let Some((value, deps)) = &*cache.borrow() {
                if deps
                    .iter()
                    .all(|(revision, saved)| revision.number.get() == *saved)
                {
                    // 即使命中缓存，外层绑定或正在绘制的帧也要订阅这些依赖。
                    for (revision, version) in deps {
                        observe_at(revision, *version);
                    }
                    return value.clone();
                }
            }
            if evaluating.replace(true) {
                // 递归读取时退回上一次结果，首次读取则返回默认值。
                return cache
                    .borrow()
                    .as_ref()
                    .map(|(v, _)| v.clone())
                    .unwrap_or_default();
            }
            let _evaluating = Evaluating(&evaluating);
            let reads = ReadScope::begin();
            let value = read();
            let deps = reads.finish();
            for (revision, version) in &deps {
                observe_at(revision, *version);
            }
            cache.replace(Some((value.clone(), deps)));
            value
        }))
    }
}

struct ObservedFrame {
    dirty: Cell<bool>,
    waker: RefCell<Option<Rc<Listener>>>,
    dependencies: RefCell<Vec<Dependency>>,
    listener: Rc<Listener>,
}

impl ObservedFrame {
    fn invalidate(&self) {
        // 已有待处理重绘时合并后续失效通知。
        if !self.dirty.replace(true) {
            self.wake();
        }
    }

    fn wake(&self) {
        let waker = self.waker.borrow().clone();
        if let Some(waker) = waker {
            waker();
        }
    }
}

impl Drop for ObservedFrame {
    fn drop(&mut self) {
        for (revision, _) in self.dependencies.get_mut() {
            revision.unsubscribe(&self.listener);
        }
    }
}

/// 在所属 UI 线程上追踪一个窗口的帧依赖。
#[derive(Clone)]
pub struct FrameObserver(Rc<ObservedFrame>);

impl Default for FrameObserver {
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
    /// 安装请求下一帧的回调，宿主应异步绘制。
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

    /// 记录本帧读取的信号，并清除待重绘标记。
    pub fn track<T>(&self, render: impl FnOnce() -> T) -> T {
        self.track_reads(render, true)
    }

    pub(crate) fn is_dirty(&self) -> bool {
        self.0.dirty.get()
    }

    /// 布局、子树和动画各自唤醒宿主，外层绘制无需重复订阅它们。
    pub(crate) fn track_isolated<T>(&self, render: impl FnOnce() -> T) -> T {
        self.track_reads(render, false)
    }

    /// 将局部测量的读取交给外层布局观察器，并报告测量是否依赖信号。
    pub(crate) fn track_measurement<T>(measure: impl FnOnce() -> T) -> (T, bool) {
        let reads = ReadScope::begin();
        let result = measure();
        let dependencies = reads.finish();
        for (revision, version) in &dependencies {
            observe_at(revision, *version);
        }
        (result, !dependencies.is_empty())
    }

    fn track_reads<T>(&self, render: impl FnOnce() -> T, propagate: bool) -> T {
        self.0.dirty.set(false);
        let reads = ReadScope::begin();
        let rendered = render();
        self.replace_dependencies(reads.finish(), propagate);
        rendered
    }

    /// 静态组件无需持有独立观察器，首次读取信号时才分配订阅。
    pub(crate) fn track_component<T>(observer: &mut Option<Self>, render: impl FnOnce() -> T) -> T {
        if let Some(current) = observer {
            let rendered = current.track_isolated(render);
            if current.0.dependencies.borrow().is_empty() {
                *observer = None;
            }
            return rendered;
        }
        let reads = ReadScope::begin();
        let rendered = render();
        let next = reads.finish();
        if !next.is_empty() {
            let current = Self::default();
            current.replace_dependencies(next, false);
            *observer = Some(current);
        }
        rendered
    }

    fn replace_dependencies(&self, next: Vec<Dependency>, propagate: bool) {
        let previous = self.0.dependencies.replace(next);
        let next = self.0.dependencies.borrow();
        // 当前帧可能切换条件分支，只保留仍被读取的信号订阅。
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
        // 求值期间发生的写入可能早于订阅注册，比较修订号可补发一帧。
        if changed_during_frame {
            self.0.invalidate();
        }
    }
}

impl<T: Clone + 'static> From<T> for Binding<T> {
    fn from(value: T) -> Self {
        Self(Rc::new(move || value.clone()))
    }
}
impl From<&str> for Binding<String> {
    fn from(value: &str) -> Self {
        Self::from(value.to_owned())
    }
}

impl<T: 'static> From<Vec<T>> for Binding<Rc<[T]>> {
    fn from(values: Vec<T>) -> Self {
        Self::from(Rc::<[T]>::from(values))
    }
}
