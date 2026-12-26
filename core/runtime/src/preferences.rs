/*! 跨节点传播交互、可见性、焦点和布局方向等配置。 */
use crate::{Binding, Bounds, Command, CrossAxisAlignment, FocusRequester, Insets};

/** 指针命中与键盘、朗读相互独立。 */
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum HitTest {
    /** 使用控件自身的交互区域。 */
    #[default]
    Auto,
    /** 整棵子树允许鼠标和触摸穿透。 */
    Ignore,
    /** 在自己的区域阻止命中下层，内部可操作控件优先。 */
    Block,
}

/** 逻辑首尾和行布局使用的书写方向。 */
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum LayoutDirection {
    /** 从左到右。 */
    #[default]
    Ltr,
    /** 从右到左。 */
    Rtl,
}

/** 通用装饰只占用现有边界，不改变控件的自然尺寸和 Ore 外框合并。 */
#[derive(Clone)]
pub enum Decoration {
    /** 以指定颜色填充节点背景。 */
    Background(/** 动态背景色。 */ Binding<u32>),
    /** 在节点边界内绘制描边。 */
    Border {
        /** 向内绘制的线条宽度。 */
        width: f32,
        /** 随绑定变化的描边颜色。 */
        color: Binding<u32>,
    },
}

impl Decoration {
    /** 按节点边界生成装饰命令，不改变布局尺寸。 */
    pub(crate) fn paint(&self, bounds: Bounds, out: &mut Vec<Command>) {
        match self {
            Self::Background(value) => out.push(Command::Rect {
                x: bounds.x,
                y: bounds.y,
                width: bounds.width,
                height: bounds.height,
                color: value.get(),
            }),
            Self::Border { width, color } if width.is_finite() && *width > 0. => {
                let stroke = width.min(bounds.width * 0.5).min(bounds.height * 0.5);
                if stroke > 0. {
                    out.push(Command::RoundedRect {
                        bounds,
                        radius: 0.,
                        color: color.get(),
                        stroke,
                    });
                }
            }
            _ => {}
        }
    }
}

/** Hidden 保留测量结果，Collapsed 也从行列的间距和弹性分配中移除。 */
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    /** 参与布局、绘制和输入。 */
    #[default]
    Visible,
    /** 保留挂载和布局占位，跳过绘制和输入。 */
    Hidden,
    /** 保留挂载状态，同时移除布局占位和交互。 */
    Collapsed,
}

/** 作用于单个窗口的音效、动效和交互提示偏好。 */
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InteractionSettings {
    /** 窗口是否允许播放交互反馈。 */
    pub sound_enabled: bool,
    /** 窗口反馈音量百分比，零表示静音。 */
    pub sound_volume: u8,
    /** 关闭后视觉属性直接达到目标，手势计时继续运行。 */
    pub animations_enabled: bool,
    /** 视觉动画时长的独立倍率，默认一倍。 */
    pub animation_scale: f32,
    /** 悬停提示显示前的等待毫秒数。 */
    pub tooltip_delay: u64,
    /** 是否显示键盘焦点提示。 */
    pub focus_visible: bool,
}

impl Default for InteractionSettings {
    /** 默认启用音效、正常速度的动画和焦点提示。 */
    fn default() -> Self {
        Self {
            sound_enabled: true,
            sound_volume: 100,
            animations_enabled: true,
            animation_scale: 1.0,
            tooltip_delay: 0,
            focus_visible: true,
        }
    }
}

/** 独立于内容尺寸的语义、反馈和交互配置。 */
#[derive(Default)]
pub struct NodeOptions {
    /** 将实际摆放边界作为关联弹出层的参考位置。 */
    pub layer_anchor: Option<crate::LayerController>,
    /** 悬停时显示的动态提示文字。 */
    pub tooltip: Option<Binding<String>>,
    /** 控制占位、显示和交互的绑定。 */
    pub visibility: Option<Binding<Visibility>>,
    /** 子树整体不透明度。 */
    pub opacity: Option<Binding<f32>>,
    /** 辅助功能使用的补充说明。 */
    pub description: Option<Binding<String>>,
    /** 可选的焦点能力覆盖值。 */
    pub focusable: Option<bool>,
    /** 禁止此节点及其子项产生反馈音。 */
    pub muted: bool,
    /** 只在控件确认有效操作且原本会发声时替换反馈。 */
    pub activation_sound: Option<crate::Sound>,
    /** 在布局收敛期间报告节点的测量尺寸，供按需列表修正估计值。 */
    pub measured_size: Option<crate::Signal<(f32, f32)>>,
    /** 布局自行处理内容边距，父级无需补齐。 */
    pub edge_to_edge: bool,
    /** 参与相邻项的分组，值是缩进分隔线的起点。 */
    pub group_inset: Option<f32>,
    /** 供测试定位，允许重复，变更不会重置挂载状态。 */
    pub test_tag: Option<String>,
    /** 纯装饰子树不拦截命中，不独立获得焦点或朗读。 */
    pub decorative: bool,
    /** 叠层中的覆盖节点不参与固有尺寸测量。 */
    pub overlay: bool,
    /** 子项在叠层内的独立横纵对齐。 */
    pub stack_alignment: Option<(CrossAxisAlignment, CrossAxisAlignment)>,
    /** 指针穿透或阻挡策略。 */
    pub hit_test: HitTest,
    /** 附加手势与子树激活通知。 */
    pub gestures: Option<std::rc::Rc<crate::GestureHandlers>>,
    /** 初次挂载请求焦点。 */
    pub initial_focus: bool,
    /** 绑定到当前挂载实例的应用句柄。 */
    pub focus_requester: Option<FocusRequester>,
    /** 平移叠加，不改变相邻节点的布局占位。 */
    pub translation: Option<Binding<(f32, f32)>>,
    /** 可选宽高、展开和透明度过渡。 */
    pub motion: Option<Box<crate::PropertyMotion>>,
    /** 限制普通容器子内容溢出，不能取消滚动视口和祖先裁剪。 */
    pub clip: bool,
    /** 自定义容器装饰，按声明顺序保留。 */
    pub decorations: Vec<Decoration>,
    /** 最近的局部方向覆盖。 */
    pub layout_direction: Option<LayoutDirection>,
    /** 逻辑边指定后保留另一方向的边距结果，挂载时根据最近的上下文选择。 */
    pub rtl_margin: Option<Insets>,
    /** 从右向左排布时采用的逻辑内边距。 */
    pub rtl_padding: Option<Insets>,
}

impl NodeOptions {
    /** 把可见位移应用到摆放和命中的共同矩形。 */
    pub(crate) fn translated(&self, mut bounds: Bounds) -> Bounds {
        if let Some(offset) = &self.translation {
            let (x, y) = offset.get();
            if x.is_finite() {
                bounds.x += x
            }
            if y.is_finite() {
                bounds.y += y
            }
        }
        bounds
    }

    /** 读取可见性绑定，未配置时参与正常布局和交互。 */
    pub(crate) fn visibility(&self) -> Visibility {
        self.visibility
            .as_ref()
            .map_or(Visibility::Visible, Binding::get)
    }
}
