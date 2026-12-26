/*! 在测试阶段复用迁移器的 Rust 语法树，检查私有声明与非当前平台的代码。 */

use std::{fs, path::Path};
use syn::{
    Attribute,
    spanned::Spanned,
    visit::{self, Visit},
};

/** 按文件收集问题，使新增缺失项不会被其他文件修复的数量抵消。 */
struct Documentation<'a> {
    /** 与语法树字节偏移对应的源文件。 */
    source: &'a str,
    /** 缺少中文块文档的声明位置和种类。 */
    missing: Vec<(usize, &'static str)>,
}

impl Documentation<'_> {
    /** 只接受写在目标声明上的块文档，避免把字符串和相邻声明的注释计入。 */
    fn check(&mut self, item: &impl Spanned, attrs: &[Attribute], kind: &'static str) {
        let prefix = if kind == "文件" { "/*!" } else { "/**" };
        let present = attrs.iter().any(|attr| {
            if !attr.path().is_ident("doc") {
                return false;
            }
            let text = &self.source[attr.span().byte_range()];
            text.starts_with(prefix) && text.chars().any(|ch| ('一'..='龥').contains(&ch))
        });
        if !present {
            self.missing.push((item.span().start().line, kind));
        }
    }
}

impl<'ast> Visit<'ast> for Documentation<'_> {
    /** 文件首部说明模块职责，每个源码文件独立检查。 */
    fn visit_file(&mut self, file: &'ast syn::File) {
        self.check(file, &file.attrs, "文件");
        visit::visit_file(self, file);
    }

    /** 覆盖单元结构体、元组结构体及具名结构体。 */
    fn visit_item_struct(&mut self, item: &'ast syn::ItemStruct) {
        self.check(item, &item.attrs, "结构体");
        visit::visit_item_struct(self, item);
    }

    /** 元组和枚举变体的字段也需要说明。 */
    fn visit_field(&mut self, field: &'ast syn::Field) {
        self.check(field, &field.attrs, "字段");
    }

    /** 检查枚举本身，并继续进入变体。 */
    fn visit_item_enum(&mut self, item: &'ast syn::ItemEnum) {
        self.check(item, &item.attrs, "枚举");
        visit::visit_item_enum(self, item);
    }

    /** 枚举的每个选项应说明取值含义。 */
    fn visit_variant(&mut self, variant: &'ast syn::Variant) {
        self.check(variant, &variant.attrs, "枚举变体");
        visit::visit_variant(self, variant);
    }

    /** 检查特征的职责说明。 */
    fn visit_item_trait(&mut self, item: &'ast syn::ItemTrait) {
        self.check(item, &item.attrs, "特征");
        visit::visit_item_trait(self, item);
    }

    /** 同时覆盖带默认实现的方法和必需方法。 */
    fn visit_trait_item_fn(&mut self, item: &'ast syn::TraitItemFn) {
        self.check(item, &item.attrs, "特征方法");
        visit::visit_trait_item_fn(self, item);
    }

    /** 无论可见性如何，固有方法和特征实现均需说明。 */
    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        self.check(item, &item.attrs, "方法");
        visit::visit_impl_item_fn(self, item);
    }

    /** 检查回调和共享对象等别名的含义。 */
    fn visit_item_type(&mut self, item: &'ast syn::ItemType) {
        self.check(item, &item.attrs, "类型别名");
    }
}

fn check(source: &str) -> Vec<(usize, &'static str)> {
    let mut docs = Documentation {
        source,
        missing: Vec::new(),
    };
    docs.visit_file(&syn::parse_file(source).expect("无法解析 Rust 源码"));
    docs.missing
}

#[test]
fn recognizes_only_documentation_attached_to_the_declaration() {
    let fixture = r#"/*! 反例。 */
/** 已说明。 */
struct Entry(usize);
impl Entry {
    fn close() { let _ = "/** 这只是字符串 */"; }
}"#;
    assert_eq!(check(fixture), [(3, "字段"), (5, "方法")]);
}

#[test]
fn declarations_in_workspace_sources_have_chinese_block_docs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let mut files = Vec::new();
    for dir in ["apps", "components", "core", "include", "tools"] {
        super::collect(&root.join(dir), &mut files).unwrap();
    }
    files.sort();
    let mut errors = Vec::new();
    for file in files {
        let source = fs::read_to_string(&file).unwrap().replace("\r\n", "\n");
        let path = file.strip_prefix(root).unwrap();
        for (line, kind) in check(&source) {
            errors.push(format!("{}:{line} {kind}缺少中文块文档", path.display()));
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
