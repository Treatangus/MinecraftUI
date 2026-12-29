/*! 将声明期的局部值、环境与副作用绑定到实际挂载实例。 */

use crate::component::{ComponentEffect, ContextValues, SceneResources};
use crate::{Bounds, Component, ComponentContext, Element, Layout, Node, Rect, Signal};
use std::{any::Any, cell::RefCell, collections::HashMap, rc::Rc};

/** 保留两次声明之间仍然有效的数据。未再次声明的值在本轮结束时释放。 */
#[derive(Default)]
struct Memory {
    /** 上一轮保留、尚未被本轮重新使用的局部值。 */
    previous: HashMap<String, Box<dyn Any>>,
    /** 本轮仍由声明持有的局部值。 */
    current: HashMap<String, Box<dyn Any>>,
    /** 本轮收集、等待挂载后执行的资源初始化请求。 */
    effects: Vec<ComponentEffect>,
}

/** 每次 render 都拥有独立的环境。只有调用了组合 API 才分配局部状态表。 */
struct Frame {
    /** 本次挂载的局部存储，首次读取时按需创建。 */
    memory: Option<Rc<RefCell<Memory>>>,
    /** 本轮子内容继承的配置。 */
    values: ContextValues,
    /** 测量阶段维护的实际可用宽度。 */
    width: Option<Signal<f32>>,
    /** 布局显式指定的宽度，可在首次测量前使用。 */
    declared_width: Option<f32>,
    /** 在当前组件内创建的内容作用域序号。 */
    child: usize,
}

thread_local! {
    /** 保存绘制子组件时继承的上下文，嵌套挂载和异常退出后都要恢复外层值。 */
    static PAINT: RefCell<Option<ContextValues>> = const { RefCell::new(None) };
    /** 记录当前线程正在构建的组合帧。 */
    static CURRENT: RefCell<Option<Frame>> = const { RefCell::new(None) };
}

/** 退出内层组合时恢复上一层的声明现场。 */
struct Restore(/** 进入当前组合以前的声明现场。 */ Option<Frame>);

impl Drop for Restore {
    /** 正常返回或提前退出时都恢复外层声明。 */
    fn drop(&mut self) {
        CURRENT.set(self.0.take());
    }
}

/** 同一挂载实例的函数状态与结构体状态彼此独立。 */
#[derive(Default)]
pub(crate) struct CompositionState(
    /** 在该挂载实例的各轮声明之间复用的状态。 */ Option<Rc<RefCell<Memory>>>,
);

impl CompositionState {
    /** 执行本次组合、移交副作用并释放未被复用的旧值。 */
    pub(crate) fn render(
        &mut self,
        component: &dyn Component,
        context: &mut ComponentContext<'_>,
    ) -> Element {
        let frame = Frame {
            memory: self.0.take(),
            values: context.inherited.clone(),
            width: context.measured_width.clone(),
            declared_width: context.layout().width,
            child: 0,
        };
        let guard = Restore(CURRENT.replace(Some(frame)));
        let element = component.render(context);
        let frame = CURRENT.take().expect("当前组件声明期已结束");
        drop(guard);
        if context.measured_width.is_none() {
            *context.measured_width = frame.width;
        }
        self.0 = frame.memory;
        if let Some(memory) = &self.0 {
            let mut memory = memory.borrow_mut();
            context.effects.append(&mut memory.effects);
            let stale = std::mem::take(&mut memory.previous);
            memory.previous = std::mem::take(&mut memory.current);
            drop(memory);
            drop(stale);
        }
        element
    }
}

/** 为声明式构建器提供局部状态和生命周期。每个挂载实例各有一份。 */
#[derive(Clone)]
pub struct Composition {
    /** 同一挂载实例共享的局部值表。 */
    memory: Rc<RefCell<Memory>>,
    /** 此内容区域可访问的祖先配置。 */
    values: ContextValues,
    /** 该区域在当前组件声明中的次序。 */
    index: usize,
}

impl Default for Composition {
    /** 使用当前声明环境，没有外层声明时建立独立环境。 */
    fn default() -> Self {
        Self::current()
    }
}

/** 即时调用子内容与随后挂载的组件应读取到相同的祖先配置。 */
struct RestoreValues(/** 进入局部环境以前保留的祖先配置。 */ Option<ContextValues>);
impl Drop for RestoreValues {
    /** 退出局部声明后恢复外层配置。 */
    fn drop(&mut self) {
        if let Some(values) = self.0.take() {
            CURRENT.with_borrow_mut(|current| {
                if let Some(frame) = current {
                    frame.values = values;
                }
            });
        }
    }
}

