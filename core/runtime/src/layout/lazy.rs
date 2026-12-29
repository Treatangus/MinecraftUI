/*! 按需列表的索引、测量与滚动锚点。固定尺寸无需分配逐项尺寸表，变高列表使用树状数组。 */
use crate::{
    Binding, Bounds, Component, ComponentContext, Composition, Element, Insets, Key, Layout,
    Length, Node, NodeOptions, Pointer, Rect, ScrollInput, Signal,
};
use std::{
    any::Any,
    cell::{OnceCell, RefCell},
    collections::{HashMap, VecDeque},
    rc::{Rc, Weak},
};

/** 限制每项至少占用一个逻辑单位，确保能按偏移定位。 */
fn extent(value: f32) -> f32 {
    if value.is_finite() { value.max(1.) } else { 1. }
}
/** 只接受非负且有限的滚动距离。 */
fn distance(value: f32) -> f32 {
    if value.is_finite() { value.max(0.) } else { 0. }
}

/** 恢复位置时优先使用业务键。键已删除时选择原索引上的项目。 */
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ScrollAnchor {
    /** 首个可见条目的稳定键，数据重排后优先按键恢复。 */
    pub key: Option<String>,
    /** 缺少稳定键或原条目被删除时使用的后备索引。 */
    pub index: usize,
    /** 首项起点已经滚出视口的逻辑距离。 */
    pub within: f32,
}

/** 下一次摆放前需要解析的滚动请求。 */
#[derive(Clone, Debug, PartialEq)]
enum Target {
    /** 直接定位到主轴的指定距离。 */
    Offset(/** 距内容起点的逻辑距离。 */ f32),
    /** 按稳定键或索引恢复原条目及项内距离。 */
    Anchor(/** 请求恢复的条目位置。 */ ScrollAnchor),
}

/** 在滚动视口和外部控制器之间共享偏移量、请求序号和锚点。 */
struct Driver {
    /** 实际滚动距离，更新时通知依赖偏移的布局。 */
    offset: Signal<f32>,
    /** 等待获得实际内容长度后执行的最后一个定位请求。 */
    pending: RefCell<Option<Target>>,
    /** 请求序号，保证目标相同的重新定位也能被观察。 */
    revision: Signal<u64>,
    /** 根据最近一次有效滚动位置产生的稳定锚点。 */
    anchor: Signal<ScrollAnchor>,
}

/** 控制一个逻辑列表。可以在列表挂载之前请求定位，定位不依赖源码行号。 */
#[derive(Clone)]
pub struct ScrollController(/** 与滚动视口共享的控制状态。 */ Rc<Driver>);

