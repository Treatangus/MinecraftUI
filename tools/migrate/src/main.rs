/*! 基于 Rust 语法树检查 0.4 项目。默认只报告，显式指定版本与写入开关才落盘。 */
/** 迁移前后公开符号的对应关系。 */
mod symbols;

use std::{
    env, fs,
    ops::Range,
    path::{Path, PathBuf},
};
use syn::{
    Expr, ExprMethodCall, Lit,
    spanned::Spanned,
    visit::{self, Visit},
};

/** 精确覆盖原文件的字节区间，不重新打印注释和未涉及的表达式。 */
struct Change {
    /** 在原文件 UTF-8 内容中的半开字节范围。 */
    area: Range<usize>,
    /** 替换该区间的 Rust 源码。 */
    text: String,
}

/** 隐藏当前模式重新声明的名称，包括元组与结构解构中的局部绑定。 */
struct Shadow<'a>(/** 外层已确认的界面接收者。 */ &'a mut Vec<String>);

impl<'ast> Visit<'ast> for Shadow<'_> {
    /** 新绑定遮蔽同名的外层值，离开作用域后由调用者恢复。 */
    fn visit_pat_ident(&mut self, pat: &'ast syn::PatIdent) {
        self.0.retain(|name| pat.ident != name);
        visit::visit_pat_ident(self, pat);
    }
}

/** 在一个 Rust 文件内收集已确认的迁移修改和需要人工复核的位置。 */
struct Audit<'a> {
    /** 去掉文件头后的原始文本，用于恢复注释和精确字节范围。 */
    source: &'a str,
    /** 输出诊断时使用的原文件路径。 */
    path: &'a Path,
    /** 已经确认安全的局部替换，最终按偏移倒序应用。 */
    changes: Vec<Change>,
    /** 必须由开发者检查的歧义位置数量。 */
    review: usize,
    /** 是否将原有的静态标识保留为自动化测试标签。 */
    tags: bool,
    /** 当前作用域已确认为框架 Ui 的变量名。 */
    receivers: Vec<String>,
    /** 调用者是否已明确指定输入来自旧版语法。 */
    legacy: bool,
    /** 当前模块与嵌套块中的导入和别名。 */
    imports: symbols::Imports,
}

