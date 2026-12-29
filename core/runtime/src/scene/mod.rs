/*! 单窗口场景。维护挂载实例、待办工作与共享交互偏好。 */

/** 一次宿主提交的结果与唤醒计划。界面空闲和临时丢帧需要区别处理。 */
mod schedule;
pub use schedule::{FrameReport, FrameSchedule, FrameStatus};

/** 按可见顺序分配焦点，处理模态恢复及将目标滚入视野。 */
mod focus;
/** 推进时间线、合并下一帧请求并录制当前场景的绘制命令。 */
mod frame;
/** 协调长按、双击、重复触发和点击通知，保持单次操作只激活一个目标。 */
mod gestures;
/** 将键盘操作派发给焦点节点。 */
mod keyboard;
/** 从窗口尺寸和缩放计算逻辑视口，协调测量与摆放并保留滚动锚点。 */
mod layout;
/** 派发指针事件并维护捕获目标。 */
mod pointer;
/** 生成和操作场景的无障碍语义树。 */
mod semantics;

use crate::animation::Animations;
use crate::component::mounted_controls::MountedControls;
use crate::component::{SceneResources, SoundOutput};
use crate::floating::FloatingEvents;
use crate::layout::{MountedNode, Placement};
use crate::motion::Tween;
use crate::{Bounds, FrameObserver, InputSource, Node, SemanticRole, Signal, Sound};
use gestures::PendingClick;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/** 由宿主按需读取的可见语义节点。路径仅用于当前场景派发，持久化和测试不依赖声明位置。 */
#[derive(Clone, Debug)]
pub struct SemanticNode {
    /** 当前挂载树中的语义操作路径，界面变化后应重新查询。 */
    pub path: Vec<String>,
    /** 当前声明可选的自动化测试标签。 */
    pub test_tag: Option<String>,
    /** 祖先到当前节点声明的测试标签，不用于事件派发。 */
    pub tags: Vec<String>,
    /** 辅助功能识别的控件类型。 */
    pub role: SemanticRole,
    /** 解析绑定后的可朗读名称。 */
    pub label: String,
    /** 补充名称以外的状态或用途说明。 */
    pub description: Option<String>,
    /** 开关与选项的选中状态。复选框的 None 表示部分选中，普通节点则无此状态。 */
    pub checked: Option<bool>,
    /** 本轮布局生成的有效语义区域。 */
    pub bounds: Bounds,
    /** 该目标是否持有键盘焦点。 */
    pub focused: bool,
    /** 是否禁止对目标执行交互操作。 */
    pub disabled: bool,
}

/** 从按下到释放期间的独占手势状态，记录方向仲裁和连发进度。 */
struct Gesture {
    /** 当前拥有按压的控件编号，空白处可没有目标。 */
    index: Option<usize>,
    /** 目标已独占后续的移动和释放输入。 */
    captured: bool,
    /** 触摸横向滑块时先等待移动方向，避免纵向滚动修改设置。 */
    pending_drag: bool,
    /** 开始手势时的纵向逻辑坐标。 */
    start_y: f32,
    /** 开始手势时的横向逻辑坐标。 */
    start_x: f32,
    /** 按下时的事件时间，独立于动效倍率。 */
    started_at: u64,
    /** 允许再次触发连发操作的最早时刻。 */
    next_repeat: u64,
    /** 已经触发长按或连发，抬起时不再补发普通点击。 */
    repeated: bool,
    /** 开始拖动前窗口内容的纵向位置。 */
    start_scroll: f32,
    /** 此次拖动是否已经切换到滚动模式。 */
    scrolling: bool,
}