impl Default for ScrollController {
    /** 创建从内容起点开始的独立控制器。 */
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollController {
    /** 创建从内容起点开始的独立控制器。 */
    pub fn new() -> Self {
        Self::from_offset(Signal::new(0.))
    }
    /** 接入应用已经持有的主轴偏移信号。 */
    pub fn from_offset(offset: Signal<f32>) -> Self {
        Self(Rc::new(Driver {
            offset,
            pending: RefCell::new(None),
            revision: Signal::new(0),
            anchor: Signal::new(ScrollAnchor::default()),
        }))
    }
    /** 绑定可持久化锚点，首次挂载时按业务键定位。 */
    pub fn from_anchor(anchor: Signal<ScrollAnchor>) -> Self {
        let initial = anchor.peek();
        let controller = Self(Rc::new(Driver {
            offset: Signal::new(0.),
            pending: RefCell::new(None),
            revision: Signal::new(0),
            anchor,
        }));
        controller.restore(initial);
        controller
    }
    /** 读取当前主轴方向上的滚动距离。 */
    pub fn offset(&self) -> f32 {
        self.0.offset.get()
    }
    /** 共享当前偏移信号，供自定义滚动条等组件联动。 */
    pub fn offset_signal(&self) -> Signal<f32> {
        self.0.offset.clone()
    }
    /** 取得首个可见条目的标识和项内距离。 */
    pub fn anchor(&self) -> ScrollAnchor {
        self.0.anchor.get()
    }
    /** 请求滚到给定的逻辑距离，布局时限制在有效范围。 */
    pub fn scroll_to(&self, offset: f32) {
        self.request(Target::Offset(distance(offset)));
    }
    /** 请求将指定索引的条目定位到视口起点。 */
    pub fn scroll_to_index(&self, index: usize) {
        self.restore(ScrollAnchor {
            index,
            ..Default::default()
        });
    }
    /** 请求按稳定数据键定位条目。 */
    pub fn scroll_to_key(&self, key: impl ToString) {
        self.restore(ScrollAnchor {
            key: Some(key.to_string()),
            ..Default::default()
        });
    }
    /** 按原锚点恢复滚动，键失效时允许回退到索引。 */
    pub fn restore(&self, anchor: ScrollAnchor) {
        self.request(Target::Anchor(anchor));
    }
    /** 替换尚未消费的定位目标并通知视口。 */
    fn request(&self, target: Target) {
        *self.0.pending.borrow_mut() = Some(target);
        self.0.revision.set(self.0.revision.peek().wrapping_add(1));
    }
}

/** 定长列表只保存一项尺寸。树状数组记录变长列表相对估计值的差异。 */
#[derive(Default)]
struct Sizes {
    /** 列表当前的条目总数。 */
    count: usize,
    /** 没有单独记录时采用的主轴尺寸。 */
    base: f32,
    /** 按树状数组维护各项相对基准尺寸的差量。 */
    tree: Vec<f64>,
}

impl Sizes {
    /** 计算指定索引之前的主轴总长度。 */
    fn prefix(&self, end: usize) -> f32 {
        let mut index = end.min(self.count);
        let mut value = index as f64 * f64::from(self.base);
        if !self.tree.is_empty() {
            while index > 0 {
                value += self.tree[index];
                index &= index - 1;
            }
        }
        value as f32
    }
    /** 更新单项实际尺寸，并修正受影响的前缀和。 */
    fn set(&mut self, index: usize, value: f32) {
        if index >= self.count {
            return;
        }
        let difference = extent(value) - (self.prefix(index + 1) - self.prefix(index));
        if difference.abs() < 0.001 {
            return;
        }
        if self.tree.is_empty() {
            self.tree.resize(self.count + 1, 0.);
        }
        let mut cursor = index + 1;
        while cursor <= self.count {
            self.tree[cursor] += f64::from(difference);
            cursor += cursor.isolate_lowest_one();
        }
    }
    /** 查找指定主轴偏移处的条目，等高时直接换算。 */
    fn at(&self, offset: f32) -> usize {
        if self.tree.is_empty() {
            return ((offset / self.base) as usize).min(self.count.saturating_sub(1));
        }
        let mut low = 0;
        let mut high = self.count;
        while high > low + 1 {
            let middle = low + (high - low) / 2;
            if self.prefix(middle) <= offset {
                low = middle
            } else {
                high = middle
            }
        }
        low
    }
}

/** 稳定键与当前位置的双向索引及主轴尺寸统计。 */
#[derive(Default)]
struct Index {
    /** 按当前展示次序排列的稳定键。 */
    keys: Vec<Rc<str>>,
    /** 按稳定键查找重排后的项索引。 */
    positions: HashMap<Rc<str>, usize>,
    /** 固定尺寸或测量修正后的主轴尺寸表。 */
    sizes: RefCell<Sizes>,
}

impl Index {
    /** 按键或后备索引解析锚点，保留有效的项内偏移。 */
    fn locate(&self, anchor: &ScrollAnchor) -> f32 {
        let sizes = self.sizes.borrow();
        let index = anchor
            .key
            .as_deref()
            .and_then(|key| self.positions.get(key))
            .copied()
            .unwrap_or(anchor.index)
            .min(sizes.count.saturating_sub(1));
        let start = sizes.prefix(index);
        start + distance(anchor.within).min((sizes.prefix(index + 1) - start - 0.001).max(0.))
    }
    /** 将主轴距离转换为可跨重排复用的锚点。 */
    fn anchor(&self, offset: f32) -> ScrollAnchor {
        let sizes = self.sizes.borrow();
        let index = sizes.at(offset);
        ScrollAnchor {
            key: self.keys.get(index).map(ToString::to_string),
            index,
            within: offset - sizes.prefix(index),
        }
    }
}

/** 根据当前索引生成条目内容。 */
type Factory = Rc<dyn Fn(usize) -> Vec<Node>>;
/** 取得不随排序和选区变化的业务键。 */
type KeyFn = Rc<dyn Fn(usize) -> String>;
/** 按条目索引计算主轴尺寸。 */
type SizeFn = Rc<dyn Fn(usize) -> f32>;
/** 按条目键收集当前已挂载内容的实际宽高。 */
type Measurements = HashMap<String, Signal<(f32, f32)>>;

/** 平台与外观无关的可见条目来源。Ore UI 滚动面板与通用列表共用。 */
pub struct VirtualItems {
    /** 可随绑定变化的列表总项数。 */
    count: Binding<usize>,
    /** 仅为挂载范围内的索引创建子树。 */
    factory: Factory,
    /** 规则列表的固定尺寸或动态列表的初始估计值。 */
    size: f32,
    /** 应用可选的逐项显式尺寸函数。 */
    sizes: Option<SizeFn>,
    /** 是否允许真实测量结果替换初始尺寸。 */
    estimate: bool,
    /** 从索引取得稳定数据键的回调。 */
    key: Option<KeyFn>,
    /** 在可见区域两侧额外挂载的条目数量。 */
    overscan: usize,
    /** 允许缓存离屏界面状态的条目数。 */
    retain: usize,
    /** 按集合依赖惰性重建的键和尺寸索引。 */
    index: OnceCell<Binding<Rc<Index>>>,
}

/** 一个虚拟视口上次测量的信息和当前保留的条目。 */
struct WindowState {
    /** 上次窗口计算采用的位置索引。 */
    model: Rc<Index>,
    /** 已应用的偏移，用于识别应用主动调整的位置。 */
    previous: f32,
    /** 同一轮尺寸变化可能先读到上一帧的大视口。保留尚未到达的主动定位，用户滚动立即取消。 */
    desired: Option<Target>,
    /** 上一轮可测量条目的尺寸信号。 */
    mounted: Measurements,
    /** 按稳定键记录的已测量尺寸，集合更新时移除失效键。 */
    known: HashMap<String, f32>,
    /** 本列表独有且有容量上限的离屏状态缓存。 */
    cache: Rc<RefCell<RowCache>>,
    /** 用于确认滚动控制器是否仍指向相同数据源的信号。 */
    offset: Signal<f32>,
}

/** 挂载时保留单项的独立信号订阅，不因视口移动重做相邻行。 */
struct Item {
    /** 按索引生成一项内容的声明函数。 */
    factory: Factory,
    /** 本轮布局中的数据索引。 */
    index: usize,
    /** 用于复用挂载实例及恢复轻量状态的数据键。 */
    identity: String,
    /** 所属列表独有的离屏状态表弱引用。 */
    cache: Weak<RefCell<RowCache>>,
}

/** 只保存已卸载行的白名单值。总量受行数及字节预算双重限制。 */
#[derive(Default)]
struct RowCache {
    /** 按回收次序保存的条目键与轻量快照。 */
    rows: VecDeque<(String, crate::UiSnapshot)>,
    /** 最多允许保留的离屏条目数。 */
    capacity: usize,
}

impl RowCache {
    /** 按容量和字节预算淘汰较早的快照。 */
    fn trim(&mut self) {
        let mut bytes: usize = self
            .rows
            .iter()
            .map(|(key, value)| key.len() + value.as_json().len())
            .sum();
        while self.rows.len() > self.capacity || bytes > 512 * 1024 {
            let Some((id, value)) = self.rows.pop_front() else {
                break;
            };
            bytes -= id.len() + value.as_json().len();
        }
    }
    /** 按稳定键消费一次快照，未命中时创建空的恢复环境。 */
    fn take(&mut self, key: &str) -> crate::UiState {
        self.rows
            .iter()
            .position(|(id, _)| id == key)
            .and_then(|i| self.rows.remove(i))
            .map(|(_, data)| crate::UiState::restore(&data))
            .unwrap_or_default()
    }
}

/** 挂载条目专用的轻量界面状态，离屏时按容量回收。 */
struct RowState {
    /** 仅该条目可见的可保存信号表。 */
    state: Rc<crate::UiState>,
    /** 离屏保存与重新挂载时使用的同一数据键。 */
    key: String,
    /** 所属列表的弱引用，整表销毁后无需保存。 */
    cache: Weak<RefCell<RowCache>>,
}

impl Drop for RowState {
    /** 条目卸载且缓存仍有效时只保存允许恢复的值。 */
    fn drop(&mut self) {
        if self.state.is_empty() {
            return;
        }
        let Some(cache) = self.cache.upgrade() else {
            return;
        };
        let mut cache = cache.borrow_mut();
        if cache.capacity == 0 {
            return;
        }
        cache
            .rows
            .push_back((std::mem::take(&mut self.key), self.state.snapshot()));
        cache.trim();
    }
}

impl Component for Item {
    /** 对已经按身份匹配的条目再比较索引和声明函数，避免无变化时重建子树。 */
    fn same_inputs(&self, other: &dyn Component) -> bool {
        (other as &dyn Any)
            .downcast_ref::<Self>()
            .is_some_and(|old| self.index == old.index && Rc::ptr_eq(&self.factory, &old.factory))
    }
    /** 恢复该条目的可保存状态并在独立作用域内声明行内容。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let state = context
            .state(|| RowState {
                state: Rc::new(
                    self.cache
                        .upgrade()
                        .map(|c| c.borrow_mut().take(&self.identity))
                        .unwrap_or_default(),
                ),
                key: self.identity.clone(),
                cache: self.cache.clone(),
            })
            .state
            .clone();
        let rows = Composition::within(state.clone(), || (self.factory)(self.index));
        let values: [Rc<dyn Any>; 1] = [state];
        Element::new(Rect::new(0.)).with_children(
            0.,
            rows.into_iter()
                .map(|n| n.with_environment(&values))
                .collect(),
        )
    }
}

/** 同一布局周期内要挂载的行及完整内容长度。 */
pub struct ItemWindow {
    /** 可见项、预取项及两端占位节点。 */
    pub nodes: Vec<Node>,
    /** 包括未挂载条目在内的内容主轴总长度。 */
    pub extent: f32,
}

impl VirtualItems {
    /** 默认固定行高或列宽 40，前后各预取两项。 */
    pub fn new(
        count: impl Into<Binding<usize>>,
        render: impl Fn(usize) -> Vec<Node> + 'static,
    ) -> Self {
        Self {
            count: count.into(),
            factory: Rc::new(render),
            size: 40.,
            sizes: None,
            estimate: false,
            key: None,
            overscan: 2,
            retain: 0,
            index: OnceCell::new(),
        }
    }
    /** 统一指定每项的主轴尺寸，适合等高或等宽列表。 */
    pub fn item_size(mut self, size: f32) -> Self {
        self.size = extent(size);
        self.estimate = false;
        self.sizes = None;
        self.index.take();
        self
    }
    /** 按索引提供各条目的明确主轴尺寸。 */
    pub fn item_size_by(mut self, size: impl Fn(usize) -> f32 + 'static) -> Self {
        self.sizes = Some(Rc::new(size));
        self.estimate = false;
        self.index.take();
        self
    }
    /** 先按估计尺寸定位，再用已挂载条目的实际大小修正。 */
    pub fn estimated_item_size(mut self, size: f32) -> Self {
        self = self.item_size(size);
        self.estimate = true;
        self
    }
    /** 按索引提供同级唯一的数据键，以便插入或重排后保持身份。 */
    pub fn item_key(mut self, key: impl Fn(usize) -> String + 'static) -> Self {
        self.key = Some(Rc::new(key));
        self.index.take();
        self
    }
    /** 设置视口两端额外预取的条目数。 */
    pub fn overscan(mut self, count: usize) -> Self {
        self.overscan = count.min(128);
        self
    }

