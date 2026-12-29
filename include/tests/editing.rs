/*! 直接通过 Scene 检查输入生命周期，覆盖 Android 的 UTF-16 接口。 */
use minecraftui::*;

/** 创建绑定字符串的普通或密码编辑场景。 */
fn field(value: &Signal<String>, password: bool) -> Scene {
    let mut ui = Ui::new();
    ui.text_field()
        .bind_text(value.clone())
        .password(password)
        .test_tag("editor");
    let mut scene = ui.mount();
    scene.layout(Bounds {
        width: 320.,
        height: 160.,
        ..Bounds::default()
    });
    assert!(scene.key(Key::Tab));
    assert!(scene.accepts_text());
    scene
}

/** 单行和多行输入框获得焦点后，三种外观都只增加闪烁的插入光标。 */
#[test]
fn editor_focus_only_adds_a_blinking_caret() {
    use MinecraftTextFieldVariant::{Inset, Outlined, Plain};

    for variant in [Inset, Outlined, Plain] {
        let mut field = Ui::new();
        field.text_field().variant(variant).default_text("Ore");
        assert_caret_blinks(field.mount(), "单行", variant);
        let mut area = Ui::new();
        area.text_area().variant(variant).default_text("Ore\nUI");
        assert_caret_blinks(area.mount(), "多行", variant);
    }
}

/** 在一个闪烁周期内移除可见的光标，检查其余绘制命令与未聚焦时一致。 */
fn assert_caret_blinks(mut scene: Scene, kind: &str, variant: MinecraftTextFieldVariant) {
    scene.layout(Bounds {
        width: 320.,
        height: 160.,
        ..Bounds::default()
    });
    let mut idle = Vec::new();
    scene.paint(&mut idle);
    assert!(scene.key(Key::Tab));
    for (ms, visible) in [(0, true), (500, false), (1000, true)] {
        scene.tick(ms);
        let mut focused = Vec::new();
        scene.paint(&mut focused);
        if visible {
            let caret = scene.text_state().unwrap().caret_bounds.unwrap();
            let index = focused
                .iter()
                .position(|command| match *command {
                    Command::Rect {
                        x,
                        y,
                        width,
                        height,
                        ..
                    } => (x, y, width, height) == (caret.x, caret.y, caret.width, caret.height),
                    _ => false,
                })
                .expect("应在插入位置绘制光标");
            focused.remove(index);
        }
        assert_eq!(
            focused, idle,
            "{kind} {variant:?} 在 {ms} ms 时只应改变光标"
        );
    }
}

/** 检查代理对和完整字素删除后的撤销、重做及外部更新。 */
#[test]
fn delete_surrogate_and_complete_grapheme_undo_redo_and_external_change() {
    let value = Signal::new(String::from("A😀"));
    let mut scene = field(&value, false);
    assert!(scene.edit_text(EditCommand::DeleteSurrounding {
        before: 2,
        after: 0,
        unit: TextUnit::Utf16
    }));
    assert_eq!(value.get(), "A");
    assert!(scene.edit_text(EditCommand::Undo));
    assert_eq!(value.get(), "A😀");
    assert!(scene.edit_text(EditCommand::Redo));
    assert!(scene.input_text("👩‍💻e\u{301}"));
    assert!(scene.key(Key::Backspace));
    assert_eq!(value.get(), "A👩‍💻");
    assert!(scene.key(Key::Backspace));
    assert_eq!(value.get(), "A");
    value.set("external".into());
    assert!(!scene.edit_text(EditCommand::Undo));
    assert_eq!(value.get(), "external");
}