/** 已挂载的组件树。布局、命中和绘制共用逻辑像素坐标。 */
pub struct Scene {
    /** 本窗口独有的挂载树根节点。 */
    root: MountedNode,
    /** 在声明重建之间持有实例的控件登记表。 */
    controls: MountedControls,
    /** 按实际遍历顺序排列的有效控件编号。 */
    control_order: Vec<usize>,
    /** 与控件编号对应的可见区域和输入约束。 */
    placements: Vec<Placement>,
    /** 本次摆放得到的浮层顺序、区域和处理器。 */
    floating: Vec<FloatingEvents>,
    /** 当前限制背景输入的最上层模态范围。 */
    active_modal: Option<usize>,
    /** 已处理的最大焦点请求序号。 */
    last_focus_request: u64,
    /** 各控件的按压时间线，指针和键盘共用。 */
    transitions: Vec<Tween>,
    /** 仍需要推进按压反馈的控件编号。 */
    active_transitions: Vec<usize>,
    /** 控件自有动画的依赖和调度记录。 */
    animations: Animations,
    /** 最近一次场景绘制的命令录制和复用计数。 */
    paint_stats: std::cell::Cell<crate::PaintStats>,
    /** 跟踪尺寸测量读取的信号。 */
    layout_observer: FrameObserver,
    /** 跟踪摆放、滚动和命中信息读取的信号。 */
    placement_observer: FrameObserver,
    /** 跟踪影响属性过渡目标的信号。 */
    motion_observer: FrameObserver,
    /** 属性过渡是否尚未全部结束。 */
    motion_active: bool,
    /** 可见属性的过渡是否需要主动请求下一帧。 */
    motion_visible: bool,
    /** 最近一次属性采样采用的窗口时刻。 */
    motion_time: u64,
    /** 已知的声明或几何变化是否需要重新布局。 */
    layout_invalid: bool,
    /** 无法安全使用已有测量时触发全树复测。 */
    remeasure_all: bool,
    /** 界面线程通知宿主安排下一帧的回调。 */
    frame_waker: RefCell<Option<Rc<dyn Fn()>>>,
    /** 除去整体界面缩放后用于布局的逻辑区域。 */
    viewport: Bounds,
    /** 宿主本次提供的原始窗口区域。 */
    host_viewport: Bounds,
    /** 宿主坐标中的原始安全边距，整体缩放时从该值重新计算。 */
    host_insets: crate::Insets,
    /** 界面逻辑坐标与宿主坐标之间的整体缩放倍率。 */
    ui_scale: f32,
    /** 宿主单位到实际设备像素的倍率。 */
    device_scale: f32,
    /** 本场景独有的交互偏好、度量环境与系统服务。 */
    resources: Rc<SceneResources>,
    /** 窗口主内容已滚过的逻辑距离。 */
    scroll: f32,
    /** 主内容当前可滚动的最大距离。 */
    max_scroll: f32,
    /** 当前持有键盘焦点的控件编号。 */
    focus: Option<usize>,
    /** 区分当前文本输入连接与旧连接的序号。 */
    focus_epoch: Cell<u64>,
    /** 同一焦点下编辑器上次报告的绑定代次。 */
    editor_revision: Cell<u64>,
    /** 该次焦点切换是否应显示视觉轮廓。 */
    focus_visible: bool,
    /** 进入模态层前保存的焦点目标及提示偏好。 */
    suspended_focus: Vec<(usize, bool)>,
    /** 软键盘明确完成编辑后，当前弹窗重新布局不能把焦点立即送回同一个编辑器。 */
    submitted_editor: Option<usize>,
    /** 当前获得悬停反馈的有效目标。 */
    hover: Option<usize>,
    /** 最近一次有效的指针逻辑位置。 */
    cursor: Option<(f32, f32)>,
    /** 此次输入是否应使用触摸目标和方向判定。 */
    touch_input: bool,
    /** 同一次指针序列所使用的设备来源。 */
    pointer_source: InputSource,
    /** 仍在处理中的按压、拖动或滚动。 */
    gesture: Option<Gesture>,
    /** 等待排除双击后再送达的点击。 */
    pending_click: Option<PendingClick>,
    /** 本次释放的逻辑位置，供目标处理点击时读取。 */
    released_at: Option<(f32, f32)>,
    /** 只向前推进的场景毫秒时钟。 */
    now: u64,
    /** 暂停期间保留布局配置，冻结输入、界面同步和后台结果投递。 */
    suspended: bool,
    /** 最近一次指针采样的事件时刻。 */
    pointer_time: u64,
    /** 到下一次必要处理的毫秒数，为空时等待外部唤醒。 */
    frame_delay: Option<u64>,
    /** 待宿主消费的窗口独立音效队列。 */
    sound: Rc<SoundOutput>,
    /** 当前提示的锚点、内容和起始时刻。 */
    hint: Option<(Bounds, String, u64)>,
}
impl Scene {
    /** 读取本窗口的累计声明与测量计数。查询本身不会触发更新。 */
    pub fn layout_stats(&self) -> crate::LayoutStats {
        self.controls.layout_stats()
    }