impl Audit<'_> {
    /** 按方法名报告暂时无法自动转换的调用。 */
    fn note(&mut self, call: &ExprMethodCall, message: &str) {
        self.review_name(&call.method, message);
    }

    /** 报告原始文件的行列和复核原因，并计入本轮检查。 */
    fn review_name(&mut self, ident: &syn::Ident, message: &str) {
        let position = ident.span().start();
        eprintln!(
            "{}:{}:{}  {}  {message}",
            self.path.display(),
            position.line,
            position.column + 1,
            ident
        );
        self.review += 1;
    }

    /** 登记一次替换，遍历完成前保持原始字节位置不变。 */
    fn replace(&mut self, area: Range<usize>, text: impl Into<String>) {
        self.changes.push(Change {
            area,
            text: text.into(),
        });
    }

    /** 从入口到配置方法检查整条调用链，出现参数歧义时保留原文。 */
    fn inspect(&mut self, top: &ExprMethodCall) {
        let mut call = top;
        let mut chain = Vec::new();
        while let Expr::MethodCall(previous) = call.receiver.as_ref() {
            chain.push(call);
            call = previous;
        }
        if let Expr::Call(constructor) = call.receiver.as_ref()
            && self.button(constructor).is_some()
        {
            for entry in std::iter::once(call).chain(chain) {
                if let Some(name) = property_name("button", &entry.method.to_string()) {
                    self.replace(entry.method.span().byte_range(), name);
                }
            }
            return;
        }
        let Expr::Path(receiver) = call.receiver.as_ref() else {
            return;
        };
        if !self
            .receivers
            .iter()
            .any(|name| receiver.path.is_ident(name.as_str()))
        {
            return;
        }
        if call.turbofish.is_some() {
            self.note(call, "请手动迁移显式泛型实参");
            return;
        }
        let name = call.method.to_string();
        let expected = match name.as_str() {
            "setting_item" => {
                self.note(call, "设置业务已迁往应用，请改用普通组合函数");
                return;
            }
            "scope" | "component" | "skin_viewer" | "menu" | "tooltip" | "pop_host"
            | "named_icon" | "svg_icon" | "list_item" | "file_input" => 2,
            "icon" | "snackbar" | "loading_mask" | "overlay" | "dialog" | "confirm" | "drawer" => 3,
            "virtual_scroll" => 4,
            "row" | "column" | "locale_provider" | "oreui_theme" | "form" | "form_field"
            | "number_input" | "button" | "switch" | "slider" | "text" | "checkbox" | "radio"
            | "radio_group" | "text_field" | "textarea" | "select" | "autocomplete"
            | "scroll_view" | "badge" | "chip" | "icon_frame" | "card" | "app" | "layout"
            | "section" | "main" | "header" | "appbar" | "appbar_button" | "appbar_icon"
            | "list" | "sidebar" | "breadcrumbs" | "pagination" | "table" | "data_table"
            | "tabs" | "button_tabs" | "stepper" | "expansion_panel" | "expansion_panels"
            | "avatar" | "card_item" | "card_title" | "card_subtitle" | "card_text"
            | "card_actions" | "panel" | "spacer" | "progress" | "spinner" | "skeleton"
            | "container" | "grid_row" | "grid_column" | "formatted_text" | "divider" | "link"
            | "alert" | "icon_button" | "image" => 1,
            _ => return,
        };
        if call.args.len() != expected {
            return;
        }
        if !self.legacy
            && let Some(label) = content_property(&name)
            && !chain.iter().any(|entry| entry.method == label)
        {
            return;
        }
        let old_id = &call.args[0];
        if !matches!(old_id,Expr::Lit(literal) if matches!(literal.lit, Lit::Str(_))) {
            self.note(call, "动态身份需使用 ui.key 或 items_by_key 并检查业务值");
            return;
        }
        let raw = &self.source[old_id.span().byte_range()];
        if chain
            .iter()
            .any(|item| item.method == "id" || item.method == "test_tag")
        {
            self.note(call, "混用旧标识和新标签，请核对该调用所用的框架版本");
            return;
        }
        let method = match name.as_str() {
            "scope" => "view",
            "appbar" => "app_bar",
            "appbar_button" => "app_bar_button",
            "appbar_icon" => "app_bar_icon",
            "textarea" => "text_area",
            "named_icon" => "icon",
            "icon" => "icon_from_set",
            other => other,
        };
        let property = content_property(method);
        let start = call.method.span().byte_range().start;
        let end = call.paren_token.span.close().byte_range().end;
        let tag = if self.tags {
            format!(".test_tag({raw})")
        } else {
            String::new()
        };
        let first = old_id.span().byte_range();
        let next = call
            .args
            .iter()
            .nth(1)
            .map(|value| value.span().byte_range().start)
            .unwrap_or(end);
        if self.comment(start..first.start) || self.comment(first.end..next) {
            self.note(call, "删除旧标识会涉及注释，请手动确认");
            return;
        }
        if let Some(property) = property {
            let mut values = chain
                .iter()
                .filter(|item| item.method == property && item.args.len() == 1);
            let Some(label) = values.next() else {
                self.note(call, "唯一参数可能是旧 ID 或新内容，请核对文案或图源");
                return;
            };
            if values.next().is_some() {
                self.note(call, "重复设置内容，请核对最终值");
                return;
            }
            if !std::ptr::eq(*chain.last().unwrap(), *label)
                && !matches!(label.args[0], Expr::Lit(_))
            {
                self.note(call, "移动内容表达式可能改变求值次序，请手动确认");
                return;
            }
            let value = label.args[0].span().byte_range();
            let property = label.dot_token.span.byte_range().start
                ..label.paren_token.span.close().byte_range().end;
            if self.comment(property.start..value.start) || self.comment(value.end..property.end) {
                self.note(call, "保留带注释的内容配置，请手动迁移");
                return;
            }
            let argument = &self.source[value];
            self.replace(start..end, format!("{method}({argument}){tag}"));
            self.replace(property, "");
        } else if matches!(
            method,
            "dialog" | "confirm" | "overlay" | "drawer" | "loading_mask"
        ) {
            let binding = call.args[1].span().byte_range();
            let viewport = call.args[2].span().byte_range();
            if self.comment(binding.end..viewport.start) {
                self.note(call, "参数之间包含注释，需保留注释和原求值顺序");
                return;
            }
            self.replace(start..binding.start, format!("{method}().bind_open(&("));
            self.replace(binding.end..viewport.start, ")).viewport(");
            if !tag.is_empty() {
                self.replace(end..end, tag);
            }
        } else if method == "menu" {
            self.replace(start..next, "menu().bind_open(");
            if !tag.is_empty() {
                self.replace(end..end, tag);
            }
        } else if method == "snackbar" {
            /* 文案将移到打开信号之前，只有字面量不会改变原求值顺序。 */
            let open = call.args[1].span().byte_range();
            let text = call.args[2].span().byte_range();
            if !matches!(call.args[2], Expr::Lit(_))
                || self.comment(open.end..text.start)
                || self.comment(text.end..end)
            {
                self.note(call, "消息文案可能改变求值顺序或包含注释，请手动迁移到 snackbar(text).bind_open(open)");
                return;
            }
            let value = &self.source[text];
            self.replace(start..open.start, format!("snackbar({value}).bind_open("));
            self.replace(open.end..end, format!("){tag}"));
        } else if method == "file_input" {
            self.replace(start..next, "file_input().picker(");
            if !tag.is_empty() {
                self.replace(end..end, tag);
            }
        } else if method == "virtual_scroll" {
            /* 旧行构造器直接返回 Node，保留底层签名，避免猜测行闭包内部的业务逻辑。 */
            self.replace(
                start..next,
                "component(minecraftui::MinecraftVirtualScroll::new(",
            );
            self.replace(end..end, format!("){tag}"));
        } else if expected == 1 {
            self.replace(start..end, format!("{method}(){tag}"));
        } else {
            self.replace(start..next, format!("{method}("));
            if !tag.is_empty() {
                self.replace(end..end, tag);
            }
        }
        for entry in chain {
            let key = entry.method.to_string();
            match (method, key.as_str()) {
                ("text_field" | "text_area", "filter") if entry.args.len() == 1 => {
                    if let Expr::Path(value) = &entry.args[0] {
                        let mut segments = value.path.segments.iter().rev();
                        if let (Some(last), Some(owner)) = (segments.next(), segments.next())
                            && last.ident == "All"
                            && owner.ident == "MinecraftTextFilter"
                            && segments.next().is_none_or(|prefix| {
                                prefix.ident == "minecraftui"
                                    || prefix.ident == "minecraftui_components"
                            })
                        {
                            self.replace(last.ident.span().byte_range(), "Text");
                        }
                    }
                }
                ("layout", "appbar") => self.remove_child_id(entry, "app_bar", 2),
                ("grid_row", "col") => self.remove_child_id(entry, "column", 3),
                ("expansion_panel", "value") => {
                    self.note(entry, "选中值由面板组的 panel(value, panel) 传入")
                }
                ("expansion_panels", "panel") if entry.args.len() == 2 => {
                    let mut panel = &entry.args[1];
                    while let Expr::MethodCall(configure) = panel {
                        if configure.method == "value" {
                            self.note(
                                configure,
                                "将面板的显式选中值移至 panel 的第一个参数，请保留原业务值的类型",
                            );
                            break;
                        }
                        panel = &configure.receiver;
                    }
                }
                _ => {}
            }
            if let Some(new) = property_name(method, &key) {
                self.replace(entry.method.span().byte_range(), new);
            }
            if key == "on_activate"
                && entry.args.len() == 1
                && let Expr::Closure(callback) = &entry.args[0]
                && callback.inputs.is_empty()
            {
                let at = callback.or2_token.span.byte_range().start;
                self.replace(at..at, "_");
            }
        }
    }

    /** 只移除明确为字面量的旧子节点 ID，保留列配置、应用栏和组合函数的求值顺序。 */
    fn remove_child_id(&mut self, call: &ExprMethodCall, method: &str, arity: usize) {
        if call.args.len() != arity
            || call.turbofish.is_some()
            || !matches!(&call.args[0], Expr::Lit(literal) if matches!(literal.lit, Lit::Str(_)))
        {
            self.note(call, "动态子项需核对重复次序与局部分组，请手动迁移");
            return;
        }
        let range = call.method.span().byte_range().start..call.args[1].span().byte_range().start;
        if self.comment(range.clone()) {
            self.note(call, "旧子项标识附近有注释，请手动迁移");
            return;
        }
        self.replace(range, format!("{method}("));
    }

    /** 判断删除或重排指定字节区间是否会损坏源码注释。 */
    fn comment(&self, range: Range<usize>) -> bool {
        let text = &self.source[range];
        text.contains("//") || text.contains("/*")
    }

    /** 允许多层引用，拒绝其他模块的同名界面类型。 */
    fn is_ui(&self, ty: &syn::Type) -> bool {
        match ty {
            syn::Type::Reference(reference) => self.is_ui(&reference.elem),
            syn::Type::Path(path) => self.ui_path(&path.path, 0),
            _ => false,
        }
    }

    /** 旧的双参数按钮默认绿色。原位拆分参数可以保留闭包体、捕获和注释。 */
    fn constructor(&mut self, call: &syn::ExprCall) {
        let Some(library) = self.button(call) else {
            return;
        };
        let Expr::Path(path) = call.func.as_ref() else {
            return;
        };
        let name = &path.path.segments.last().unwrap().ident;
        if name == "with_text" && call.args.len() == 1 {
            self.replace(name.span().byte_range(), "new");
        } else if name == "new" && call.args.len() == 2 {
            let gap = call.args[0].span().byte_range().end..call.args[1].span().byte_range().start;
            if let Expr::Closure(callback) = &call.args[1]
                && callback.inputs.is_empty()
                && !self.comment(gap.clone())
            {
                self.replace(
                    gap,
                    format!(").variant({library}::MinecraftButtonVariant::Primary).on_activate("),
                );
                let at = callback.or2_token.span.byte_range().start;
                self.replace(at..at, "_");
            } else {
                self.review_name(
                    name,
                    "旧按钮默认绿色。请使用 Primary 并保留原回调的求值时机和注释",
                );
            }
        }
    }

    /** 在显式 Ui 类型或已确认的框架组合位置识别闭包入参。其他参数可遮蔽外层同名变量。 */
    fn closure(&mut self, closure: &syn::ExprClosure, inferred: Option<usize>) {
        let saved = self.receivers.clone();
        for (index, argument) in closure.inputs.iter().enumerate() {
            Shadow(&mut self.receivers).visit_pat(argument);
            let (pat, ui) = match argument {
                syn::Pat::Type(typed) => (&*typed.pat, self.is_ui(&typed.ty)),
                pat => (pat, inferred == Some(index)),
            };
            if ui && let syn::Pat::Ident(id) = pat {
                self.receivers.push(id.ident.to_string());
            }
        }
        visit::visit_expr_closure(self, closure);
        self.receivers = saved;
    }

    /** 只处理明确声明为 Ui 的参数和构造局部变量。避免改写其他库的同名方法。 */
    fn arguments(&mut self, signature: &syn::Signature) {
        self.receivers.clear();
        for argument in &signature.inputs {
            if let syn::FnArg::Typed(arg) = argument
                && let syn::Pat::Ident(pattern) = &*arg.pat
                && self.is_ui(&arg.ty)
            {
                self.receivers.push(pattern.ident.to_string());
            }
        }
    }
}

