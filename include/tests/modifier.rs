/*! 可复用配置和普通构建器共享布局、绘制、输入与焦点行为。 */
use minecraftui::{Command, Key, Pointer, prelude::*};

/** 构建并布局应用修饰符的场景。 */
fn mounted(content: impl FnOnce(&mut Ui)) -> Scene {
    let mut ui = Ui::new();
    content(&mut ui);
    let mut scene = ui.mount();
    scene.layout(Bounds {
        x: 0.,
        y: 0.,
        width: 360.,
        height: 800.,
    });
    scene
}

/** 通过测试标签查询节点边界。 */
fn bounds(scene: &Scene, tag: &str) -> Bounds {
    let found = scene.bounds_by_tag(tag);
    assert_eq!(found.len(), 1, "{tag}");
    found[0]
}

/** 向修饰后的目标派发点击。 */
fn click(scene: &mut Scene, x: f32, y: f32) {
    scene.pointer(Pointer::Down { x, y });
    scene.pointer(Pointer::Up { x, y });
    scene.tick(30);
}

/** 验证修饰符按边生效并保持外部几何尺寸。 */
#[test]
fn modifier_order_is_per_edge_and_preserves_outer_geometry() {
    let style = Modifier::new()
        .size((200., 64.))
        .margin(8.)
        .padding(12.)
        .padding_horizontal(24.);
    let scene = mounted(|ui| {
        ui.column().modifier(&style).test_tag("base").content(|ui| {
            ui.text("body").test_tag("inside");
        });
        ui.column()
            .modifier(style)
            .width(260.)
            .padding(12.)
            .test_tag("second")
            .content(|ui| {
                ui.text("body").test_tag("inside-2");
            });
        ui.row()
            .layout_direction(LayoutDirection::Rtl)
            .padding(12.)
            .padding_start(24.)
            .padding_left(6.)
            .content(|ui| {
                ui.text("a").width(60.).test_tag("a");
                ui.text("b").width(40.).test_tag("b");
            });
    });
    assert_eq!(
        bounds(&scene, "base"),
        Bounds {
            x: 8.,
            y: 8.,
            width: 200.,
            height: 64.
        }
    );
    let inside = bounds(&scene, "inside");
    assert_eq!((inside.x, inside.y, inside.width), (32., 20., 152.));
    let second = bounds(&scene, "second");
    assert_eq!((second.y, second.width, second.height), (88., 260., 64.));
    assert_eq!(bounds(&scene, "inside-2").width, 236.);
    assert_eq!(bounds(&scene, "a").x, 276.);
    assert_eq!(bounds(&scene, "b").x, 236.);
}

/** 核对行内换行、百分比及严格最小尺寸的分配。 */
#[test]
fn row_shares_wrap_percentages_and_strict_minimums() {
    let scene = mounted(|ui| {
        ui.row().width(320.).gap(8.).content(|ui| {
            ui.text("x").test_tag("a");
            ui.text("long").test_tag("b");
        });
        ui.row().gap(12.).wrap(true).content(|ui| {
            for _ in 0..3 {
                ui.text("x").width_percent(50.).test_tag("half");
            }
        });
        ui.row().gap(12.).wrap(true).content(|ui| {
            for _ in 0..12 {
                ui.text("x").width_percent(20.).test_tag("fifth");
            }
        });
        ui.row().gap(10.).content(|ui| {
            ui.text("first").width(120.).weight(1.).test_tag("part");
            ui.text("x").weight(4.).test_tag("part");
        });
        ui.row().width(120.).content(|ui| {
            ui.text("x").min_width(90.).test_tag("strict");
            ui.text("x").min_width(90.).test_tag("strict");
        });
        ui.column().height(200.).content(|ui| {
            ui.text("a").weight(1.).min_height(100.).test_tag("top");
            ui.text("b").weight(3.).test_tag("bottom");
        });
    });
    assert_eq!(bounds(&scene, "a").width, 156.);
    assert_eq!(bounds(&scene, "b").width, 156.);
    let widths = |tag: &str| {
        scene
            .bounds_by_tag(tag)
            .into_iter()
            .map(|bounds| bounds.width.round())
            .collect::<Vec<_>>()
    };
    assert_eq!(widths("half"), [174., 174., 180.]);
    assert_eq!(
        widths("fifth"),
        [62., 62., 62., 62., 62., 62., 62., 62., 62., 62., 70., 70.]
    );
    assert_eq!(widths("part"), [70., 280.]);
    assert_eq!(widths("strict"), [90., 90.]);
    assert!((bounds(&scene, "top").height - 100.).abs() < 0.001);
    assert!((bounds(&scene, "bottom").height - 100.).abs() < 0.001);
    assert_eq!(
        scene.bounds_by_tag("part")[0].height,
        bounds(&scene, "a").height
    );
}

