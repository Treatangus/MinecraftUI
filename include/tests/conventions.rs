/*! 使用语法树检查所有目标平台上的 Rust 声明，保留源文件中的文档注释格式。 */

use std::{fs, path::Path};
use syn::{
    Attribute, ForeignItem, ImplItem, Item, TraitItem,
    spanned::Spanned,
    visit::{self, Visit},
};

/** 记录单个源文件的检查结果。 */
struct Documentation<'a> {
    /** 与语法树的字节偏移对应的源码。 */
    source: &'a str,
    /** 每个缺少中文块文档的声明所在行和种类。 */
    missing: Vec<(usize, &'static str)>,
}

impl Documentation<'_> {
    /** 只认当前声明的原始块文档，忽略普通注释、字符串与相邻声明的文档。 */
    fn check(&mut self, item: &impl Spanned, attrs: &[Attribute], kind: &'static str) {
        let prefix = if kind == "文件" { "/*!" } else { "/**" };
        let present = attrs.iter().any(|attr| {
            if !attr.path().is_ident("doc") {
                return false;
            }
            let text = &self.source[attr.span().byte_range()];
            text.starts_with(prefix) && text.chars().any(|ch| ('一'..='鿿').contains(&ch))
        });
        if !present {
            self.missing.push((item.span().start().line, kind));
        }
    }
}

impl<'ast> Visit<'ast> for Documentation<'_> {
    /** 每个文件都以 Rust 的内部文档注释说明本模块职责。 */
    fn visit_file(&mut self, file: &'ast syn::File) {
        self.check(file, &file.attrs, "文件");
        visit::visit_file(self, file);
    }

    /** 检查所有独立声明，继续遍历内联模块、局部函数和函数内常量。 */
    fn visit_item(&mut self, item: &'ast Item) {
        match item {
            Item::Mod(i) => self.check(i, &i.attrs, "模块"),
            Item::Struct(i) => self.check(i, &i.attrs, "结构体"),
            Item::Union(i) => self.check(i, &i.attrs, "联合体"),
            Item::Enum(i) => self.check(i, &i.attrs, "枚举"),
            Item::Trait(i) => self.check(i, &i.attrs, "特征"),
            Item::TraitAlias(i) => self.check(i, &i.attrs, "特征别名"),
            Item::Type(i) => self.check(i, &i.attrs, "类型别名"),
            Item::Const(i) => self.check(i, &i.attrs, "常量"),
            Item::Static(i) => self.check(i, &i.attrs, "静态变量"),
            Item::Fn(i) => self.check(i, &i.attrs, "函数"),
            Item::Macro(i) if i.ident.is_some() => self.check(i, &i.attrs, "宏定义"),
            _ => {}
        }
        visit::visit_item(self, item);
    }

    /** 覆盖具名字段、元组字段和枚举变体携带的数据。 */
    fn visit_field(&mut self, field: &'ast syn::Field) {
        self.check(field, &field.attrs, "字段");
        visit::visit_field(self, field);
    }

    /** 每个选项需要独立说明何时使用。 */
    fn visit_variant(&mut self, variant: &'ast syn::Variant) {
        self.check(variant, &variant.attrs, "枚举变体");
        visit::visit_variant(self, variant);
    }

    /** 同时覆盖带默认值和需要实现者提供的关联项。 */
    fn visit_trait_item(&mut self, item: &'ast TraitItem) {
        match item {
            TraitItem::Const(i) => self.check(i, &i.attrs, "关联常量"),
            TraitItem::Type(i) => self.check(i, &i.attrs, "关联类型"),
            TraitItem::Fn(i) => self.check(i, &i.attrs, "特征方法"),
            _ => {}
        }
        visit::visit_trait_item(self, item);
    }

    /** 兼顾固有实现与特征实现，构造器及链式属性均由方法声明检查。 */
    fn visit_impl_item(&mut self, item: &'ast ImplItem) {
        match item {
            ImplItem::Const(i) => self.check(i, &i.attrs, "关联常量"),
            ImplItem::Type(i) => self.check(i, &i.attrs, "关联类型"),
            ImplItem::Fn(i) => self.check(i, &i.attrs, "方法"),
            _ => {}
        }
        visit::visit_impl_item(self, item);
    }

    /** 即使宿主平台未启用，也检查其原生接口声明。 */
    fn visit_foreign_item(&mut self, item: &'ast ForeignItem) {
        match item {
            ForeignItem::Fn(i) => self.check(i, &i.attrs, "外部函数"),
            ForeignItem::Static(i) => self.check(i, &i.attrs, "外部静态变量"),
            ForeignItem::Type(i) => self.check(i, &i.attrs, "外部类型"),
            _ => {}
        }
        visit::visit_foreign_item(self, item);
    }

    /** 线程局部变量写在宏参数中，需要单独解析其声明。 */
    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        if mac
            .path
            .segments
            .last()
            .is_some_and(|part| part.ident == "thread_local")
        {
            let body: syn::File = syn::parse2(mac.tokens.clone()).expect("线程局部声明语法无效");
            for item in &body.items {
                self.visit_item(item);
            }
        }
    }
}

