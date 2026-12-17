//! 连续与分段滑块，包括绘制、轨道几何和停靠动效。

use std::{cell::RefCell, ops::RangeInclusive, rc::Rc};

use minecraftui_core::{
    Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, InputSource,
    Insets, Key, Pointer, RangeInput, Signal, Sound, ValueChange, VisualState,
};

use crate::ore_ui::{self, Bevel, DISABLED_EDGE, SLIDE_MS, SWAY_MS, inset, rect};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};

const DISABLED_RAIL: u32 = 0xffcfd0d4;
const DISABLED_THUMB_SHADOW: u32 = 0xffb0b1b5;

type CommitHandler = Rc<RefCell<dyn FnMut(ValueChange<u8>)>>;

#[derive(Clone)]
pub struct MinecraftSlider {
    disabled: Binding<bool>,
    readonly: Binding<bool>,
    vertical: bool,
    frame: bool,
    color: Option<u32>,
    min: u8,
    max: u8,
    segments: Option<u8>,
    value: Option<Signal<u8>>,
    initial: u8,
    on_commit: Option<CommitHandler>,
}

struct SliderState {
    theme: Option<Rc<MinecraftTheme>>,
    props: MinecraftSlider,
    local_value: u8,
    continuous_start: Option<u8>,
    slide: Option<Slide>,
    drag: Option<DragPreview>,
    pointer_sound: Option<Sound>,
}

impl MinecraftSlider {
    pub fn new(range: RangeInclusive<u8>) -> Self {
        let min = (*range.start()).min(*range.end());
        let max = (*range.start()).max(*range.end());
        Self {
            disabled: false.into(),
            readonly: false.into(),
            vertical: false,
            frame: true,
            color: None,
            min,
            max,
            segments: None,
            value: None,
            initial: min,
            on_commit: None,
        }
    }

    pub fn bind_value(mut self, value: Signal<u8>) -> Self {
        self.value = Some(value);
        self
    }

    pub fn range(mut self, range: RangeInclusive<u8>) -> Self {
        self.min = (*range.start()).min(*range.end());
        self.max = (*range.start()).max(*range.end());
        let count = self.segments.unwrap_or(0);
        self.segments(count)
    }

    /// 将值域分成等长区间，松手时吸附到最近的档位。区间数为零时使用连续轨道。
    pub fn segments(mut self, count: u8) -> Self {
        let count = count.min(self.max - self.min);
        self.segments = (count > 0).then_some(count);
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// 只读时显示当前值，保持正常配色且禁止用户修改。
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.readonly = readonly.into();
        self
    }

    /// 轨道竖直显示，最低值位于底部。
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    /// 嵌入设置项时可只画轨道和滑块，沿用父级背景。
    pub fn frame(mut self, frame: bool) -> Self {
        self.frame = frame;
        self
    }

    /// 设置填充段颜色，保留轨道的矩阵边缘。
    pub fn color(mut self, color: u32) -> Self {
        self.color = Some(color);
        self
    }

    /// 指针手势或键盘调节改变值后，通知应用本次提交的结果。
    pub fn on_commit(mut self, callback: impl FnMut(ValueChange<u8>) + 'static) -> Self {
        self.on_commit = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

impl Component for MinecraftSlider {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let state = cx
            .state(|| {
                Rc::new(RefCell::new(SliderState {
                    theme: None,
                    props: self.clone(),
                    local_value: self.initial,
                    continuous_start: None,
                    slide: None,
                    drag: None,
                    pointer_sound: None,
                }))
            })
            .clone();
        state.borrow_mut().update(self);
        state.borrow_mut().theme = cx.inherited::<MinecraftTheme>();
        let drag = state.clone();
        let keyboard = state.clone();
        let reading = state.clone();
        let paint = SliderPaint(state.clone());
        Element::new(paint)
            .with_accessibility_label(Binding::from_reader(move || {
                let slider = reading.borrow();
                let value = slider.current();
                format!("{value} ({}–{})", slider.props.min, slider.props.max)
            }))
            .track_pointer()
            .with_range_input(RangeInput::new(
                self.disabled.clone(),
                self.min < self.max,
                move |bounds, pointer, now| {
                    let mut slider = drag.borrow_mut();
                    let (bounds, pointer) = if slider.props.vertical {
                        let axis = VerticalAxis::new(bounds);
                        (axis.bounds(), axis.pointer(pointer))
                    } else {
                        (bounds, pointer)
                    };
                    let changed = slider.adjust_pointer(bounds, pointer, now);
                    (changed, slider.pointer_sound.take())
                },
                move |key| keyboard.borrow_mut().adjust(key),
                Some(Sound::Click),
            ))
            .with_animation(move |now| state.borrow_mut().advance(now))
    }
}

struct SliderPaint(Rc<RefCell<SliderState>>);

impl ElementExt for SliderPaint {
    fn height(&self) -> f32 {
        if self.0.borrow().props.vertical {
            180.0
        } else {
            58.0
        }
    }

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
            // 输入坐标做逆旋转，两个方向复用同一个轨道及档位算法。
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

struct VerticalAxis {
    center: (f32, f32),
    length: f32,
    thickness: f32,
}

impl VerticalAxis {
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

