/*! 命名空间、参数、语言切换、回退顺序和布局方向。 */
use minecraftui::{Catalog, LanguageTag, prelude::*};
use std::sync::Arc;

/** 用于测试数量变化和语言切换的任务消息。 */
const TASKS: MessageKey = MessageKey::new("app.tasks");

/** 验证语言偏好按顺序匹配并保留自定义语言。 */
#[test]
fn preferences_match_order_and_keep_user_defined_languages() {
    let mut catalog = Catalog::default();
    catalog.extend_namespace(
        "zh-Hans",
        "app",
        [("hello".into(), "你好".to_owned())].into(),
    );
    catalog.extend_namespace("fr", "app", [("hello".into(), "Bonjour".to_owned())].into());
    assert_eq!(
        catalog
            .select_language(None, &["nl", "zh_CN", "fr-CA"], "en")
            .as_str(),
        "zh-hans"
    );
    assert_eq!(
        catalog
            .select_language(None, &["zh-Hant", "fr-CA"], "en")
            .as_str(),
        "fr"
    );
    assert_eq!(
        catalog
            .select_language(Some("fr-CA"), &["zh"], "en")
            .as_str(),
        "fr-ca"
    );
    assert!(LanguageTag::new("ar").is_rtl());
    assert!(!LanguageTag::new("ar-Latn").is_rtl());
    assert_eq!(LanguageTag::new("ru").category(12), "many");
    assert_eq!(LanguageTag::new("ru").category(22), "few");
}

/** 检查消息在使用时解析并响应计数、语言和局部覆盖。 */
#[test]
fn message_is_resolved_at_use_and_reacts_to_count_language_and_local_override() {
    let mut catalog = Catalog::default();
    catalog.extend_namespace(
        "en",
        "app",
        [
            (
                "tasks.one".into(),
                "{name} {count} task at {load}".to_owned(),
            ),
            (
                "tasks.other".into(),
                "{name} {count} tasks at {load}".to_owned(),
            ),
        ]
        .into(),
    );
    catalog.extend_namespace(
        "zh-Hans",
        "app",
        [("tasks.other".into(), "{name} {count} 项 {load}".to_owned())].into(),
    );
    let language = Signal::new("en".to_owned());
    let count = Signal::new(1);
    let changes = count.clone();
    let message = tr(TASKS)
        .arg("name", "{load}")
        .percent("load", 75_i64)
        .count(Binding::derive(move || changes.get()));
    let mut ui = Ui::new();
    ui.locale_provider()
        .language(&language)
        .catalog(Arc::new(catalog))
        .content(move |ui| {
            let message = message.clone();
            ui.locale_provider()
                .messages(
                    "en",
                    [("app.tasks.other".into(), "local {count}".into())].into(),
                )
                .content(move |ui| {
                    ui.text(message.clone());
                });
        });
    let mut scene = ui.mount();
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width: 400.,
        height: 300.,
    });
    let labels = |scene: &Scene| {
        scene
            .semantics()
            .into_iter()
            .map(|n| n.label)
            .collect::<Vec<_>>()
    };
    assert!(labels(&scene).contains(&"{load} 1 task at 75%".to_owned()));
    count.set(1234);
    scene.tick(32);
    assert!(labels(&scene).contains(&"local 1,234".to_owned()));
    language.set("zh-CN".into());
    scene.tick(64);
    assert!(labels(&scene).contains(&"{load} 1,234 项 75%".to_owned()));
}

/** 核对语言环境提供默认布局方向且允许局部覆盖。 */
#[test]
fn locale_provider_supplies_layout_direction_and_allows_a_local_override() {
    let mut ui = Ui::new();
    ui.locale_provider().language("he-IL").content(|ui| {
        ui.row().padding_start(16.).content(|ui| {
            ui.text("rtl").width(40.).test_tag("rtl");
        });
        ui.locale_provider().right_to_left(false).content(|ui| {
            ui.row().padding_start(16.).content(|ui| {
                ui.text("ltr").width(40.).test_tag("ltr");
            });
        });
    });
    let mut scene = ui.mount();
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width: 300.,
        height: 200.,
    });
    assert_eq!(scene.bounds_by_tag("rtl")[0].x, 244.);
    assert_eq!(scene.bounds_by_tag("ltr")[0].x, 16.);
}

/** 检查当前内置译文先于应用回退，显式文本具有最高优先级。 */
#[test]
fn current_builtin_translation_precedes_application_fallback_and_explicit_text_wins() {
    let mut ui = Ui::new();
    ui.locale_provider()
        .language("zh-CN")
        .messages(
            "en",
            [("oreui.picker.open".into(), "English fallback".into())].into(),
        )
        .content(|ui| {
            ui.select();
            ui.select().placeholder("明确设置");
        });
    let mut scene = ui.mount();
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width: 300.,
        height: 200.,
    });
    let labels = scene
        .semantics()
        .into_iter()
        .map(|s| s.label)
        .collect::<Vec<_>>();
    assert!(labels.iter().any(|label| label == "请选择"), "{labels:?}");
    assert!(labels.iter().any(|label| label == "明确设置"));
}

/** 控件自己提供可操作的语义名称。语言变化只影响默认文字。 */
#[test]
fn file_actions_follow_locale_while_explicit_prompts_stay_unchanged() {
    let language = Signal::new("zh-Hans".to_string());
    let mut ui = Ui::new();
    ui.locale_provider().language(&language).content(|ui| {
        ui.file_input();
        ui.file_input().prompt("导入存档");
        ui.text_field().clearable(true).default_text("abc");
    });
    let mut scene = ui.mount();
    scene.layout(Bounds {
        width: 400.,
        height: 810.,
        ..Default::default()
    });
    let actions = |scene: &Scene| {
        scene
            .semantics()
            .into_iter()
            .filter(|node| node.role == minecraftui::SemanticRole::Button)
            .map(|node| node.label)
            .collect::<Vec<_>>()
    };
    assert_eq!(actions(&scene), ["选择文件", "导入存档", "清空输入"]);
    language.set("en".into());
    scene.tick(16);
    assert_eq!(actions(&scene), ["Choose files", "导入存档", "Clear"]);
}
