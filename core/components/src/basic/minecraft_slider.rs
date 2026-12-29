/*! 连续与分段滑块，包括绘制、轨道几何和停靠动效。 */

use std::{cell::RefCell, ops::RangeInclusive, rc::Rc};

use minecraftui_runtime::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, InputSource,
    Insets, Key, Pointer, RangeInput, Signal, Sound, ValueChange, VisualState,
};

use crate::ore_ui::{self, Bevel, DISABLED_EDGE, SLIDE_MS, SWAY_MS, inset, label, rect};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};
use crate::{Color, FrameMode};

/** 滑块禁用时的轨道颜色。 */
const DISABLED_RAIL: u32 = 0xffcfd0d4;
/** 滑块禁用时的滑钮阴影色。 */
const DISABLED_THUMB_SHADOW: u32 = 0xffb0b1b5;
/** 刻度文本占据的行高。 */
const SCALE_TEXT_HEIGHT: f32 = 18.0;
/** 刻度文本到边界的留白。 */
const SCALE_TEXT_INSET: f32 = 8.0;

/** 默认共享 f64 值。迁移旧应用时仍可直接绑定整数音量。 */
#[derive(Clone)]
pub enum MinecraftSliderValue {
    /** 浮点数值。 */
    Number(/** 可连续拖动的双精度数值。 */ Signal<f64>),
    /** 无符号八位整数值。 */
    Byte(/** 按无符号八位整数回写的绑定值。 */ Signal<u8>),
    /** 有符号整数值。 */
    Integer(/** 按有符号整数回写的绑定值。 */ Signal<i32>),
    /** 与数字框共享步进约束和已提交值。 */
    Field(/** 与数字输入框共用的范围、步长和值。 */ crate::IntField),
}

impl<T> From<&Signal<T>> for MinecraftSliderValue
where
    Self: From<Signal<T>>,
{
    /** 从借用信号建立双向绑定，不复制当前值。 */
    fn from(source: &Signal<T>) -> Self {
        Self::from(Signal::from(source))
    }
}

impl From<Signal<f64>> for MinecraftSliderValue {
    /** 将输入转换为 MinecraftSliderValue，保留原值的类型语义。 */
    fn from(value: Signal<f64>) -> Self {
        Self::Number(value)
    }
}
impl From<Signal<u8>> for MinecraftSliderValue {
    /** 将输入转换为 MinecraftSliderValue，保留原值的类型语义。 */
    fn from(value: Signal<u8>) -> Self {
        Self::Byte(value)
    }
}
impl From<Signal<i32>> for MinecraftSliderValue {
    /** 将输入转换为 MinecraftSliderValue，保留原值的类型语义。 */
    fn from(value: Signal<i32>) -> Self {
        Self::Integer(value)
    }
}
impl MinecraftSliderValue {
    /** 将绑定的不同数值类型统一读取为浮点数。 */
    fn read(&self) -> f64 {
        match self {
            Self::Number(v) => v.get(),
            Self::Byte(v) => v.get().into(),
            Self::Integer(v) => v.get().into(),
            Self::Field(field) => field.get().into(),
        }
    }

    /** 仅当实际写入时返回新值，显式绑定字段时由字段完成吸附。 */
    fn write(&self, value: f64) -> Option<f64> {
        match self {
            Self::Number(v) => v.set(value),
            Self::Byte(v) => v.set(value as u8),
            Self::Integer(v) => v.set(value as i32),
            Self::Field(field) => return field.accept(value).then(|| field.get().into()),
        }
        .then_some(value)
    }

    /** 判断两个绑定是否指向同一可写源。 */
    fn same_source(&self, next: &Self) -> bool {
        match (self, next) {
            (Self::Number(a), Self::Number(b)) => a.same_source(b),
            (Self::Byte(a), Self::Byte(b)) => a.same_source(b),
            (Self::Integer(a), Self::Integer(b)) => a.same_source(b),
            (Self::Field(a), Self::Field(b)) => a.same_source(b),
            _ => false,
        }
    }
}

/** 每次声明只启用一种值来源，初始值仅在本地模式下生效。 */
#[derive(Clone)]
enum SliderSource {
    /** 首次挂载时采用显式初值，省略时采用最终范围的下界。 */
    Local(/** 调用方指定的初始值。 */ Option<f64>),
    /** 通过回调提出候选值，由外部决定是否接收。 */
    Controlled(/** 由应用提供的当前值。 */ Binding<f64>),
    /** 在用户操作时写回信号或整数模型。 */
    Bound(/** 允许滑块写入的数值来源。 */ MinecraftSliderValue),
}

/** 支持连续数值、离散档位和键盘步进的滑块。 */
#[derive(Clone)]
pub struct MinecraftSlider {
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 是否阻止用户改写当前值。 */
    readonly: Binding<bool>,
    /** 是否沿纵轴排列。 */
    vertical: bool,
    /** 外框的绘制规则。 */
    frame: FrameMode,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<Color>,
    /** 允许的最小值。 */
    min: f64,
    /** 允许的最大值。 */
    max: f64,
    /** 两个端点之间的等距分段数，零表示连续滑动。 */
    segments: Option<u8>,
    /** 连续滑动时限制有效数值的步长。 */
    step: Option<f64>,
    /** 相邻标记对应的数值间隔。 */
    tick_interval: Option<f64>,
    /** 刻度旁是否显示数值。 */
    show_tick_labels: bool,
    /** 是否显示当前数值。 */
    show_value: bool,
    /** 显示在值后面的单位或文字。 */
    suffix: String,
    /** 显示的小数位数。 */
    precision: Option<usize>,
    /** 将数值转换为标签文字的函数。 */
    format: Option<Rc<dyn Fn(f64) -> String>>,
    /** 轨道的逻辑高度。 */
    track_height: f32,
    /** 滑块的逻辑宽度和高度。 */
    thumb_size: (f32, f32),
    /** 滑块的数值来源及写回方式。 */
    source: SliderSource,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<f64>>,
    /** 一次调整结束后接收最终值的回调。 */
    on_commit: Option<crate::ChangeHandler<f64>>,
}

/** 跨次声明保留的滑块交互与数值状态。 */
struct SliderState {
    /** 当前子树继承的主题颜色。 */
    theme: Option<Rc<MinecraftTheme>>,
    /** 此次挂载所使用的控件声明。 */
    props: MinecraftSlider,
    /** 无外部绑定时的数值。 */
    local_value: f64,
    /** 连续调整开始前的值，结束时用于合并提交。 */
    continuous_start: Option<f64>,
    /** 等待受控父级采纳的最近候选值。 */
    last_requested: Option<f64>,
    /** 当前是否绘制外框。 */
    frame: bool,
    /** 视觉过渡的时长倍率。 */
    animation_scale: f32,
    /** 内容区域的内边距。 */
    padding: Insets,
    /** 滑块当前的过渡状态。 */
    slide: Option<Slide>,
    /** 正在进行的指针拖动。 */
    drag: Option<DragPreview>,
    /** 本次指针操作尚未交给宿主的反馈音。 */
    pointer_sound: Option<Sound>,
}

