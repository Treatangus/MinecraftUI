/*! 两种阅读尺寸都引用正在使用的源文件。阅读模式与演示状态互相独立。 */
use super::{Example, Preview};
use minecraftui::{CrossAxisAlignment, MinecraftButtonVariant, MinecraftTabItem, Signal, Ui};

/** 在并排查看与放大阅读之间保留所选源码页。 */
#[derive(Clone)]
pub(super) struct Reader {
    /** 是否打开大尺寸源码阅读对话框。 */
    open: Signal<bool>,
    /** 当前选择的调用代码或控件实现标签。 */
    tab: Signal<String>,
}

impl Reader {
    /** 在当前组合中记住阅读面板状态。 */
    pub(super) fn new(ui: &mut Ui) -> Self {
        Self {
            open: ui.state(false),
            tab: ui.state("usage".into()),
        }
    }

    /** 手机首屏优先留给可操作的 View，两种源码一键打开。 */
    pub(super) fn shortcuts(&self, ui: &mut Ui, preview: &Preview) {
        ui.row().gap(6.).content(|ui| {
            for (id, label) in [
                ("usage", "combo_source_usage"),
                ("definition", "combo_view_impl"),
            ] {
                let reader = self.clone();
                ui.button(preview.text(label))
                    .test_tag(format!("open-{id}"))
                    .height(42.)
                    .font_size(15.)
                    .on_activate(move |_| {
                        reader.tab.set(id.to_owned());
                        reader.open.set(true);
                    });
            }
        });
    }

    /** 显示调用方式和实现源码两个切换项。 */
    fn tabs(&self, ui: &mut Ui, preview: &Preview) {
        ui.button_tabs()
            .test_tag("source-tabs")
            .items(vec![
                MinecraftTabItem::new("usage", preview.text("combo_callsite")),
                MinecraftTabItem::new("definition", preview.text("combo_implement")),
            ])
            .font_size(15.)
            .bind_selection(&self.tab);
    }

    /** 在宽屏示例旁显示源码和放大阅读入口。 */
    pub(super) fn inspector(
        &self,
        ui: &mut Ui,
        preview: &Preview,
        example: &'static Example,
        width: f32,
    ) {
        let reader = self.clone();
        let open = self.open.clone();
        let label = preview.text("combo_fullscreen");
        let target = preview.viewport_size.get().1;
        ui.column().width(width.max(1.)).gap(8.).content(|ui| {
            self.tabs(ui, preview);
            ui.panel()
                .body_height((target * 0.40).clamp(215., 420.))
                .gap(6.)
                .content(move |ui| reader.code(ui, example, false))
                .footer(move |ui| {
                    let open = open.clone();
                    ui.button(label.clone())
                        .height(38.)
                        .font_size(14.)
                        .test_tag("open-source")
                        .on_activate(move |_| {
                            open.set(true);
                        });
                });
        });
    }

    /** 使用自定义 Dialog 放大代码。头部、切换和关闭均可操作，正文独立滚动。 */
    pub(super) fn dialog(&self, ui: &mut Ui, preview: &Preview, example: &'static Example) {
        let reader = self.clone();
        let state = preview.clone();
        ui.dialog()
            .bind_open(&self.open)
            .width(940.)
            .show(move |ui| {
                let close = reader.open.clone();
                let height = (state.viewport_size.get().1 - 222.).clamp(100., 660.);
                ui.column()
                    .gap(10.)
                    .test_tag("source-reader")
                    .content(|ui| {
                        ui.row()
                            .gap(8.)
                            .align(CrossAxisAlignment::Center)
                            .content(|ui| {
                                ui.text(state.text("combo_view_source"))
                                    .font_size(19.)
                                    .wrap(true);
                                ui.button(state.text("combo_close"))
                                    .height(40.)
                                    .width(90.)
                                    .variant(MinecraftButtonVariant::Secondary)
                                    .test_tag("close-source")
                                    .on_activate(move |_| {
                                        close.set(false);
                                    });
                            });
                        reader.tabs(ui, &state);
                        let reader = reader.clone();
                        ui.panel()
                            .body_height(height)
                            .gap(6.)
                            .content(move |ui| reader.code(ui, example, true));
                    });
            });
    }

    /** 按阅读区域展示所选示例的真实源码。 */
    fn code(&self, ui: &mut Ui, example: &'static Example, full: bool) {
        let tab = self.tab.clone();
        ui.view(move |ui| {
            let definition = tab.get() == "definition";
            let file = if definition {
                example.path.to_owned()
            } else {
                format!("combinations/{}.rs", example.id)
            };
            let source = if definition {
                example.source
            } else {
                example.usage
            };
            ui.column()
                .gap(8.)
                .test_tag(if definition {
                    "view-source"
                } else {
                    "view-usage"
                })
                .content(|ui| {
                    ui.text(file).font_size(14.).color(0xffa5df87).wrap(true);
                    ui.divider().color(0xff58595a);
                    /* 侧栏从函数开始，放大阅读保留模块说明、导入与事件声明。 */
                    let start = if full {
                        0
                    } else {
                        let prefix = if definition {
                            "pub fn "
                        } else {
                            "pub(super) fn "
                        };
                        source.find(prefix).unwrap_or_default()
                    };
                    rust_code(ui, &source[start..]);
                });
        });
    }
}

/** 注释、声明和表达式使用不同亮度，保留原有空行与缩进。 */
pub(in crate::showcase) fn rust_code(ui: &mut Ui, source: &str) {
    ui.column().content(|ui| {
        for line in source.trim().lines() {
            let token = line.trim_start();
            let color = if token.starts_with("//") || token.starts_with("/*") {
                0xffafc0a6
            } else if token.starts_with("pub ")
                || token.starts_with("pub(")
                || token.starts_with("fn ")
            {
                0xffa5df87
            } else if token.starts_with("use ") || token.starts_with("let ") {
                0xff96d2ee
            } else {
                0xfff4f4f1
            };
            if line.is_empty() {
                ui.text("").height(8.);
            } else {
                ui.text(line.to_owned())
                    .font_size(14.)
                    .color(color)
                    .wrap(true);
            }
        }
    });
}
