/*! 开关的声明、滑块绘制和横向回摆。 */

use std::{cell::RefCell, rc::Rc};

use minecraftui_runtime::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets,
    SemanticRole, Signal, Sound, ValueChange, VisualState,
};

use crate::forms::choice::{ChoiceLabel, MinecraftControlLabelPosition};
use crate::ore_ui::{
    self, Bevel, DISABLED_EDGE, DISABLED_FACE, DISABLED_SHADOW, DISABLED_TEXT, SLIDE_MS, SWAY_MS,
    inset, label, rect,
};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};
use crate::{Color, FrameMode, minecraft_icon::paint_named_icon};

/** Ore UI 默认开关几何。静止时两侧各预留 2 像素给回摆动画。 */
const TRACK_WIDTH: f32 = 62.;
/** 开关轨道的高度。 */
const TRACK_HEIGHT: f32 = 28.;
/** 开关滑钮的边长。 */
const THUMB_SIZE: f32 = 32.;
/** 滑钮回摆时的额外空间。 */
const SWAY_SPACE: f32 = 2.;
/** 开关文字左侧的默认内边距。 */
const TEXT_INSET_LEFT: f32 = 11.;
/** 开关文字右侧的默认内边距。 */
const TEXT_INSET_RIGHT: f32 = 9.;

/** 使用 Ore UI 轨道与滑块的布尔开关，可以单独交互或跟随组合行展示。 */
pub struct MinecraftSwitch {
    /** 外框的绘制规则。 */
    frame: FrameMode,
    /** 标签相对指示器的位置。 */
    label_position: MinecraftControlLabelPosition,
    /** 标签与指示器的间距。 */
    label_gap: f32,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<Color>,
    /** 选中状态下展示的图标。 */
    checked_icon: Option<String>,
    /** 未选中状态下展示的图标。 */
    unchecked_icon: Option<String>,
    /** 首次挂载时使用的初始值。 */
    initial: bool,
    /** 由外部提供的受控值。 */
    controlled: Option<Binding<bool>>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 是否阻止用户改写当前值。 */
    readonly: Binding<bool>,
    /** 展示给用户的标签。 */
    label: Binding<String>,
    /** 替换默认文字的自定义标签。 */
    label_content: Option<crate::NodeContent>,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 与外部共享的可写开关状态。 */
    value: Option<Signal<bool>>,
    /** 值变化时接收旧值、新值与输入来源的回调。 */
    on_change: Option<crate::ChangeHandler<bool>>,
}

/** 开关的当前选中状态、主题和输入配置。 */
struct SwitchState {
    /** 未提供外部绑定时保存的本地值。 */
    local: Signal<bool>,
    /** 在相邻帧之间保留的运动状态。 */
    motion: Rc<RefCell<SwitchMotion>>,
}

/** 处理开关滑块的过渡与反向移动。 */
struct SwitchMotion {
    /** 当前显示位置。 */
    position: f32,
    /** 水平方向的附加位移。 */
    offset_x: f32,
    /** 滑块当前的过渡状态。 */
    slide: Option<Slide>,
}

/** 记录滑块过渡的起点、目标和时间。 */
struct Slide {
    /** 过渡开始时的位置。 */
    from: f32,
    /** 反向过渡开始时保留的偏移。 */
    from_offset: f32,
    /** 动画的目标位置。 */
    to: f32,
    /** 记录开始时刻的毫秒时间戳。 */
    started_at: u64,
}

impl MinecraftSwitch {
    /** 使用可绑定的标签创建开关。 */
    pub fn new(label: impl Into<Binding<String>>) -> Self {
        Self {
            frame: FrameMode::Auto,
            label_position: MinecraftControlLabelPosition::Start,
            label_gap: 6.0,
            color: None,
            checked_icon: None,
            unchecked_icon: None,
            initial: false,
            controlled: None,
            disabled: false.into(),
            readonly: false.into(),
            label: label.into(),
            label_content: None,
            font_size: 17.0,
            value: None,
            on_change: None,
        }
    }

