/*! 可以单独挂载的简短示例。示例与应用的完整展示页面在相同的编译环境下检查。 */
#[cfg(test)]
use minecraftui::Ui;
/** 基础控件的独立示例。页面用法及文档站共用这些函数。 */
pub mod basic;
/** 卡片的独立示例。页面用法及文档站共用这些函数。 */
pub mod cards;
/** 配置的独立示例。页面用法及文档站共用这些函数。 */
pub mod configuration;
/** 数据与媒体的独立示例。页面用法及文档站共用这些函数。 */
pub mod data;
/** 反馈的独立示例。页面用法及文档站共用这些函数。 */
pub mod feedback;
/** 表单与输入的独立示例。页面用法及文档站共用这些函数。 */
pub mod forms;
/** 布局与滚动的独立示例。页面用法及文档站共用这些函数。 */
pub mod layout;
/** 导航的独立示例。页面用法及文档站共用这些函数。 */
pub mod navigation;
/** 浮层与对话框的独立示例。页面用法及文档站共用这些函数。 */
pub mod overlays;

/** 示例的完整源码或函数体。完整页面示例由对应的交互测试驱动。 */
pub(crate) struct Example {
    /** 编译时嵌入的实际示例源文件。 */
    pub(crate) file: &'static str,
    /** 要摘取的函数签名起始片段，空值表示展示整份文件。 */
    pub(crate) function: Option<&'static str>,
    /** 测试时用于实际挂载和绘制该示例的调用入口。 */
    #[cfg(test)]
    pub(crate) run: Option<fn(&mut Ui)>,
}
impl Example {
    /** 展示共享的完整 Rust 模块。 */
    pub(crate) const fn file(file: &'static str) -> Self {
        Self {
            file,
            function: None,
            #[cfg(test)]
            run: None,
        }
    }
    /** 保留字面量、注释和多行格式，仅去掉函数声明的一级缩进。 */
    pub(crate) fn source(&self) -> std::borrow::Cow<'static, str> {
        let Some(name) = self.function else {
            return self.file.into();
        };
        let (_, body) = self.file.split_once(name).expect("示例函数存在");
        let (_, body) = body.split_once('{').expect("示例函数有主体");
        let (body, _) = body.split_once("\n}").expect("示例函数结束括号独占一行");
        body.lines()
            .skip(1)
            .map(|line| line.strip_prefix("    ").unwrap_or(line))
            .collect::<Vec<_>>()
            .join("\n")
            .into()
    }
}
