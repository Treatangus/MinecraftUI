/*! 验证命令复用不丢失信号订阅，也不会沿用已失效的分支。 */
use minecraftui_runtime::*;
use std::{cell::Cell, rc::Rc};

/** 跟踪绘制次数及动态分支订阅是否正确的测试元素。 */
#[derive(Clone)]
struct Probe {
    /** 已执行的绘制次数。 */
    paints: Rc<Cell<usize>>,
    /** 是否改用另一条颜色绑定。 */
    alternate: Signal<bool>,
    /** 默认分支读取的颜色。 */
    normal: Signal<u32>,
    /** 切换分支后读取的颜色。 */
    other: Signal<u32>,
}

impl Probe {
    /** 构造一份可独立观测的绘制依赖。 */
    fn new() -> Self {
        Self {
            paints: Default::default(),
            alternate: Signal::new(false),
            normal: Signal::new(0xffabc012),
            other: Signal::new(0xffef4500),
        }
    }
}

impl Component for Probe {
    /** 挂载用于验证绘制缓存的探针。 */
    fn render(&self, _: &mut ComponentContext<'_>) -> Element {
        Element::new(self.clone())
    }
}

impl ElementExt for Probe {
    /** 返回测试元素固定的逻辑高度。 */
    fn height(&self) -> f32 {
        50.
    }
    /** 记录一次绘制并只读取当前分支的颜色。 */
    fn paint(&self, bounds: Bounds, _: Option<Insets>, _: VisualState, out: &mut Vec<Command>) {
        self.paints.set(self.paints.get() + 1);
        let color = if self.alternate.get() {
            self.other.get()
        } else {
            self.normal.get()
        };
        out.push(Command::Rect {
            x: bounds.x,
            y: bounds.y,
            width: bounds.width,
            height: bounds.height,
            color,
        });
    }
}

/** 验证重复绘制只保留最新一帧的依赖。 */
#[test]
fn repeated_frames_preserve_only_the_latest_dependencies() {
    let first = Probe::new();
    let second = Probe::new();
    let mut scene = Node::column(
        "root",
        Layout::default(),
        10.,
        vec![
            Node::component("first", Layout::default(), first.clone()),
            Node::component("second", Layout::default(), second.clone()),
        ],
    )
    .mount();
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width: 240.,
        height: 320.,
    });
    let frame = FrameObserver::default();
    let wakes = Rc::new(Cell::new(0));
    let counter = wakes.clone();
    frame.set_waker(Some(Rc::new(move || counter.set(counter.get() + 1))));
    let draw = |scene: &Scene| {
        frame.track(|| {
            let mut commands = Vec::new();
            scene.paint(&mut commands);
            commands
        })
    };
    let initial = draw(&scene);
    assert_eq!(draw(&scene), initial);
    assert_eq!(
        scene.paint_stats(),
        PaintStats {
            recorded: 0,
            reused: 2,
            reused_commands: 2
        }
    );
    first.normal.set(0xff123456);
    assert_eq!(wakes.get(), 1);
    assert_ne!(draw(&scene), initial);
    assert_eq!((first.paints.get(), second.paints.get()), (2, 1));
    first.alternate.set(true);
    let changed = draw(&scene);
    assert_eq!(draw(&scene), changed);
    let before = wakes.get();
    first.normal.set(0xff112233);
    assert_eq!(before, wakes.get());
    first.other.set(0xff345678);
    assert_eq!(before + 1, wakes.get());
    let updated = draw(&scene);
    assert_eq!((first.paints.get(), second.paints.get()), (4, 1));
    scene.invalidate_layout();
    scene.tick(80);
    assert_eq!(draw(&scene), updated);
    assert_eq!((first.paints.get(), second.paints.get()), (5, 2));
}
/** 内层计算提前退出时移除它的依赖，后续读取继续归属外层窗口。 */
#[test]
fn interrupted_dependency_collection_restores_outer_reads() {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    let frame = FrameObserver::default();
    let wakes = Rc::new(Cell::new(0));
    let count = wakes.clone();
    frame.set_waker(Some(Rc::new(move || count.set(count.get() + 1))));
    let skipped = Signal::new(0);
    let visible = Signal::new(1);
    frame.track(|| {
        let result = catch_unwind(AssertUnwindSafe(|| {
            FrameObserver::default().track(|| {
                skipped.get();
                panic!("模拟嵌套绘制中断");
            });
        }));
        assert!(result.is_err());
        assert_eq!(visible.get(), 1);
    });
    skipped.set(1);
    assert_eq!(wakes.get(), 0);
    visible.set(2);
    assert_eq!(wakes.get(), 1);
}