    /** 设置显示文案，可传入响应式绑定。 */
    pub fn text(mut self, label: impl Into<Binding<String>>) -> Self {
        self.label = label.into();
        self
    }
    /** 用自定义内容替换默认标签，保留原控件的交互逻辑。 */
    pub fn label_content(
        mut self,
        slot: impl Fn() -> Vec<minecraftui_runtime::Node> + 'static,
    ) -> Self {
        self.label_content = Some(Rc::new(slot));
        self
    }

    /** 设置行内部可以隐藏面框，开关本身的图标和动画仍由控件绘制。 */
    pub fn frame(mut self, frame: impl Into<FrameMode>) -> Self {
        self.frame = frame.into();
        self
    }

    /** 指定标签显示在指示器的哪一侧。 */
    pub fn label_position(mut self, position: MinecraftControlLabelPosition) -> Self {
        self.label_position = position;
        self
    }
    /** 设置标签与指示器之间的逻辑间距。 */
    pub fn label_gap(mut self, gap: f32) -> Self {
        if gap.is_finite() && gap >= 0.0 {
            self.label_gap = gap;
        }
        self
    }
    /** 覆盖开关开启时的轨道配色。 */
    pub fn color(mut self, color: impl Into<Color>) -> Self {
        self.color = Some(color.into());
        self
    }
    /** 替换轨道左半边的开启标记，滑块移至右侧时可见。 */
    pub fn checked_icon(mut self, name: impl Into<String>) -> Self {
        self.checked_icon = Some(name.into());
        self
    }
    /** 替换轨道右半边的关闭标记，滑块移至左侧时可见。 */
    pub fn unchecked_icon(mut self, name: impl Into<String>) -> Self {
        self.unchecked_icon = Some(name.into());
        self
    }
    /** 指定非受控实例首次挂载时是否选中。 */
    pub fn default_checked(mut self, initial: bool) -> Self {
        self.initial = initial;
        self.value = None;
        self.controlled = None;
        self
    }
    /** 从外部读取选中状态，用户提出的更改交由 on_change 处理。 */
    pub fn checked(mut self, checked: impl Into<Binding<bool>>) -> Self {
        self.controlled = Some(checked.into());
        self.value = None;
        self
    }