/** 验证反向选区的预编辑取消后只提交一次。 */
#[test]
fn reverse_selection_preedit_escape_then_finish_is_one_commit() {
    let value = Signal::new(String::from("A😀BC"));
    let mut scene = field(&value, false);
    let revision = value.revision();
    assert!(scene.edit_text(EditCommand::Select {
        anchor: 3,
        caret: 1
    }));
    assert!(scene.edit_text(EditCommand::Preedit {
        text: "中文",
        cursor: Some(3)
    }));
    let mut commands = Vec::new();
    scene.paint(&mut commands);
    let visible = scene.text_state().unwrap();
    assert_eq!(visible.text, "A中文BC");
    assert_eq!(visible.caret, 2);
    assert_eq!(visible.composing, Some(1..3));
    assert!(visible.caret_bounds.is_some());
    assert_eq!(value.revision(), revision);
    assert!(scene.key(Key::Escape));
    assert!(scene.accepts_text());
    assert_eq!(scene.text_state().unwrap().text, "A😀BC");
    assert!(scene.edit_text(EditCommand::Preedit {
        text: "中",
        cursor: None
    }));
    assert!(scene.edit_text(EditCommand::FinishPreedit));
    assert!(!scene.edit_text(EditCommand::FinishPreedit));
    assert_eq!(value.get(), "A中BC");
    assert_eq!(value.revision(), revision + 1);
    assert!(scene.edit_text(EditCommand::Extend(Key::Left)));
    assert!(scene.input_text("字"));
    assert_eq!(value.get(), "A字BC");
    assert!(scene.edit_text(EditCommand::SelectAll));
    assert!(scene.key(Key::Delete));
    assert_eq!(value.get(), "");
}

/** 检查密码框隐藏候选内容且不记录编辑历史。 */
#[test]
fn passwords_hide_candidates_and_do_not_record_history() {
    let value = Signal::new(String::from("😀A"));
    let mut scene = field(&value, true);
    assert!(scene.input_text("好"));
    assert!(!scene.edit_text(EditCommand::Undo));
    assert!(scene.edit_text(EditCommand::Preedit {
        text: "待",
        cursor: None
    }));
    let state = scene.text_state().unwrap();
    assert!(state.obscured);
    assert_eq!(state.text, "••••");
    assert_eq!(state.caret, 4);
    assert!(scene.edit_text(EditCommand::CancelPreedit));
    assert_eq!(value.get(), "😀A好");
}

/** 验证长度限制按字素簇计数，替换选区可释放容量。 */
#[test]
fn max_length_counts_clusters_and_replacing_selection_reclaims_capacity() {
    let mut ui = Ui::new();
    let value = Signal::new(String::new());
    ui.text_field().bind_text(value.clone()).max_length(2);
    let mut scene = ui.mount();
    scene.layout(Bounds {
        width: 240.,
        height: 80.,
        ..Bounds::default()
    });
    scene.key(Key::Tab);
    scene.input_text("🍕👨‍👧x");
    assert_eq!(value.get(), "🍕👨‍👧");
    scene.edit_text(EditCommand::Extend(Key::Left));
    scene.input_text("µ");
    assert_eq!(value.get(), "🍕µ");
}

/** 验证数字键盘提示不会取代过滤规则或暴露密码。 */
#[test]
fn number_keyboard_hints_do_not_replace_filtering_or_reveal_passwords() {
    let mut ui = Ui::new();
    ui.text_field()
        .filter(MinecraftTextFilter::Number)
        .password(true);
    ui.number_input().layout(MinecraftNumberInputLayout::Basic);
    ui.number_input()
        .layout(MinecraftNumberInputLayout::Basic)
        .min(0.);
    let mut scene = ui.mount();
    scene.layout(Bounds {
        width: 360.,
        height: 380.,
        ..Bounds::default()
    });
    assert!(scene.key(Key::Tab));
    assert!(scene.input_text("12A"));
    let state = scene.text_state().unwrap();
    assert_eq!(
        state.keyboard,
        KeyboardType::Number {
            signed: false,
            decimal: false
        }
    );
    assert_eq!(state.text, "••");
    assert!(state.obscured);
    assert!(scene.key(Key::Tab));
    assert_eq!(
        scene.text_state().unwrap().keyboard,
        KeyboardType::Number {
            signed: true,
            decimal: true
        }
    );
    assert!(scene.key(Key::Tab));
    assert_eq!(
        scene.text_state().unwrap().keyboard,
        KeyboardType::Number {
            signed: false,
            decimal: true
        }
    );
}