    /** 离屏后可选保留最近若干行的 saveable 值，默认不保留，最多 256 行。 */
    pub fn retain_state(mut self, count: usize) -> Self {
        self.retain = count.min(256);
        self
    }

    /** 集合发生变化时重建位置索引，普通滚动沿用上次结果。 */
    fn model(&self) -> Rc<Index> {
        self.index
            .get_or_init(|| {
                let (count, key, by, base) = (
                    self.count.clone(),
                    self.key.clone(),
                    self.sizes.clone(),
                    self.size,
                );
                Binding::derive(move || {
                    let count = count.get();
                    let mut index = Index::default();
                    let mut sizes = Sizes {
                        count,
                        base,
                        ..Default::default()
                    };
                    if let Some(key) = &key {
                        for position in 0..count {
                            let id: Rc<str> = key(position).into();
                            assert!(
                                index.positions.insert(id.clone(), position).is_none(),
                                "列表包含重复键 {id}"
                            );
                            index.keys.push(id);
                        }
                    }
                    if let Some(size) = &by {
                        for position in 0..count {
                            sizes.set(position, size(position));
                        }
                    }
                    index.sizes = RefCell::new(sizes);
                    Rc::new(index)
                })
            })
            .get()
    }

    /** 按稳定键修正偏移，在范围两侧放置占位节点。未进入预取区的条目不创建组件树。 */
    pub fn window(
        &self,
        viewport: f32,
        controller: &ScrollController,
        horizontal: bool,
    ) -> ItemWindow {
        let model = self.model();
        let driver = &controller.0;
        let state = Composition::current().remember(
            "virtual-window".into(),
            |previous: &Rc<RefCell<WindowState>>| {
                previous.borrow().offset.same_source(&driver.offset)
            },
            || {
                Rc::new(RefCell::new(WindowState {
                    model: model.clone(),
                    previous: -1.,
                    desired: None,
                    mounted: HashMap::new(),
                    known: HashMap::new(),
                    cache: Default::default(),
                    offset: driver.offset.clone(),
                }))
            },
        );
        let mut state = state.borrow_mut();
        let changed = !Rc::ptr_eq(&state.model, &model);
        {
            let mut cache = state.cache.borrow_mut();
            if cache.capacity != self.retain {
                cache.capacity = self.retain;
                cache.trim();
            }
        }
        let mut old = std::mem::take(&mut state.mounted);
        if self.estimate {
            if changed {
                state
                    .known
                    .retain(|id, _| model.positions.contains_key(id.as_str()));
                for (id, measured) in &state.known {
                    if let Some(index) = model.positions.get(id.as_str()) {
                        model.sizes.borrow_mut().set(*index, *measured);
                    }
                }
            }
            for (id, measurement) in &old {
                let size = measurement.get();
                let value = if horizontal { size.0 } else { size.1 };
                if value <= 0. {
                    continue;
                }
                let position = if self.key.is_some() {
                    model.positions.get(id.as_str()).copied()
                } else {
                    id.parse().ok()
                };
                if let Some(index) = position {
                    model.sizes.borrow_mut().set(index, value);
                    if self.key.is_some() {
                        state.known.insert(id.clone(), value);
                    }
                }
            }
        } else {
            state.known.clear();
        }
        state.model = model.clone();
        let viewport = distance(viewport);
        let offset = distance(controller.offset());
        driver.revision.get();
        if state.previous != offset {
            state.desired = None;
        }
        let pending = driver
            .pending
            .borrow_mut()
            .take()
            .or_else(|| state.desired.take());
        let offset = match &pending {
            Some(Target::Offset(value)) => *value,
            Some(Target::Anchor(anchor)) => model.locate(anchor),
            None if offset > 0. && state.previous == offset => model.locate(&driver.anchor.peek()),
            None => offset,
        };
        let sizes = model.sizes.borrow();
        let total = sizes.prefix(sizes.count);
        let maximum = (total - viewport).max(0.);
        state.desired = if offset > maximum { pending } else { None };
        let offset = offset.min(maximum);
        state.previous = offset;
        driver.offset.set(offset);
        driver.anchor.set(model.anchor(offset));
        let start = sizes.at(offset).saturating_sub(self.overscan);
        let last = sizes.at(offset + viewport);
        let end = (last + usize::from(sizes.prefix(last) < offset + viewport))
            .saturating_add(self.overscan)
            .min(sizes.count);
        let mut nodes = Vec::with_capacity(end.saturating_sub(start) + 2);
        let spacer = |key: &str, length: f32| {
            let layout = if horizontal {
                Layout::default().with_width(length)
            } else {
                Layout::default().with_height(length)
            };
            Node::column(key, layout, 0., vec![])
        };
        nodes.push(spacer("before", sizes.prefix(start)));
        for index in start..end {
            let key = model
                .keys
                .get(index)
                .map_or_else(|| index.to_string(), ToString::to_string);
            let size = sizes.prefix(index + 1) - sizes.prefix(index);
            let mut layout = Layout::default();
            let mut options = NodeOptions::default();
            if self.estimate {
                let measurement = old.remove(&key).unwrap_or_else(|| Signal::new((0., 0.)));
                measurement.get();
                state.mounted.insert(key.clone(), measurement.clone());
                options.measured_size = Some(measurement);
                if horizontal {
                    layout = layout.with_width(Length::Auto);
                    layout.flex_shrink = Some(0.);
                }
            } else if horizontal {
                layout.width = Some(size);
            } else {
                layout.height = Some(size);
            }
            let node_key = format!("row:{key}");
            let item = Item {
                factory: self.factory.clone(),
                identity: key,
                index,
                cache: Rc::downgrade(&state.cache),
            };
            nodes.push(Node::component(node_key, layout, item).with_options(options));
        }
        nodes.push(spacer("after", (total - sizes.prefix(end)).max(0.)));
        ItemWindow {
            nodes,
            extent: total,
        }
    }
}

/** 垂直按需挂载任意组件树。 */
pub type LazyColumn = LazyList<false>;
/** 水平按需挂载任意组件树。 */
pub type LazyRow = LazyList<true>;

/** 通用滚动视口。方向由构造类型决定，渲染机制与 Ore UI 的列表共享。 */
pub struct LazyList<const HORIZONTAL: bool> {
    /** 描述列表数量、身份、尺寸和内容的虚拟化模型。 */
    items: VirtualItems,
    /** 应用可选的外部滚动控制器。 */
    controller: Option<ScrollController>,
    /** 限制当前视口滚动操作的绑定。 */
    disabled: Binding<bool>,
}

impl<const H: bool> LazyList<H> {
    /** 以条目数量和按需创建内容的函数构造滚动列表。 */
    pub fn new(
        count: impl Into<Binding<usize>>,
        content: impl Fn(usize) -> Vec<Node> + 'static,
    ) -> Self {
        Self {
            items: VirtualItems::new(count, content),
            controller: None,
            disabled: false.into(),
        }
    }
    /** 将视口与外部滚动控制器关联。 */
    pub fn controller(mut self, controller: &ScrollController) -> Self {
        self.controller = Some(controller.clone());
        self
    }
    /** 按索引提供同级唯一的数据键，以便插入或重排后保持身份。 */
    pub fn item_key(mut self, key: impl Fn(usize) -> String + 'static) -> Self {
        self.items = self.items.item_key(key);
        self
    }
    /** 统一指定每项的主轴尺寸，适合等高或等宽列表。 */
    pub fn item_size(mut self, size: f32) -> Self {
        self.items = self.items.item_size(size);
        self
    }
    /** 先按估计尺寸定位，再用已挂载条目的实际大小修正。 */
    pub fn estimated_item_size(mut self, size: f32) -> Self {
        self.items = self.items.estimated_item_size(size);
        self
    }
    /** 按索引提供各条目的明确主轴尺寸。 */
    pub fn item_size_by(mut self, size: impl Fn(usize) -> f32 + 'static) -> Self {
        self.items = self.items.item_size_by(size);
        self
    }
    /** 限制离屏后保留的轻量条目状态数量，零表示直接回收。 */
    pub fn retain_state(mut self, value: usize) -> Self {
        self.items = self.items.retain_state(value);
        self
    }
    /** 设置视口两端额外预取的条目数。 */
    pub fn overscan(mut self, value: usize) -> Self {
        self.items = self.items.overscan(value);
        self
    }
    /** 暂停此视口的交互滚动，同时保留现有位置。 */
    pub fn disabled(mut self, value: impl Into<Binding<bool>>) -> Self {
        self.disabled = value.into();
        self
    }
}

/** 跨重声明保留的滚动控制器、视口大小和拖动起点。 */
struct ViewState {
    /** 未注入外部控制器时使用的内部位置。 */
    controller: ScrollController,
    /** 最近一次摆放测得的视口主轴长度。 */
    viewport: Signal<f32>,
    /** 跨声明保留的按下坐标与初始偏移。 */
    drag: Rc<std::cell::Cell<Option<(f32, f32)>>>,
}

impl<const H: bool> Component for LazyList<H> {
    /** 按主轴方向安排预取窗口和占位内容，复用挂载期滚动状态。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let initial = if H {
            context.available_width()
        } else {
            context.layout().height.unwrap_or(180.)
        };
        let state = context.state(|| ViewState {
            controller: ScrollController::new(),
            viewport: Signal::new(initial),
            drag: Default::default(),
        });
        let controller = self.controller.as_ref().unwrap_or(&state.controller);
        let viewport = state.viewport.get();
        let window = self.items.window(viewport, controller, H);
        let children = if H {
            /* 宽度下限容纳全部占位，布局和命中共用滚动变换。 */
            let width = window.extent.max(viewport);
            let offset = controller.offset_signal();
            let options = NodeOptions {
                translation: Some(Binding::from_reader(move || (-offset.get(), 0.))),
                ..Default::default()
            };
            let row = Layout {
                width: Some(width),
                min_width: Some(width),
                ..Default::default()
            };
            vec![Node::row("track", row, 0., window.nodes).with_options(options)]
        } else {
            window.nodes
        };
        let scroll = Viewport {
            horizontal: H,
            disabled: self.disabled.clone(),
            offset: controller.offset_signal(),
            viewport: state.viewport.clone(),
            total: window.extent,
            drag: state.drag.clone(),
        };
        Element::new(Rect::new(if H { 40. } else { 180. }))
            .with_scroll_input(scroll)
            .with_children(0., children)
    }
}