/** 受控件类型和回调形参个数约束，避免将业务事件的入参当成 Ui。 */
fn ui_parameter(control: &str, method: &str, arity: usize) -> Option<usize> {
    match (control, method, arity) {
        ("tabs" | "button_tabs", "content", 2) | ("dialog" | "form", "actions", 2) => Some(1),
        ("stepper", "content", 3) => Some(2),
        ("select", "current_content", 2)
        | ("menu", "trigger_content", 2)
        | ("items_by_key", "items_by_key", 2) => Some(0),
        ("grid_row", "col" | "column", 1)
        | (
            "card" | "card_item",
            "prepend" | "title" | "subtitle" | "append" | "item" | "text",
            1,
        )
        | ("panel" | "card" | "alert", "actions", 1)
        | ("drawer" | "panel", "header" | "footer", 1)
        | ("appbar" | "app_bar" | "header", "leading" | "left" | "right", 1)
        | ("layout", "top" | "bottom" | "start" | "end", 1)
        | ("image", "placeholder" | "fallback", 1)
        | (
            _,
            "content" | "base" | "scope" | "view" | "provide" | "provide_shared" | "key" | "show"
            | "trigger_content" | "popup_content" | "expanded_content" | "anchor_content"
            | "no_data_content" | "loading_content" | "title_content" | "bottom_content"
            | "leading_content" | "trailing_content" | "footer_content" | "left_content"
            | "right_content",
            1,
        ) => Some(0),
        _ => None,
    }
}