impl Composition {
    /** 为父控件正在声明的子内容提供环境。退出时恢复外层配置。 */
    pub fn within<T: 'static, R>(value: Rc<T>, compose: impl FnOnce() -> R) -> R {
        let before = CURRENT.with_borrow_mut(|current| {
            current.as_mut().map(|frame| {
                let next = frame.values.extend(Some(value));
                std::mem::replace(&mut frame.values, next)
            })
        });
        let _guard = RestoreValues(before);
        compose()
    }

    /** 获取本轮组件的声明环境。场景挂载前创建的根声明独立拥有状态。 */
    pub fn current() -> Self {
        CURRENT.with_borrow_mut(|current| {
            if let Some(frame) = current {
                let index = frame.child;
                frame.child += 1;
                Self {
                    memory: frame.memory.get_or_insert_with(Default::default).clone(),
                    values: frame.values.clone(),
                    index,
                }
            } else {
                Self {
                    memory: Default::default(),
                    values: ContextValues::default()
                        .extend(Some(Rc::new(crate::Dispatcher::default())))
                        .extend(Some(Rc::new(crate::UiState::default()))),
                    index: 0,
                }
            }
        })
    }

    /** 让共享绘制函数也能查到所在子树的资源。结束时恢复上下文，不持有全局注册表。 */
    pub(crate) fn painting<R>(values: &ContextValues, draw: impl FnOnce() -> R) -> R {
        /** 结束绘制时恢复上层的环境。 */
        struct Pop(/** 绘制期间暂存的上层环境。 */ Option<ContextValues>);
        impl Drop for Pop {
            /** 离开绘制回调时恢复原有上下文。 */
            fn drop(&mut self) {
                PAINT.set(self.0.take());
            }
        }
        let _restore = Pop(PAINT.replace(Some(values.clone())));
        draw()
    }

    /** 在当前使用点读取祖先环境，不分配局部身份或推进声明次序。 */
    pub fn ambient<T: 'static>() -> Option<Rc<T>> {
        PAINT.with_borrow(|paint| match paint {
            Some(scope) => scope.get(),
            None => CURRENT.with_borrow(|current| current.as_ref()?.values.get()),
        })
    }

    /** 同一组件内部多次声明的独立内容需要区分来源。 */
    pub fn index(&self) -> usize {
        self.index
    }

    /** 查找最近祖先提供的同类型环境。 */
    pub fn inherited<T: 'static>(&self) -> Option<Rc<T>> {
        self.values.get()
    }

    /** 宿主当前视口。使用此方法的组合会在视口变化时重新声明。 */
    pub fn viewport(&self) -> Bounds {
        self.inherited::<SceneResources>()
            .map_or_else(Bounds::default, |scene| scene.viewport.get())
    }

    /** 窗口内容需要主动避让的逻辑边距，随配置和界面倍率响应式更新。 */
    pub fn safe_area(&self) -> crate::Insets {
        self.inherited::<SceneResources>()
            .map_or_else(Default::default, |scene| scene.safe_area.get())
    }

    /** 最近一次完成布局的组件内容宽度。只为实际读取者建立测量依赖。 */
    pub fn available_width(&self) -> f32 {
        let signal = CURRENT.with_borrow_mut(|current| {
            current.as_mut().map(|frame| {
                let fallback = frame
                    .declared_width
                    .unwrap_or_else(|| frame.values.viewport_bounds().width);
                frame
                    .width
                    .get_or_insert_with(|| Signal::new(fallback))
                    .clone()
            })
        });
        signal.map_or_else(|| self.viewport().width, |width| width.get())
    }

    /** 用户配置的缩放只应用一次。 */
    pub fn font_size(&self, base: f32) -> f32 {
        self.inherited::<SceneResources>()
            .map_or(base, |scene| base * scene.font_scale.get())
    }

    /** 以调用位置为单位复用状态。初始化期间不持有状态表的借用。 */
    pub fn remember<T: Clone + 'static>(
        &self,
        identity: String,
        reuse: impl FnOnce(&T) -> bool,
        initial: impl FnOnce() -> T,
    ) -> T {
        let old = self.memory.borrow_mut().previous.remove(&identity);
        let value = old
            .map(|old| {
                *old.downcast::<T>()
                    .unwrap_or_else(|_| panic!("局部状态 {identity} 的数据类型发生变化"))
            })
            .filter(reuse)
            .unwrap_or_else(initial);
        let mut memory = self.memory.borrow_mut();
        assert!(
            !memory.current.contains_key(&identity),
            "重复声明局部状态 {identity}"
        );
        memory.current.insert(identity, Box::new(value.clone()));
        value
    }

    /** 在整棵树更新后启动，依赖改变或声明移除时先清理旧资源。 */
    pub fn effect<D: PartialEq + 'static, C: FnOnce() + 'static>(
        &self,
        key: String,
        dependencies: D,
        setup: impl FnOnce() -> C + 'static,
    ) {
        let mut memory = self.memory.borrow_mut();
        assert!(
            !memory.effects.iter().any(|effect| effect.key == key),
            "重复声明副作用 {key}"
        );
        memory
            .effects
            .push(ComponentEffect::new(key, dependencies, setup));
    }

    /** 在首次声明之前导入宿主保留的轻量状态。 */
    pub fn restored(mut self, snapshot: &crate::UiSnapshot) -> Self {
        self.values = self
            .values
            .extend(Some(Rc::new(crate::UiState::restore(snapshot))));
        self
    }

    /** 只有一次声明的根节点也需要在实际挂载和卸载时执行副作用。 */
    pub fn root(&self, children: Vec<Node>) -> Node {
        let effects = std::mem::take(&mut self.memory.borrow_mut().effects);
        let root = if effects.is_empty() && self.memory.borrow().current.is_empty() {
            Node::column("", Layout::default(), 0., children)
        } else {
            Node::component_with_children(
                "",
                Layout::default(),
                RootEffects {
                    effects: RefCell::new(effects),
                    _memory: self.memory.clone(),
                },
                0.,
                children,
            )
        };
        let root = if let Some(state) = self.inherited::<crate::UiState>() {
            root.with_context(state)
        } else {
            root
        };
        if let Some(dispatcher) = self.inherited::<crate::Dispatcher>() {
            root.with_context(dispatcher)
        } else {
            root
        }
    }
}

/** 保存根声明的局部数据并把副作用交给挂载系统。 */
struct RootEffects {
    /** 根声明首次挂载时提交的副作用。 */
    effects: RefCell<Vec<ComponentEffect>>,
    /** 在根节点存续期间保留组合状态和异步接收者。 */
    _memory: Rc<RefCell<Memory>>,
}
impl Component for RootEffects {
    /** 将根级副作用交给当前挂载实例管理。 */
    fn render(&self, context: &mut ComponentContext<'_>) -> Element {
        context.effects.append(&mut self.effects.borrow_mut());
        Element::new(Rect::new(0.))
    }
}
