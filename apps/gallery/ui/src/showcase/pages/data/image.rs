/*! 图片适应、裁切、采样与失败回退。 */
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};
use minecraftui::{ImageFit, ImageSampling, ImageSource, Ui};

/** 图片页的资源、适应与采样属性。 */
pub(in crate::showcase) const PAGE: ComponentPage = ComponentPage {
    name: "MinecraftImage",
    group: Group::Data,
    icon: "image",
    supports_disabling: false,
    render: image,
    properties: &[
        "src",
        "fit",
        "sampling",
        "alignment",
        "opacity",
        "tint",
        "cache",
        "placeholder",
        "fallback",
        "alt",
    ],
    events: &[],
    example: sample!(data::image),
};
/** 比较图片的缩放、裁切、采样和加载失败回退。 */
fn image(ui: &mut Ui, preview: &Preview) {
    /** 不同图片显示方式共用的原始 PNG 数据。 */
    const SOURCE: &[u8] = include_bytes!("../../images/avatar-demo.png");
    for (row, modes) in [
        [("Contain", ImageFit::Contain), ("Cover", ImageFit::Cover)],
        [
            ("Stretch", ImageFit::Stretch),
            ("Original", ImageFit::Original),
        ],
    ]
    .into_iter()
    .enumerate()
    {
        ui.key(format!("modes_{row}"), |ui| {
            ui.row().gap(12.).content(|ui| {
                for (label, fit) in modes {
                    ui.key(format!("column:{}", label), |ui| {
                        ui.column().gap(4.).content(|ui| {
                            ui.text(label);
                            ui.image(SOURCE)
                                .test_tag("example")
                                .fit(fit)
                                .height(76.)
                                .alt(preview.text("avatar_images"));
                        });
                    });
                }
            });
        });
    }
    ui.row().gap(12.).content(|ui| {
        for (label, mode) in [
            ("Nearest", ImageSampling::Nearest),
            ("Linear", ImageSampling::Linear),
        ] {
            ui.key(format!("column:{}", label), |ui| {
                ui.column().gap(4.).content(|ui| {
                    ui.text(label);
                    ui.image(ImageSource::bytes(SOURCE))
                        .test_tag("example")
                        .height(76.)
                        .sampling(mode)
                        .alt(preview.text("avatar_images"));
                });
            });
        }
    });
}
