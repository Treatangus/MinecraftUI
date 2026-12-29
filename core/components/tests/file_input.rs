/*! 系统文件选择返回时只允许当前绑定仍有效的接收者写回。 */
use minecraftui_components::*;
use minecraftui_runtime::*;
/** 模拟宿主的逻辑视口。 */
fn viewport() -> Bounds {
    Bounds {
        width: 360.,
        height: 480.,
        ..Default::default()
    }
}

/** 发起原生选择，在回传之前卸载或换绑。 */
fn picker_result(remove: bool, rebind: bool) -> (usize, usize, u32) {
    let use_other = Signal::new(false);
    let other = Signal::new(Vec::<MinecraftSelectedFile>::new());
    let (replace, second) = (use_other.clone(), other.clone());
    let picker = MinecraftFilePicker::default();
    let active = Signal::new(true);
    let files = Signal::new(Vec::<MinecraftSelectedFile>::new());
    let changes = Signal::new(0u32);
    let (is_active, channel, selected, count) = (
        active.clone(),
        picker.clone(),
        files.clone(),
        changes.clone(),
    );
    let mut scene = Node::scope("page", Layout::default(), 0., move || {
        if !is_active.get() {
            return vec![];
        }
        let events = count.clone();
        let input = MinecraftFileInput::new(channel.clone())
            .bind_files(if replace.get() {
                second.clone()
            } else {
                selected.clone()
            })
            .on_change(move |_| {
                events.set(events.peek() + 1);
            });
        vec![Node::component("file", Layout::default(), input)]
    })
    .mount();
    scene.layout(viewport());
    let browse = scene
        .semantics()
        .into_iter()
        .find(|n| n.path.last().is_some_and(|name| name == "browse"))
        .unwrap();
    assert_eq!(browse.role, SemanticRole::Button);
    assert_eq!(browse.label, "Choose files");
    assert!(scene.activate_semantic(&browse.path));
    let req = picker.take_request().expect("控件发出请求");
    active.set(!remove);
    use_other.set(rebind);
    scene.layout(viewport());
    assert_eq!(scene.bounds_for(&["page", "file"]).is_none(), remove);
    assert_eq!(
        scene.semantics().iter().any(|n| n.path == browse.path),
        !remove
    );
    let sample = MinecraftSelectedFile {
        location: MinecraftFileLocation::Uri("content://example/test".into()),
        name: "sample.txt".into(),
        size: Some(0),
        mime_type: Some("text/plain".into()),
    };
    assert!(picker.complete(req.id, MinecraftFilePickerResult::Selected(vec![sample])));
    (files.peek().len(), other.peek().len(), changes.peek())
}

/** 对照样本。 */
#[test]
fn picker_live() {
    assert_eq!(picker_result(false, false), (1, 0, 1));
}

/** 迟到结果样本。 */
#[test]
fn picker_removed() {
    assert_eq!(picker_result(true, false), (0, 0, 0));
}

/** 对话框仍在等待期间，将同一个文件控件改绑到另一个信号。 */
#[test]
fn picker_rebound() {
    assert_eq!(picker_result(false, true), (0, 0, 0));
}