/** 返回源码中需要补充说明的行号和声明种类。 */
fn check(source: &str) -> syn::Result<Vec<(usize, &'static str)>> {
    let mut docs = Documentation {
        source,
        missing: Vec::new(),
    };
    docs.visit_file(&syn::parse_file(source)?);
    Ok(docs.missing)
}

/** 检查框架、应用与开发工具的源文件，忽略构建产物和符号链接。 */
fn inspect(path: &Path, errors: &mut Vec<String>) {
    if path.is_dir() {
        for entry in fs::read_dir(path).unwrap() {
            let entry = entry.unwrap();
            if !entry.file_type().unwrap().is_symlink() && entry.file_name() != "target" {
                inspect(&entry.path(), errors);
            }
        }
    } else if path.extension().is_some_and(|ext| ext == "rs") {
        let source = fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        for (line, kind) in check(&source).unwrap_or_else(|error| {
            panic!("{}:{} {error}", path.display(), error.span().start().line)
        }) {
            errors.push(format!("{}:{line} {kind}缺少中文块文档", path.display()));
        }
    }
}

/** 验证字符串及其他声明的文档无法代替所属声明的说明。 */
#[test]
fn recognizes_only_documentation_attached_to_the_declaration() {
    let fixture = r#"/*! 反例。 */
/** 已说明。 */
struct Entry(usize);
impl Entry {
    fn close() { let _ = "/** 这只是字符串 */"; }
}"#;
    assert_eq!(check(fixture).unwrap(), [(3, "字段"), (5, "方法")]);
}

/** 检查未激活的平台代码、关联项和宏内线程局部声明。 */
#[test]
fn checks_private_and_conditional_declarations() {
    let fixture = r#"/*! 反例。 */
#[cfg(any())] mod host {
    /// 格式不符。
    const MAX: usize = 1;
    /** English only. */ static START: usize = 0;
    fn prepare() {}
    macro_rules! task { () => {} }
    thread_local! { static HANDLE: usize = 0; }
    /** 对外契约。 */
    trait Provider { type Key; const ID: u32; fn read(); }
    unsafe extern "C" { fn open(); }
}"#;
    assert_eq!(
        check(fixture).unwrap(),
        [
            (2, "模块"),
            (3, "常量"),
            (5, "静态变量"),
            (6, "函数"),
            (7, "宏定义"),
            (8, "静态变量"),
            (10, "关联类型"),
            (10, "关联常量"),
            (10, "特征方法"),
            (11, "外部函数")
        ]
    );
}

/** 从工作区根目录核对私有、公开和非当前平台声明。 */
#[test]
fn declarations_in_workspace_sources_have_chinese_block_docs() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = package.parent().expect("include 应位于工作区根目录内");
    let mut errors = Vec::new();
    for dir in ["apps", "core", "tools"] {
        inspect(&root.join(dir), &mut errors);
    }
    for dir in ["src", "tests"] {
        inspect(&package.join(dir), &mut errors);
    }
    errors.sort();
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
