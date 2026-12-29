/*! 构造与常规行高匹配的图标节点。 */
use crate::MinecraftIcon;
use minecraftui_runtime::{Binding, Layout, Node};

/** 创建按资源名查找图标的节点。 */
pub(crate) fn named_icon(icon: &Binding<String>) -> Node {
    Node::component(
        "icon",
        Layout::default().with_width(24.).with_height(24.),
        MinecraftIcon::named(icon.clone()).size(24.),
    )
}