    /** 宿主可读取根节点设置的资源。局部覆盖只影响所属子树。 */
    pub fn root_context<T: 'static>(&self) -> Option<Rc<T>> {
        self.root.inherited()
    }
    /** 挂载给定根节点并建立该窗口独有的资源和输入状态。 */
    pub(crate) fn new(root: Node, service: Option<Rc<dyn std::any::Any>>) -> Self {
        let mut controls = MountedControls::default();
        let sound = Rc::new(SoundOutput::default());
        let resources = Rc::new(SceneResources {
            dispatcher: root.root_service::<crate::Dispatcher>().unwrap_or_default(),
            settings: Signal::new(crate::InteractionSettings::default()),
            viewport: Signal::new(Bounds::default()),
            safe_area: Signal::new(crate::Insets::default()),
            sound: sound.clone(),
            font_scale: Signal::new(1.0),
            pixel_scale: Signal::new(1.),
            width_changed: Default::default(),
            pages: Default::default(),
        });
        let root = root.into_mounted(&mut controls, resources.clone(), service);
        let mut scene = Self {
            root,
            controls,
            control_order: Vec::new(),
            placements: Vec::new(),
            floating: Vec::new(),
            active_modal: None,
            last_focus_request: 0,
            transitions: Vec::new(),
            active_transitions: Vec::new(),
            animations: Animations::default(),
            paint_stats: Default::default(),
            layout_observer: FrameObserver::default(),
            placement_observer: FrameObserver::default(),
            motion_observer: FrameObserver::default(),
            motion_active: false,
            motion_visible: false,
            motion_time: 0,
            layout_invalid: true,
            remeasure_all: true,
            frame_waker: RefCell::new(None),
            viewport: Bounds::default(),
            host_viewport: Bounds::default(),
            host_insets: crate::Insets::default(),
            ui_scale: 1.0,
            device_scale: 1.,
            resources,
            scroll: 0.0,
            max_scroll: 0.0,
            focus: None,
            focus_epoch: Cell::default(),
            editor_revision: Cell::default(),
            focus_visible: false,
            suspended_focus: Vec::new(),
            submitted_editor: None,
            hover: None,
            cursor: None,
            touch_input: false,
            pointer_source: InputSource::Mouse,
            gesture: None,
            pending_click: None,
            released_at: None,
            now: 0,
            suspended: false,
            pointer_time: 0,
            frame_delay: None,
            hint: None,
            sound,
        };
        scene.sync_nodes();
        scene
    }

    /** 连接或解除场景的重绘唤醒器，已有观察者同步更新。 */
    pub fn set_frame_waker(&self, waker: Option<Rc<dyn Fn()>>) {
        self.root.set_scope_waker(waker.as_ref());
        self.layout_observer.set_waker(waker.clone());
        self.placement_observer.set_waker(waker.clone());
        self.motion_observer.set_waker(waker.clone());
        self.animations.set_waker(waker.clone());
        self.frame_waker.replace(waker);
    }

    /** 挂起时结束手势和编辑会话，已经入队的后台结果保留到窗口恢复。 */
    pub fn suspend(&mut self) {
        if self.suspended {
            return;
        }
        self.suspended = true;
        if let Some(index) = self.focus {
            self.controls
                .get_mut(index)
                .edit_text(crate::EditCommand::CancelPreedit);
            self.renew_input_session();
        }
        self.pending_click = None;
        self.cancel();
        self.sound.clear();
        self.frame_delay = None;
    }

    /** 恢复最后一次收到的视口和安全边距，优先处理卸载及换绑后再投递结果。 */
    pub fn resume(&mut self) {
        if self.suspended {
            self.suspended = false;
            self.invalidate_layout();
            self.layout(self.host_viewport);
        }
    }

    /** 挂起期间应等待宿主恢复，避免主动提交空帧。 */
    pub fn is_suspended(&self) -> bool {
        self.suspended
    }

    /** 控件的自然尺寸若由外部非响应式状态改变，可显式请求重新测量。 */
    pub fn invalidate_layout(&mut self) {
        for &index in &self.control_order {
            self.controls.record(index).paint.invalidate();
        }
        self.layout_invalid = true;
        self.remeasure_all = true;
        if let Some(wake) = self.frame_waker.get_mut() {
            wake();
        }
    }

    /** 工作线程投递完成时唤醒所属窗口。普通 UI 信号仍沿用 set_frame_waker。 */
    pub fn set_dispatch_waker(&self, waker: Option<crate::WindowWake>) {
        self.resources.dispatcher.set_waker(waker);
    }

    /** 先协调失效声明和卸载，再投递仍然有效的异步结果。 */
    fn sync_nodes(&mut self) {
        /* 先移除过期声明和换绑的接收者，再消费已到达的结果。 */
        self.refresh_tree();
        if self.resources.dispatcher.has_pending() {
            let dispatcher = self.resources.dispatcher.clone();
            dispatcher.drain(|| self.refresh_tree());
        }
    }

    /** 刷新受影响的局部子树，并同步控件的动画、手势与生命周期。 */
    fn refresh_tree(&mut self) {
        if let Some(page) = self.resources.pages.leaving.take().upgrade()
            && let Some(index) = self.focus
        {
            let mut path = Vec::new();
            if self.root.control_path(index, &mut path) && path.contains(&page.key) {
                page.focus.replace(Some((path, self.focus_visible)));
            }
        }
        let changed = self
            .root
            .refresh_scopes(&mut self.controls, self.frame_waker.get_mut().as_ref());
        let retired = self.controls.take_retired();
        let inserted = self.controls.take_inserted();
        let updated = self.controls.take_updated();
        if !changed && retired.is_empty() && inserted.is_empty() {
            return;
        }

        for index in retired {
            self.unmount_control(index);
            self.controls.release(index);
        }
        let count = self.controls.len();
        self.placements.resize(count, Placement::default());
        self.transitions.resize(count, Tween::default());
        self.control_order.clear();
        self.root.visit_controls(&mut |index, options| {
            self.controls.record_mut(index).gestures = options.gestures.clone();
            self.control_order.push(index);
        });
        for index in inserted {
            let control = self.controls.get_mut(index);
            control.mount();
            if control.has_animation() {
                self.animations.register(index);
            }
        }
        for index in updated {
            if self.controls.get(index).has_animation() {
                self.animations.register(index);
            } else {
                self.animations.remove(index);
            }
        }
        self.layout_invalid = true;
        self.controls.flush_effects();
    }

    /** 在释放控件编号前撤销焦点、捕获、动画和待发事件。 */
    fn unmount_control(&mut self, index: usize) {
        if self.pending_click.is_some_and(|click| click.index == index) {
            self.pending_click = None;
        }
        if self
            .gesture
            .as_ref()
            .is_some_and(|g| g.index == Some(index))
        {
            self.cancel();
        }
        if self.focus == Some(index) {
            self.set_focus(None, false);
        }
        self.suspended_focus.retain(|(stored, _)| *stored != index);
        if self.submitted_editor == Some(index) {
            self.submitted_editor = None;
        }
        if self.hover == Some(index) {
            self.hover = None;
        }
        self.animations.remove(index);
        self.active_transitions.retain(|&id| id != index);
        self.transitions[index] = Tween::default();
        self.placements[index] = Placement::default();
        self.controls.get_mut(index).unmount();
    }

    /** 更新该窗口的反馈偏好。限制音量和非法倍率，静音切换时清除积压音效。 */
    pub fn set_interaction_settings(&mut self, mut settings: crate::InteractionSettings) {
        settings.sound_volume = settings.sound_volume.min(100);
        if !settings.animation_scale.is_finite() || settings.animation_scale < 0.0 {
            settings.animation_scale = 1.0;
        }
        let muted = self.sound_volume() == 0;
        if self.resources.settings.set(settings) {
            self.advance_presses(settings);
            if muted || self.sound_volume() == 0 {
                self.sound.clear();
            }
        }
    }
    /** 读取当前窗口的交互配置。 */
    pub fn interaction_settings(&self) -> crate::InteractionSettings {
        self.resources.settings.get()
    }
    /** 取得考虑静音开关后的有效音量百分比。 */
    pub fn sound_volume(&self) -> u8 {
        if self.suspended {
            return 0;
        }
        let settings = self.resources.settings.get();
        if settings.sound_enabled {
            settings.sound_volume
        } else {
            0
        }
    }
    /** 按顺序消费一次有效反馈，静音时丢弃待播请求。 */
    pub fn take_sound(&mut self) -> Option<Sound> {
        if self.sound_volume() == 0 {
            self.sound.clear();
            return None;
        }
        self.sound.take()
    }

    /** 结合可见范围、焦点声明和输入限制判断目标是否可获得焦点。 */
    fn can_focus(&self, index: usize) -> bool {
        !self.placements[index].skip_focus
            && !self.placements[index].focus_bounds.is_empty()
            && self.controls.get(index).focusable()
            && self.input_enabled(index)
    }

    /** 检查当前控件、滚动祖先和模态层是否都允许输入。 */
    fn input_enabled(&self, index: usize) -> bool {
        if self.input_blocked(index) || self.controls.get(index).disabled() {
            return false;
        }
        let mut parent = self.placements[index].scroll_ancestor;
        while let Some(index) = parent {
            if self.controls.get(index).disabled() {
                return false;
            }
            parent = self.placements[index].scroll_ancestor;
        }
        true
    }

    /** 检查祖先拦截规则和当前模态层是否阻止此目标。 */
    fn input_blocked(&self, index: usize) -> bool {
        let placement = self.placements[index];
        placement.input_blocked || placement.modal != self.active_modal
    }
}
impl Drop for Scene {
    /** 解除窗口唤醒器并按逆序卸载仍然存活的控件。 */
    fn drop(&mut self) {
        self.set_frame_waker(None);
        let mut order = std::mem::take(&mut self.control_order);
        while let Some(index) = order.pop() {
            self.unmount_control(index);
            self.controls.release(index);
        }
    }
}

