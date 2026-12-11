//! 为子树提供按控件类型划分的默认属性。

use std::{
    any::{Any, TypeId},
    collections::HashMap,
    rc::Rc,
};

use minecraftui_core::{Binding, Component, ComponentContext, Element, Layout, Node, Rect};

use crate::minecraft_app::ShellSlot;

/// 同一控件类型的默认值使用调用者约定的结构体。
#[derive(Clone, Default)]
pub struct MinecraftDefaults(HashMap<TypeId, Rc<dyn Any>>);

impl MinecraftDefaults {
    pub fn with<C: Component, T: 'static>(mut self, defaults: T) -> Self {
        self.0.insert(TypeId::of::<C>(), Rc::new(defaults));
        self
    }

    pub fn get<C: Component, T: 'static>(&self) -> Option<&T> {
        self.0.get(&TypeId::of::<C>())?.downcast_ref()
    }
}

/// 在一组子组件中覆盖指定控件类型的默认值。
#[derive(Default)]
pub struct MinecraftDefaultsProvider {
    defaults: Option<Binding<MinecraftDefaults>>,
    content: Option<ShellSlot>,
}

impl MinecraftDefaultsProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn defaults(mut self, defaults: impl Into<Binding<MinecraftDefaults>>) -> Self {
        self.defaults = Some(defaults.into());
        self
    }

    pub fn content(mut self, content: impl Fn() -> Vec<Node> + 'static) -> Self {
        self.content = Some(Rc::new(content));
        self
    }
}

impl Component for MinecraftDefaultsProvider {
    fn render(&self, cx: &mut ComponentContext<'_>) -> Element {
        let mut merged = cx
            .inherited::<MinecraftDefaults>()
            .as_deref()
            .cloned()
            .unwrap_or_default();
        if let Some(defaults) = &self.defaults {
            merged.0.extend(defaults.get().0);
        }
        let children = self.content.as_ref().map_or_else(Vec::new, |slot| slot());
        let scope = Node::column("defaults", Layout::default(), 0.0, children)
            .with_context(Rc::new(merged));
        Element::new(Rect::new(0.0)).with_children(0.0, vec![scope])
    }
}
