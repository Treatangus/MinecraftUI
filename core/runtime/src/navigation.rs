/*! 单窗口内的类型化页面栈。仅保留路由和显式保存的数据，页面内容随挂载创建。 */
use crate::{
    Component, ComponentContext, Element, Layout, Node, Rect, Signal, UiState,
    component::SceneResources,
};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

/** 只在当前界面线程分配挂载键，进程恢复后重新分配。 */
fn next_id() -> u64 {
    thread_local! {
        /** 为当前线程的新导航记录分配独立标识。 */
        static NEXT: Cell<u64> = const { Cell::new(0) };
    }
    NEXT.with(|next| {
        let id = next.get().checked_add(1).expect("页面标识已用尽");
        next.set(id);
        id
    })
}

/** 只记录挂载路径和焦点框可见性，移除的控件编号不会被重用。 */
pub(crate) type FocusPath = (Vec<String>, bool);

/** 进出页面时才请求保存或恢复焦点，普通帧无需遍历树。 */
#[derive(Default)]
pub(crate) struct PageFocus {
    /** 下一次协调前保存即将离开的页面。 */
    pub leaving: RefCell<Weak<Page>>,
    /** 布局完成后匹配的原焦点路径。 */
    pub returning: RefCell<Option<FocusPath>>,
}

/** 各次入栈单独拥有的轻量状态，不强持有场景。 */
#[derive(Default)]
pub(crate) struct Page {
    /** 页面根节点的唯一挂载标识。 */
    pub key: String,
    /** 仅该次入栈可见的显式保存值。 */
    state: Rc<UiState>,
    /** 进程内可选的键盘焦点。 */
    pub focus: RefCell<Option<FocusPath>>,
    /** 当前场景的焦点交接服务。 */
    host: RefCell<Weak<SceneResources>>,
}

/** 栈内的一次访问。 */
struct Entry<P> {
    /** 包含应用参数的路由。 */
    route: P,
    /** 与路由值无关的独立序号。 */
    id: u64,
    /** 挂载时共享的页面状态。 */
    page: Rc<Page>,
}

impl<P> Entry<P> {
    /** 创建新身份。恢复数据也不复用旧进程的挂载标识。 */
    fn new(route: P, state: UiState) -> Self {
        let id = next_id();
        Self {
            route,
            id,
            page: Rc::new(Page {
                key: format!("@page-{id}"),
                state: Rc::new(state),
                ..Default::default()
            }),
        }
    }
}

/** 可克隆的轻量导航句柄。栈始终含有根页，切换顶级页面时使用 `reset`。 */
#[derive(Clone)]
pub struct Navigator<P> {
    /** 路由和页面独立状态，当前项位于末尾。 */
    entries: Rc<RefCell<Vec<Entry<P>>>>,
    /** 界面仅订阅栈顶身份，读取时无需复制整个栈。 */
    active: Signal<u64>,
}