/** 根据原属性及接收控件选择迁移后的内容属性。 */
fn content_property(method: &str) -> Option<&'static str> {
    match method {
        "button" | "text" | "chip" | "link" | "alert" | "formatted_text" => Some("text"),
        "icon_frame" => Some("icon"),
        "image" => Some("src"),
        _ => None,
    }
}

/** 属性只能在对应的构造器链上更名，业务对象的同名方法保持原样。 */
fn property_name(control: &str, method: &str) -> Option<&'static str> {
    Some(match (control, method) {
        ("list", "bind_single" | "bind_multiple") => "bind_selection",
        ("list", "show_radio") => "show_indicator",
        ("list_item", "label") => "title",
        ("list_item", "subtitle") => "description",
        ("list_item", "left_content")
        | ("card" | "card_item", "prepend")
        | ("app_bar", "leading") => "leading_content",
        ("list_item", "right_content") | ("card" | "card_item", "append") => "trailing_content",
        ("list_item", "bottom_content") => "footer_content",
        ("button", "style") => "variant",
        ("button", "leading_icon") => "icon",
        ("app_bar", "right") => "actions",
        ("card" | "card_item", "title") => "title_content",
        ("card" | "card_item", "subtitle") => "supporting_content",
        ("card" | "card_item", "subtitle_text") => "description",
        ("number_input", "bind_optional_value") => "bind_value",
        ("text_area", "rows") => "min_rows",
        ("dialog" | "confirm", "show_close") => "show_close_button",
        ("dialog", "body_padding") => "content_padding",
        ("dialog", "action_padding") => "actions_padding",
        _ => return None,
    })
}

