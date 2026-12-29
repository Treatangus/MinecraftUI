/*! 只依赖 minecraftui-runtime 的自绘元素，宿主可将命令交给任意渲染器。 */
use minecraftui_runtime::{
    Bounds, Command, Component, ComponentContext, Element, ElementExt, Insets, Layout, Node,
    VisualState,
};

/** 自定义进度条。 */
#[derive(Clone, Copy)]
struct Meter {
    /** 已完成的比例，范围从 0 到 1。 */
    progress: f32,
}

impl Component for Meter {
    /** 返回参与常规布局的自绘元素。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(*self)
    }
}

impl ElementExt for Meter {
    /** 进度条占用的逻辑高度。 */
    fn height(&self) -> f32 {
        8.
    }

    /** 使用布局结果决定实际绘制范围，不依赖窗口、主题和后端。 */
    fn paint(&self, area: Bounds, _: Option<Insets>, _: VisualState, output: &mut Vec<Command>) {
        output.push(Command::Rect {
            x: area.x,
            y: area.y,
            width: area.width * self.progress.clamp(0., 1.),
            height: area.height,
            color: 0xff5d9e37,
        });
    }
}

/** 无显示设备也可检查自绘元素的命令。 */
fn main() {
    let mut scene = Node::component("meter", Layout::default(), Meter { progress: 0.25 }).mount();
    scene.layout(Bounds {
        width: 240.,
        height: 80.,
        ..Bounds::default()
    });
    let mut commands = Vec::new();
    scene.paint(&mut commands);
    assert!(
        commands
            .iter()
            .any(|command| matches!(command, Command::Rect { width, .. } if *width == 60.))
    );
}
