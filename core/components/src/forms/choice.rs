/*! 开关、单选与复选共用的标签定位，以及单选和复选的外观配置。 */

use minecraftui_runtime::{Bounds, Element, Insets};

/** 选择标记与标签的相对位置。 */
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinecraftControlLabelPosition {
    /** 在指示器的起始侧显示标签。 */
    Start,
    /** 在指示器的末尾侧显示标签。 */
    #[default]
    End,
}

/** 开关与勾选控件共用逻辑方向和可缩小的内容间距。 */
#[derive(Clone, Copy)]
pub(crate) struct ChoiceLabel {
    /** 标记与标签的相对位置。 */
    pub position: MinecraftControlLabelPosition,
    /** 标记和标签之间的逻辑间距。 */
    pub gap: f32,
    /** 选择标记的逻辑尺寸。 */
    pub size: f32,
}

impl Default for ChoiceLabel {
    /** 返回首次声明使用的默认配置。 */
    fn default() -> Self {
        Self {
            position: MinecraftControlLabelPosition::End,
            gap: 8.0,
            size: 24.0,
        }
    }
}
impl ChoiceLabel {
    /** 旋转方形标记后，以对角线作为占用宽高。 */
    fn extent(self, rotate: bool) -> f32 {
        if rotate {
            self.size * std::f32::consts::SQRT_2
        } else {
            self.size
        }
    }

    /** 计算标签和选择标记的可用区域。 */
    pub(crate) fn bounds(
        self,
        bounds: Bounds,
        padding: Option<Insets>,
        rotate: bool,
    ) -> Option<(Bounds, Bounds)> {
        let side = self.extent(rotate);
        let content = padding
            .unwrap_or(Insets::new(8.0, 0.0, 8.0, 0.0))
            .apply(bounds);
        let size = side.min(content.width).min(content.height);
        if size < 4.0 {
            return None;
        }
        let first = self.position == MinecraftControlLabelPosition::Start;
        let indicator = Bounds {
            x: if first {
                content.x + content.width - size
            } else {
                content.x
            },
            y: content.y + (content.height - size) * 0.5,
            width: size,
            height: size,
        };
        let text = Bounds {
            x: if first {
                content.x
            } else {
                content.x + size + self.gap
            },
            width: (content.width - size - self.gap).max(0.0),
            ..content
        };
        Some((indicator, text))
    }

    /** 组合选择标记与标签，并保留激活区域。 */
    pub(crate) fn attach(
        self,
        element: Element,
        compose: Option<&crate::NodeContent>,
        rotate: bool,
    ) -> Element {
        let Some(compose) = compose else {
            return element;
        };
        let side = self.extent(rotate);
        let occupied = side + self.gap + 8.0;
        let (start, end) = if self.position == MinecraftControlLabelPosition::End {
            (occupied, 8.0)
        } else {
            (8.0, occupied)
        };
        let child = minecraftui_runtime::Node::column(
            "label",
            minecraftui_runtime::Layout {
                padding: Some(Insets::new(start, 0.0, end, 0.0)),
                min_height: Some(40.0),
                justify: minecraftui_runtime::MainAxisAlignment::Center,
                ..Default::default()
            },
            0.0,
            compose(),
        );
        element.with_children(0.0, vec![child])
    }
}

/** 只转发相同的公开配置。选中值类型、事件与绘制由各控件管理。 */
macro_rules! choice_properties {
    () => {
        /** 设置标签文案。 */
        pub fn text(mut self, text: impl Into<Binding<String>>) -> Self {
            self.text = text.into();
            self
        }

        /** 设置逻辑字号，仅接受有限正值。 */
        pub fn font_size(mut self, size: f32) -> Self {
            if size.is_finite() && size > 0.0 {
                self.font_size = size;
            }
            self
        }

        /** 禁用时使用禁用配色，并停止接收焦点和激活。 */
        pub fn disabled(mut self, disabled: impl Into<Binding<bool>>) -> Self {
            self.disabled = disabled.into();
            self
        }

        /** 只读时保留视觉和焦点反馈，忽略用户对值的修改。 */
        pub fn readonly(mut self, readonly: impl Into<Binding<bool>>) -> Self {
            self.readonly = readonly.into();
            self
        }

        /** 设置选中标记的底色，格式为 ARGB。 */
        pub fn color(mut self, color: impl Into<Color>) -> Self {
            self.color = Some(color.into());
            self
        }

        /** 配置外框的绘制方式。 */
        pub fn frame(mut self, frame: impl Into<FrameMode>) -> Self {
            self.frame = frame.into();
            self
        }
        /** 指定标签显示在指示器的哪一侧。 */
        pub fn label_position(mut self, position: MinecraftControlLabelPosition) -> Self {
            self.label.position = position;
            self
        }
        /** 设置标签与指示器之间的逻辑间距。 */
        pub fn label_gap(mut self, gap: f32) -> Self {
            if gap.is_finite() && gap >= 0.0 {
                self.label.gap = gap;
            }
            self
        }
        /** 设置选择标记的逻辑尺寸。 */
        pub fn indicator_size(mut self, size: f32) -> Self {
            if size.is_finite() && size >= 4.0 {
                self.label.size = size;
            }
            self
        }
        /** 用自定义内容替换默认标签，保留原控件的交互逻辑。 */
        pub fn label_content(
            mut self,
            compose: impl Fn() -> Vec<minecraftui_runtime::Node> + 'static,
        ) -> Self {
            self.label_content = Some(Rc::new(compose));
            self
        }
    };
}

pub(super) use choice_properties;
