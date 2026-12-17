//! 开关的声明、滑块绘制和横向回摆。

use std::{cell::RefCell, rc::Rc};

use minecraftui_core::{
    Activation, Binding, Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets,
    SemanticRole, Signal, Sound, ValueChange, VisualState,
};

use crate::ore_ui::{
    self, Bevel, DISABLED_EDGE, DISABLED_FACE, DISABLED_SHADOW, DISABLED_TEXT, SLIDE_MS, SWAY_MS,
    inset, label, rect,
};
use crate::oreui_theme::{MinecraftTheme, ORE_COLORS};

type ChangeHandler = Rc<RefCell<dyn FnMut(ValueChange<bool>)>>;

pub struct MinecraftSwitch {
    frame: bool,
    disabled: Binding<bool>,
    readonly: Binding<bool>,
    label: Binding<String>,
    font_size: f32,
    value: Option<Signal<bool>>,
    on_change: Option<ChangeHandler>,
}

struct SwitchState {
    local: Signal<bool>,
    motion: Rc<RefCell<SwitchMotion>>,
}

struct SwitchMotion {
    position: f32,
    offset_x: f32,
    slide: Option<Slide>,
}

struct Slide {
    from: f32,
    from_offset: f32,
    to: f32,
    started_at: u64,
}

impl MinecraftSwitch {
    pub fn new(label: impl Into<String>, value: Signal<bool>) -> Self {
        let label: String = label.into();
        Self::with_text(label).bind_checked(value)
    }

    pub fn with_text(label: impl Into<Binding<String>>) -> Self {
        Self {
            frame: true,
            disabled: false.into(),
            readonly: false.into(),
            label: label.into(),
            font_size: 17.0,
            value: None,
            on_change: None,
        }
    }

    pub fn text(mut self, label: impl Into<Binding<String>>) -> Self {
        self.label = label.into();
        self
    }

    /// 设置行内部可以隐藏面框，开关本身的图标和动画仍由控件绘制。
    pub fn frame(mut self, frame: bool) -> Self {
        self.frame = frame;
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.font_size = size;
        }
        self
    }

    pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// 只读时保留开关的显示状态，并阻止激活翻转。
    pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
        self.readonly = readonly.into();
        self
    }

    pub fn bind_checked(mut self, value: Signal<bool>) -> Self {
        self.value = Some(value);
        self
    }

    /// 先写入绑定值，再通知应用开关已改变。
    pub fn on_change(mut self, callback: impl FnMut(ValueChange<bool>) + 'static) -> Self {
        self.on_change = Some(Rc::new(RefCell::new(callback)));
        self
    }
}

impl Component for MinecraftSwitch {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let mounted = cx.state(|| {
            let value = self.value.as_ref().is_some_and(Signal::peek);
            SwitchState {
                local: Signal::new(false),
                motion: Rc::new(RefCell::new(SwitchMotion {
                    position: f32::from(u8::from(value)),
                    offset_x: 0.0,
                    slide: None,
                })),
            }
        });
        let value = self.value.clone().unwrap_or_else(|| mounted.local.clone());
        let motion = mounted.motion.clone();
        let callback = self.on_change.clone();
        let changed_value = value.clone();
        let selected = value.clone();
        let disabled = self.disabled.clone();
        let readonly = self.readonly.clone();
        Element::new(SwitchPaint {
            theme: cx.inherited::<MinecraftTheme>(),
            frame: self.frame,
            disabled: disabled.clone(),
            label: self.label.clone(),
            font_size: cx.font_size(self.font_size),
            value: value.clone(),
            motion: motion.clone(),
        })
        .track_pointer()
        .with_accessibility_label(self.label.clone())
        .with_accessibility_checked(Binding::from_reader(move || Some(selected.get())))
        .with_activation(Activation::new(
            SemanticRole::Switch,
            self.disabled.clone(),
            move |source| {
                if readonly.get() {
                    return None;
                }
                let old_value = changed_value.get();
                let new_value = !old_value;
                changed_value.set(new_value);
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
            motion.borrow_mut().advance(target, disabled.get(), now)
        })
    }
}

