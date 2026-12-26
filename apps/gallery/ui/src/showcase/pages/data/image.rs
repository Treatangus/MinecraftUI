/*! 图片适应、裁切、采样与失败回退。 */
use crate::showcase::Preview;
use crate::showcase::catalog::{ComponentPage, Group};
use minecraftui::{ImageFit, ImageSampling, ImageSource, Ui};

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
fn image(ui: &mut Ui, preview: &Preview) {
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