impl MinecraftSlider {
    /** 按给定数值闭区间创建滑块。未提供值时从最终范围下界开始。 */
    pub fn new<T: Into<f64> + Copy>(range: RangeInclusive<T>) -> Self {
        Self {
            disabled: false.into(),
            readonly: false.into(),
            vertical: false,
            frame: FrameMode::Auto,
            color: None,
            min: 0.0,
            max: 100.0,
            segments: None,
            step: None,
            tick_interval: None,
            show_tick_labels: false,
            show_value: false,
            suffix: String::new(),
            precision: None,
            format: None,
            track_height: TRACK_HEIGHT,
            thumb_size: (THUMB_SIZE, THUMB_SIZE),
            source: SliderSource::Local(None),
            on_change: None,
            on_commit: None,
        }
        .range(range)
    }

    /** 普通信号只共享数值。整数信号只写可表示的整数，显式绑定字段时遵循字段刻度。 */
    pub fn bind_value(mut self, value: impl Into<MinecraftSliderValue>) -> Self {
        self.source = SliderSource::Bound(value.into());
        self
    }

    /** 指定非受控实例首次挂载时的初始值。 */
    pub fn default_value(mut self, value: f64) -> Self {
        self.source = SliderSource::Local(value.is_finite().then_some(value));
        self
    }

    /** 由外部控制当前值，变更候选通过 on_change 交给调用方。 */
    pub fn value(mut self, value: impl Into<Binding<f64>>) -> Self {
        self.source = SliderSource::Controlled(value.into());
        self
    }

    /** 设置数值闭区间。整数信号只保留范围内能表示的整点，不足两个时停用调节。 */
    pub fn range<T: Into<f64> + Copy>(mut self, range: RangeInclusive<T>) -> Self {
        let (a, b) = ((*range.start()).into(), (*range.end()).into());
        if a.is_finite() && b.is_finite() && (a - b).is_finite() {
            self.min = a.min(b);
            self.max = a.max(b);
        }
        self
    }

    /** 设置数值下界。 */
    pub fn min(mut self, value: f64) -> Self {
        if value.is_finite() && (self.max - value).is_finite() {
            self.min = value;
            self.max = self.max.max(value);
        }
        self
    }

    /** 设置数值上界。 */
    pub fn max(mut self, value: f64) -> Self {
        if value.is_finite() && (value - self.min).is_finite() {
            self.max = value;
            self.min = self.min.min(value);
        }
        self
    }

    /** 数值步长与 segments 互斥，以最后一次显式配置为准。 */
    pub fn step(mut self, value: f64) -> Self {
        if value.is_finite() && value > 0.0 {
            self.segments = None;
            self.step = Some(value);
        }
        self
    }

    /** 额外的参考刻度只影响绘制，不限制可选值。 */
    pub fn tick_interval(mut self, interval: f64) -> Self {
        self.tick_interval = (interval.is_finite() && interval > 0.0).then_some(interval);
        self
    }