impl<'ast> Visit<'ast> for Audit<'_> {
    /** 先登记顶层导入，再按语法树检查实际使用位置。 */
    fn visit_file(&mut self, file: &'ast syn::File) {
        self.imports(file.items.iter());
        visit::visit_file(self, file);
    }
    /** 按模块隔离导入与别名，离开后恢复外层作用域。 */
    fn visit_item_mod(&mut self, module: &'ast syn::ItemMod) {
        if let Some((_, items)) = &module.content {
            let outer = std::mem::take(&mut self.imports);
            self.imports(items.iter());
            visit::visit_item_mod(self, module);
            self.imports = outer;
        }
    }
    /** 只改写能确认来源的框架路径和枚举成员。 */
    fn visit_path(&mut self, path: &'ast syn::Path) {
        self.type_path(path);
        visit::visit_path(self, path);
    }
    /** 检查直接构造器的迁移规则并继续访问其参数。 */
    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        self.constructor(call);
        visit::visit_expr_call(self, call);
    }
    /** 从普通函数签名重新确定界面变量。 */
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        let saved = std::mem::take(&mut self.receivers);
        self.arguments(&item.sig);
        visit::visit_item_fn(self, item);
        self.receivers = saved;
    }
    /** 从实现方法的显式形参确定可迁移的接收者。 */
    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        let saved = std::mem::take(&mut self.receivers);
        self.arguments(&item.sig);
        visit::visit_impl_item_fn(self, item);
        self.receivers = saved;
    }
    /** 隔离块内使用的局部导入和变量遮蔽。 */
    fn visit_block(&mut self, block: &'ast syn::Block) {
        let saved = self.receivers.clone();
        let mut items = block
            .stmts
            .iter()
            .filter_map(|stmt| match stmt {
                syn::Stmt::Item(item @ syn::Item::Use(_)) => Some(item),
                _ => None,
            })
            .peekable();
        let outer = items.peek().map(|_| self.imports.clone());
        if outer.is_some() {
            self.imports(items);
        }
        visit::visit_block(self, block);
        if let Some(outer) = outer {
            self.imports = outer;
        }
        self.receivers = saved;
    }
    /** 先检查初始化表达式，再登记构造结果和名称遮蔽。 */
    fn visit_local(&mut self, local: &'ast syn::Local) {
        visit::visit_local(self, local);
        let (pat, typed) = match &local.pat {
            syn::Pat::Type(typed) => (&*typed.pat, self.is_ui(&typed.ty)),
            pat => (pat, false),
        };
        Shadow(&mut self.receivers).visit_pat(pat);
        if let syn::Pat::Ident(binding) = pat {
            let constructed = local.init.as_ref().is_some_and(|initial| {
                matches!(&*initial.expr,Expr::Call(call)
                    if matches!(&*call.func,Expr::Path(path) if self.ui_path(&path.path,1) &&
                        path.path.segments.last().is_some_and(|method|method.ident=="new")))
            });
            if typed || constructed {
                self.receivers.push(binding.ident.to_string());
            }
        }
    }
    /** 普通闭包只信任显式标注为 Ui 的形参。 */
    fn visit_expr_closure(&mut self, closure: &'ast syn::ExprClosure) {
        self.closure(closure, None);
    }

    /** 匹配分支的绑定只在当前守卫和分支体内生效。 */
    fn visit_arm(&mut self, arm: &'ast syn::Arm) {
        let saved = self.receivers.clone();
        Shadow(&mut self.receivers).visit_pat(&arm.pat);
        visit::visit_arm(self, arm);
        self.receivers = saved;
    }

    /** let 链先访问右侧表达式，从下一项条件开始遮蔽已绑定的名称。 */
    fn visit_expr_let(&mut self, binding: &'ast syn::ExprLet) {
        visit::visit_expr_let(self, binding);
        Shadow(&mut self.receivers).visit_pat(&binding.pat);
    }

    /** 条件中的绑定只在成功分支可见，失败分支继续使用外层的界面对象。 */
    fn visit_expr_if(&mut self, branch: &'ast syn::ExprIf) {
        let saved = self.receivers.clone();
        self.visit_expr(&branch.cond);
        self.visit_block(&branch.then_branch);
        self.receivers = saved;
        if let Some((_, otherwise)) = &branch.else_branch {
            self.visit_expr(otherwise);
        }
    }

    /** 退出 while let 后恢复条件中被遮蔽的接收者。 */
    fn visit_expr_while(&mut self, loop_expr: &'ast syn::ExprWhile) {
        let saved = self.receivers.clone();
        visit::visit_expr_while(self, loop_expr);
        self.receivers = saved;
    }

    /** 循环模式在遍历表达式求值之后才生效。 */
    fn visit_expr_for_loop(&mut self, loop_expr: &'ast syn::ExprForLoop) {
        self.visit_expr(&loop_expr.expr);
        let saved = self.receivers.clone();
        Shadow(&mut self.receivers).visit_pat(&loop_expr.pat);
        self.visit_block(&loop_expr.body);
        self.receivers = saved;
    }

    /** 报告需要人工迁出的业务类型及已精简的扩展依赖。 */
    fn visit_ident(&mut self, ident: &'ast syn::Ident) {
        let advice = match ident.to_string().as_str() {
            "Dimens" => "删除通用页面尺寸依赖，改由应用定义页面尺寸",
            "SettingItemLayout" | "MinecraftSettingItem" => "将业务设置行迁入应用的组合函数",
            "MinecraftListItemExt" => "列表项已提供内置组合方法，请移除扩展导入",
            _ => return,
        };
        self.review_name(ident, advice);
    }
    /** 每条调用链只转换一次，并检查各层参数中的嵌套声明。 */
    fn visit_expr_method_call(&mut self, top: &'ast ExprMethodCall) {
        self.inspect(top);
        let mut base = top;
        while let Expr::MethodCall(parent) = &*base.receiver {
            base = parent;
        }
        let control = match &*base.receiver {
            Expr::Path(receiver)
                if self
                    .receivers
                    .iter()
                    .any(|name| receiver.path.is_ident(name.as_str())) =>
            {
                Some(base.method.to_string())
            }
            _ => None,
        };
        let mut call = top;
        loop {
            for (index, argument) in call.args.iter().enumerate() {
                if let (Some(control), Expr::Closure(closure)) = (&control, argument)
                    && index + 1 == call.args.len()
                {
                    self.closure(
                        closure,
                        ui_parameter(control, &call.method.to_string(), closure.inputs.len()),
                    );
                } else {
                    self.visit_expr(argument);
                }
            }
            match call.receiver.as_ref() {
                Expr::MethodCall(parent) => call = parent,
                other => {
                    visit::visit_expr(self, other);
                    break;
                }
            }
        }
    }
}

