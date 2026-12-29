/*! 供自定义宿主使用的列布局构造器。 */
use crate::{Component, Control, Layout, Node, Scene};

/** 自定义宿主可直接挂载的一列底层控件或组件。 */
#[derive(Default)]
pub struct Column {
    /** 按声明次序排列的子节点。 */
    children: Vec<Node>,
    /** 相邻子节点之间的非负留白。 */
    gap: f32,
}
impl Column {
    /** 创建无间距的空列。 */
    pub fn new() -> Self {
        Self::default()
    }
    /** 指定相邻子节点间的逻辑距离。 */
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.max(0.0);
        self
    }
    /** 添加一个实现底层控件协议的值。 */
    pub fn child(mut self, child: impl Control + 'static) -> Self {
        let id = self.children.len().to_string();
        self.children
            .push(Node::control(id, Layout::default(), child));
        self
    }
    /** 将独立的组件值添加到纵向容器。 */
    pub fn component(mut self, child: impl Component) -> Self {
        let id = self.children.len().to_string();
        self.children
            .push(Node::component(id, Layout::default(), child));
        self
    }
    /** 消费声明并创建可持续布局和交互的场景。 */
    pub fn mount(self) -> Scene {
        Node::column("", Layout::default(), self.gap, self.children).mount()
    }
}