    fn bounds(&self) -> Bounds {
        let (x, y) = self.center;
        Bounds {
            x: x - self.length * 0.5,
            y: y - self.thickness * 0.5,
            width: self.length,
            height: self.thickness,
        }
    }

    fn point(&self, x: f32, y: f32) -> (f32, f32) {
        let (cx, cy) = self.center;
        (cx - (y - cy), cy + (x - cx))
    }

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
    fn update(&mut self, next: &MinecraftSlider) {
        let same_source = match (&self.props.value, &next.value) {
            (Some(current), Some(next)) => current.same_source(next),
            (None, None) => true,
            _ => false,
        };
        let previous = &self.props;
        if !same_source
            || (
                previous.min,
                previous.max,
                previous.segments,
                previous.vertical,
            ) != (next.min, next.max, next.segments, next.vertical)
        {
            // 新的值源或分段几何会让旧拖动轨迹失效。
            self.continuous_start = None;
            self.slide = None;
            self.drag = None;
            self.pointer_sound = None;
        }
        if next.value.is_none() {
            self.local_value = previous
                .value
                .as_ref()
                .map_or(self.local_value, Signal::peek)
                .clamp(next.min, next.max);
        }
        self.props = next.clone();
    }

    fn current(&self) -> u8 {
        let value = self.raw_value().clamp(self.props.min, self.props.max);
        match self.props.segments {
            Some(segments) => self.stop(self.step_for(value, segments), segments),
            None => value,
        }
    }

    fn raw_value(&self) -> u8 {
        self.props
            .value
            .as_ref()
            .map_or(self.local_value, Signal::get)
    }

    fn set(&mut self, next: u8) -> bool {
        let changed = self.current() != next;
        if let Some(value) = &self.props.value {
            value.set(next);
        } else {
            self.local_value = next;
        }
        changed
    }

    fn notify_commit(&mut self, old_value: u8, new_value: u8, source: InputSource) {
        if old_value != new_value {
            if let Some(callback) = &self.props.on_commit {
                (callback.borrow_mut())(ValueChange {
                    old_value,
                    new_value,
                    source,
                });
            }
        }
    }

    fn adjust_continuous_pointer(&mut self, bounds: Bounds, pointer: Pointer, x: f32) -> bool {
        // 连续滑块实时写值，提交事件汇总整个手势的变化。
        if matches!(pointer, Pointer::Down { .. }) {
            self.continuous_start = Some(self.current());
        }
        let Some(start) = self.continuous_start else {
            return false;
        };
        let track = SliderTrack::new(bounds, None);
        let changed = if x.is_finite() && track.travel() > 0.0 {
            let next = self.props.min
                + (track.fraction_at(x) * f32::from(self.props.max - self.props.min)).round() as u8;
            self.set(next)
        } else {
            false
        };
        if matches!(pointer, Pointer::Up { .. }) {
            self.continuous_start = None;
            self.commit_pointer(start, self.current());
        }
        changed
    }

    fn commit_pointer(&mut self, old_value: u8, new_value: u8) {
        if old_value != new_value {
            // 交互入口已经检查禁用，应用的值监听器即使禁用本控件也不会取消本次提示。
            self.pointer_sound = Some(Sound::Click);
        }
        self.notify_commit(old_value, new_value, InputSource::Pointer);
    }

    fn stop(&self, index: u8, segments: u8) -> u8 {
        let span = f32::from(self.props.max - self.props.min);
        self.props.min + (span * f32::from(index) / f32::from(segments)).round() as u8
    }

    fn step_for(&self, value: u8, segments: u8) -> u8 {
        let span = f32::from(self.props.max - self.props.min);
        (f32::from(value - self.props.min) * f32::from(segments) / span).round() as u8
    }

    fn target_position(&self, segments: u8) -> StepPosition {
        let value = self.raw_value().clamp(self.props.min, self.props.max);
        StepPosition::at(self.step_for(value, segments), segments)
    }

    fn displayed_position(&self, segments: u8) -> (StepPosition, f32) {
        if let Some(drag) = &self.drag {
            return (StepPosition::preview(drag.fraction, segments), 0.0);
        }
        self.slide.as_ref().map_or_else(
            || (self.target_position(segments), 0.0),
            |slide| (slide.displayed, slide.offset_x),
        )
    }

