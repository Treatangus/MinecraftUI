/*! 链式属性和 Modifier 使用同一套展开规则。直接设置时不构建中间列表。 */
use super::{Builder, Size};
use minecraftui_runtime::{
    Binding, BorderCollapse, BorderEdges, CrossAxisAlignment, Decoration, FocusRequester, HitTest,
    Insets, Layout, LayoutDirection, Length, NodeOptions, Visibility,
};
use std::{borrow::Borrow, rc::Rc};

/** 对当前布局和节点交互配置应用一步修改。 */
type Change = Rc<dyn Fn(&mut Layout, &mut NodeOptions)>;

/** 可复用的布局和视觉属性。按调用顺序展开，不复制节点身份、回调或业务状态。 */
#[derive(Clone, Default)]
pub struct Modifier {
    /** 普通属性只覆盖本次声明的部分，平移和装饰按顺序累积。 */
    changes: Vec<Change>,
}

impl Modifier {
    /** 创建一个不修改任何属性的起点。 */
    pub fn new() -> Self {
        Self::default()
    }

    /** 保存一条可在多个节点上重放的修饰规则。 */
    fn update(mut self, change: impl Fn(&mut Layout, &mut NodeOptions) + 'static) -> Self {
        self.changes.push(Rc::new(change));
        self
    }

    /** 串接已有配置，保留调用顺序。 */
    pub fn then(mut self, other: impl Borrow<Self>) -> Self {
        self.changes.extend(other.borrow().changes.iter().cloned());
        self
    }
}

impl<T> Builder<'_, T> {
    /** 将布局或输入修饰直接应用于当前声明。 */
    fn update(self, change: impl FnOnce(&mut Layout, &mut NodeOptions)) -> Self {
        change(&mut self.declaration.layout, &mut self.declaration.options);
        self
    }

    /** 在当前调用位置展开配置，支持按值和按引用传入。 */
    pub fn modifier(self, modifier: impl Borrow<Modifier>) -> Self {
        for change in &modifier.borrow().changes {
            change(&mut self.declaration.layout, &mut self.declaration.options);
        }
        self
    }

    /** 给当前挂载实例绑定焦点句柄，不能由共享样式意外复制。 */
    pub fn focus_requester(self, requester: impl Borrow<FocusRequester>) -> Self {
        self.declaration.options.focus_requester = Some(requester.borrow().clone());
        self
    }

    /** 首次挂载时尝试请求一次焦点。重新声明不抢回焦点。 */
    pub fn initial_focus(self, enabled: bool) -> Self {
        self.declaration.options.initial_focus = enabled;
        self
    }
}

/** 涉及逻辑首尾时同时维护两个方向，直到挂载时最近的语言和方向上下文确定。 */
#[derive(Clone, Copy)]
enum Side {
    /** 物理左侧。 */
    Left,
    /** 顶侧。 */
    Top,
    /** 物理右侧。 */
    Right,
    /** 底侧。 */
    Bottom,
    /** 跟随阅读方向的起始侧。 */
    Start,
    /** 跟随阅读方向的结束侧。 */
    End,
    /** 同时设置左右两侧。 */
    Horizontal,
    /** 同时设置上下两侧。 */
    Vertical,
}

impl Side {
    /** 更新指定边或指定方向上的两个边。 */
    fn set(self, insets: &mut Insets, value: f32, rtl: bool) {
        match self {
            Self::Horizontal => {
                insets.left = value;
                insets.right = value
            }
            Self::Vertical => {
                insets.top = value;
                insets.bottom = value
            }
            Self::Left => insets.left = value,
            Self::Top => insets.top = value,
            Self::Right => insets.right = value,
            Self::Bottom => insets.bottom = value,
            Self::Start | Self::End => {
                if matches!(self, Self::Start) ^ rtl {
                    insets.left = value
                } else {
                    insets.right = value
                }
            }
        }
    }
}

