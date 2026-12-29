/*! 可选的本地检查器。面板是独立的 Ore UI 场景，检查业务树时不会选到面板本身。 */
/** 检查器局部界面。仅使用已有文字、按钮、行列与滚动容器。 */
mod panel;
use minecraftui_i18n::Locale;
use minecraftui_runtime::{
    Binding, Bounds, Command, InputSource, InspectNode, Inspection, Key, LayoutStats, Pointer,
    Scene, Signal,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

/** 每个窗口可安装一个检查器。克隆句柄用于工具栏和自定义调试入口。 */
#[derive(Clone)]
pub struct Inspector {
    /** 仅可见性需要参加窗口帧调度。 */
    open: Signal<bool>,
    /** 复用应用的语言选择。 */
    locale: Binding<Locale>,
    /** 关闭时释放面板场景和节点快照。 */
    state: Rc<RefCell<Option<Session>>>,
}

/** 单次面板打开期间的局部状态。 */
#[derive(Default)]
struct Session {
    /** 最近一帧的只读挂载树。 */
    snapshot: Option<Rc<Inspection>>,
    /** 使用挂载序号跟踪选择，不使用数组下标跨帧定位。 */
    selected: Option<u64>,
    /** 最近一次点选对应的真实事件目标。 */
    target: Option<u64>,
    /** 实际用于派发面板事件的独立场景。 */
    panel: Option<Scene>,
    /** 当前面板范围，以宿主逻辑坐标表示。 */
    bounds: Bounds,
    /** 面板交互仅写入动作，不在事件回调中重借用场景。 */
    action: Rc<Cell<Option<Action>>>,
    /** 本轮按压是否从面板内开始。 */
    pressed: bool,
    /** 正在拖动面板时延后刷新，抬手后再同步期间发生的树变化。 */
    pending_refresh: bool,
    /** 切换到屏幕的另一侧，以便检查被面板遮挡的内容。 */
    opposite: bool,
    /** 当前功能页。 */
    tab: Tab,
    /** 树列表每次只声明一小页。 */
    first: usize,
    /** 本次显示语言。 */
    chinese: bool,
    /** 最后一次完成提交的后端信息，由平台传入，不根据设备名称猜测。 */
    render: String,
    /** 独立窗口逐帧采样，只在实时页和悬浮模式下累计。 */
    monitor: Option<Monitor>,
    /** 缩为悬浮读数时，面板外的事件仍由应用处理。 */
    floating: bool,
    /** 只记录上一帧的布局计数，连续监测时不需要复制整棵树。 */
    previous_layout: Option<LayoutStats>,
    /** 最近一帧业务场景的计数差值。 */
    delta: Option<LayoutStats>,
}

/** 最近一次已完成的统计窗口。首帧与路径切换后暂不估算帧率。 */
#[derive(Clone, Copy, PartialEq)]
struct Reading {
    /** 最近一次成功提交所使用的实际绘制后端和提交路径。 */
    path: Path,
    /** 采样期间每秒成功提交的画面数。 */
    fps: Option<f64>,
    /** 宿主从开始绘制到提交完成的平均毫秒数。 */
    ms: f64,
}

impl Reading {
    /** 在取得完整的时间区间前避免显示虚假的零帧率。 */
    fn rate(self) -> String {
        self.fps
            .map_or_else(|| "—".to_owned(), |fps| format!("{fps:.1}"))
    }
}

/** 根据成功的提交区分 CPU、离屏 Vulkan 和交换链。 */
#[derive(Clone, Copy, PartialEq)]
enum Path {
    /** 软件光栅化后提交缓冲区。 */
    Cpu,
    /** Vulkan 离屏绘制，读回到宿主缓冲区。 */
    Vulkan,
    /** Vulkan 交换链直呈。 */
    Swapchain,
}

/** 半秒合并一次读数，避免逐帧排版或保存帧历史。 */
struct Monitor {
    /** 仅更新读数绑定，保留面板的滚动位置。 */
    reading: Signal<Reading>,
    /** 统计区间左端的提交完成时刻。 */
    start: Instant,
    /** 区间内完成的帧间隔数，起点本身不计入。 */
    frames: u32,
    /** 与帧计数对应的绘制和提交耗时总和。 */
    work: Duration,
}

impl Monitor {
    /** 第一次成功提交只能提供路径和本帧用时。 */
    fn new(end: Instant, elapsed: Duration, path: Path) -> Self {
        Self {
            reading: Signal::new(Reading {
                path,
                fps: None,
                ms: elapsed.as_secs_f64() * 1000.,
            }),
            start: end,
            frames: 0,
            work: Duration::ZERO,
        }
    }

    /** 以相邻成功提交之间的实际时间计算帧率。不同路径的数据分开累计。 */
    fn record(&mut self, end: Instant, elapsed: Duration, path: Path) {
        if self.reading.peek().path != path {
            self.reading.set(Reading {
                path,
                fps: None,
                ms: elapsed.as_secs_f64() * 1000.,
            });
        } else {
            self.frames += 1;
            self.work += elapsed;
            let interval = end.duration_since(self.start);
            if interval < Duration::from_millis(500) {
                return;
            }
            self.reading.set(Reading {
                path,
                fps: Some(f64::from(self.frames) / interval.as_secs_f64()),
                ms: self.work.as_secs_f64() * 1000. / f64::from(self.frames),
            });
        }
        self.start = end;
        self.frames = 0;
        self.work = Duration::ZERO;
    }
}

/** 检查面板可显示的三组数据。 */
#[derive(Clone, Copy, Default, PartialEq)]
enum Tab {
    /** 当前节点与事件目标。 */
    #[default]
    Node,
    /** 实际挂载顺序。 */
    Tree,
    /** 业务帧统计和后端报告。 */
    Frame,
}

/** 面板动作在当前事件提交后依次处理。 */
#[derive(Clone, Copy)]
enum Action {
    /** 关闭并丢弃全部采样。 */
    Close,
    /** 在两侧或上下区域间切换。 */
    Move,
    /** 在完整诊断页和可穿透输入的悬浮读数之间切换。 */
    Float,
    /** 显示对应信息，重选帧页可手动刷新。 */
    Tab(/** 目标页。 */ Tab),
    /** 定位仍存在的节点。 */
    Select(/** 目标挂载序号。 */ u64),
    /** 向前或向后浏览树。 */
    Page(/** 新起点。 */ usize),
}

impl Default for Inspector {
    /** 默认关闭，只有显式打开后才会创建面板。 */
    fn default() -> Self {
        Self {
            open: Signal::new(false),
            locale: Locale::En.into(),
            state: Rc::default(),
        }
    }
}

impl Inspector {
    /** 新建独立检查器，需通过应用入口安装到同一个窗口。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 选择面板语言，允许复用已有的本地化信号。 */
    pub fn locale(mut self, locale: impl Into<Binding<Locale>>) -> Self {
        self.locale = locale.into();
        self
    }

    /** 打开只读点选模式。 */
    pub fn open(&self) {
        if !self.is_open() {
            self.state.replace(Some(Session::default()));
            self.open.set(true);
        } else if self.floating() {
            self.apply(Some(Action::Float));
        }
    }

    /** 退出点选模式，同时释放快照和面板所有订阅。 */
    pub fn close(&self) {
        self.state.take();
        self.open.set(false);
    }

    /** 完整面板和悬浮读数都属于可见状态。 */
    pub fn is_open(&self) -> bool {
        self.open.get()
    }

    /** 只有完整面板拦截应用的键盘、文本和辅助操作。 */
    #[doc(hidden)]
    pub fn captures_input(&self) -> bool {
        self.is_open() && !self.floating()
    }

    /** 悬浮期间仍可操作应用。 */
    #[doc(hidden)]
    pub fn floating(&self) -> bool {
        self.state.borrow().as_ref().is_some_and(|s| s.floating)
    }

    /** 实时页可见时，请求宿主在下一个显示周期再次采样。 */
    #[doc(hidden)]
    pub fn monitoring(&self) -> bool {
        self.state
            .borrow()
            .as_ref()
            .is_some_and(|s| s.tab == Tab::Frame)
    }

    /** 宿主成功提交后传入时间与实际路径。只在诊断页开启期间计数。 */
    #[doc(hidden)]
    pub fn record_submission(&self, end: Instant, elapsed: Duration, vulkan: bool, direct: bool) {
        let mut state = self.state.borrow_mut();
        let Some(state) = state.as_mut().filter(|s| s.tab == Tab::Frame) else {
            return;
        };
        let path = if direct {
            Path::Swapchain
        } else if vulkan {
            Path::Vulkan
        } else {
            Path::Cpu
        };
        if let Some(monitor) = &mut state.monitor {
            monitor.record(end, elapsed, path);
        } else {
            state.monitor = Some(Monitor::new(end, elapsed, path));
            state.panel = None;
        }
    }

    /** 原生表面更换时，丢弃旧表面的后端、报告和计时。 */
    #[doc(hidden)]
    pub fn reset_render_sample(&self) {
        if let Some(state) = self.state.borrow_mut().as_mut() {
            state.render.clear();
            state.monitor = None;
            state.panel = None;
        }
    }

    /** 当前选中的节点，原挂载移除后自动清空。 */
    pub fn selected(&self) -> Option<InspectNode> {
        let state = self.state.borrow();
        let state = state.as_ref()?;
        state.node(state.selected).cloned()
    }

    /** 上一次点选会由哪一个节点接收指针。 */
    pub fn target(&self) -> Option<InspectNode> {
        let state = self.state.borrow();
        let state = state.as_ref()?;
        state.node(state.target).cloned()
    }

    /** 当前的只读布局快照。关闭后返回空值。 */
    pub fn snapshot(&self) -> Option<Rc<Inspection>> {
        self.state.borrow().as_ref()?.snapshot.clone()
    }

    /** 由宿主提供已提交的渲染路径、耗时与回退阶段。 */
    #[doc(hidden)]
    pub fn report(&self, message: String) {
        if let Some(state) = self.state.borrow_mut().as_mut() {
            state.render = message;
        }
    }

    /** 在业务绘制完成后追加高亮和面板，不影响用户的辅助功能树。 */
    #[doc(hidden)]
    pub fn paint(&self, scene: &Scene, out: &mut Vec<Command>) {
        if let Some(state) = self.state.borrow_mut().as_mut() {
            state.paint(scene, self.locale.get() == Locale::ZhHans, out);
        }
    }

    /** 检查时拦截完整按压序列，面板关闭动作也不向背景补发抬手。 */
    #[doc(hidden)]
    pub fn pointer(&self, scene: &Scene, input: Pointer, source: InputSource, ms: u64) -> bool {
        let action = {
            let mut state = self.state.borrow_mut();
            let Some(state) = state.as_mut() else {
                return false;
            };
            if let Pointer::Down { x, y } = input {
                state.pressed = state.bounds.contains(x, y);
                if !state.pressed && !state.floating {
                    state.monitor = None;
                    let picked = scene.inspect(Some((x, y, source)));
                    state.selected = picked.picked;
                    state.target = picked.target;
                    state.tab = Tab::Node;
                    state.panel = None;
                }
            }
            if state.floating && !state.pressed {
                return false;
            }
            if (state.pressed || matches!(input, Pointer::Scroll { .. } | Pointer::Move { .. }))
                && let Some(panel) = &mut state.panel
            {
                match source {
                    InputSource::Touch => panel.touch_at(input, ms),
                    InputSource::Pen => panel.pen_at(input, ms),
                    _ => panel.pointer_at(input, ms),
                };
            }
            if matches!(input, Pointer::Up { .. } | Pointer::Cancel) {
                state.pressed = false;
            }
            state.action.take()
        };
        self.apply(action);
        true
    }

    /** 返回或 Esc 直接退出，其他按键仅在面板内导航。 */
    #[doc(hidden)]
    pub fn key(&self, key: Key) -> bool {
        if !self.is_open() {
            return false;
        }
        if key == Key::Escape {
            self.close();
            return true;
        }
        if self.floating() {
            return false;
        }
        let action = {
            let mut state = self.state.borrow_mut();
            let Some(state) = state.as_mut() else {
                return false;
            };
            if let Some(panel) = &mut state.panel {
                panel.key(key);
            }
            state.action.take()
        };
        self.apply(action);
        true
    }

    /** 单次动作最多导致一次面板重建。 */
    fn apply(&self, action: Option<Action>) {
        let Some(action) = action else { return };
        if matches!(action, Action::Close) {
            self.close();
            return;
        }
        if let Some(state) = self.state.borrow_mut().as_mut() {
            match action {
                Action::Move => state.opposite = !state.opposite,
                Action::Float => {
                    state.floating = !state.floating;
                    state.snapshot = None;
                    state.pressed = false;
                }
                Action::Tab(tab) => {
                    if tab != Tab::Frame {
                        state.monitor = None;
                    }
                    state.tab = tab;
                    if tab == Tab::Tree {
                        state.first = state
                            .position()
                            .map_or(0, |i| i / panel::PAGE * panel::PAGE);
                    }
                }
                Action::Page(first) => state.first = first,
                Action::Select(id) => {
                    state.selected = Some(id);
                    state.tab = Tab::Node;
                }
                Action::Close => unreachable!(),
            }
            state.panel = None;
        }
    }
}

impl Session {
    /** 在最近的快照中查找仍挂载的目标。 */
    fn node(&self, id: Option<u64>) -> Option<&InspectNode> {
        let id = id?;
        self.snapshot
            .as_ref()?
            .nodes
            .iter()
            .find(|node| node.id == id)
    }

    /** 取得当前节点在按层级排列的快照中的位置。 */
    fn position(&self) -> Option<usize> {
        let selected = self.selected?;
        self.snapshot
            .as_ref()?
            .nodes
            .iter()
            .position(|node| node.id == selected)
    }

    /** 业务帧和检查面板分别记录命令与布局计数。 */
    fn paint(&mut self, scene: &Scene, chinese: bool, out: &mut Vec<Command>) {
        let bounds = panel::bounds(scene.inspection_area(), self.opposite, self.floating);
        if self.bounds != bounds || self.chinese != chinese {
            self.bounds = bounds;
            self.chinese = chinese;
            self.panel = None;
        }
        if bounds.width < 1. || bounds.height < 1. {
            return;
        }
        let previous_layout = self.previous_layout.replace(scene.layout_stats());
        if self.floating {
            if self.panel.is_none() {
                self.panel = Some(panel::floating(self, scene));
            }
            self.paint_panel(scene, out);
            return;
        }
        /* 实时读数通过绑定刷新，节点树和详细分段只在进入页面或手动刷新时采集。 */
        if self.monitor.is_some() && self.panel.is_some() {
            self.paint_panel(scene, out);
            return;
        }
        let info = Rc::new(scene.inspect(None));
        let previous = self.node(self.selected).cloned();
        let last = self.snapshot.replace(info.clone());
        self.delta = previous_layout.map(|prev| LayoutStats {
            declarations: info.layout.declarations.saturating_sub(prev.declarations),
            measurements: info.layout.measurements.saturating_sub(prev.measurements),
            reused_measurements: info
                .layout
                .reused_measurements
                .saturating_sub(prev.reused_measurements),
        });
        if self.node(self.selected).is_none() {
            self.selected = None;
        }
        if self.node(self.target).is_none() {
            self.target = None;
        }
        let tree_changed = last.as_ref().is_some_and(|prev| {
            prev.nodes.len() != info.nodes.len()
                || prev
                    .nodes
                    .iter()
                    .zip(&info.nodes)
                    .any(|(old, new)| old.id != new.id)
        });
        self.pending_refresh |= tree_changed || previous.as_ref() != self.node(self.selected);
        if !self.pressed && self.pending_refresh {
            self.pending_refresh = false;
            self.panel = None;
        }
        if self.monitor.is_none()
            && let Some(node) = self.node(self.selected)
        {
            let mut rect = node.visible;
            rect.x *= info.ui_scale;
            rect.y *= info.ui_scale;
            rect.width *= info.ui_scale;
            rect.height *= info.ui_scale;
            if rect.width > 0. && rect.height > 0. {
                out.push(Command::RoundedRect {
                    bounds: rect,
                    radius: 0.,
                    color: 0x323cf1db,
                    stroke: 0.,
                });
                out.push(Command::RoundedRect {
                    bounds: rect,
                    radius: 0.,
                    color: 0xff59f5ce,
                    stroke: 2.,
                });
            }
        }
        if self.panel.is_none() {
            self.panel = Some(panel::build(self, &info, scene));
        }
        self.paint_panel(scene, out);
    }

    /** 两种显示方式共用不透明底色和独立的响应式场景。 */
    fn paint_panel(&mut self, scene: &Scene, out: &mut Vec<Command>) {
        let bounds = self.bounds;
        out.push(Command::RoundedRect {
            bounds,
            radius: 0.,
            color: 0xff1e2023,
            stroke: 0.,
        });
        out.push(Command::RoundedRect {
            bounds,
            radius: 0.,
            color: 0xff6b7076,
            stroke: 2.,
        });
        if let Some(panel) = &mut self.panel {
            panel.tick(scene.time_ms());
            panel.paint(out);
        }
    }
}