    fn cancel_drag(&mut self, segments: u8, now: u64) -> bool {
        let Some(drag) = self.drag.take() else {
            return false;
        };
        // 取消时只回到已提交的值，预览不会写入信号。
        self.slide = Some(Slide::settle(
            StepPosition::preview(drag.fraction, segments),
            self.target_position(segments),
            0.0,
            now,
        ));
        true
    }
    fn advance(&mut self, now_ms: u64) -> bool {
        if self.props.disabled.get() {
            self.drag = None;
            self.slide = None;
            self.continuous_start = None;
            return false;
        }
        if self.props.readonly.get() {
            self.drag = None;
            self.continuous_start = None;
        }
        let Some(segments) = self.props.segments else {
            return false;
        };
        if self.drag.is_some() {
            return false;
        }
        let target = self.target_position(segments);
        let slide = self.slide.get_or_insert_with(|| Slide::at(target, now_ms));
        slide.advance(target, now_ms)
    }

    fn paint_track(&self, b: Bounds, padding: Insets, state: VisualState, out: &mut Vec<Command>) {
        if b.width < 8.0 || b.height < 4.0 {
            return;
        }
        let disabled = self.props.disabled.get();
        let theme = self.theme.as_deref().unwrap_or(&ORE_COLORS);
        if self.props.frame {
            ore_ui::paint_panel(out, inset(b, 2.0), theme);
        }
        let content = padding.apply(b);
        if content.width < 8.0 || content.height < 4.0 {
            return;
        }
        let rail = SliderTrack::new(content, self.props.segments);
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
            let fraction = f32::from(value - self.props.min)
                / f32::from((self.props.max - self.props.min).max(1));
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
                Bevel::highlighted(self.props.color.unwrap_or(theme.track_fill), 40, 20)
            },
        );
        if let Some(dividers) = &rail.dividers {
            // 稠密档位仅抽稀可见刻度，吸附和键盘调值仍保留所有逻辑档位。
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
            // 用绘制的滑块矩形判定高亮，点击轨道仍然可以调整值。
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

    fn adjust_pointer(&mut self, bounds: Bounds, pointer: Pointer, now: u64) -> bool {
        self.pointer_sound = None;
        let x = match pointer {
            Pointer::Down { x, .. } | Pointer::Move { x, .. } | Pointer::Up { x, .. } => x,
            Pointer::Cancel => {
                self.continuous_start = None;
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
            if let Some(segments) = self.props.segments {
                return self.cancel_drag(segments, now);
            }
            return false;
        }
        let Some(segments) = self.props.segments else {
            return self.adjust_continuous_pointer(bounds, pointer, x);
        };
        let rail = SliderTrack::new(bounds, self.props.segments);
        if !x.is_finite() || rail.travel() <= 0.0 {
            return self.cancel_drag(segments, now);
        }
        if let Pointer::Down { y, .. } = pointer {
            let (position, offset_x) = self.displayed_position(segments);
            let center = rail.step_geometry(position, segments, offset_x).0;
            // 抓住滑块边缘时保留指针偏移，滑块不会突然跳向指针中心。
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
        // 分段滑块拖动期间只更新连续位置预览。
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
        // 先确定最近档位，再决定滑钮回摆的方向，回摆不影响提交值。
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
        self.set(new_value);
        self.slide = Some(Slide::settle(
            StepPosition::preview(fraction, segments),
            target,
            sway,
            now,
        ));
        self.commit_pointer(old_value, new_value);
        true
    }

    fn adjust(&mut self, key: Key) -> bool {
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
            let next_step = match key {
                Key::Left | Key::Down => current_step.saturating_sub(1),
                Key::Right | Key::Up => current_step.saturating_add(1).min(segments),
                Key::Home => 0,
                Key::End => segments,
                _ => return false,
            };
            self.stop(next_step, segments)
        } else {
            match key {
                Key::Left | Key::Down => current.saturating_sub(1).max(self.props.min),
                Key::Right | Key::Up => current.saturating_add(1).min(self.props.max),
                Key::Home => self.props.min,
                Key::End => self.props.max,
                _ => return false,
            }
        };
        let changed = self.set(next);
        self.notify_commit(current, next, InputSource::Keyboard);
        changed
    }
}

// 轨道尺寸、档位和绘制坐标

const TRACK_MARGIN: f32 = 10.0;
const TRACK_HEIGHT: f32 = 12.0;
const THUMB_SIZE: f32 = 32.0;

struct Dividers {
    count: u8,
    origin: f32,
    stride: f32,
    width: f32,
}

impl Dividers {
    fn center(&self, step: f32) -> f32 {
        self.origin + self.stride * step
    }

    fn nearest(&self, x: f32) -> u8 {
        let index = ((x - self.origin) / self.stride).round();
        (index as u8).clamp(1, self.count - 1)
    }
}

#[derive(Clone, Copy, PartialEq)]
struct StepPosition {
    step: f32,
    // 对端点应用偏移，确保滑块留在轨道内且填充全空或全满。
    end_adjustment: f32,
}

impl StepPosition {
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

    fn preview(fraction: f32, segments: u8) -> Self {
        Self {
            step: f32::from(segments) * fraction,
            end_adjustment: 1.0 - 2.0 * fraction,
        }
    }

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

struct SliderTrack {
    bounds: Bounds,
    inside: Bounds,
    thumb_width: f32,
    thumb_height: f32,
    dividers: Option<Dividers>,
}

impl SliderTrack {
    fn new(bounds: Bounds, segments: Option<u8>) -> Self {
        let margin = TRACK_MARGIN.min(bounds.width * 0.25);
        let thumb_height = THUMB_SIZE
            .min(bounds.height)
            .min((bounds.width - 2.0 * margin) * 0.5);
        let track_height = TRACK_HEIGHT.min(bounds.height);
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
                // 轨道过窄时在滑块可移动范围内均分，避免首档退到端点以外。
                let dense = (inside.width + width) / segments < thumb_height * 0.5;
                let inset = if dense {
                    (thumb_height * 0.5 - 2.0 + width * 0.5).max(0.0)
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
            thumb_width: thumb_height,
            thumb_height,
            dividers,
        }
    }

    fn travel(&self) -> f32 {
        self.bounds.width - self.thumb_width
    }

    fn thumb_bounds(&self, center: f32) -> Bounds {
        // 绘制、悬停和抓取共用同一滑块矩形。
        Bounds {
            x: center - self.thumb_width * 0.5,
            y: self.bounds.y + (self.bounds.height - self.thumb_height) * 0.5,
            width: self.thumb_width,
            height: self.thumb_height,
        }
    }

    fn linear_center(&self, fraction: f32) -> f32 {
        self.bounds.x + self.thumb_width * 0.5 + self.travel() * fraction
    }

    fn fraction_at(&self, x: f32) -> f32 {
        ((x - self.linear_center(0.0)) / self.travel()).clamp(0.0, 1.0)
    }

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

    fn step_geometry(&self, position: StepPosition, segments: u8, offset_x: f32) -> (f32, f32) {
        let (center, fill_end) = if let Some(dividers) = &self.dividers {
            // 两个偏移随轨道宽度换算，窗口缩放时动画仍保持连续。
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
        // 回摆只移动滑钮，进度保持在目标档位，滑钮也不会超出轨道。
        (
            (center + offset_x).clamp(self.linear_center(0.0), self.linear_center(1.0)),
            fill_end,
        )
    }
}

// 拖动方向和停靠动画

const MAX_SWAY: f32 = 4.0;

fn smooth_step(progress: f32) -> f32 {
    progress * progress * (3.0 - 2.0 * progress)
}

enum SlideCurve {
    Linear,
    Snap { sway: f32 },
}

impl SlideCurve {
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
                // 吸附结束时速度降到零，与回摆的起点平滑衔接。
                let progress = smooth_step(ore_ui::animation_progress(elapsed, SLIDE_MS));
                Some((slide.from.interpolate(slide.target, progress), 0.0))
            }
            Self::Snap { sway } if sway != 0.0 && elapsed < SLIDE_MS + SWAY_MS => {
                // 只回摆一次，并让起步和收尾的速度都降到零。
                let progress = ore_ui::animation_progress(elapsed - SLIDE_MS, SWAY_MS);
                let phase = std::f32::consts::TAU * smooth_step(progress);
                let offset = sway * phase.sin() * (1.0 - progress);
                Some((slide.target, offset))
            }
            _ => None,
        }
    }
}

struct Slide {
    displayed: StepPosition,
    from: StepPosition,
    target: StepPosition,
    offset_x: f32,
    from_offset_x: f32,
    started_at: u64,
    curve: SlideCurve,
    running: bool,
}

impl Slide {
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

    fn advance(&mut self, target: StepPosition, now: u64) -> bool {
        if self.running {
            let elapsed = now.saturating_sub(self.started_at);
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

struct DragPreview {
    grab_offset: f32,
    fraction: f32,
    direction: f32,
}

impl DragPreview {
    fn new(grab_offset: f32, fraction: f32) -> Self {
        Self {
            grab_offset,
            fraction,
            direction: 0.0,
        }
    }

    fn move_to(&mut self, fraction: f32) -> bool {
        if self.fraction == fraction {
            return false;
        }
        self.direction = (fraction - self.fraction).signum();
        self.fraction = fraction;
        true
    }
}