/** 共享实现避免直接调用与复用时产生不同的尺寸、方向或覆盖规则。 */
macro_rules! common_properties {
    () => {
        /** 设置宽和高。固定尺寸包含内边距，外边距额外占位。 */
        pub fn size(self, size: impl Into<Size>) -> Self {
            let Size(width, height) = size.into();
            self.width(width).height(height)
        }
        /** 约束宽度。 */
        pub fn width(self, width: impl Into<Length>) -> Self {
            let width = width.into();
            self.update(move |layout, options| {
                if let Some(motion) = &mut options.motion {
                    motion.width = None;
                }
                *layout = layout.with_width(width);
            })
        }
        /** 约束高度。 */
        pub fn height(self, height: impl Into<Length>) -> Self {
            let height = height.into();
            self.update(move |layout, options| {
                if let Some(motion) = &mut options.motion {
                    motion.height = None;
                }
                *layout = layout.with_height(height);
            })
        }
        /** 填满有界的可用宽度。 */
        pub fn fill_width(self) -> Self {
            self.width(Length::Fill)
        }
        /** 填满有界的可用高度。 */
        pub fn fill_height(self) -> Self {
            self.height(Length::Fill)
        }
        /** 填满有界的可用空间。 */
        pub fn fill_size(self) -> Self {
            self.fill_width().fill_height()
        }
        /** 使用固有宽度。 */
        pub fn wrap_content_width(self) -> Self {
            self.width(Length::Auto)
        }
        /** 使用自然高度。 */
        pub fn wrap_content_height(self) -> Self {
            self.height(Length::Auto)
        }
        /** 按本行扣除间距与外边距后的可用宽度百分比分配。 */
        pub fn width_percent(self, percent: f32) -> Self {
            self.width(Length::Percent(percent))
        }
        /** 按有界高度的百分比分配。 */
        pub fn height_percent(self, percent: f32) -> Self {
            self.height(Length::Percent(percent))
        }
        /** 同时设置宽高下限。 */
        pub fn min_size(self, width: f32, height: f32) -> Self {
            self.min_width(width).min_height(height)
        }
        /** 同时设置宽高上限。 */
        pub fn max_size(self, width: f32, height: f32) -> Self {
            self.max_width(width).max_height(height)
        }

        /** 设置最小宽度，空间不足时仍保留下限。 */
        pub fn min_width(self, value: f32) -> Self {
            self.update(move |layout, _| layout.min_width = Some(value))
        }

        /** 设置最小高度。 */
        pub fn min_height(self, value: f32) -> Self {
            self.update(move |layout, _| layout.min_height = Some(value))
        }

        /** 限制最大宽度。 */
        pub fn max_width(self, value: f32) -> Self {
            self.update(move |layout, _| layout.max_width = Some(value))
        }

        /** 限制最大高度。 */
        pub fn max_height(self, value: f32) -> Self {
            self.update(move |layout, _| layout.max_height = Some(value))
        }

        /** 无显式高度时按宽高比计算自然高度。 */
        pub fn aspect_ratio(self, value: f32) -> Self {
            self.update(move |layout, _| layout.aspect_ratio = Some(value))
        }

        /** 按主轴剩余空间的最终份额分配。与固有尺寸无关。 */
        pub fn weight(self, value: f32) -> Self {
            self.update(move |layout, _| layout.weight = Some(value))
        }

        /** 按比例分配基础宽度之外的剩余空间。 */
        pub fn flex_grow(self, value: f32) -> Self {
            self.update(move |layout, _| layout.flex_grow = Some(value))
        }

        /** 空间不足时按基础宽度加权收缩。 */
        pub fn flex_shrink(self, value: f32) -> Self {
            self.update(move |layout, _| layout.flex_shrink = Some(value))
        }

        /** 作为叠层的覆盖项绘制，退出固有尺寸计算。 */
        pub fn overlay(self, value: bool) -> Self {
            self.update(move |_, options| options.overlay = value)
        }

        /** 设置子树指针策略，键盘和朗读独立。 */
        pub fn hit_test(self, value: HitTest) -> Self {
            self.update(move |_, options| options.hit_test = value)
        }

        /** 是否允许可聚焦控件参与焦点导航。 */
        pub fn focusable(self, value: bool) -> Self {
            self.update(move |_, options| options.focusable = Some(value))
        }

        /** 是否允许此子树产生反馈声。 */
        pub fn sound(self, value: bool) -> Self {
            self.update(move |_, options| options.muted = !value)
        }

        /** 替换当前目标的有效激活反馈，不影响其他独立子操作。 */
        pub fn activation_sound(self, sound: minecraftui_runtime::Sound) -> Self {
            self.update(move |_, options| options.activation_sound = Some(sound))
        }

        /** 把子内容限制在本容器的内容区域，不能解除祖先裁剪。 */
        pub fn clip(self, value: bool) -> Self {
            self.update(move |_, options| options.clip = value)
        }

        /** 覆盖当前节点与后代的布局方向。 */
        pub fn layout_direction(self, value: LayoutDirection) -> Self {
            self.update(move |_, options| options.layout_direction = Some(value))
        }

        /** 紧贴的 Ore 外框是否合并。 */
        pub fn border_collapse(self, value: BorderCollapse) -> Self {
            self.update(move |layout, _| layout.border_collapse = value)
        }

        /** 指定 Ore 外框绘制的边。 */
        pub fn border_edges(self, value: BorderEdges) -> Self {
            self.update(move |layout, _| layout.border_edges = value)
        }

        /** 横纵方向独立定位叠层子项。 */
        pub fn stack_align(
            self,
            horizontal: CrossAxisAlignment,
            vertical: CrossAxisAlignment,
        ) -> Self {
            self.update(move |_, options| options.stack_alignment = Some((horizontal, vertical)))
        }

        /** 使用给定可见性，Hidden 保留尺寸，Collapsed 释放空间。 */
        pub fn visibility(self, value: impl Into<Binding<Visibility>>) -> Self {
            let value = value.into();
            self.update(move |_, options| options.visibility = Some(value.clone()))
        }

        /** 隐藏时保留挂载状态并释放布局占位。 */
        pub fn visible(self, value: impl Into<Binding<bool>>) -> Self {
            let value = value.into();
            self.visibility(Binding::from_reader(move || {
                if value.get() {
                    Visibility::Visible
                } else {
                    Visibility::Collapsed
                }
            }))
        }

        /** 透明度只影响绘制，不改变输入或朗读。 */
        pub fn opacity(self, value: impl Into<Binding<f32>>) -> Self {
            let value = value.into();
            self.update(move |_, options| {
                if let Some(motion) = &mut options.motion {
                    motion.opacity = None;
                }
                options.opacity = Some(value.clone());
            })
        }

        /** 在目标逻辑宽度之间过渡，布局与命中使用每一帧的实际宽度。 */
        pub fn animate_width(
            self,
            value: impl Into<Binding<f32>>,
            spec: minecraftui_runtime::MotionSpec,
        ) -> Self {
            let value = value.into();
            self.update(move |_, options| {
                options.motion.get_or_insert_with(Default::default).width =
                    Some(minecraftui_runtime::AnimatedValue::new(value.clone(), spec));
            })
        }

        /** 在目标逻辑高度之间过渡。 */
        pub fn animate_height(
            self,
            value: impl Into<Binding<f32>>,
            spec: minecraftui_runtime::MotionSpec,
        ) -> Self {
            let value = value.into();
            self.update(move |_, options| {
                options.motion.get_or_insert_with(Default::default).height =
                    Some(minecraftui_runtime::AnimatedValue::new(value.clone(), spec));
            })
        }

        /** 只改变透明度，不改变布局与交互。 */
        pub fn animate_opacity(
            self,
            value: impl Into<Binding<f32>>,
            spec: minecraftui_runtime::MotionSpec,
        ) -> Self {
            let value = value.into();
            self.update(move |_, options| {
                options.motion.get_or_insert_with(Default::default).opacity =
                    Some(minecraftui_runtime::AnimatedValue::new(value.clone(), spec));
            })
        }

        /** 在零高度与自然高度之间展开和收起。保留子控件，收起后释放间距。 */
        pub fn animate_expansion(
            self,
            expanded: impl Into<Binding<bool>>,
            spec: minecraftui_runtime::MotionSpec,
        ) -> Self {
            let expanded = expanded.into();
            let value = Binding::from_reader(move || if expanded.get() { 1. } else { 0. });
            self.update(move |_, options| {
                options
                    .motion
                    .get_or_insert_with(Default::default)
                    .expansion = Some(minecraftui_runtime::AnimatedValue::new(value.clone(), spec));
            })
        }

        /** 在控件自身底色下绘制背景。 */
        pub fn background_color(self, value: impl Into<Binding<u32>>) -> Self {
            let value = value.into();
            self.update(move |_, options| {
                options
                    .decorations
                    .push(Decoration::Background(value.clone()))
            })
        }

        /** 在已有边界内装饰描边，不影响 Ore 外框合并和布局。 */
        pub fn border(self, width: f32, color: impl Into<Binding<u32>>) -> Self {
            let color = color.into();
            self.update(move |_, options| {
                options.decorations.push(Decoration::Border {
                    width,
                    color: color.clone(),
                })
            })
        }

        /** 相对原位置平移。命中、焦点、弹出锚点和无障碍边界随之移动。 */
        pub fn translate(self, x: f32, y: f32) -> Self {
            self.translation((x, y))
        }

        /** 支持动态平移，平移更新只要求重新摆放。 */
        pub fn translation(self, value: impl Into<Binding<(f32, f32)>>) -> Self {
            let value = value.into();
            self.update(move |_, options| {
                let value = value.clone();
                options.translation = Some(if let Some(previous) = options.translation.take() {
                    Binding::from_reader(move || {
                        let (x, y) = previous.get();
                        let (dx, dy) = value.get();
                        (x + dx, y + dy)
                    })
                } else {
                    value
                });
            })
        }

        /** 在指定方向应用内边距或外边距修饰。 */
        fn inset(self, padding: bool, side: Side, value: f32) -> Self {
            self.update(move |layout, options| {
                let (physical, rtl) = if padding {
                    (
                        layout.padding.get_or_insert_with(Insets::default),
                        &mut options.rtl_padding,
                    )
                } else {
                    (&mut layout.margin, &mut options.rtl_margin)
                };
                if matches!(side, Side::Start | Side::End) {
                    rtl.get_or_insert(*physical);
                }
                side.set(physical, value, false);
                if let Some(other) = rtl {
                    side.set(other, value, true);
                }
            })
        }

        /** 设置全部内边距。支持统一数值、水平与垂直数值对、四边数值和 Insets。 */
        pub fn padding(self, value: impl Into<Insets>) -> Self {
            let value = value.into();
            self.update(move |layout, options| {
                layout.padding = Some(value);
                options.rtl_padding = None;
            })
        }

        /** 只更新水平内边距，保留其他边。 */
        pub fn padding_horizontal(self, value: f32) -> Self {
            self.inset(true, Side::Horizontal, value)
        }

        /** 只更新垂直内边距，保留其他边。 */
        pub fn padding_vertical(self, value: f32) -> Self {
            self.inset(true, Side::Vertical, value)
        }

        /** 只更新左内边距，保留其他边。 */
        pub fn padding_left(self, value: f32) -> Self {
            self.inset(true, Side::Left, value)
        }

        /** 只更新上内边距，保留其他边。 */
        pub fn padding_top(self, value: f32) -> Self {
            self.inset(true, Side::Top, value)
        }

        /** 只更新右内边距，保留其他边。 */
        pub fn padding_right(self, value: f32) -> Self {
            self.inset(true, Side::Right, value)
        }

        /** 只更新下内边距，保留其他边。 */
        pub fn padding_bottom(self, value: f32) -> Self {
            self.inset(true, Side::Bottom, value)
        }

        /** 只更新逻辑起始内边距，保留其他边。 */
        pub fn padding_start(self, value: f32) -> Self {
            self.inset(true, Side::Start, value)
        }

        /** 只更新逻辑结束内边距，保留其他边。 */
        pub fn padding_end(self, value: f32) -> Self {
            self.inset(true, Side::End, value)
        }

        /** 设置全部外边距。支持统一数值、水平与垂直数值对、四边数值和 Insets。 */
        pub fn margin(self, value: impl Into<Insets>) -> Self {
            let value = value.into();
            self.update(move |layout, options| {
                layout.margin = value;
                options.rtl_margin = None;
            })
        }

        /** 只更新水平外边距，保留其他边。 */
        pub fn margin_horizontal(self, value: f32) -> Self {
            self.inset(false, Side::Horizontal, value)
        }

        /** 只更新垂直外边距，保留其他边。 */
        pub fn margin_vertical(self, value: f32) -> Self {
            self.inset(false, Side::Vertical, value)
        }

        /** 只更新左外边距，保留其他边。 */
        pub fn margin_left(self, value: f32) -> Self {
            self.inset(false, Side::Left, value)
        }

        /** 只更新上外边距，保留其他边。 */
        pub fn margin_top(self, value: f32) -> Self {
            self.inset(false, Side::Top, value)
        }

        /** 只更新右外边距，保留其他边。 */
        pub fn margin_right(self, value: f32) -> Self {
            self.inset(false, Side::Right, value)
        }

        /** 只更新下外边距，保留其他边。 */
        pub fn margin_bottom(self, value: f32) -> Self {
            self.inset(false, Side::Bottom, value)
        }

        /** 只更新逻辑起始外边距，保留其他边。 */
        pub fn margin_start(self, value: f32) -> Self {
            self.inset(false, Side::Start, value)
        }

        /** 只更新逻辑结束外边距，保留其他边。 */
        pub fn margin_end(self, value: f32) -> Self {
            self.inset(false, Side::End, value)
        }
    };
}

impl Modifier {
    common_properties!();
}
impl<T> Builder<'_, T> {
    common_properties!();
}
