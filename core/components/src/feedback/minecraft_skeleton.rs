/*! 占位表面的尺寸与纯代码呼吸动画。 */

use std::{cell::Cell, f32::consts::TAU, rc::Rc};

use minecraftui_runtime::{Binding, Component, ComponentContext, Element, Rect};

use crate::oreui_colors::SURFACE_LIGHT;

/** 在内容加载时保留原有布局空间。 */
pub struct MinecraftSkeleton {
    /** 是否启用视觉过渡。 */
    animated: Binding<bool>,
}

impl Default for MinecraftSkeleton {
    /** 返回骨架屏的默认配置。 */
    fn default() -> Self {
        Self {
            animated: true.into(),
        }
    }
}

impl MinecraftSkeleton {
    /** 创建骨架屏。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 用绑定关闭呼吸动画时，保留完全不透明的占位背景。 */
    pub fn animated(mut self, animated: impl Into<Binding<bool>>) -> Self {
        self.animated = animated.into();
        self
    }
}

impl Component for MinecraftSkeleton {
    /** 将骨架屏的声明与当前挂载状态组合成可布局元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let opacity = context.state(|| Rc::new(Cell::new(255u32))).clone();
        let animated = self.animated.clone();
        let settings = context.interaction_settings();
        let color = Binding::from_reader({
            let opacity = opacity.clone();
            move || (SURFACE_LIGHT & 0x00ffffff) | (opacity.get() << 24)
        });
        let rect: Element = Rect::new(20.0).with_fill(color).into();
        rect.with_animation(move |now| {
            let active =
                settings.animations_enabled && settings.animation_scale > 0. && animated.get();
            let ms = (2500. * settings.animation_scale).max(1.) as u64;
            let phase = (now % ms) as f32 / ms as f32;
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
