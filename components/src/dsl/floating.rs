/*! 通用锚点浮层与窗口覆盖层。内容由同一个组合函数完整声明。 */
use super::*;

/** 用户发起的关闭请求。直接更新应用状态不受此请求拦截。 */
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerDismissReason {
    /** 用户点击浮层以外的区域。 */
    Outside,
    /** 用户按下 Escape 或触发等效返回操作。 */
    Escape,
}

/** 关联当前窗口内的锚点或视口。长内容在有限空间中可以滚动。 */
pub struct Layer {
    /** 控制浮层打开、关闭与锚点的句柄。 */
    controller: LayerController,
    /** 负责构建内部内容的声明。 */
    content: Rc<dyn Fn(&mut Ui)>,
    /** 浮层相对锚点的目标位置。 */
    position: FloatingPosition,
    /** 遮罩使用的颜色。 */
    scrim: Option<u32>,
    /** 是否允许容器保留当前焦点。 */
    retain_focus: bool,
    /** 关闭浮层前使用的请求回调。 */
    request: Option<Rc<dyn Fn(LayerDismissReason) -> bool>>,
    /** 浮层关闭完成后的通知。 */
    on_closed: Option<Rc<dyn Fn()>>,
}

impl Ui {
    /** 在当前挂载期创建一个可从事件回调操作的层。 */
    #[track_caller]
    pub fn layer(&mut self) -> LayerController {
        self.remember(LayerController::new)
    }

    /** 用同一个控制器标记锚点和弹出内容，无需引用内部节点路径。 */
    #[track_caller]
    pub fn popup(
        &mut self,
        controller: &LayerController,
        content: impl Fn(&mut Ui) + 'static,
    ) -> Builder<'_, Layer> {
        self.component(Layer {
            controller: controller.clone(),
            content: Rc::new(content),
            position: FloatingPosition::new(FloatingSide::Bottom, FloatingAlign::Start, 4.),
            scrim: None,
            retain_focus: false,
            request: None,
            on_closed: None,
        })
    }

    /** 打开所属窗口的模态覆盖层。声明点不占据行列布局空间。 */
    #[track_caller]
    pub fn cover(
        &mut self,
        controller: &LayerController,
        content: impl Fn(&mut Ui) + 'static,
    ) -> Builder<'_, Layer> {
        self.popup(controller, content).scrim(0x99000000)
    }
}
impl<T> Builder<'_, T> {
    /** 跟踪该节点的最终位置和可见裁剪区。 */
    pub fn popup_anchor(self, controller: &LayerController) -> Self {
        self.declaration.options.layer_anchor = Some(controller.clone());
        self
    }
}
impl Builder<'_, Layer> {
    /** 锚点位置、对齐和距离，越界时自动翻转。 */
    pub fn position(self, position: FloatingPosition) -> Self {
        self.configure(|layer| Layer { position, ..layer })
    }
    /** 启用模态并指定覆盖层遮罩颜色。 */
    pub fn scrim(self, color: u32) -> Self {
        self.configure(|layer| Layer {
            scrim: Some(color),
            ..layer
        })
    }
    /** 点击列表时保留输入框焦点。 */
    pub fn retain_focus(self, keep: bool) -> Self {
        self.configure(|layer| Layer {
            retain_focus: keep,
            ..layer
        })
    }
    /** 只处理用户点击外侧或按返回键，返回 false 可阻止关闭。 */
    pub fn on_close_request(self, request: impl Fn(LayerDismissReason) -> bool + 'static) -> Self {
        self.configure(|layer| Layer {
            request: Some(Rc::new(request)),
            ..layer
        })
    }
    /** 在本次展示内容实际卸载后调用一次。 */
    pub fn on_closed(self, callback: impl Fn() + 'static) -> Self {
        self.configure(|layer| Layer {
            on_closed: Some(Rc::new(callback)),
            ..layer
        })
    }
}

impl Component for Layer {
    /** 判断此节点是否脱离普通文档流布局。 */
    fn outside_flow(&self) -> bool {
        true
    }
    /** 将本次声明与挂载状态组合成可布局的元素。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        let host = Element::new(Rect::new(0.));
        if !self.controller.is_open() {
            return host;
        }
        let controller = self.controller.clone();
        let guard = self.request.clone();
        let dismiss = Rc::new(move |reason| {
            if guard.as_ref().is_none_or(|guard| guard(reason)) {
                controller.close();
            }
        });
        let outside = dismiss.clone();
        let mut floating = Floating::new(self.position)
            .on_outside(move || outside(LayerDismissReason::Outside))
            .consume_outside(true)
            .on_key(move |key| {
                if key != Key::Escape {
                    return (false, None);
                }
                dismiss(LayerDismissReason::Escape);
                (true, None)
            });
        floating = match self.scrim {
            Some(color) => floating.modal(color).modal_margin(0.),
            None => floating.anchored(&self.controller),
        };
        if self.retain_focus {
            floating = floating.retain_focus();
        }
        if let Some(closed) = self.on_closed.clone() {
            context.effect("layer/visible", (), move || move || closed());
        }
        let mut layout = context.layout();
        layout.margin = Insets::default();
        layout.padding.get_or_insert_with(Insets::default);
        if layout.width.is_none() && layout.width_rule.is_none() {
            layout.width = Some(if self.scrim.is_some() { 420. } else { 240. });
        }
        if !layout.has_bounded_height() {
            layout = layout.with_height(Length::Auto);
        }
        let mut ui = Ui::new();
        ui.provide(self.controller.clone(), |ui| (self.content)(ui));
        let scroll = MinecraftScrollView::new(Vec::new())
            .with_children()
            .scrollbar_placement(MinecraftScrollbarPlacement::Overlay);
        let body = Node::component_with_children("surface", layout, scroll, 0., ui.into_nodes());
        let layer = Node::floating("layer", Layout::default(), floating, None, Some(body));
        host.with_children(0., vec![layer])
    }
}