/** 解析源码并生成互不重叠的替换，保留无法确定语义的写法。 */
fn migrate(
    path: &Path,
    source: &str,
    tags: bool,
    legacy: bool,
) -> Result<(String, usize, usize), String> {
    let bom = source.starts_with('\u{feff}');
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let (header, source) = if source.starts_with("#!") && !source.starts_with("#![") {
        source.split_at(source.find('\n').unwrap_or(source.len()))
    } else {
        ("", source)
    };
    let parsed = syn::parse_file(source).map_err(|error| format!("{} {error}", path.display()))?;
    let mut audit = Audit {
        path,
        source,
        tags,
        review: 0,
        changes: Vec::new(),
        receivers: Vec::new(),
        imports: symbols::Imports::default(),
        legacy,
    };
    audit.visit_file(&parsed);
    audit.changes.sort_by_key(|change| change.area.start);
    let count = audit.changes.len();
    let mut result = source.to_string();
    let mut boundary = source.len();
    for change in audit.changes.into_iter().rev() {
        if change.area.end > boundary {
            return Err(format!("{} 存在重叠修改", path.display()));
        }
        boundary = change.area.start;
        result.replace_range(change.area, &change.text);
    }
    syn::parse_file(&result)
        .map_err(|error| format!("{} 迁移后语法无效 {error}", path.display()))?;
    result.insert_str(0, header);
    if bom {
        result.insert(0, '\u{feff}');
    }
    Ok((result, count, audit.review))
}

/** 递归收集指定路径中的 Rust 源文件。 */
fn collect(path: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("输入不存在 {}", path.display()));
    }
    if path.is_symlink() {
        return Ok(());
    }
    if path.is_dir() {
        for entry in fs::read_dir(path).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if !matches!(
                entry.file_name().to_str(),
                Some("target" | ".git" | ".ainqh")
            ) {
                collect(&entry.path(), files)?;
            }
        }
    } else if path.extension().is_some_and(|extension| extension == "rs") {
        files.push(path.to_owned());
    }
    Ok(())
}

