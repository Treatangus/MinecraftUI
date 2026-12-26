/*! 表单与输入的独立示例。页面用法及文档站共用这些函数。 */
use minecraftui::*;

/** 自动补全的最小可运行示例。 */
pub fn autocomplete(ui: &mut Ui) {
    ui.autocomplete()
        .clearable(true)
        .placeholder("Search")
        .icon_size(20.0)
        .options(vec![
            MinecraftSelectOption::new("forest", "Forest").icon("mc-world"),
        ]);
}

/** 复选框的最小可运行示例。 */
pub fn checkbox(ui: &mut Ui) {
    let coordinates = ui.state(false);
    ui.checkbox()
        .text("Show coordinates")
        .bind_checked(coordinates);
}

/** 文件输入的最小可运行示例。 */
pub fn file_input(ui: &mut Ui) {
    ui.file_input()
        .accept(".png,.jpg")
        .multiple(true)
        .variant(MinecraftFileInputVariant::Compact);
}

/** 表单的最小可运行示例。 */
pub fn form(ui: &mut Ui) {
    let name = ui.state(String::new());
    let field = name.clone();
    ui.form()
        .validate_on(MinecraftValidateOn::Submit)
        .field("name", name, String::new(), |value| {
            value.is_empty().then(|| "Enter a name".to_owned())
        })
        .content(move |ui| {
            ui.text_field().bind_text(&field);
        })
        .actions(|form, ui| {
            ui.button("Submit").on_activate(move |_| {
                form.submit();
            });
        });
}

/** 表单字段的最小可运行示例。 */
pub fn form_field(ui: &mut Ui) {
    ui.form_field()
        .name("name")
        .label("World name")
        .required(true)
        .hint("Enter a unique name")
        .content(|ui| {
            ui.text_field();
        });
}

/** 数值输入框的最小可运行示例。 */
pub fn number_input(ui: &mut Ui) {
    ui.number_input()
        .label("Item count")
        .min(0.0)
        .max(64.0)
        .step(4.0)
        .layout(MinecraftNumberInputLayout::Horizontal)
        .default_value(24.0);
}

/** 单选项的最小可运行示例。 */
pub fn radio(ui: &mut Ui) {
    let mode = ui.state(0_usize);
    ui.radio()
        .text("Creative")
        .rotate(true)
        .option(1)
        .bind_selection(mode);
}

/** 单选组的最小可运行示例。 */
pub fn radio_group(ui: &mut Ui) {
    ui.radio_group()
        .options(vec![
            MinecraftRadioOption::new(0, "Survival"),
            MinecraftRadioOption::new(1, "Creative"),
        ])
        .default_selection(0);
}

/** 选择器的最小可运行示例。 */
pub fn select(ui: &mut Ui) {
    let difficulty = ui.state(Some("easy".to_owned()));
    ui.select()
        .bind_value(difficulty)
        .height(34.0)
        .label("Difficulty")
        .presentation(MinecraftSelectPresentation::Auto)
        .icon_size(24.0)
        .options(vec![
            MinecraftSelectOption::new("easy", "Easy")
                .description("Start here")
                .icon("mc-home")
                .icon_size(18.0),
            MinecraftSelectOption::new("normal", "Normal").icon("mc-world"),
            MinecraftSelectOption::new("hard", "Hard").icon("mc-warning"),
        ]);
}

/** 多行文本域的最小可运行示例。 */
pub fn text_area(ui: &mut Ui) {
    ui.text_area()
        .placeholder("World notes")
        .min_rows(3)
        .max_rows(6)
        .show_counter(true)
        .max_length(120)
        .auto_grow(true);
}

/** 单行输入框的最小可运行示例。 */
pub fn text_field(ui: &mut Ui) {
    let name = ui.state(String::new());
    ui.text_field()
        .placeholder("World name")
        .clearable(true)
        .max_length(32)
        .show_counter(true)
        .bind_text(name);
}