/** 确认输入法完成操作仅提交当前字段且保留对话框。 */
#[test]
fn ime_done_commits_the_current_field_once_without_dismissing_its_dialog() {
    let open = Signal::new(true);
    let field = IntField::new(0..=200, 5, 100);
    let count = Signal::new(0u32);
    let mut ui = Ui::new();
    let current = field.clone();
    let commits = count.clone();
    ui.dialog().width(320.).bind_open(&open).show(move |ui| {
        let calls = commits.clone();
        ui.number_input()
            .layout(MinecraftNumberInputLayout::Basic)
            .bind_field(&current)
            .on_commit(move |_| {
                calls.set(calls.peek() + 1);
            });
    });
    let mut scene = ui.mount();
    scene.layout(Bounds {
        width: 390.,
        height: 640.,
        ..Bounds::default()
    });
    let initial = scene.text_state().unwrap();
    assert_eq!(
        initial.keyboard,
        KeyboardType::Number {
            signed: false,
            decimal: false
        }
    );
    assert!(scene.edit_text(EditCommand::SelectAll));
    assert!(scene.edit_text(EditCommand::Preedit {
        text: "135",
        cursor: None
    }));
    assert_eq!(field.get(), 100);
    assert!(scene.edit_text(EditCommand::Submit));
    scene.tick(17);
    assert!(open.get());
    assert!(!scene.accepts_text());
    assert!(!scene.edit_text(EditCommand::Submit));
    assert_eq!(field.get(), 135);
    assert_eq!(count.get(), 1);
    scene.layout(Bounds {
        width: 540.,
        height: 320.,
        ..Bounds::default()
    });
    assert!(!scene.accepts_text());
    assert!(scene.key(Key::Tab));
    assert!(scene.accepts_text());
    assert_ne!(scene.text_state().unwrap().session, initial.session);
    assert!(scene.key(Key::Escape));
    assert!(!open.get());
}

/** 检查输入法组合文本提交与多行换行的处理。 */
#[test]
fn ime_done_submits_composed_text_and_leaves_multiline_newlines_to_the_ime() {
    let mut ui = Ui::new();
    let output = Signal::new(String::new());
    let target = output.clone();
    ui.text_field().on_submit(move |value| {
        target.set(value);
    });
    ui.text_area();
    let mut scene = ui.mount();
    scene.layout(Bounds {
        width: 360.,
        height: 380.,
        ..Bounds::default()
    });
    assert!(scene.key(Key::Tab));
    assert!(scene.edit_text(EditCommand::Preedit {
        text: "完成",
        cursor: None
    }));
    assert!(scene.edit_text(EditCommand::Submit));
    assert_eq!(output.get(), "完成");
    assert!(!scene.accepts_text());
    assert!(scene.key(Key::Tab));
    assert!(scene.key(Key::Tab));
    assert!(scene.text_multiline());
    assert!(!scene.edit_text(EditCommand::Submit));
    assert!(scene.accepts_text());
}

/** 只在内存中记录操作，测试不读取或替换机器上的实际剪贴板。 */
#[derive(Default)]
struct MemoryClipboard {
    /** 最近一次成功写入的文本。 */
    value: Option<String>,
    /** 模拟系统剪贴板被其他应用占用。 */
    busy: bool,
    /** 读写服务的实际调用次数。 */
    attempts: u32,
    /** 模拟同步的系统服务调用期间应用替换了原文。 */
    replace: Option<Signal<String>>,
    /** 模拟系统服务返回前页面切换到另一个内容相同的记录。 */
    retarget: Option<Signal<bool>>,
}

impl Clipboard for MemoryClipboard {
    /** 只允许从未被占用的模拟剪贴板读取。 */
    fn read_text(&mut self) -> Option<String> {
        self.attempts += 1;
        if let Some(switched) = self.retarget.take() {
            switched.set(true);
        }
        if self.busy { None } else { self.value.clone() }
    }

    /** 记录一次写入，并按需触发一次外部业务更新。 */
    fn write_text(&mut self, text: &str) -> bool {
        self.attempts += 1;
        if self.busy {
            return false;
        }
        self.value = Some(text.to_owned());
        if let Some(signal) = self.replace.take() {
            signal.set("different record".to_owned());
        }
        true
    }
}