/** 滚动位置属于控制器，按下原点在列表重声明后仍然有效。 */
struct Viewport {
    /** 为真时沿横轴处理滚动距离。 */
    horizontal: bool,
    /** 是否拦截本视口的滚动请求。 */
    disabled: Binding<bool>,
    /** 视口起点在内容中的位置。 */
    offset: Signal<f32>,
    /** 反馈给窗口计算的实际可见主轴长度。 */
    viewport: Signal<f32>,
    /** 包含占位项的内容总长度。 */
    total: f32,
    /** 当前拖动的起点坐标与初始偏移。 */
    drag: Rc<std::cell::Cell<Option<(f32, f32)>>>,
}

impl Viewport {
    /** 将请求距离限制在内容范围内并返回是否实际移动。 */
    fn set(&self, target: f32) -> bool {
        !self.disabled()
            && self
                .offset
                .set(distance(target).min((self.total - self.viewport.peek()).max(0.)))
    }
    /** 根据主轴方向选取指针坐标。 */
    fn coordinate(&self, x: f32, y: f32) -> f32 {
        if self.horizontal { x } else { y }
    }
}

impl ScrollInput for Viewport {
    /** 向手势系统声明横向或纵向滚动方向。 */
    fn horizontal(&self) -> bool {
        self.horizontal
    }
    /** 读取当前视口的禁用状态。 */
    fn disabled(&self) -> bool {
        self.disabled.get()
    }
    /** 确定是否允许视口获得键盘焦点。 */
    fn focusable(&self) -> bool {
        !self.disabled() && self.total > self.viewport.peek()
    }
    /** 判断坐标能否启动视口滚动。 */
    fn hit(&self, bounds: Bounds, x: f32, y: f32) -> bool {
        bounds.contains(x, y)
    }
    /** 声明是否由布局器对纵向子项应用滚动偏移。 */
    fn scrolls_children(&self) -> bool {
        true
    }
    /** 同步可见长度并返回子内容的可用区域和偏移。 */
    fn child_viewport(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        _: f32,
    ) -> Option<(Bounds, f32)> {
        let bounds = padding.unwrap_or_default().apply(bounds);
        self.viewport
            .set(self.coordinate(bounds.width, bounds.height));
        Some((
            bounds,
            if self.horizontal {
                0.
            } else {
                self.offset.get()
            },
        ))
    }
    /** 以最短距离将目标条目移动到可见范围。 */
    fn reveal(&mut self, view: Bounds, child: Bounds) -> bool {
        let start = self.coordinate(child.x - view.x, child.y - view.y);
        let end = start + self.coordinate(child.width - view.width, child.height - view.height);
        let delta = if start < 0. { start } else { end.max(0.) };
        self.set(self.offset.peek() + delta)
    }
    /** 在当前位置上叠加滚动距离。 */
    fn scroll(&mut self, delta: f32) -> bool {
        self.set(self.offset.peek() - delta)
    }
    /** 将当前方向可用的导航键转换为定位操作。 */
    fn key(&mut self, key: Key) -> bool {
        match key {
            Key::Home => self.set(0.),
            Key::End => self.set(self.total),
            Key::Left if self.horizontal => self.scroll(40.),
            Key::Right if self.horizontal => self.scroll(-40.),
            Key::Up if !self.horizontal => self.scroll(40.),
            Key::Down if !self.horizontal => self.scroll(-40.),
            _ => false,
        }
    }
    /** 根据按下原点处理拖动，并在抬起或取消时结束手势。 */
    fn pointer(&mut self, _: Bounds, _: Option<Insets>, pointer: Pointer) -> bool {
        match pointer {
            Pointer::Down { x, y } => {
                self.drag
                    .set(Some((self.coordinate(x, y), self.offset.peek())));
                true
            }
            Pointer::Move { x, y } => self.drag.get().is_some_and(|(origin, initial)| {
                self.set(initial + origin - self.coordinate(x, y))
            }),
            Pointer::Up { .. } | Pointer::Cancel => self.drag.take().is_some(),
            Pointer::Scroll { delta_y } => self.scroll(delta_y),
        }
    }
    /** 丢弃当前拖动的原点信息。 */
    fn cancel(&mut self) {
        self.drag.set(None);
    }
}