    /** 在参考刻度或分段位置下方显示数值，默认隐藏。 */
    pub fn show_tick_labels(mut self, visible: bool) -> Self {
        self.show_tick_labels = visible;
        self
    }
    /** 控制是否展示当前数值。 */
    pub fn show_value(mut self, visible: bool) -> Self {
        self.show_value = visible;
        self
    }
    /** 在显示值末尾附加单位或说明。 */
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = suffix.into();
        self
    }
    /** 限制显示的小数位数。 */
    pub fn precision(mut self, digits: usize) -> Self {
        self.precision = Some(digits.min(15));
        self
    }
    /** 自定义数值到显示文本的转换。 */
    pub fn format_value(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(format));
        self
    }
    /** 设置轨道的逻辑高度。 */
    pub fn track_height(mut self, value: f32) -> Self {
        if value.is_finite() && value > 0.0 {
            self.track_height = value;
        }
        self
    }
    /** 设置滑块的逻辑宽度和高度。 */
    pub fn thumb_size(mut self, size: (f32, f32)) -> Self {
        if [size.0, size.1].iter().all(|v| v.is_finite() && *v > 0.0) {
            self.thumb_size = size;
        }
        self
    }
    /** 按精度、自定义格式和单位生成值标签。 */
    fn formatted(&self, value: f64) -> String {
        let n = if let Some(format) = &self.format {
            format(value)
        } else if let Some(digits) = self.precision {
            format!("{value:.digits$}")
        } else {
            format!("{value:.10}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_owned()
        };
        format!("{n}{}", self.suffix)
    }
    /** 按最终绑定解析有效刻度，避免切换值源时遗留旧字段的范围或步长。 */
    fn resolved(self) -> Self {
        match &self.source {
            SliderSource::Bound(MinecraftSliderValue::Field(field)) => {
                let scale = field.scale();
                self.range(scale.bounds()).step(scale.step_size().into())
            }
            SliderSource::Bound(MinecraftSliderValue::Byte(_)) => {
                self.integer_range(0.0, u8::MAX.into())
            }
            SliderSource::Bound(MinecraftSliderValue::Integer(_)) => {
                self.integer_range(i32::MIN.into(), i32::MAX.into())
            }
            _ => self,
        }
    }

    /** 同一整数只对应一个可达档位，过密的分段会使方向键停留在原值。 */
    fn integer_range(mut self, lower: f64, upper: f64) -> Self {
        self.min = self.min.ceil().clamp(lower, upper);
        self.max = self.max.floor().clamp(self.min, upper);
        let span = self.max - self.min;
        if let Some(segments) = self.segments {
            self = self.segments(segments.min(span as u8));
        }
        self
    }

    /** 普通整数信号按自己的类型取整，整数模型自行处理步点。 */
    fn integer_signal(&self) -> bool {
        matches!(
            self.source,
            SliderSource::Bound(MinecraftSliderValue::Byte(_) | MinecraftSliderValue::Integer(_))
        )
    }

    /** 从起点计算刻度，避免连续累加造成误差。小数步长先计算刻度，再按绑定类型取整。 */
    fn step_at(&self, index: f64, step: f64) -> f64 {
        let value = self.min + index * step;
        if value <= self.min {
            self.min
        } else if value >= self.max {
            self.max
        } else if self.integer_signal() {
            value.round()
        } else if value.fract() == 0.0 {
            value
        } else {
            format!("{value:.14e}")
                .parse()
                .unwrap_or(value)
                .clamp(self.min, self.max)
        }
    }

    /** 将滑块提出的数值吸附到最近步点，末端不足一步时仍允许选择上界。 */
    fn normalize(&self, value: f64) -> f64 {
        if matches!(
            self.source,
            SliderSource::Bound(MinecraftSliderValue::Field(_))
        ) {
            /* 整数模型写入时负责吸附，指针候选不提前量化。 */
            return value;
        }
        if !value.is_finite() || value <= self.min {
            return self.min;
        }
        if value >= self.max {
            return self.max;
        }
        if let Some(step) = self.step {
            let index = ((value - self.min) / step).round();
            if index.is_finite() {
                let nearest = self.step_at(index, step);
                return if self.max - value < (nearest - value).abs() {
                    self.max
                } else {
                    nearest
                };
            }
        }
        if self.integer_signal() {
            value.round()
        } else {
            value
        }
    }

    /** 信号也可能由其他编辑器写入，方向键从实际值移动到指定方向的相邻刻度。 */
    fn adjacent(&self, current: f64, direction: f64) -> f64 {
        let Some(step) = self
            .step
            .filter(|step| *step >= 1.0 || !self.integer_signal())
        else {
            return (current + direction).clamp(self.min, self.max);
        };
        let index = ((current - self.min) / step).round();
        let nearest = self.step_at(index, step);
        if (nearest - current) * direction > 0.0 {
            nearest
        } else {
            self.step_at(index + direction, step)
        }
    }

    /** 将值域分成等长区间，松手时吸附到最近的档位。区间数为零时使用连续轨道。 */
    pub fn segments(mut self, count: u8) -> Self {
        self.segments = (count > 0).then_some(count);
        self.step = None;
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 只读时显示当前值，保持正常配色且禁止用户修改。 */
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.readonly = readonly.into();
        self
    }

    /** 轨道竖直显示，最低值位于底部。 */
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    /** 嵌入设置项时可只画轨道和滑块，沿用父级背景。 */
    pub fn frame(mut self, frame: impl Into<FrameMode>) -> Self {
        self.frame = frame.into();
        self
    }

    /** 设置填充段颜色，保留轨道的矩阵边缘。 */
    pub fn color(mut self, color: impl Into<Color>) -> Self {
        self.color = Some(color.into());
        self
    }

    /** 监听用户提出的值变更，受控模式由调用方决定是否采纳。 */
    pub fn on_change(mut self, callback: impl FnMut(ValueChange<f64>) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }

    /** 指针手势或键盘调节改变值后，通知应用本次提交的结果。 */
    pub fn on_commit(mut self, callback: impl FnMut(ValueChange<f64>) + 'static) -> Self {
        self.on_commit = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

impl Component for MinecraftSlider {
    /** 将滑块的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let mut props = self.clone().resolved();
        let disabled = crate::minecraft_form_field::field_disabled(context, &self.disabled);
        props.disabled = disabled.clone();
        let adjustable = props.min < props.max;
        let state = context
            .state(|| {
                let initial = match props.source {
                    SliderSource::Local(Some(value)) => props.normalize(value),
                    _ => props.min,
                };
                Rc::new(RefCell::new(SliderState {
                    theme: None,
                    props: props.clone(),
                    local_value: initial,
                    continuous_start: None,
                    last_requested: None,
                    frame: true,
                    animation_scale: 1.0,
                    padding: Insets::default(),
                    slide: None,
                    drag: None,
                    pointer_sound: None,
                }))
            })
            .clone();
        {
            let mut slider = state.borrow_mut();
            slider.update(props);
            slider.theme = context.inherited::<MinecraftTheme>();
            let settings = context.interaction_settings();
            slider.animation_scale = if settings.animations_enabled {
                settings.animation_scale
            } else {
                0.0
            };
            if slider.animation_scale <= 0.0 {
                slider.slide = None;
            }
            slider.frame = self.frame.resolve(
                context
                    .inherited::<crate::design::frame::NestedContent>()
                    .is_none(),
            );
            slider.padding = context.layout().padding.unwrap_or_default();
        }
        let drag = state.clone();
        let keyboard = state.clone();
        let reading = state.clone();
        let paint = SliderPaint(state.clone());
        Element::new(paint)
            .with_accessibility_label(Binding::from_reader(move || {
                let slider = reading.borrow();
                let value = slider.props.formatted(slider.current());
                format!("{value} ({}–{})", slider.props.min, slider.props.max)
            }))
            .track_pointer()
            .with_range_input(
                RangeInput::new(
                    disabled,
                    adjustable,
                    move |bounds, pointer, now, source| {
                        let mut slider = drag.borrow_mut();
                        let padding = slider.padding;
                        let (bounds, pointer) = if slider.props.vertical {
                            let axis = VerticalAxis::new(bounds);
                            (
                                Insets::new(
                                    padding.bottom,
                                    padding.left,
                                    padding.top,
                                    padding.right,
                                )
                                .apply(axis.bounds()),
                                axis.pointer(pointer),
                            )
                        } else {
                            (padding.apply(bounds), pointer)
                        };
                        let bounds = slider.track_area(bounds);
                        let changed = slider.adjust_pointer(bounds, pointer, now, source);
                        (changed, slider.pointer_sound.take())
                    },
                    move |key, source| keyboard.borrow_mut().adjust(key, source),
                    Some(Sound::Click),
                )
                .horizontal_drag(!self.vertical),
            )
            .with_animation(move |now| state.borrow_mut().advance(now))
    }
}

/** 使用滑块当前状态绘制轨道、刻度和数值。 */
struct SliderPaint(/** 绘制和手势共用的滑块位置与过渡状态。 */ Rc<RefCell<SliderState>>);

impl ElementExt for SliderPaint {
    /** 分别计算横向与纵向滑块的默认高度。 */
    fn height(&self) -> f32 {
        if self.0.borrow().props.vertical {
            180.0
        } else {
            let state = self.0.borrow();
            let p = &state.props;
            let base = if state.frame { 58.0_f32 } else { 36.0 };
            /* 优先复用轨道周围的留白，避免带刻度的面板无谓增高。 */
            let inset = if state.has_tick_labels() {
                SCALE_TEXT_INSET
            } else {
                0.0
            };
            (base - inset).max(p.track_height.max(p.thumb_size.1) + 4.0) + state.label_margin()
        }
    }

    /** 根据方向旋转绘制区域，显示轨道、滑钮和刻度。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let slider = self.0.borrow();
        let padding = padding.unwrap_or_default();
        if slider.props.vertical {
            let axis = VerticalAxis::new(bounds);
            let state = VisualState {
                pointer: state.pointer.map(|(x, y)| axis.point(x, y)),
                ..state
            };
            /* 输入坐标做逆旋转，两个方向复用同一个轨道及档位算法。 */
            out.push(Command::PushRotation {
                center: axis.center,
                degrees: -90.0,
            });
            slider.paint_track(
                axis.bounds(),
                Insets::new(padding.bottom, padding.left, padding.top, padding.right),
                state,
                out,
            );
            out.push(Command::PopTransform);
        } else {
            slider.paint_track(bounds, padding, state, out);
        }
    }
}

/** 将纵向指针位置映射到数值轴。 */
struct VerticalAxis {
    /** 滑块中心的逻辑坐标。 */
    center: (f32, f32),
    /** 参与计算的总长度。 */
    length: f32,
    /** 轨道或边缘的逻辑厚度。 */
    thickness: f32,
}

impl VerticalAxis {
    /** 根据原始矩形建立纵轴坐标映射。 */
    fn new(bounds: Bounds) -> Self {
        Self {
            center: (
                bounds.x + bounds.width * 0.5,
                bounds.y + bounds.height * 0.5,
            ),
            length: bounds.height,
            thickness: bounds.width,
        }
    }

    /** 将绘制区域换算到旋转后的坐标系。 */
    fn bounds(&self) -> Bounds {
        let (x, y) = self.center;
        Bounds {
            x: x - self.length * 0.5,
            y: y - self.thickness * 0.5,
            width: self.length,
            height: self.thickness,
        }
    }

    /** 将单个坐标映射到旋转后的逻辑轴。 */
    fn point(&self, x: f32, y: f32) -> (f32, f32) {
        let (context, cy) = self.center;
        (context - (y - cy), cy + (x - context))
    }

    /** 将指针事件转换为沿数值轴移动的事件。 */
    fn pointer(&self, pointer: Pointer) -> Pointer {
        match pointer {
            Pointer::Down { x, y } => {
                let (x, y) = self.point(x, y);
                Pointer::Down { x, y }
            }
            Pointer::Move { x, y } => {
                let (x, y) = self.point(x, y);
                Pointer::Move { x, y }
            }
            Pointer::Up { x, y } => {
                let (x, y) = self.point(x, y);
                Pointer::Up { x, y }
            }
            _ => pointer,
        }
    }
}

impl SliderState {
    /** 更新滑块声明并保留仍有效的拖动状态。 */
    fn update(&mut self, next: MinecraftSlider) {
        let same_source = match (&self.props.source, &next.source) {
            (SliderSource::Bound(a), SliderSource::Bound(b)) => a.same_source(b),
            (SliderSource::Controlled(a), SliderSource::Controlled(b)) => !a.source_changed(b),
            (SliderSource::Local(_), SliderSource::Local(_)) => true,
            _ => false,
        };
        let previous = &self.props;
        if !same_source
            || (
                previous.min,
                previous.max,
                previous.segments,
                previous.step,
                previous.vertical,
            ) != (next.min, next.max, next.segments, next.step, next.vertical)
        {
            /* 新的值源或分段几何会让旧拖动轨迹失效。 */
            if matches!(next.source, SliderSource::Local(_)) {
                self.local_value = next.normalize(self.current());
            }
            self.continuous_start = None;
            self.last_requested = None;
            self.slide = None;
            self.drag = None;
            self.pointer_sound = None;
        }
        self.props = next;
    }

    /** 共享信号可能被其他控件写入步点之间的值，读取时保留原值，仅在本控件操作时吸附。 */
    fn current(&self) -> f64 {
        let value = match &self.props.source {
            SliderSource::Local(_) => self.local_value,
            SliderSource::Controlled(binding) => binding.get(),
            SliderSource::Bound(binding) => binding.read(),
        };
        if !value.is_finite() {
            return self.props.min;
        }
        let value = value.clamp(self.props.min, self.props.max);
        if let (SliderSource::Local(_), Some(segments)) = (&self.props.source, self.props.segments)
        {
            return self.stop(self.step_for(value, segments), segments);
        }
        value
    }

    /** 写入合法候选值并通知实际变更。 */
    fn set(&mut self, old_value: f64, next: f64, source: InputSource) -> bool {
        if old_value == next {
            return false;
        }
        let Some(next) = (match &self.props.source {
            SliderSource::Bound(binding) => binding.write(next),
            SliderSource::Local(_) => {
                self.local_value = next;
                Some(next)
            }
            SliderSource::Controlled(_) => Some(next),
        }) else {
            return false;
        };
        if self.continuous_start.is_some() {
            self.last_requested = Some(next);
        }
        if let Some(callback) = &self.props.on_change {
            (callback.borrow_mut())(ValueChange {
                old_value,
                new_value: next,
                source,
            });
        }
        true
    }

    /** 在调整结束时向调用方转交提交事件。 */
    fn notify_commit(&mut self, old_value: f64, new_value: f64, source: InputSource) {
        if old_value != new_value
            && let Some(callback) = &self.props.on_commit
        {
            (callback.borrow_mut())(ValueChange {
                old_value,
                new_value,
                source,
            });
        }
    }

    /** 由指针位置更新连续滑块。 */
    fn adjust_continuous_pointer(
        &mut self,
        bounds: Bounds,
        pointer: Pointer,
        x: f32,
        source: InputSource,
    ) -> bool {
        /* 连续滑块实时写值，提交事件汇总整个手势的变化。 */
        if matches!(pointer, Pointer::Down { .. }) {
            self.continuous_start = Some(self.current());
            self.last_requested = None;
        }
        let Some(start) = self.continuous_start else {
            return false;
        };
        let track = SliderTrack::new(bounds, &self.props);
        let changed = if x.is_finite() && track.travel() > 0.0 {
            let next = self.props.min
                + f64::from(track.fraction_at(x)) * (self.props.max - self.props.min);
            self.set(
                self.last_requested.unwrap_or(start),
                self.props.normalize(next),
                source,
            )
        } else {
            false
        };
        if matches!(pointer, Pointer::Up { .. }) {
            self.continuous_start = None;
            let end = self.last_requested.take().unwrap_or(start);
            self.commit_pointer(start, end, source);
        }
        changed
    }

    /** 在指针抬起时结束预览并提交有效值。 */
    fn commit_pointer(&mut self, old_value: f64, new_value: f64, source: InputSource) {
        if old_value != new_value {
            /* 交互入口已经检查禁用，应用的值监听器即使禁用本控件也不会取消本次提示。 */
            self.pointer_sound = Some(Sound::Click);
        }
        self.notify_commit(old_value, new_value, source);
    }

    /** 将档位索引映射为范围内的数值。 */
    fn stop(&self, index: u8, segments: u8) -> f64 {
        if index == segments {
            return self.props.max;
        }
        self.props.normalize(
            self.props.min
                + (self.props.max - self.props.min) * (f64::from(index) / f64::from(segments)),
        )
    }

    /** 为键盘操作计算一次调整的数值跨度。 */
    fn step_for(&self, value: f64, segments: u8) -> u8 {
        let span = self.props.max - self.props.min;
        if span <= 0.0 {
            return 0;
        }
        (((value - self.props.min) / span) * f64::from(segments)).round() as u8
    }

    /** 根据当前数值确定滑块目标位置。 */
    fn target_position(&self, segments: u8) -> StepPosition {
        StepPosition::at(self.step_for(self.current(), segments), segments)
    }

    /** 返回包含过渡动画在内的实际显示位置。 */
    fn displayed_position(&self, segments: u8) -> (StepPosition, f32) {
        if let Some(drag) = &self.drag {
            return (StepPosition::preview(drag.fraction, segments), 0.0);
        }
        if self.animation_scale <= 0.0 {
            return (self.target_position(segments), 0.0);
        }
        self.slide.as_ref().map_or_else(
            || (self.target_position(segments), 0.0),
            |slide| (slide.displayed, slide.offset_x),
        )
    }

    /** 放弃尚未提交的拖动预览。 */
    fn cancel_drag(&mut self, segments: u8, now: u64) -> bool {
        let Some(drag) = self.drag.take() else {
            return false;
        };
        /* 取消时只回到已提交的值，预览不会写入信号。 */
        self.slide = Some(Slide::settle(
            StepPosition::preview(drag.fraction, segments),
            self.target_position(segments),
            0.0,
            now,
        ));
        true
    }
    /** 按单调时钟推进当前动画并报告是否需要后续帧。 */
    fn advance(&mut self, now_ms: u64) -> bool {
        if self.props.disabled.get() {
            self.drag = None;
            self.slide = None;
            self.continuous_start = None;
            self.last_requested = None;
            return false;
        }
        if self.props.readonly.get() {
            self.drag = None;
            self.continuous_start = None;
            self.last_requested = None;
        }
        let Some(segments) = self.props.segments else {
            return false;
        };
        if self.drag.is_some() {
            return false;
        }
        if self.animation_scale <= 0.0 {
            self.slide = None;
            return false;
        }
        let target = self.target_position(segments);
        let slide = self.slide.get_or_insert_with(|| Slide::at(target, now_ms));
        slide.advance(target, now_ms, self.animation_scale)
    }

    /** 判断轨道是否需要为刻度文字留位。 */
    fn has_tick_labels(&self) -> bool {
        self.props.show_tick_labels
            && (self.props.tick_interval.is_some() || self.props.segments.is_some())
    }

    /** 计算刻度文字占用的边缘空间。 */
    fn label_margin(&self) -> f32 {
        (if self.has_tick_labels() {
            SCALE_TEXT_HEIGHT + SCALE_TEXT_INSET
        } else {
            0.0
        }) + if self.props.show_value {
            SCALE_TEXT_HEIGHT
        } else {
            0.0
        }
    }

    /** 扣除数值和刻度标签所占空间。 */
    fn track_area(&self, mut b: Bounds) -> Bounds {
        if b.height >= self.label_margin() + 12.0 {
            if self.props.show_value {
                b.y += SCALE_TEXT_HEIGHT;
            }
            b.height -= self.label_margin();
        }
        b
    }

    /** 绘制轨道刻度及其标签。 */
    fn paint_scale(
        &self,
        content: Bounds,
        rail: &SliderTrack,
        center: f32,
        theme: &MinecraftTheme,
        out: &mut Vec<Command>,
    ) {
        let p = &self.props;
        let span = p.max - p.min;
        let room = content.height >= self.label_margin() + 12.0;
        if p.show_value && room {
            let value = self.drag.as_ref().zip(p.segments).map_or_else(
                || self.current(),
                |(drag, n)| self.stop(rail.nearest_stop(rail.linear_center(drag.fraction), n), n),
            );
            let width = content.width.min(104.0);
            let x = (center - width * 0.5)
                .clamp(content.x, content.x + (content.width - width).max(0.0));
            label(
                out,
                &p.formatted(value),
                Bounds {
                    x,
                    y: content.y,
                    width,
                    height: SCALE_TEXT_HEIGHT,
                },
                13.0,
                theme.text,
                true,
            );
        }
        if span <= 0.0 || rail.travel() <= 0.0 {
            return;
        }
        let Some(interval) = p
            .tick_interval
            .or_else(|| p.segments.map(|n| span / f64::from(n)))
        else {
            return;
        };
        /* 抽稀极小的间隔，刻度绘制开销始终与可见宽度相关。 */
        let count = span / interval;
        if count <= 0.0 || !count.is_finite() {
            return;
        }
        let capacity = (rail.travel() / 8.0).floor().clamp(1.0, 2048.0);
        let stride = (count / f64::from(capacity)).ceil().max(1.0);
        let n = (count / stride).floor() as usize;
        let available = (content.width - 2.0 * SCALE_TEXT_INSET).max(0.0);
        let width = ((available - 2.0) * 0.5).clamp(0.0, 50.0);
        let left_edge = content.x + SCALE_TEXT_INSET;
        let right_edge = left_edge + available - width;
        let show_labels = p.show_tick_labels && room && width >= 28.0;
        let includes_max = (count - count.round()).abs() < 1e-8 && count >= 1.0;
        /* 文字过密时只跳过相撞的文字，刻度线仍按配置绘制，并为末端数值留位。 */
        let append_max = includes_max && (count - n as f64 * stride).abs() >= 1e-8;
        let mut last_right = f32::NEG_INFINITY;
        for i in 0..=n + usize::from(append_max) {
            let index = if i > n { count } else { i as f64 * stride };
            let fraction = (index / count).clamp(0.0, 1.0) as f32;
            let x = if let Some(k) = p.segments {
                let position = fraction * f32::from(k);
                let lo = position.floor() as u8;
                rail.step_geometry(
                    StepPosition::at(lo, k).interpolate(
                        StepPosition::at(lo.saturating_add(1).min(k), k),
                        position.fract(),
                    ),
                    k,
                    0.0,
                )
                .0
            } else {
                rail.linear_center(fraction)
            };
            if p.tick_interval.is_some() && fraction > 0.0 && fraction < 1.0 {
                rect(
                    out,
                    x - 1.0,
                    rail.inside.y,
                    2.0,
                    rail.inside.height,
                    theme.text_secondary,
                );
            }
            if show_labels {
                let left = (x - width * 0.5).clamp(left_edge, right_edge);
                if left < last_right
                    || (includes_max && fraction < 1.0 && left + width > right_edge)
                {
                    continue;
                }
                last_right = left + width;
                let value = if fraction == 1.0 {
                    p.max
                } else {
                    p.min + index * interval
                };
                label(
                    out,
                    &p.formatted(value),
                    Bounds {
                        x: left,
                        y: content.y + content.height - SCALE_TEXT_HEIGHT - SCALE_TEXT_INSET,
                        width,
                        height: SCALE_TEXT_HEIGHT,
                    },
                    12.0,
                    theme.text_secondary,
                    true,
                );
            }
        }
    }

    /** 绘制轨道背景、已填充区域和当前位置。 */
    fn paint_track(&self, b: Bounds, padding: Insets, state: VisualState, out: &mut Vec<Command>) {
        if b.width < 8.0 || b.height < 4.0 {
            return;
        }
        let disabled = self.props.disabled.get();
        let theme = self.theme.as_deref().unwrap_or(&ORE_COLORS);
        if self.frame {
            ore_ui::paint_panel(out, inset(b, 2.0), theme);
        }
        let content = padding.apply(b);
        if content.width < 8.0 || content.height < 4.0 {
            return;
        }
        let rail = SliderTrack::new(self.track_area(content), &self.props);
        let track = rail.bounds;
        if disabled {
            ore_ui::paint_framed(
                out,
                track,
                Bevel::highlighted(DISABLED_RAIL, 40, 20),
                DISABLED_EDGE,
                (0.0, 0),
            );
        } else {
            ore_ui::paint_framed(
                out,
                track,
                Bevel::highlighted(theme.track, 40, 20),
                theme.border,
                (0.0, 0),
            );
        }
        let (thumb_center, fill_width) = if let Some(segments) = self.props.segments {
            let (position, offset_x) = if disabled {
                (self.target_position(segments), 0.0)
            } else {
                self.displayed_position(segments)
            };
            let (center, fill_end) = rail.step_geometry(position, segments, offset_x);
            (
                center,
                (fill_end - rail.inside.x).clamp(0.0, rail.inside.width),
            )
        } else {
            let value = self.current();
            let fraction = ((value - self.props.min)
                / (self.props.max - self.props.min).max(f64::MIN_POSITIVE))
                as f32;
            let center = rail.linear_center(fraction);
            let width = if value == self.props.min {
                0.0
            } else if value == self.props.max {
                rail.inside.width
            } else {
                (center - rail.inside.x).clamp(0.0, rail.inside.width)
            };
            (center, width)
        };
        ore_ui::paint_matrix(
            out,
            Bounds {
                width: fill_width,
                ..rail.inside
            },
            if disabled {
                Bevel::highlighted(DISABLED_RAIL, 40, 20)
            } else {
                Bevel::highlighted(
                    self.props
                        .color
                        .map_or(theme.track_fill, |c| c.resolve(theme)),
                    40,
                    20,
                )
            },
        );
        if let Some(dividers) = &rail.dividers {
            /* 稠密档位仅抽稀可见刻度，吸附和键盘调值仍保留所有逻辑档位。 */
            let stride = (8.0 / dividers.stride).ceil().max(1.0) as usize;
            for index in (1..dividers.count).filter(|i| usize::from(*i) % stride == 0) {
                rect(
                    out,
                    dividers.center(f32::from(index)) - dividers.width * 0.5,
                    track.y,
                    dividers.width,
                    track.height,
                    if disabled {
                        DISABLED_EDGE
                    } else {
                        theme.border
                    },
                );
            }
        }
        self.paint_scale(content, &rail, thumb_center, theme, out);
        let handle = rail.thumb_bounds(thumb_center);
        if disabled {
            ore_ui::paint_framed(
                out,
                handle,
                Bevel::highlighted(DISABLED_RAIL, 60, 40),
                DISABLED_EDGE,
                (4.0, DISABLED_THUMB_SHADOW),
            );
        } else {
            /* 用绘制的滑块矩形判定高亮，点击轨道仍然可以调整值。 */
            let hovered = state.pointer.is_some_and(|(x, y)| handle.contains(x, y));
            ore_ui::paint_thumb(
                out,
                handle,
                VisualState {
                    hovered,
                    focused: state.focused,
                    ..VisualState::default()
                },
                theme,
            );
        }
    }

    /** 将拖动位置换算为预览或直接写入的值。 */
    fn adjust_pointer(
        &mut self,
        bounds: Bounds,
        pointer: Pointer,
        now: u64,
        source: InputSource,
    ) -> bool {
        self.pointer_sound = None;
        let x = match pointer {
            Pointer::Down { x, .. } | Pointer::Move { x, .. } | Pointer::Up { x, .. } => x,
            Pointer::Cancel => {
                self.continuous_start = None;
                self.last_requested = None;
                return self
                    .props
                    .segments
                    .is_some_and(|segments| self.cancel_drag(segments, now));
            }
            _ => return false,
        };
        if self.props.disabled.get()
            || self.props.readonly.get()
            || bounds.width < 8.0
            || bounds.height < 4.0
        {
            self.continuous_start = None;
            self.last_requested = None;
            if let Some(segments) = self.props.segments {
                return self.cancel_drag(segments, now);
            }
            return false;
        }
        let Some(segments) = self.props.segments else {
            return self.adjust_continuous_pointer(bounds, pointer, x, source);
        };
        let rail = SliderTrack::new(bounds, &self.props);
        if !x.is_finite() || rail.travel() <= 0.0 {
            return self.cancel_drag(segments, now);
        }
        if let Pointer::Down { y, .. } = pointer {
            let (position, offset_x) = self.displayed_position(segments);
            let center = rail.step_geometry(position, segments, offset_x).0;
            /* 抓住滑块边缘时保留指针偏移，滑块不会突然跳向指针中心。 */
            let grab_offset = if rail.thumb_bounds(center).contains(x, y) {
                x - center
            } else {
                0.0
            };
            let fraction = rail.fraction_at(x - grab_offset);
            self.drag = Some(DragPreview::new(grab_offset, fraction));
            return true;
        }

        let Some(drag) = &mut self.drag else {
            return false;
        };
        /* 分段滑块拖动期间只更新连续位置预览。 */
        let changed = drag.move_to(rail.fraction_at(x - drag.grab_offset));
        if !matches!(pointer, Pointer::Up { .. }) {
            return changed;
        }

        let fraction = drag.fraction;
        let drag_direction = drag.direction;
        let release_center = rail.linear_center(fraction);
        let index = rail.nearest_stop(release_center, segments);
        let target = StepPosition::at(index, segments);
        let old_value = self.current();
        let new_value = self.stop(index, segments);
        let target_center = rail.step_geometry(target, segments, 0.0).0;
        /* 先确定最近档位，再决定滑钮回摆的方向，回摆不影响提交值。 */
        let sway = if drag_direction != 0.0
            || old_value != new_value
            || (target_center - release_center).abs() >= 0.5
        {
            let direction = if index == 0 {
                1.0
            } else if index == segments {
                -1.0
            } else if drag_direction != 0.0 {
                drag_direction
            } else {
                (target_center - release_center).signum()
            };
            direction * MAX_SWAY.min(rail.travel() / f32::from(segments) * 0.25)
        } else {
            0.0
        };
        self.drag = None;
        self.set(old_value, new_value, source);
        self.slide = Some(Slide::settle(
            StepPosition::preview(fraction, segments),
            target,
            sway,
            now,
        ));
        self.commit_pointer(old_value, new_value, source);
        true
    }

    /** 按键盘方向和步长调整当前数值。 */
    fn adjust(&mut self, key: Key, source: InputSource) -> bool {
        if matches!(
            (self.props.vertical, key),
            (false, Key::Up | Key::Down) | (true, Key::Left | Key::Right)
        ) {
            return false;
        }
        if self.props.disabled.get()
            || self.props.readonly.get()
            || self.drag.is_some()
            || self.continuous_start.is_some()
        {
            return false;
        }
        let current = self.current();
        let next = if let Some(segments) = self.props.segments {
            let current_step = self.step_for(current, segments);
            let nearest = self.stop(current_step, segments);
            let next_step = match key {
                Key::Left | Key::Down if nearest < current => current_step,
                Key::Right | Key::Up if nearest > current => current_step,
                Key::Left | Key::Down => current_step.saturating_sub(1),
                Key::Right | Key::Up => current_step.saturating_add(1).min(segments),
                Key::Home => 0,
                Key::End => segments,
                _ => return false,
            };
            self.stop(next_step, segments)
        } else {
            match key {
                Key::Left | Key::Down => self.props.adjacent(current, -1.0),
                Key::Right | Key::Up => self.props.adjacent(current, 1.0),
                Key::Home => self.props.min,
                Key::End => self.props.max,
                _ => return false,
            }
        };
        let changed = self.set(current, next, source);
        self.notify_commit(current, next, source);
        changed
    }
}

/* 轨道尺寸、档位和绘制坐标 */

/** 滑轨两端为滑钮预留的空间。 */
const TRACK_MARGIN: f32 = 10.0;
/** 滑轨的绘制高度。 */
const TRACK_HEIGHT: f32 = 12.0;
/** 滑钮方块的边长。 */
const THUMB_SIZE: f32 = 32.0;

/** 离散档位的数量和间距。 */
struct Dividers {
    /** 当前项目数量。 */
    count: u8,
    /** 第一个刻度的参考坐标。 */
    origin: f32,
    /** 相邻刻度的间隔。 */
    stride: f32,
    /** 布局使用的逻辑宽度。 */
    width: f32,
}

impl Dividers {
    /** 返回指定刻度的中心位置。 */
    fn center(&self, step: f32) -> f32 {
        self.origin + self.stride * step
    }

    /** 查找距离输入位置最近的档位。 */
    fn nearest(&self, x: f32) -> u8 {
        let index = ((x - self.origin) / self.stride).round();
        (index as u8).clamp(1, self.count - 1)
    }
}

/** 目标档位及其在轨道中的位置。 */
#[derive(Clone, Copy, PartialEq)]
struct StepPosition {
    /** 允许在两个档位间插值的相对位置。 */
    step: f32,
    /* 对端点应用偏移，确保滑块留在轨道内且填充全空或全满。 */
    /** 在两端避让滑块半宽所需的偏移系数。 */
    end_adjustment: f32,
}

impl StepPosition {
    /** 计算给定档位的几何位置。 */
    fn at(index: u8, segments: u8) -> Self {
        let end_adjustment = if index == 0 {
            1.0
        } else if index == segments {
            -1.0
        } else {
            0.0
        };
        Self {
            step: f32::from(index),
            end_adjustment,
        }
    }

    /** 根据拖动状态返回用于显示的档位。 */
    fn preview(fraction: f32, segments: u8) -> Self {
        Self {
            step: f32::from(segments) * fraction,
            end_adjustment: 1.0 - 2.0 * fraction,
        }
    }

    /** 计算两个档位之间的连续显示位置。 */
    fn interpolate(self, target: Self, progress: f32) -> Self {
        Self {
            step: ore_ui::interpolate(self.step, target.step, progress),
            end_adjustment: ore_ui::interpolate(
                self.end_adjustment,
                target.end_adjustment,
                progress,
            ),
        }
    }
}

/** 轨道与滑块的可用运动范围。 */
struct SliderTrack {
    /** 映射前的逻辑边界。 */
    bounds: Bounds,
    /** 轨道内可填充的区域。 */
    inside: Bounds,
    /** 滑块的逻辑宽度。 */
    thumb_width: f32,
    /** 滑块的逻辑高度。 */
    thumb_height: f32,
    /** 分段滑块的档位间距。 */
    dividers: Option<Dividers>,
}

impl SliderTrack {
    /** 从可用区域与配置计算滑块行程。 */
    fn new(bounds: Bounds, props: &MinecraftSlider) -> Self {
        let segments = props.segments;
        let margin = TRACK_MARGIN.min(bounds.width * 0.25);
        let thumb_height = props.thumb_size.1.min(bounds.height);
        let thumb_width = props.thumb_size.0.min((bounds.width - 2.0 * margin) * 0.5);
        let track_height = props.track_height.min(bounds.height);
        let bounds = Bounds {
            x: bounds.x + margin,
            y: bounds.y + (bounds.height - track_height) * 0.5,
            width: bounds.width - 2.0 * margin,
            height: track_height,
        };
        let inside = inset(bounds, 2.0);
        let dividers = segments
            .filter(|&count| count > 1 && inside.width > 0.0)
            .map(|count| {
                let segments = f32::from(count);
                let width = 2.0_f32.min(inside.width);
                /* 轨道过窄时在滑块可移动范围内均分，避免首档退到端点以外。 */
                let dense = (inside.width + width) / segments < thumb_width * 0.5;
                let inset = if dense {
                    (thumb_width * 0.5 - 2.0 + width * 0.5).max(0.0)
                } else {
                    0.0
                };
                Dividers {
                    count,
                    origin: inside.x - width * 0.5 + inset,
                    stride: (inside.width + width - 2.0 * inset) / segments,
                    width,
                }
            });
        Self {
            bounds,
            inside,
            thumb_width,
            thumb_height,
            dividers,
        }
    }

    /** 返回滑块中心在两端之间的可移动距离。 */
    fn travel(&self) -> f32 {
        self.bounds.width - self.thumb_width
    }

    /** 根据中心位置确定滑块矩形。 */
    fn thumb_bounds(&self, center: f32) -> Bounds {
        /* 绘制、悬停和抓取共用同一滑块矩形。 */
        Bounds {
            x: center - self.thumb_width * 0.5,
            y: self.bounds.y + (self.bounds.height - self.thumb_height) * 0.5,
            width: self.thumb_width,
            height: self.thumb_height,
        }
    }

    /** 从归一化进度计算连续轨道中心。 */
    fn linear_center(&self, fraction: f32) -> f32 {
        self.bounds.x + self.thumb_width * 0.5 + self.travel() * fraction
    }

    /** 将轨道坐标换算为受限的进度比例。 */
    fn fraction_at(&self, x: f32) -> f32 {
        ((x - self.linear_center(0.0)) / self.travel()).clamp(0.0, 1.0)
    }

    /** 依据轨道位置选择最接近的合法值。 */
    fn nearest_stop(&self, x: f32, segments: u8) -> u8 {
        let Some(dividers) = &self.dividers else {
            return (self.fraction_at(x) * f32::from(segments)).round() as u8;
        };
        let interior = dividers.nearest(x);
        [
            (0, self.linear_center(0.0)),
            (interior, dividers.center(f32::from(interior))),
            (segments, self.linear_center(1.0)),
        ]
        .into_iter()
        .min_by(|&(_, a), &(_, b)| (x - a).abs().total_cmp(&(x - b).abs()))
        .map_or(0, |(index, _)| index)
    }

    /** 按分段数量建立离散档位几何。 */
    fn step_geometry(&self, position: StepPosition, segments: u8, offset_x: f32) -> (f32, f32) {
        let (center, fill_end) = if let Some(dividers) = &self.dividers {
            /* 两个偏移随轨道宽度换算，窗口缩放时动画仍保持连续。 */
            let divider_center = dividers.center(position.step);
            let end_inset = self.linear_center(0.0) - dividers.origin;
            let thumb_center = divider_center + position.end_adjustment * end_inset;
            let fill_end =
                divider_center + position.end_adjustment * (self.inside.x - dividers.origin);
            (thumb_center, fill_end)
        } else {
            let fraction = position.step / f32::from(segments);
            (
                self.linear_center(fraction),
                self.inside.x + self.inside.width * fraction,
            )
        };
        /* 回摆只移动滑钮，进度保持在目标档位，滑钮也不会超出轨道。 */
        (
            (center + offset_x).clamp(self.linear_center(0.0), self.linear_center(1.0)),
            fill_end,
        )
    }
}

/* 拖动方向和停靠动画 */

/** 滑钮回摆允许的最大偏移。 */
const MAX_SWAY: f32 = 4.0;

/** 平滑插值滑钮的移动进度。 */
fn smooth_step(progress: f32) -> f32 {
    progress * progress * (3.0 - 2.0 * progress)
}

/** 区分连续移动和档位吸附时的过渡曲线。 */
enum SlideCurve {
    /** 在两个位置之间按时间比例推进。 */
    Linear,
    /** 吸附到档位并在边界内回摆。 */
    Snap {
        /** 吸附期间的附加摆动量。 */
        sway: f32,
    },
}

impl SlideCurve {
    /** 依据当前曲线将时间比例映射到位移比例。 */
    fn sample(&self, slide: &Slide, elapsed: u64) -> Option<(StepPosition, f32)> {
        match *self {
            Self::Linear if elapsed < SLIDE_MS => {
                let progress = ore_ui::animation_progress(elapsed, SLIDE_MS);
                Some((
                    slide.from.interpolate(slide.target, progress),
                    ore_ui::interpolate(slide.from_offset_x, 0.0, progress),
                ))
            }
            Self::Snap { .. } if elapsed < SLIDE_MS => {
                /* 吸附结束时速度降到零，与回摆的起点平滑衔接。 */
                let progress = smooth_step(ore_ui::animation_progress(elapsed, SLIDE_MS));
                Some((slide.from.interpolate(slide.target, progress), 0.0))
            }
            Self::Snap { sway } if sway != 0.0 && elapsed < SLIDE_MS + SWAY_MS => {
                /* 只回摆一次，并让起步和收尾的速度都降到零。 */
                let progress = ore_ui::animation_progress(elapsed - SLIDE_MS, SWAY_MS);
                let phase = std::f32::consts::TAU * smooth_step(progress);
                let offset = sway * phase.sin() * (1.0 - progress);
                Some((slide.target, offset))
            }
            _ => None,
        }
    }
}

/** 记录滑块过渡的起点、目标和时间。 */
struct Slide {
    /** 当前已显示的位置。 */
    displayed: StepPosition,
    /** 过渡开始时的位置。 */
    from: StepPosition,
    /** 需要到达的目标位置。 */
    target: StepPosition,
    /** 水平方向的附加位移。 */
    offset_x: f32,
    /** 过渡起点相对目标的水平偏移。 */
    from_offset_x: f32,
    /** 记录开始时刻的毫秒时间戳。 */
    started_at: u64,
    /** 当前位置过渡所用的曲线。 */
    curve: SlideCurve,
    /** 是否还需推进过渡。 */
    running: bool,
}

impl Slide {
    /** 对当前时刻的滑块位置采样。 */
    fn at(target: StepPosition, now: u64) -> Self {
        Self {
            displayed: target,
            from: target,
            target,
            offset_x: 0.0,
            from_offset_x: 0.0,
            started_at: now,
            curve: SlideCurve::Linear,
            running: false,
        }
    }

    /** 松手后从预览位置启动吸附到目标档位的过渡。 */
    fn settle(from: StepPosition, target: StepPosition, sway: f32, now: u64) -> Self {
        Self {
            displayed: from,
            from,
            target,
            offset_x: 0.0,
            from_offset_x: 0.0,
            started_at: now,
            curve: SlideCurve::Snap { sway },
            running: from != target || sway != 0.0,
        }
    }

    /** 按单调时钟推进当前动画并报告是否需要后续帧。 */
    fn advance(&mut self, target: StepPosition, now: u64, scale: f32) -> bool {
        if self.running {
            let elapsed = (now.saturating_sub(self.started_at) as f64 / f64::from(scale)) as u64;
            if let Some((position, offset_x)) = self.curve.sample(self, elapsed) {
                self.displayed = position;
                self.offset_x = offset_x;
            } else {
                self.displayed = self.target;
                self.offset_x = 0.0;
                self.running = false;
            }
        }
        if self.target != target {
            self.from = self.displayed;
            self.target = target;
            self.from_offset_x = self.offset_x;
            self.started_at = now;
            self.curve = SlideCurve::Linear;
            self.running = self.from != self.target || self.from_offset_x != 0.0;
        }
        self.running
    }
}

/** 用户拖动时显示的预览值。 */
struct DragPreview {
    /** 按下点到滑块参考位置的距离。 */
    grab_offset: f32,
    /** 指针在有效行程内的归一化进度。 */
    fraction: f32,
    /** 此次拖动相对于轨道正向的移动方向。 */
    direction: f32,
}

impl DragPreview {
    /** 用拖动起点和原值初始化预览。 */
    fn new(grab_offset: f32, fraction: f32) -> Self {
        Self {
            grab_offset,
            fraction,
            direction: 0.0,
        }
    }

    /** 更新拖动时显示的位置。 */
    fn move_to(&mut self, fraction: f32) -> bool {
        if self.fraction == fraction {
            return false;
        }
        self.direction = (fraction - self.fraction).signum();
        self.fraction = fraction;
        true
    }
}