/** 反向选区、代理对、组合字符、失败剪切与单次撤销共用编辑器的实际实现。 */
#[test]
fn clipboard_selection_is_atomic_and_undoable() {
    let value = Signal::new("A😀e\u{301}B".to_owned());
    let mut scene = field(&value, false);
    let mut service = MemoryClipboard::default();
    assert!(!scene.clipboard(ClipboardAction::Copy, &mut service));
    assert_eq!(service.attempts, 0);
    assert!(scene.edit_text(EditCommand::Select {
        anchor: 5,
        caret: 1
    }));
    assert!(scene.clipboard(ClipboardAction::Copy, &mut service));
    assert_eq!(service.value.as_deref(), Some("😀e\u{301}"));
    let before = scene.text_state();
    service.busy = true;
    assert!(!scene.clipboard(ClipboardAction::Cut, &mut service));
    assert!(!scene.clipboard(ClipboardAction::Paste, &mut service));
    assert_eq!(scene.text_state(), before);
    service.busy = false;
    assert!(scene.clipboard(ClipboardAction::Cut, &mut service));
    assert_eq!(value.get(), "AB");
    assert!(scene.edit_text(EditCommand::Undo));
    assert_eq!(value.get(), "A😀e\u{301}B");
    assert!(scene.edit_text(EditCommand::Redo));
    assert!(scene.clipboard(ClipboardAction::Paste, &mut service));
    assert_eq!(value.get(), "A😀e\u{301}B");
    assert!(scene.edit_text(EditCommand::Undo));
    assert_eq!(value.get(), "AB");
    assert!(scene.edit_text(EditCommand::SelectAll));
    service.replace = Some(value.clone());
    assert!(!scene.clipboard(ClipboardAction::Cut, &mut service));
    assert_eq!(value.get(), "different record");
}

/** 密码、预编辑及暂停状态不得向外部服务发送未授权的内容。 */
#[test]
fn clipboard_does_not_export_passwords_candidates_or_inactive_editors() {
    let value = Signal::new("Private".to_owned());
    let mut service = MemoryClipboard::default();
    for password in [true, false] {
        let mut scene = field(&value, password);
        assert!(scene.edit_text(EditCommand::SelectAll));
        if !password {
            assert!(scene.edit_text(EditCommand::Preedit {
                text: "候选",
                cursor: None
            }));
        }
        assert!(!scene.clipboard(ClipboardAction::Copy, &mut service));
        assert!(!scene.clipboard(ClipboardAction::Cut, &mut service));
        scene.suspend();
        assert!(!scene.clipboard(ClipboardAction::Paste, &mut service));
        assert_eq!(value.get(), "Private");
        assert_eq!(service.attempts, 0);
    }
}

/** 粘贴不能绕过单行换行过滤、长度上限和完整字素检查。 */
#[test]
fn pasted_text_follows_the_regular_input_limits() {
    let value = Signal::new(String::new());
    let mut ui = Ui::new();
    ui.text_field().bind_text(&value).max_length(2);
    let mut app = Application::from_ui(ui);
    app.resize(260., 95.);
    app.key(Key::Tab);
    let mut service = MemoryClipboard {
        value: Some("A\r\n👩‍💻B".to_owned()),
        ..Default::default()
    };
    assert!(
        app.scene_mut()
            .clipboard(ClipboardAction::Paste, &mut service)
    );
    assert_eq!(value.get(), "A👩‍💻");
}

/** 验证相同值的不同记录无法共用剪贴板请求和输入会话。 */
#[test]
fn clipboard_and_input_session_cannot_follow_an_equal_value_to_another_record() {
    let first = Signal::new("same".to_owned());
    let second = Signal::new(first.peek());
    let switched = Signal::new(false);
    let (record, a, b) = (switched.clone(), first.clone(), second.clone());
    let mut ui = Ui::new();
    ui.view(move |ui| {
        ui.text_field()
            .bind_text(if record.get() { &b } else { &a });
    });
    let mut scene = ui.mount();
    let size = Bounds {
        width: 320.,
        height: 180.,
        ..Default::default()
    };
    scene.layout(size);
    assert!(scene.key(Key::Tab));
    let before = scene.text_state().unwrap();
    let mut clipboard = MemoryClipboard {
        value: Some("old paste".to_owned()),
        retarget: Some(switched),
        ..Default::default()
    };
    assert!(!scene.clipboard(ClipboardAction::Paste, &mut clipboard));
    scene.layout(size);
    assert_eq!(
        (first.peek(), second.peek()),
        ("same".to_owned(), "same".to_owned())
    );
    assert_ne!(scene.text_state().unwrap().session, before.session);
    assert!(scene.edit_text(EditCommand::SelectAll));
    assert!(scene.input_text("new"));
    assert_eq!(first.peek(), "same");
    assert_eq!(second.peek(), "new");
}