/** 解析迁移选项并汇总替换和需人工检查的位置。 */
fn main() -> Result<(), String> {
    let mut paths = Vec::new();
    let mut check = false;
    let mut apply = false;
    let mut legacy = false;
    let mut tags = false;
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--apply" => apply = true,
            "--from-0.4" => legacy = true,
            "--test-tags" => tags = true,
            "--check" => check = true,
            path if path.starts_with('-') => return Err(format!("未知选项 {path}")),
            path => collect(Path::new(path), &mut paths)?,
        }
    }
    if paths.is_empty() || (apply && (check || !legacy)) {
        return Err("用法 minecraftui-migrate [--check | --from-0.4 --apply] [--test-tags] <Rust 文件或目录>".to_owned());
    }
    paths.sort();
    paths.dedup();
    let mut pending = Vec::new();
    let mut total = 0;
    let mut review = 0;
    for path in paths {
        let source = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let (updated, count, unresolved) = migrate(&path, &source, tags, legacy)?;
        review += unresolved;
        if count > 0 {
            total += count;
            println!("{}  {count} 处可迁移", path.display());
            pending.push((path, updated));
        }
    }
    println!(
        "{} 份文件，{total} 处可迁移，{} 处需人工检查",
        pending.len(),
        review
    );
    if apply {
        for (path, source) in pending {
            fs::write(path, source).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/** 验证自动迁移保留原有行为和源码格式。 */
#[cfg(test)]
mod tests {
    use super::*;

    /** 对内存中的 Rust 片段应用迁移补丁。 */
    fn patch(source: &str) -> (String, usize, usize) {
        migrate(Path::new("example.rs"), source, true, true).unwrap()
    }

    /** 验证字节偏移能保留中文、字节序标记、注释及原始字符串。 */
    #[test]
    fn byte_offsets_preserve_unicode_bom_comments_raw_strings_and_business_values() {
        let source = "\u{feff}// 中文\r\nfn demo(ui:&mut Ui){ ui.list_item(\"旧身份\", route.id()).label(\"森林\").subtitle(\"🌲\"); }\r\n";
        let expected = "\u{feff}// 中文\r\nfn demo(ui:&mut Ui){ ui.list_item(route.id()).test_tag(\"旧身份\").title(\"森林\").description(\"🌲\"); }\r\n";
        let result = patch(source);
        assert_eq!(result.0, expected);
        assert_eq!(result.2, 0);
        let code = r##"fn demo(ui: &mut Ui){ui.link("website").text(r#"https://example.com/a"#).href(route.url());}"##;
        assert_eq!(
            patch(code).0,
            r##"fn demo(ui: &mut Ui){ui.link(r#"https://example.com/a"#).test_tag("website").href(route.url());}"##
        );
    }

    /** 验证遇到歧义或有副作用的表达式时保留源码。 */
    #[test]
    fn ambiguous_or_effectful_changes_do_not_modify_source() {
        let src = r#"fn demo(ui:&mut Ui){
            ui.button("possibly label");
            ui.text(format!("row-{i}")).text(title());
            ui.button("x").text("a").text("b");
            ui.image("x").width(expensive()).src(load());
            ui.slider(/* keep */ "v");
            ui.button("old").text(/* note */ "save");
            ui.setting_item("profile");
        }"#;
        let result = patch(src);
        assert_eq!((result.0.as_str(), result.1, result.2), (src, 0, 7));
    }

    /** 核对窗口层中的局部视口、绑定及求值顺序。 */
    #[test]
    fn window_layers_keep_local_viewports_bindings_and_expression_order() {
        let source = r#"fn page(ui:&mut Ui) {
            ui.overlay("preview",open.clone(),size());
            ui.drawer("side",drawer,(300.,260.));
            ui.loading_mask("busy",loading,(300.,260.));
            ui.menu("actions",menu);
            ui.snackbar("saved",saved,"Saved");
            ui.snackbar("later",visible(),status_text());
        }"#;
        let (out, _, review) = patch(source);
        assert_eq!(review, 1);
        for fragment in [
            "overlay().bind_open(&(open.clone())).viewport(size())",
            "drawer().bind_open(&(drawer)).viewport((300.,260.))",
            "loading_mask().bind_open(&(loading)).viewport((300.,260.))",
            r#"menu().bind_open(menu).test_tag("actions")"#,
            r#"snackbar("Saved").bind_open(saved).test_tag("saved")"#,
            r#"ui.snackbar("later",visible(),status_text())"#,
        ] {
            assert!(out.contains(fragment), "{out}");
        }
    }

    /** 验证作用域绑定、回调和对话框的打开语义。 */
    #[test]
    fn scope_binding_callbacks_and_dialog_open_preserve_semantics() {
        let src = r#"fn demo(view:&mut Ui){
            view.scope("main",|view|{
                view.button("button").text("OK").on_activate(move || run());
                view.dialog("dialog",state.open.clone(),(400.,300.)).show_close(true);
                view.list("list").bind_multiple(selected);
            });
        }"#;
        let (out, _, review) = patch(src);
        assert_eq!(review, 0);
        assert!(out.contains("view.view(|view|"));
        assert!(
            out.contains(r#"view.button("OK").test_tag("button").on_activate(move |_| run())"#)
        );
        assert!(out.contains(".bind_open(&(state.open.clone())).viewport((400.,300.))"));
        assert!(out.contains(".show_close_button(true)"));
        assert!(out.contains(".bind_selection(selected)"));
        assert_eq!(patch(&out).0, out);
    }

    /** 保留文件选择器显式指定的宿主通道。 */
    #[test]
    fn file_input_preserves_explicit_host_channels() {
        let (out, _, issues) = patch(
            r#"use minecraftui::Ui;
            fn view(ui: &mut Ui) {
                ui.file_input("open", service.clone()).multiple(true);
                ui.file_input().required(true);
            }"#,
        );
        assert_eq!(issues, 0);
        assert!(out.contains("ui.file_input().picker(service.clone())"));
        assert!(out.contains("ui.file_input().required(true)"));
    }

    /** 仅改写已知编辑器和类型上的文本过滤属性。 */
    #[test]
    fn text_filter_rewrite_is_scoped_to_known_editors_and_type() {
        let source = r#"fn demo(ui:&mut Ui) {
            ui.text_field("name").filter(MinecraftTextFilter::All);
            ui.textarea("notes").filter(minecraftui::MinecraftTextFilter::All);
            ui.text_field("external").filter(custom::MinecraftTextFilter::All);
            let scope = Scope::All;
        }"#;
        let (changed, _, review) = patch(source);
        assert_eq!(review, 0);
        assert_eq!(changed.matches("MinecraftTextFilter::Text").count(), 2);
        assert!(changed.contains("custom::MinecraftTextFilter::All"));
        assert!(changed.contains("Scope::All"));
    }

    /** 核对子节点迁移后的配置与业务值。 */
    #[test]
    fn structural_children_keep_configuration_and_business_values() {
        let src = r#"fn demo(ui:&mut Ui){
            ui.layout("frame").appbar("bar", toolbar());
            ui.grid_row("grid").col("video", options(), |ui| { ui.switch("x"); });
            ui.expansion_panels("group").panel("world", make_panel());
        }"#;
        let (changed, _, review) = patch(src);
        assert_eq!(review, 0);
        assert!(changed.contains(".app_bar(toolbar())"));
        assert!(changed.contains(".column(options(), |ui|"));
        assert!(changed.contains(r#".panel("world", make_panel())"#));
        assert_eq!(patch(&changed).0, changed);
        let sensitive = r#"fn demo(ui:&mut Ui){
            ui.grid_row("grid").col(key(), column, draw);
            ui.layout("frame").appbar(/* keep */ "bar", bar);
            ui.expansion_panels("group").panel("world", make_panel().value(9));
        }"#;
        let (changed, _, review) = patch(sensitive);
        assert_eq!(review, 3);
        assert!(changed.contains(".col(key(), column, draw)"));
        assert!(changed.contains(".appbar(/* keep */"));
        assert!(changed.contains(".value(9)"));
    }

    /** 跳过无关接收者和已经迁移的界面接口。 */
    #[test]
    fn unrelated_receivers_and_new_ui_apis_are_untouched() {
        let source = r#"fn demo(ui:&mut Backend){ui.slider("business");}
        fn widget(ui:&mut Ui){
            ui.text("hello");ui.button("Save").icon("save");ui.list_item("world").title("World");
            let ui=service();ui.row("other");
        }"#;
        assert_eq!(
            migrate(Path::new("input.rs"), source, false, false).unwrap(),
            (source.to_owned(), 0, 0)
        );
    }

    /** 区分界面参数与同名遮蔽的业务值。 */
    #[test]
    fn distinguishes_ui_parameters_from_shadowed_business_values() {
        let source = r#"fn screen(ui:&mut Ui) {
            ui.row("row").content(|inner| inner.switch("active"));
            ui.dialog("dlg", open, area).actions(|ui, actions| {
                ui.slider("business");
                actions.slider("real");
            });
            backend.map(|ui| ui.switch("business"));
            ui.button("b").text("Run").on_click(|ui| ui.switch("business"));
            other.content(|ui| ui.slider("business"));
            for ui in list {ui.slider("business");}
            match data { Some(ui) => ui.switch("business"), None => () }
            {let (ui,_) = data; ui.slider("business");}
            ui.switch("outside");
        }"#;
        let (out, _, review) = patch(source);
        assert_eq!(review, 0);
        assert!(out.contains(r#"inner.switch().test_tag("active")"#));
        assert!(out.contains(r#"actions.slider().test_tag("real")"#));
        assert!(out.contains(r#"ui.switch().test_tag("outside")"#));
        assert_eq!(out.matches(r#"ui.switch("business")"#).count(), 3);
        assert_eq!(out.matches(r#"ui.slider("business")"#).count(), 4);
    }

    /** 验证条件模式绑定不会泄漏至其他分支和循环外。 */
    #[test]
    fn conditional_pattern_scope_ends_before_else_and_after_loop() {
        let source = r#"fn page(ui:&mut Ui) {
            if let Some(ui) = source(ui.switch("lookup")) && ui.switch("business") {
                ui.slider("business");
            } else if enabled {
                ui.switch("failure");
            }
            while let Some((_, ui)) = stream.next() {
                ui.slider("business");
            }
            ui.slider("after");
        }"#;
        let (out, _, review) = patch(source);
        assert_eq!(review, 0);
        for expected in [
            r#"ui.switch().test_tag("lookup")"#,
            r#"ui.switch().test_tag("failure")"#,
            r#"ui.slider().test_tag("after")"#,
            r#"ui.switch("business")"#,
        ] {
            assert!(out.contains(expected), "{out}");
        }
        assert_eq!(out.matches(r#"ui.slider("business")"#).count(), 2);
    }

    /** 保留按钮配色和底层构造器回调。 */
    #[test]
    fn button_colors_and_raw_constructor_callbacks_survive_migration() {
        let src = r#"use minecraftui::{MinecraftButton as Action, MinecraftButtonStyle as Paint, ButtonVariant, Ui};
        fn form(ui:&mut Ui){
            ui.button("a").text("红色").style(Paint::Red);
            ui.icon_button("b").variant(ButtonVariant::Text);
            let _=Action::new("保存", move || submit(1,2));
            let _=minecraftui::MinecraftButton::with_text("取消").style(minecraftui::MinecraftButtonStyle::Gray);
            let _=Action::with_text("清除").style(Paint::Plain);
        }"#;
        let (out, _, review) = patch(src);
        assert_eq!(review, 0);
        for expected in [
            "MinecraftButtonVariant as Paint, MinecraftButtonVariant",
            ".variant(Paint::Danger)",
            ".variant(MinecraftButtonVariant::Text)",
            r#"Action::new("保存").variant(minecraftui::MinecraftButtonVariant::Primary).on_activate(move |_| submit(1,2))"#,
            r#"MinecraftButton::new("取消").variant(minecraftui::MinecraftButtonVariant::Secondary)"#,
            r#"Action::new("清除").variant(Paint::Text)"#,
        ] {
            assert!(out.contains(expected), "{out}");
        }
        assert_eq!(patch(&out).0, out);
    }

    /** 保留本地类型别名并忽略其他模块的同名类型。 */
    #[test]
    fn imported_types_keep_local_aliases_and_ignore_foreign_modules() {
        let code = r#"use minecraftui::{MinecraftRow, MinecraftButtonStyle, ButtonVariant};
        fn paint(style:MinecraftButtonStyle)->ButtonVariant{ ButtonVariant::Text }
        mod business {
            use crm::{Ui,MinecraftButtonStyle, MinecraftRow};
            fn form(ui:&mut Ui, item: MinecraftRow){
                ui.button("a").text("red").style(MinecraftButtonStyle::Red);
                crm::MinecraftButton::new("old", || {});
            }
        }
        fn foreign(ui:&mut other::Ui){ui.row("id");}
        fn other() {let mut ui=other::Ui::new(); ui.row("id");}
        "#;
        let (out, _, review) = patch(code);
        assert_eq!(review, 0);
        assert!(out.contains(
            "MinecraftGridRow, MinecraftButtonVariant, MinecraftButtonVariant as ButtonVariant"
        ));
        assert!(out.contains("paint(style:MinecraftButtonVariant)->ButtonVariant"));
        assert_eq!(
            out.split_once("mod business").unwrap().1,
            code.split_once("mod business").unwrap().1
        );
    }

    /** 无法确定原始回调用途时保留注释和求值顺序。 */
    #[test]
    fn ambiguous_raw_callback_preserves_comments_and_evaluation() {
        let code = r#"fn screen(){
            minecraftui::MinecraftButton::new("first", /* action */ || go());
            minecraftui::MinecraftButton::new("second", choose_action());
        }"#;
        assert_eq!(patch(code), (code.to_owned(), 0, 2));
    }

    /** 验证本地构造器和脚本首行不影响 UTF-8 偏移。 */
    #[test]
    fn local_constructors_and_shebangs_keep_utf8_positions() {
        let s = "#!/usr/bin/env rust-script\nfn main(){ let mut ui=Ui::new(); ui.switch(\"音量\").text(\"允许音效\"); }";
        assert_eq!(
            patch(s).0,
            s.replace("switch(\"音量\")", "switch().test_tag(\"音量\")")
        );
    }
}