#[cfg(feature = "inspector")]
impl Scene {
    /** 以宿主逻辑坐标返回检查面板可用的安全区域，无需遍历业务节点。 */
    #[doc(hidden)]
    pub fn inspection_area(&self) -> Bounds {
        self.host_insets.apply(self.host_viewport)
    }

    /** 获取已完成布局的只读节点树。点选位置使用宿主坐标，不触发点击、声音、焦点或业务依赖。 */
    pub fn inspect(&self, point: Option<(f32, f32, crate::InputSource)>) -> crate::Inspection {
        crate::state::reactive::untracked(|| {
            let mut result = crate::Inspection {
                nodes: Vec::with_capacity(self.control_order.len()),
                picked: None,
                target: None,
                layout: self.layout_stats(),
                paint: self.paint_stats(),
                viewport: self.viewport,
                ui_scale: self.ui_scale,
                device_scale: self.device_scale,
                safe_area: self.resources.safe_area.peek(),
            };
            let point = point.map(|(x, y, source)| (x / self.ui_scale, y / self.ui_scale, source));
            let mut query = crate::layout::inspect::Query {
                controls: &self.controls,
                placements: &self.placements,
                point: point.map(|(x, y, _)| (x, y)),
                target: point.and_then(|(x, y, source)| {
                    self.hit_for(x, y, source == crate::InputSource::Touch)
                }),
                focus: self.focus,
                order: 0,
                out: &mut result,
            };
            self.root.inspect(&mut query, None, self.viewport, 0);
            result
        })
    }
}