/** 检查数字框换绑后丢弃未提交内容和组合文本。 */
#[test]
fn a_rebound_number_discards_uncommitted_input_and_composition() {
    let first = IntField::new(0..=200, 5, 100);
    let second = IntField::new(0..=200, 5, 65);
    let selected = Signal::new(false);
    let (record, a, b) = (selected.clone(), first.clone(), second.clone());
    let mut ui = Ui::new();
    ui.view(move |ui| {
        ui.number_input()
            .layout(MinecraftNumberInputLayout::Basic)
            .bind_field(if record.get() { &b } else { &a });
    });
    let mut scene = ui.mount();
    let size = Bounds {
        width: 320.,
        height: 180.,
        ..Default::default()
    };
    scene.layout(size);
    assert!(scene.key(Key::Tab));
    let session = scene.text_state().unwrap().session;
    assert!(scene.edit_text(EditCommand::SelectAll));
    assert!(scene.input_text("135"));
    assert!(scene.edit_text(EditCommand::Preedit {
        text: "0",
        cursor: None
    }));
    selected.set(true);
    scene.layout(size);
    let state = scene.text_state().expect("焦点仍在数字框");
    assert_eq!(state.text, "65");
    assert!(state.composing.is_none());
    assert_ne!(state.session, session);
    assert!(scene.key(Key::Enter));
    assert_eq!((first.get(), second.get()), (100, 65));
}

/** 区分受控值拒绝写入、同源重声明与解除绑定。 */
#[test]
fn controlled_rejection_same_source_redeclaration_and_unbinding_are_distinct() {
    let mode = Signal::new((0_u8, false));
    let first = Signal::new("one".to_owned());
    let second = Signal::new(first.peek());
    let proposals = Signal::new(String::new());
    let mut ui = Ui::new();
    let (state, a, b, request) = (
        mode.clone(),
        first.clone(),
        second.clone(),
        proposals.clone(),
    );
    ui.view(move |ui| {
        let (index, hint) = state.get();
        let editor = ui
            .text_field()
            .placeholder(if hint { "Name" } else { "名称" });
        let editor = match index {
            1 => editor.text(&a),
            2 => editor.text(&b),
            3 => editor.bind_text(&b),
            _ => editor.default_text("local"),
        };
        let request = request.clone();
        editor.on_change(move |e| {
            request.set(e.new_value);
        });
    });
    let mut scene = ui.mount();
    let size = Bounds {
        width: 320.,
        height: 180.,
        ..Default::default()
    };
    scene.layout(size);
    assert!(scene.key(Key::Tab));
    let initial = scene.text_state().unwrap();
    assert_eq!(initial.text, "local");
    mode.set((1, false));
    let controlled = scene.sync_text_state().unwrap();
    assert_ne!(controlled.session, initial.session);
    assert!(scene.edit_text(EditCommand::SelectAll));
    assert!(scene.input_text("denied"));
    assert_eq!(proposals.peek(), "denied");
    assert_eq!(first.peek(), "one");
    assert_eq!(scene.text_state().unwrap().text, "one");
    assert!(scene.edit_text(EditCommand::SelectAll));
    assert!(scene.edit_text(EditCommand::Preedit {
        text: "候选",
        cursor: None
    }));
    mode.set((1, true));
    let redeclared = scene.sync_text_state().unwrap();
    assert_eq!(redeclared.session, controlled.session);
    assert_eq!(redeclared.text, "候选");
    mode.set((2, true));
    let replaced = scene.sync_text_state().unwrap();
    assert_ne!(replaced.session, controlled.session);
    assert_eq!(replaced.text, "one");
    assert!(replaced.composing.is_none());
    mode.set((3, true));
    assert_ne!(scene.sync_text_state().unwrap().session, replaced.session);
    assert!(scene.edit_text(EditCommand::SelectAll));
    assert!(scene.input_text("two"));
    assert_eq!(second.peek(), "two");
    mode.set((0, false));
    assert_eq!(scene.sync_text_state().unwrap().text, "two");
    assert!(scene.edit_text(EditCommand::SelectAll));
    assert!(scene.input_text("mine"));
    assert_eq!(scene.text_state().unwrap().text, "mine");
    assert_eq!(
        (first.peek(), second.peek()),
        ("one".to_owned(), "two".to_owned())
    );
}
