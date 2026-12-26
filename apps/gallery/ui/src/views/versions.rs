/*! 组合可折叠版本列表，并按稳定分组保留选择。 */
use minecraftui::{Binding, MinecraftListItem, Ui};

/** 展开状态由原生列表项管理。稳定键让不同分组各自记住选择。 */
pub fn version_group(
    ui: &mut Ui,
    zh: bool,
    id: &'static str,
    name: &'static str,
    builds: &[(&'static str, &'static str)],
    open: bool,
) -> MinecraftListItem {
    let builds = builds.to_vec();
    let selected = ui.key(id, |ui| {
        ui.state(builds.first().map_or("", |entry| entry.0).to_owned())
    });
    let current = selected.clone();
    MinecraftListItem::new(id, name)
        .description(Binding::derive(move || {
            let prefix = if zh { "已选" } else { "Selected" };
            format!("{prefix}  {}", current.get())
        }))
        .default_expanded(open)
        .expanded_content(move |ui| {
            ui.list()
                .items(
                    builds
                        .iter()
                        .map(|&(version, date)| {
                            MinecraftListItem::new(version, version).description(date)
                        })
                        .collect(),
                )
                .bind_selection(&selected);
        })
}
