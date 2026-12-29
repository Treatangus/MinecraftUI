/*! 解析显式导入和带包名的路径。业务类型可以与控件重名，不能用全文替换做迁移。 */

use std::collections::{HashMap, HashSet};

use super::Audit;
use syn::{Ident, Item, Path, UseTree};

/** 只列出语义不变的公开类型名。设置行一类需改写业务逻辑的类型由主检查器报告。 */
fn renamed(name: &str) -> Option<&'static str> {
    Some(match name {
        "SliderValue" => "MinecraftSliderValue",
        "NumberInputLayout" => "MinecraftNumberInputLayout",
        "NumberBinding" => "MinecraftNumberBinding",
        "TextFieldVariant" => "MinecraftTextFieldVariant",
        "DialogCloseReason" => "MinecraftDialogCloseReason",
        "SnackbarCloseReason" => "MinecraftSnackbarCloseReason",
        "IndicatorPosition" => "MinecraftIndicatorPosition",
        "ListSelectionBinding" => "MinecraftListSelectionBinding",
        "SidebarDisplayMode" => "MinecraftSidebarDisplayMode",
        "TabWidthMode" => "MinecraftTabWidthMode",
        "TabIconPosition" => "MinecraftTabIconPosition",
        "CardVariant" => "MinecraftCardVariant",
        "ControlLabelPosition" => "MinecraftControlLabelPosition",
        "DuplicatePolicy" => "MinecraftDuplicatePolicy",
        "MinecraftAppbar" => "MinecraftAppBar",
        "MinecraftAppbarButton" => "MinecraftAppBarButton",
        "MinecraftAppbarIcon" => "MinecraftAppBarIcon",
        "MinecraftAppbarPosition" => "MinecraftAppBarPosition",
        "MinecraftTextarea" => "MinecraftTextArea",
        "MinecraftRow" => "MinecraftGridRow",
        "MinecraftCol" => "MinecraftGridColumn",
        "MinecraftButtonStyle" | "ButtonVariant" => "MinecraftButtonVariant",
        _ => return None,
    })
}

/** 记录导入前的类型与来源，用于区分显式别名、同名类型和旧按钮预设。 */
#[derive(Clone)]
struct Symbol {
    /** 原始包名，应用可只依赖控件包。 */
    library: String,
    /** 原始类型名，独立于源文件使用的局部别名。 */
    original: String,
    /** 需要同步改名的局部引用。显式别名始终保留。 */
    rename: Option<&'static str>,
}

/** 每个 Rust 模块独立收集导入，块内的局部导入只在该块内有效。 */
#[derive(Clone, Default)]
pub(super) struct Imports(
    /** 从当前词法作用域的本地名称到原始框架符号的映射。 */ HashMap<String, Symbol>,
);

/** 仅处理框架的公开重导出。 */
fn framework(name: &str) -> bool {
    matches!(name, "minecraftui" | "minecraftui_components")
}

/** 展开同组导入，同时保留类型名和 as 后的局部名。 */
fn collect<'a>(
    tree: &'a UseTree,
    prefix: &str,
    out: &mut Vec<(String, &'a Ident, Option<&'a Ident>)>,
) {
    match tree {
        UseTree::Path(path) => {
            let library = if prefix.is_empty() {
                path.ident.to_string()
            } else {
                "foreign".to_owned()
            };
            collect(&path.tree, &library, out);
        }
        UseTree::Group(group) => {
            for item in &group.items {
                collect(item, prefix, out)
            }
        }
        UseTree::Name(name) => out.push((prefix.to_owned(), &name.ident, None)),
        UseTree::Rename(rename) => {
            out.push((prefix.to_owned(), &rename.ident, Some(&rename.rename)))
        }
        UseTree::Glob(_) => {}
    }
}

impl Audit<'_> {
    /** 先取整个作用域的名称，再修改导入。两个旧按钮类型可同时出现，合并后仍保留不同的局部名。 */
    pub(super) fn imports<'a>(&mut self, items: impl Iterator<Item = &'a Item>) {
        let mut names = Vec::new();
        for item in items {
            if let Item::Use(import) = item {
                collect(&import.tree, "", &mut names);
            }
        }
        let mut taken: HashSet<String> = names
            .iter()
            .map(|(_, id, alias)| alias.unwrap_or(id).to_string())
            .collect();
        for (library, ident, alias) in names {
            let original = ident.to_string();
            let local = alias.unwrap_or(ident).to_string();
            let mut rename = None;
            if framework(&library)
                && let Some(new) = renamed(&original)
            {
                let mut target = new.to_owned();
                if alias.is_none() {
                    if taken.insert(target.clone()) {
                        rename = Some(new)
                    } else {
                        target = format!("{new} as {original}")
                    }
                }
                self.replace(ident.span().byte_range(), target);
            }
            self.imports.0.insert(
                local,
                Symbol {
                    library,
                    original,
                    rename,
                },
            );
        }
    }

    /** 求出框架类型的位置、所属包与原名。拒绝猜测业务模块中的同名类型。 */
    fn resolve(&self, path: &Path) -> Option<(usize, Symbol)> {
        let name = path.segments.first()?.ident.to_string();
        if framework(&name) {
            let original = path.segments.get(1)?.ident.to_string();
            return Some((
                1,
                Symbol {
                    library: name,
                    rename: renamed(&original),
                    original,
                },
            ));
        }
        let symbol = self.imports.0.get(&name)?;
        framework(&symbol.library).then(|| (0, symbol.clone()))
    }

    /** 识别应用显式导入、直接限定或传统简写的 Ui，排除第三方命名空间。 */
    pub(super) fn ui_path(&self, path: &Path, extra: usize) -> bool {
        if let Some((position, symbol)) = self.resolve(path) {
            return symbol.original == "Ui" && path.segments.len() == position + 1 + extra;
        }
        path.segments.len() == 1 + extra
            && path.segments[0].ident == "Ui"
            && !self.imports.0.contains_key("Ui")
    }

    /** 判断方法链是否从已确认的原生按钮构造器开始。 */
    pub(super) fn button(&self, call: &syn::ExprCall) -> Option<String> {
        let syn::Expr::Path(function) = call.func.as_ref() else {
            return None;
        };
        let (position, symbol) = self.resolve(&function.path)?;
        (symbol.original == "MinecraftButton"
            && function.path.segments.len() == position + 2
            && matches!(
                function.path.segments.last()?.ident.to_string().as_str(),
                "new" | "with_text"
            ))
        .then_some(symbol.library)
    }

    /** 同步迁移类型注解、枚举值、模式匹配与关联函数中的公共路径。 */
    pub(super) fn type_path(&mut self, path: &Path) {
        let Some((position, symbol)) = self.resolve(path) else {
            return;
        };
        if let Some(new) = symbol.rename {
            self.replace(path.segments[position].ident.span().byte_range(), new);
        }
        if symbol.original == "MinecraftButtonStyle"
            && let Some(value) = path.segments.get(position + 1)
        {
            let replacement = match value.ident.to_string().as_str() {
                "Green" => "Primary",
                "Gray" => "Secondary",
                "Red" => "Danger",
                "Plain" => "Text",
                _ => return,
            };
            self.replace(value.ident.span().byte_range(), replacement);
        }
    }
}