struct SwitchPaint {
    theme: Option<Rc<MinecraftTheme>>,
    frame: bool,
    disabled: Binding<bool>,
    label: Binding<String>,
    font_size: f32,
    value: Signal<bool>,
    motion: Rc<RefCell<SwitchMotion>>,
}

impl SwitchPaint {
    fn paint_body(
        &self,
        bounds: Bounds,
        padding: Insets,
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
        let content = padding.apply(face);
        let track_width = content.width.min(62.0);
        let track_height = content.height.min(28.0);
        let track = Bounds {
            x: content.x + content.width - track_width,
            y: content.y + (content.height - track_height) * 0.5,
            width: track_width,
            height: track_height,
        };
        if track.width >= 20.0 && track.height >= 8.0 {
            self.paint_track(track, content.y, disabled, state, out);
        }
        label(
            out,
            &self.label.get(),
            Bounds {
                width: (content.width - track_width - 6.0).max(0.0),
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

    fn paint_track(
        &self,
        track: Bounds,
        content_top: f32,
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
                Bevel::highlighted(theme.track_fill, 20, 10),
            );
        }
        if track.width >= 46.0 && track.height >= 16.0 {
            paint_marks(out, track, disabled, theme);
        }
        // 滑块向上高出轨道，底边仍与轨道对齐。
        let bottom = track.y + track.height;
        let thumb_size = 32.0_f32.min(track.width * 0.53).min(bottom - content_top);
        let (position, horizontal_offset) = if disabled {
            (f32::from(u8::from(self.value.get())), 0.0)
        } else {
            let motion = self.motion.borrow();
            (motion.position, motion.offset_x)
        };
        let handle = Bounds {
            x: track.x + (track.width - thumb_size) * position + horizontal_offset,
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
            // 只让当前指针下的滑钮变色，轨道与标签不继承整行的交互状态。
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

fn paint_marks(out: &mut Vec<Command>, track: Bounds, disabled: bool, theme: &MinecraftTheme) {
    let center_y = track.y + track.height * 0.5;
    rect(
        out,
        track.x + track.width * 0.25 - 1.0,
        center_y - 6.0,
        2.0,
        12.0,
        if disabled { DISABLED_TEXT } else { theme.text },
    );
    let center_x = track.x + track.width * 0.75;
    let edge = if disabled {
        DISABLED_TEXT
    } else {
        theme.border
    };
    ore_ui::paint_cells(
        out,
        [
            center_x - 6.0,
            center_x - 4.0,
            center_x + 4.0,
            center_x + 6.0,
        ],
        [
            center_y - 6.0,
            center_y - 4.0,
            center_y + 4.0,
            center_y + 6.0,
        ],
        [[0, edge, 0], [edge, 0, edge], [0, edge, 0]],
    );
}

impl SwitchMotion {
    fn advance(&mut self, target: f32, disabled: bool, now_ms: u64) -> bool {
        if disabled {
            self.position = target;
            self.offset_x = 0.0;
            self.slide = None;
            return false;
        }
        if target != self.slide.as_ref().map_or(self.position, |slide| slide.to) {
            // 动画中再次切换时，从当前的位移和回弹位置继续。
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
        let elapsed = now_ms.saturating_sub(slide.started_at);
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
                * 2.0
                * (std::f32::consts::TAU * progress).sin()
                * (1.0 - progress).sqrt();
        }
        true
    }
}

impl ElementExt for SwitchPaint {
    fn height(&self) -> f32 {
        58.0_f32.max(self.font_size + 8.0)
    }

    fn paint(
        &self,
        bounds: Bounds,
        padding: Option<Insets>,
        state: VisualState,
        out: &mut Vec<Command>,
    ) {
        self.paint_body(
            bounds,
            padding.unwrap_or_else(|| Insets::new(11.0, 0.0, 9.0, 0.0)),
            state,
            out,
        );
    }
}
