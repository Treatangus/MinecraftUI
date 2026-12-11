//! 占位表面的尺寸与纯代码呼吸动画。

use std::{cell::Cell, f32::consts::TAU, rc::Rc};

use minecraftui_core::{Binding, Component, ComponentContext, Element, Rect};

use crate::oreui_colors::SURFACE_LIGHT;

/// 在内容加载时保留原有布局空间。
pub struct MinecraftSkeleton {
    animated: Binding<bool>,
}

impl Default for MinecraftSkeleton {
    fn default() -> Self {
        Self {
            animated: true.into(),
        }
    }
}

impl MinecraftSkeleton {
    pub fn new() -> Self {
        Self::default()
    }

    /// 用绑定关闭呼吸动画时，保留完全不透明的占位背景。
    pub fn animated(mut self, animated: impl Into<Binding<bool>>) -> Self {
        self.animated = animated.into();
        self
    }
}

impl Component for MinecraftSkeleton {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let opacity = cx.state(|| Rc::new(Cell::new(255u32))).clone();
        let animated = self.animated.clone();
        let color = Binding::from_reader({
            let opacity = opacity.clone();
            move || (SURFACE_LIGHT & 0x00ffffff) | (opacity.get() << 24)
        });
        let rect: Element = Rect::new(20.0).with_fill(color).into();
        rect.with_animation(move |now| {
            let active = animated.get();
            let phase = (now % 2500) as f32 / 2500.0;
            let alpha = if active {
                (255.0 - (1.0 - (phase * TAU).cos()) * 70.125).round() as u32
            } else {
                255
            };
            opacity.set(alpha);
            active
        })
    }
}
