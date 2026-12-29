/*! 增量测量必须与强制完整测量得到同一边界。 */
use minecraftui_runtime::*;
/** 提供统一的逻辑视口，保持同一个 Scene。 */
fn viewport(width: f32) -> Bounds {
    Bounds {
        width,
        height: 480.,
        ..Default::default()
    }
}

/** 模拟宽度改变会换行的自绘内容，每少 12 个逻辑像素多占一行。 */
struct WrappingContent;

impl ElementExt for WrappingContent {
    /** 一行的高度，单位为逻辑像素。 */
    fn height(&self) -> f32 {
        20.
    }
    /** 让预留宽度的变化可以由最终边界高度观察。 */
    fn height_for_width(&self, width: f32) -> f32 {
        if width >= 100. {
            20.
        } else if width >= 88. {
            40.
        } else {
            60.
        }
    }
    /** 只测试测量结果，无需绘制。 */
    fn paint(&self, _: Bounds, _: Option<Insets>, _: VisualState, _: &mut Vec<Command>) {}
}

/** 只有预留宽度读取信号，便于隔离测量缓存的影响。 */
#[derive(Clone)]
struct ScrollProbe {
    /** 从内容宽度中扣除的逻辑像素。 */
    reserved: Signal<f32>,
}

impl Component for ScrollProbe {
    /** 以公开组件入口装入可变宽度的自绘内容。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(WrappingContent).with_scroll_input(self.clone())
    }
}

impl ScrollInput for ScrollProbe {
    /** 在测量时读取本轮预留宽度。 */
    fn reserved_width(&self, _: f32, _: Option<Insets>) -> f32 {
        self.reserved.get()
    }
    /** 保持启用。 */
    fn disabled(&self) -> bool {
        false
    }
    /** 不参与焦点导航。 */
    fn focusable(&self) -> bool {
        false
    }
    /** 不处理命中。 */
    fn hit(&self, _: Bounds, _: f32, _: f32) -> bool {
        false
    }
    /** 无独立子视口。 */
    fn child_viewport(&self, _: Bounds, _: Option<Insets>, _: f32) -> Option<(Bounds, f32)> {
        None
    }
    /** 内容由根图元测量。 */
    fn scrolls_children(&self) -> bool {
        false
    }
    /** 不处理定位。 */
    fn reveal(&mut self, _: Bounds, _: Bounds) -> bool {
        false
    }
    /** 不处理滚动。 */
    fn scroll(&mut self, _: f32) -> bool {
        false
    }
    /** 不处理按键。 */
    fn key(&mut self, _: Key) -> bool {
        false
    }
    /** 不处理指针。 */
    fn pointer(&mut self, _: Bounds, _: Option<Insets>, _: Pointer) -> bool {
        false
    }
    /** 此示例没有待取消的手势。 */
    fn cancel(&mut self) {}
}

/** 在两份独立场景上对比持续增量和每次强制重新测量。 */
#[test]
fn reserved_width_and_measurement_cache() {
    let reserved = Signal::new(0.);
    let create = || {
        Node::component(
            "probe",
            Layout::default(),
            ScrollProbe {
                reserved: reserved.clone(),
            },
        )
        .mount()
    };
    let mut incremental = create();
    let mut full = create();
    let height = |scene: &mut Scene| {
        scene.layout(viewport(100.));
        scene.bounds_for(&["probe"]).unwrap().height
    };
    let mut observations = vec![];
    for width in [0., 12., 24., 12., 0.] {
        reserved.set(width);
        full.invalidate_layout();
        let pair = (height(&mut incremental), height(&mut full));
        observations.push(pair);
    }
    assert_eq!(
        observations,
        vec![(20., 20.), (40., 40.), (60., 60.), (40., 40.), (20., 20.)]
    );
}