impl<P: Clone + PartialEq + 'static> Navigator<P> {
    /** 创建只包含根页面的独立栈。 */
    pub fn new(root: P) -> Self {
        Self::from_entries(vec![Entry::new(root, UiState::default())])
    }

    /** 用校验完成的非空序列建立观察源。 */
    fn from_entries(entries: Vec<Entry<P>>) -> Self {
        Self {
            active: Signal::new(entries.last().unwrap().id),
            entries: Rc::new(RefCell::new(entries)),
        }
    }

    /** 读取当前页面及参数并订阅切换。 */
    pub fn current(&self) -> P {
        self.active.get();
        self.entries.borrow().last().unwrap().route.clone()
    }

    /** 返回本次入栈的身份。它只用于进程内的声明与事件校验。 */
    pub fn entry_id(&self) -> u64 {
        self.active.get()
    }

    /** 获取当前条目的显式状态。可在页面之外协调标题栏或滚动容器。 */
    pub fn state(&self) -> Rc<UiState> {
        self.active.get();
        self.entries.borrow().last().unwrap().page.state.clone()
    }

    /** 读取从根到当前项的路由副本，适合面包屑及应用自有的恢复编码。 */
    pub fn routes(&self) -> Vec<P> {
        self.active.get();
        self.entries
            .borrow()
            .iter()
            .map(|entry| entry.route.clone())
            .collect()
    }

    /** 只读上一页，用于显示返回目标。 */
    pub fn previous(&self) -> Option<P> {
        self.active.get();
        let entries = self.entries.borrow();
        entries
            .get(entries.len().checked_sub(2)?)
            .map(|entry| entry.route.clone())
    }

    /** 是否还有可以返回的上一页。 */
    pub fn can_pop(&self) -> bool {
        self.active.get();
        self.entries.borrow().len() > 1
    }

    /** 进入新页面。连续点击同一目标和参数时只入栈一次。 */
    pub fn push(&self, route: P) -> bool {
        let mut entries = self.entries.borrow_mut();
        let current = entries.last().unwrap();
        if current.route == route {
            return false;
        }
        if let Some(host) = current.page.host.borrow().upgrade() {
            host.pages.leaving.replace(Rc::downgrade(&current.page));
        }
        let next = Entry::new(route, UiState::default());
        let id = next.id;
        entries.push(next);
        drop(entries);
        self.active.set(id)
    }

    /** 弹出当前页面。根页面返回 false，由外层导航或宿主继续处理。 */
    pub fn pop(&self) -> bool {
        let mut entries = self.entries.borrow_mut();
        if entries.len() == 1 {
            return false;
        }
        let removed = entries.pop();
        let id = entries.last().unwrap().id;
        drop(entries);
        drop(removed);
        self.active.set(id)
    }

    /** 以新身份替换当前页面，原页面不再参与返回。 */
    pub fn replace(&self, route: P) {
        let next = Entry::new(route, UiState::default());
        let id = next.id;
        let old = std::mem::replace(self.entries.borrow_mut().last_mut().unwrap(), next);
        drop(old);
        self.active.set(id);
    }

    /** 清空历史，建立一个全新的顶级页面。 */
    pub fn reset(&self, route: P) {
        let root = Entry::new(route, UiState::default());
        let id = root.id;
        self.entries.replace(vec![root]);
        self.active.set(id);
    }

    /** 显式编码稳定路由和各页登记的状态。总量最多 128 KiB、64 页，应用可拒绝保存敏感参数。 */
    pub fn snapshot(&self, encode: impl Fn(&P) -> Option<String>) -> Option<String> {
        let entries = self.entries.borrow();
        if entries.len() > MAX_SAVED_PAGES {
            return None;
        }
        let mut out = String::from("[1");
        for entry in entries.iter() {
            let route = encode(&entry.route)?;
            if route.is_empty() || route.len() > MAX_ROUTE_BYTES {
                return None;
            }
            let state = entry.page.state.snapshot();
            out.push_str(",[");
            out.push_str(&serde_json::to_string(&route).ok()?);
            out.push(',');
            out.push_str(state.as_json());
            out.push(']');
            if out.len() >= crate::state::snapshot::MAX_BYTES {
                return None;
            }
        }
        out.push(']');
        Some(out)
    }

    /** 完整校验版本、路由及每页快照，遇到未知路由或损坏数据时交由调用方选择根页面。 */
    pub fn restore(text: &str, decode: impl Fn(&str) -> Option<P>) -> Option<Self> {
        Self::decode_history(text, decode).map(Self::from_entries)
    }

    /** 在宿主晚于声明提供状态时替换已有栈，保留其他组件持有的同一导航句柄。无效输入保持原栈。 */
    pub fn restore_history(&self, text: &str, decode: impl Fn(&str) -> Option<P>) -> bool {
        let Some(entries) = Self::decode_history(text, decode) else {
            return false;
        };
        let id = entries.last().unwrap().id;
        self.entries.replace(entries);
        self.active.set(id)
    }

    /** 完整解析后再统一发布，防止恢复到一半时向视图暴露无效的中间状态。 */
    fn decode_history(text: &str, decode: impl Fn(&str) -> Option<P>) -> Option<Vec<Entry<P>>> {
        if text.len() > crate::state::snapshot::MAX_BYTES {
            return None;
        }
        let value: serde_json::Value = serde_json::from_str(text).ok()?;
        let items = value.as_array()?;
        if !(2..=MAX_SAVED_PAGES + 1).contains(&items.len()) || items[0].as_u64()? != 1 {
            return None;
        }
        let mut entries = Vec::with_capacity(items.len() - 1);
        for item in &items[1..] {
            let [key, data] = item.as_array()?.as_slice() else {
                return None;
            };
            let key = key.as_str()?;
            if key.is_empty() || key.len() > MAX_ROUTE_BYTES {
                return None;
            }
            let route = decode(key)?;
            let state = UiState::restore_page(data)?;
            entries.push(Entry::new(route, state));
        }
        Some(entries)
    }

    /** 构造当前页面的独立挂载边界，供声明式入口和自定义宿主共享。 */
    pub fn page(&self, content: impl Fn(P, Self) -> Vec<Node> + 'static) -> Node {
        let route = self.current();
        let page = self.entries.borrow().last().unwrap().page.clone();
        let nav = self.clone();
        let owner = self.clone();
        let id = self.entry_id();
        Node::component(
            &page.key,
            Layout::default(),
            PageHost {
                page: page.clone(),
                compose: Box::new(move || content(route.clone(), nav.clone())),
                back: Box::new(move || owner.active.peek() == id && owner.pop()),
            },
        )
        .with_context(page.state.clone())
    }
}

/** 只有显式跨进程保存时才限制条目数。 */
const MAX_SAVED_PAGES: usize = 64;
/** 单个编码路由允许占用的最大字节数。 */
const MAX_ROUTE_BYTES: usize = 1024;

/** 仅活跃页面持有声明闭包，历史条目不会保留组件树、观察器或任务。 */
pub(crate) struct PageHost {
    /** 页面身份及显式保存的数据。 */
    pub page: Rc<Page>,
    /** 当前树的声明入口。 */
    compose: Box<dyn Fn() -> Vec<Node>>,
    /** 页面仍处于栈顶时才允许返回。 */
    pub back: Box<dyn Fn() -> bool>,
}

impl Component for PageHost {
    /** 重新进入已有页面时，在本帧摆放完成后恢复仍然存在的焦点。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let host = context.require::<SceneResources>();
        self.page.host.replace(Rc::downgrade(&host));
        if let Some(path) = self.page.focus.take() {
            host.pages.returning.replace(Some(path));
        }
        Element::new(Rect::new(0.)).with_children(0., (self.compose)())
    }
}
