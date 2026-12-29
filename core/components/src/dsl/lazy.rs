/*! 按需挂载的普通组合函数与固定高度的 Ore 滚动面板。 */
use super::*;
use minecraftui_runtime::{LazyColumn, LazyList, LazyRow, ScrollController};

/** 普通组合与 Ore UI 滚动面板使用同一条目声明约定。 */
pub(super) fn item_nodes(compose: impl Fn(&mut Ui, usize)) -> impl Fn(usize) -> Vec<Node> {
    move |index| {
        let mut ui = Ui::new();
        compose(&mut ui, index);
        ui.into_nodes()
    }
}

impl Ui {
    /** 只为可见项目和附近的预取区创建组合。 */
    #[track_caller]
    pub fn lazy_column(
        &mut self,
        count: impl Into<Binding<usize>>,
        compose: impl Fn(&mut Ui, usize) + 'static,
    ) -> Builder<'_, LazyColumn> {
        let id = self.identity("lazy-column");
        self.component_with_identity(id, LazyColumn::new(count, item_nodes(compose)))
    }

    /** 横向列表使用相同的稳定键、测量、偏移和键盘策略。 */
    #[track_caller]
    pub fn lazy_row(
        &mut self,
        count: impl Into<Binding<usize>>,
        compose: impl Fn(&mut Ui, usize) + 'static,
    ) -> Builder<'_, LazyRow> {
        let id = self.identity("lazy-row");
        self.component_with_identity(id, LazyRow::new(count, item_nodes(compose)))
    }
}
impl<const H: bool> Builder<'_, LazyList<H>> {
    /** 绑定滚动控制器，允许应用跳转并读取锚点。 */
    pub fn controller(self, value: &ScrollController) -> Self {
        self.configure(|list| list.controller(value))
    }
    /** 为每个索引提供稳定的业务键，用于重排与滚动锚点恢复。 */
    pub fn item_key(self, key: impl Fn(usize) -> String + 'static) -> Self {
        self.configure(|list| list.item_key(key))
    }
    /** 声明固定条目尺寸。 */
    pub fn item_size(self, size: f32) -> Self {
        self.configure(|list| list.item_size(size))
    }
    /** 指定尚未测量的条目所占的预估尺寸。 */
    pub fn estimated_item_size(self, size: f32) -> Self {
        self.configure(|list| list.estimated_item_size(size))
    }
    /** 按数据索引提供已知的条目尺寸。 */
    pub fn item_size_by(self, size: impl Fn(usize) -> f32 + 'static) -> Self {
        self.configure(|list| list.item_size_by(size))
    }
    /** 限制卸载后可恢复的行数。未显式登记的本地状态照常释放。 */
    pub fn retain_state(self, count: usize) -> Self {
        self.configure(|list| list.retain_state(count))
    }
    /** 指定在可见窗口之外额外挂载的条目数量。 */
    pub fn overscan(self, count: usize) -> Self {
        self.configure(|list| list.overscan(count))
    }
    /** 禁用后保留布局，阻止用户操作。 */
    pub fn disabled(self, value: impl Into<Binding<bool>>) -> Self {
        self.configure(|list| list.disabled(value))
    }
}