    /** 设置文本的逻辑字号，最终字号还受字体缩放影响。 */
    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /** 只读时保留开关的显示状态，并阻止激活翻转。 */
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.readonly = readonly.into();
        self
    }

    /** 双向绑定选中状态，可直接传入信号引用。 */
    pub fn bind_checked(mut self, value: impl Into<Signal<bool>>) -> Self {
        self.value = Some(value.into());
        self.controlled = None;
        self
    }

    /** 先写入绑定值，再通知应用开关已改变。 */
    pub fn on_change(mut self, callback: impl FnMut(ValueChange<bool>) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

impl Component for MinecraftSwitch {
    /** 将开关的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let mounted = context.state(|| {
            let value = self.controlled.as_ref().map_or_else(
                || self.value.as_ref().map_or(self.initial, Signal::peek),
                Binding::get,
            );
            SwitchState {
                local: Signal::new(self.initial),
                motion: Rc::new(RefCell::new(SwitchMotion {
                    position: f32::from(u8::from(value)),
                    offset_x: 0.0,
                    slide: None,
                })),
            }
        });
        let writable = self.value.clone().unwrap_or_else(|| mounted.local.clone());
        let controlled = self.controlled.is_some();
        let value = self
            .controlled
            .clone()
            .unwrap_or_else(|| Binding::from(&writable));
        let motion = mounted.motion.clone();
        let callback = self.on_change.clone();
        let changed_value = value.clone();
        let selected = value.clone();
        let disabled = crate::minecraft_form_field::field_disabled(context, &self.disabled);
        let readonly = self.readonly.clone();
        let settings = context.interaction_settings();
        let scale = if settings.animations_enabled {
            settings.animation_scale
        } else {
            0.0
        };
        if scale <= 0.0 {
            motion
                .borrow_mut()
                .advance(f32::from(u8::from(value.get())), true, 0, 1.0);
        }
        let element = Element::new(SwitchPaint {
            has_label_content: self.label_content.is_some(),
            theme: context.inherited::<MinecraftTheme>(),
            frame: self.frame.resolve(
                context
                    .inherited::<crate::design::frame::NestedContent>()
                    .is_none(),
            ),
            label_position: self.label_position,
            label_gap: self.label_gap,
            color: self.color,
            checked_icon: self.checked_icon.clone(),
            unchecked_icon: self.unchecked_icon.clone(),
            disabled: disabled.clone(),
            label: if self.label_content.is_some() {
                String::new().into()
            } else {
                self.label.clone()
            },
            font_size: context.font_size(self.font_size),
            value: value.clone(),
            motion: motion.clone(),
        })
        .track_pointer()
        .with_accessibility_label(self.label.clone())
        .with_accessibility_checked(Binding::from_reader(move || Some(selected.get())))
        .with_activation(Activation::new(
            SemanticRole::Switch,
            disabled.clone(),
            move |source| {
                if readonly.get() {
                    return None;
                }
                let old_value = changed_value.get();
                let new_value = !old_value;
                if !controlled {
                    writable.set(new_value);
                }
                if let Some(callback) = &callback {
                    (callback.borrow_mut())(ValueChange {
                        old_value,
                        new_value,
                        source,
                    });
                }
                Some(Sound::Click)
            },
        ))
        .with_animation(move |now| {
            let target = f32::from(u8::from(value.get()));
            motion
                .borrow_mut()
                .advance(target, disabled.get() || scale <= 0.0, now, scale)
        });
        ChoiceLabel {
            position: self.label_position,
            gap: self.label_gap,
            size: 64.0,
        }
        .attach(element, self.label_content.as_ref(), false)
    }
}

/** 依据开关状态绘制轨道、状态标记和滑块。 */
struct SwitchPaint {
    /** 是否存在自定义标签。 */
    has_label_content: bool,
    /** 当前子树继承的主题颜色。 */
    theme: Option<Rc<MinecraftTheme>>,
    /** 当前是否绘制外框。 */
    frame: bool,
    /** 标签相对指示器的位置。 */
    label_position: MinecraftControlLabelPosition,
    /** 标签与指示器的间距。 */
    label_gap: f32,
    /** 前景或表面的颜色覆盖值。 */
    color: Option<Color>,
    /** 选中状态下展示的图标。 */
    checked_icon: Option<String>,
    /** 未选中状态下展示的图标。 */
    unchecked_icon: Option<String>,
    /** 禁用条件，生效时拦截控件操作。 */
    disabled: Binding<bool>,
    /** 展示给用户的标签。 */
    label: Binding<String>,
    /** 文字的逻辑字号。 */
    font_size: f32,
    /** 绘制状态标记时使用的选中值。 */
    value: Binding<bool>,
    /** 在相邻帧之间保留的运动状态。 */
    motion: Rc<RefCell<SwitchMotion>>,
}

impl SwitchPaint {
    /** 空标签的开关作为独立指示器使用，无需为文字保留左右留白。 */
    fn indicator_only(&self) -> bool {
        !self.has_label_content && self.label.get().is_empty()
    }

    /** 绘制控件表面和前景内容。 */
    fn paint_body(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let face = inset(bounds, 2.0);
        if face.width < 8.0 {
            return;
        }
        let disabled = self.disabled.get();
        let theme = self.theme.as_deref().unwrap_or(&ORE_COLORS);
        if self.frame {
            ore_ui::paint_panel(out, face, theme);
        }
        let indicator = self.indicator_only();
        let content = if indicator {
            /* 组合行已经有内边距。显式传入的 padding 仍由控件严格遵循。 */
            padding
                .unwrap_or_default()
                .apply(if self.frame { face } else { bounds })
        } else {
            padding
                .unwrap_or_else(|| Insets::new(TEXT_INSET_LEFT, 0., TEXT_INSET_RIGHT, 0.))
                .apply(face)
        };
        let scale = (content.width / TRACK_WIDTH)
            .min(content.height / (THUMB_SIZE * 2. - TRACK_HEIGHT))
            .min(1.);
        let track_width = TRACK_WIDTH * scale;
        let track_height = TRACK_HEIGHT * scale;
        let track = Bounds {
            x: if indicator {
                content.x + (content.width - track_width) * 0.5
            } else if self.label_position == MinecraftControlLabelPosition::Start {
                content.x + content.width - track_width
            } else {
                content.x
            },
            y: content.y + (content.height - track_height) * 0.5,
            width: track_width,
            height: track_height,
        };
        if track.width >= 20.0 && track.height >= 8.0 {
            self.paint_track(track, scale, disabled, state, out);
        }
        if indicator {
            return;
        }
        label(
            out,
            &self.label.get(),
            Bounds {
                x: if self.label_position == MinecraftControlLabelPosition::Start {
                    content.x
                } else {
                    content.x + track_width + self.label_gap
                },
                width: (content.width - track_width - self.label_gap).max(0.0),
                ..content
            },
            self.font_size,
            if disabled {
                DISABLED_SHADOW
            } else {
                theme.text
            },
            false,
        );
    }

    /** 绘制轨道背景、已填充区域和当前位置。 */
    fn paint_track(
        &self,
        track: Bounds,
        scale: f32,
        disabled: bool,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        let theme = self.theme.as_deref().unwrap_or(&ORE_COLORS);
        if disabled {
            ore_ui::paint_framed(
                out,
                track,
                Bevel::flat(DISABLED_FACE),
                DISABLED_EDGE,
                (0.0, 0),
            );
        } else {
            ore_ui::paint_framed(
                out,
                track,
                Bevel::highlighted(theme.track, 20, 10),
                theme.border,
                (0.0, 0),
            );
            let inside = inset(track, 2.0);
            ore_ui::paint_matrix(
                out,
                Bounds {
                    width: inside.width * 0.5,
                    ..inside
                },
                Bevel::highlighted(
                    self.color.map_or(theme.track_fill, |c| c.resolve(theme)),
                    20,
                    10,
                ),
            );
        }
        if scale >= 0.5 {
            paint_marks(
                out,
                track,
                disabled,
                theme,
                self.checked_icon.as_deref(),
                self.unchecked_icon.as_deref(),
            );
        }
        /* 滑块向上高出轨道，底边仍与轨道对齐。 */
        let bottom = track.y + track.height;
        let thumb_size = THUMB_SIZE * scale;
        let (position, horizontal_offset) = if disabled {
            (f32::from(u8::from(self.value.get())), 0.0)
        } else {
            let motion = self.motion.borrow();
            (motion.position, motion.offset_x)
        };
        let handle = Bounds {
            x: track.x + (track.width - thumb_size) * position + horizontal_offset * scale,
            y: bottom - thumb_size,
            width: thumb_size,
            height: thumb_size,
        };
        if disabled {
            ore_ui::paint_framed(
                out,
                handle,
                Bevel::flat(DISABLED_FACE),
                DISABLED_EDGE,
                (4.0, DISABLED_SHADOW),
            );
        } else {
            /* 只让当前指针下的滑钮变色，轨道与标签不继承整行的交互状态。 */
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
}

/** 在滑钮下方的固定轨道上绘制开关状态标记。 */
fn paint_marks(
    out: &mut Vec<Command>,
    track: Bounds,
    disabled: bool,
    theme: &MinecraftTheme,
    checked_icon: Option<&str>,
    unchecked_icon: Option<&str>,
) {
    /* 两个标记始终固定在轨道上，随后绘制的滑块自然遮住其中一侧。 */
    let left = Bounds {
        width: track.width * 0.5,
        ..track
    };
    let right = Bounds {
        x: left.x + left.width,
        ..left
    };
    let scale = track.width / TRACK_WIDTH;
    let size = 16. * scale;
    let center_y = track.y + track.height * 0.5;
    let ink = if disabled { DISABLED_TEXT } else { theme.text };
    if !checked_icon.is_some_and(|name| paint_named_icon(name, size, ink, left, out)) {
        rect(
            out,
            track.x + track.width * 0.25 - scale,
            center_y - 6.0 * scale,
            2. * scale,
            12. * scale,
            ink,
        );
    }
    let center_x = track.x + track.width * 0.75;
    let edge = if disabled {
        DISABLED_TEXT
    } else {
        theme.border
    };
    if unchecked_icon.is_some_and(|name| paint_named_icon(name, size, edge, right, out)) {
        return;
    }
    ore_ui::paint_cells(
        out,
        [
            center_x - 6.0 * scale,
            center_x - 4.0 * scale,
            center_x + 4.0 * scale,
            center_x + 6.0 * scale,
        ],
        [
            center_y - 6.0 * scale,
            center_y - 4.0 * scale,
            center_y + 4.0 * scale,
            center_y + 6.0 * scale,
        ],
        [[0, edge, 0], [edge, 0, edge], [0, edge, 0]],
    );
}

impl SwitchMotion {
    /** 按单调时钟推进当前动画并报告是否需要后续帧。 */
    fn advance(&mut self, target: f32, disabled: bool, now_ms: u64, scale: f32) -> bool {
        if disabled {
            self.position = target;
            self.offset_x = 0.0;
            self.slide = None;
            return false;
        }
        if target != self.slide.as_ref().map_or(self.position, |slide| slide.to) {
            /* 动画中再次切换时，从当前的位移和回弹位置继续。 */
            self.slide = Some(Slide {
                from: self.position,
                from_offset: self.offset_x,
                to: target,
                started_at: now_ms,
            });
        }
        let Some(slide) = &self.slide else {
            return false;
        };
        let elapsed = (now_ms.saturating_sub(slide.started_at) as f64 / f64::from(scale)) as u64;
        if elapsed >= SLIDE_MS + SWAY_MS {
            self.position = slide.to;
            self.offset_x = 0.0;
            self.slide = None;
            return false;
        }
        if elapsed < SLIDE_MS {
            let remaining = 1.0 - ore_ui::animation_progress(elapsed, SLIDE_MS);
            let eased = 1.0 - remaining.powi(3);
            self.position = ore_ui::interpolate(slide.from, slide.to, eased);
            self.offset_x = slide.from_offset * (1.0 - eased);
        } else {
            self.position = slide.to;
            let progress = ore_ui::animation_progress(elapsed - SLIDE_MS, SWAY_MS);
            let direction = if slide.to == 1.0 { 1.0 } else { -1.0 };
            self.offset_x = direction
                * SWAY_SPACE
                * (std::f32::consts::TAU * progress).sin()
                * (1.0 - progress).sqrt();
        }
        true
    }
}

impl ElementExt for SwitchPaint {
    /** 自动宽度只预留轨道和回摆空间。带文字时继续使用父级分配的空间。 */
    fn intrinsic_width(&self) -> Option<f32> {
        self.indicator_only()
            .then_some(TRACK_WIDTH + 2. * SWAY_SPACE + if self.frame { 4. } else { 0. })
    }

    /** 按外框设置和标签尺寸确定开关高度。 */
    fn height(&self) -> f32 {
        (if self.frame { 58.0_f32 } else { 40.0 }).max(self.font_size + 8.0)
    }

    /** 绘制开关轨道、固定标记和滑动中的滑钮。 */
    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        self.paint_body(bounds, padding, state, out);
    }
}