/** 验证堆叠层独立对齐且不撑大容器。 */
#[test]
fn stack_sizes_exclude_overlays_and_align_them_independently() {
    let scene = mounted(|ui| {
        for overlay in [false, true] {
            ui.stack()
                .wrap_content_width()
                .test_tag("stack")
                .content(|ui| {
                    ui.text("first").size((100., 84.));
                    ui.text("overlay").size((120., 122.)).overlay(overlay);
                    ui.text("tag")
                        .overlay(true)
                        .size((24., 26.))
                        .test_tag("tag")
                        .stack_align(CrossAxisAlignment::End, CrossAxisAlignment::Center);
                });
        }
    });
    let stack = scene.bounds_by_tag("stack");
    assert_eq!((stack[0].width, stack[0].height), (120., 122.));
    assert_eq!((stack[1].width, stack[1].height), (100., 84.));
    let label = scene.bounds_by_tag("tag")[1];
    assert_eq!((label.x, label.y), (76., 151.));
}

/** 检查平移无需重新布局即可更新命中区域和语义边界。 */
#[test]
fn translation_updates_real_targets_and_semantics_without_reflow() {
    let count = Signal::new(0);
    let log = count.clone();
    let delta = Signal::new((100., 0.));
    let offset = delta.clone();
    let mut scene = mounted(|ui| {
        ui.column().width(80.).content(|ui| {
            ui.button("moved")
                .size((72., 40.))
                .translate(10., 0.)
                .translation(Binding::derive(move || offset.get()))
                .opacity(0.)
                .on_activate(move |_| {
                    log.set(log.peek() + 1);
                });
        });
        ui.text("below").test_tag("below");
    });
    assert_eq!(bounds(&scene, "below").y, 40.);
    let target = |scene: &Scene| {
        scene
            .semantics()
            .into_iter()
            .find(|node| node.label == "moved")
            .unwrap()
    };
    assert_eq!(target(&scene).bounds.x, 110.);
    click(&mut scene, 20., 12.);
    assert_eq!(count.get(), 0);
    click(&mut scene, 125., 12.);
    assert_eq!(count.get(), 1);
    delta.set((160., 0.));
    click(&mut scene, 190., 12.);
    assert_eq!(target(&scene).bounds.x, 170.);
    assert_eq!(count.get(), 2);
    assert!(scene.activate_semantic(&target(&scene).path));
    assert_eq!(count.get(), 3);
}

/** 区分指针穿透与阻断对点击、键盘及无障碍的影响。 */
#[test]
fn pointer_pass_through_keeps_keyboard_and_semantics_but_block_stops_clicks() {
    for strategy in [HitTest::Ignore, HitTest::Block] {
        let count = Signal::new(0);
        let hit = count.clone();
        let top = count.clone();
        let mut scene = mounted(|ui| {
            ui.stack().height(48.).content(|ui| {
                ui.button("under").fill_size().on_activate(move |_| {
                    hit.set(hit.peek() + 1);
                });
                ui.column().hit_test(strategy).fill_size().content(|ui| {
                    if strategy == HitTest::Ignore {
                        ui.button("keyboard")
                            .initial_focus(true)
                            .fill_size()
                            .on_activate(move |_| {
                                top.set(top.peek() + 10);
                            });
                    }
                });
            });
        });
        if strategy == HitTest::Ignore {
            assert!(
                scene
                    .semantics()
                    .iter()
                    .any(|n| n.label == "keyboard" && n.focused)
            );
            assert!(scene.key(Key::Enter));
        }
        click(&mut scene, 20., 24.);
        assert_eq!(
            count.get(),
            if strategy == HitTest::Ignore { 11 } else { 0 }
        );
    }
}

/** 验证显式焦点只属于当前挂载实例。 */
#[test]
fn explicit_focus_is_scoped_to_the_mounted_instance() {
    let request = FocusRequester::new();
    assert!(!request.request_focus());
    let visible = Signal::new(true);
    let inside = visible.clone();
    let handle = request.clone();
    let mut scene = mounted(|ui| {
        ui.button("first").initial_focus(true);
        ui.view(move |ui| {
            if inside.get() {
                ui.button("second").focus_requester(&handle);
            } else {
                ui.button("other");
            }
        });
    });
    let focused = |s: &Scene| {
        s.semantics()
            .into_iter()
            .find(|n| n.focused)
            .map(|n| n.label)
    };
    assert_eq!(focused(&scene).as_deref(), Some("first"));
    assert!(request.request_focus());
    scene.tick(16);
    assert_eq!(focused(&scene).as_deref(), Some("second"));
    visible.set(false);
    scene.tick(32);
    assert!(!request.request_focus());
    assert!(focused(&scene).is_none());
}

/** 核对装饰不会改变边界或覆盖标准内容。 */
#[test]
fn decorations_do_not_change_bounds_or_erase_standard_content() {
    let base = Modifier::new()
        .background_color(0xff0a0b0c)
        .border(2., 0xff334455);
    let scene = mounted(|ui| {
        ui.column().modifier(base).size((130., 36.)).content(|ui| {
            ui.text("caption").test_tag("caption");
        });
    });
    let mut commands = Vec::new();
    scene.paint(&mut commands);
    assert_eq!(bounds(&scene, "caption").width, 130.);
    assert!(commands.iter().any(|cmd| matches!(
        cmd,
        Command::Rect {
            color: 0xff0a0b0c,
            ..
        }
    )));
    assert!(commands.iter().any(|cmd| matches!(
        cmd,
        Command::RoundedRect {
            color: 0xff334455,
            stroke: 2.,
            ..
        }
    )));
}
