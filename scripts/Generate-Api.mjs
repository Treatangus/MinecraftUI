// 在仓库根目录先运行 cargo doc --no-deps -p minecraftui，再用 Node 生成 README 的 API 区块。
import { readFileSync, writeFileSync } from "node:fs";

const read = path => readFileSync(path, "utf8").replaceAll("\r\n", "\n");
const gallery = "apps/gallery/ui";
const showcase = `${gallery}/src/showcase`;
const labels = JSON.parse(read(`${gallery}/locales/zh-Hans.json`));
const messages = JSON.parse(read(`${gallery}/locales/components.zh-Hans.json`));
const english = JSON.parse(read(`${gallery}/locales/components.en.json`));
const apiStart = "<!-- minecraftui-api:start -->";
const apiEnd = "<!-- minecraftui-api:end -->";

// 读取 rustdoc 展开的实际方法，宏产生的属性和手写方法使用相同规则。
function signatures(type) {
    const html = read(`target/doc/minecraftui/struct.${type}.html`);
    const headers = html.matchAll(/<h([34]) class="code-header">([\s\S]*?)<\/h[34]>/g);
    const result = [];
    let owner;
    for (const [, level, source] of headers) {
        const text = source.replace(/<[^>]+>/g, "")
            .replaceAll("&lt;", "<").replaceAll("&gt;", ">").replaceAll("&amp;", "&")
            .replaceAll("&#39;", "'").replace(/\s+/g, " ").replaceAll("( ", "(").replaceAll(", )", ")");
        if (level === "3") {
            owner = text.match(/^impl Builder<'_, (\w+)>$/)?.[1];
            continue;
        }
        const method = text.match(/^pub fn (\w+)(.*?)\((?:&mut )?self(?:, )?(.*)\) -> (.*)$/);
        if (!method) continue;
        const [, name, generics, args, output] = method;
        const control = type === "Ui" ? output.match(/^Builder<'_, (\w+)>$/)?.[1] : owner;
        if (control) result.push({ control, name, generics, args });
    }
    return result;
}

const constructors = signatures("Ui");
const methods = signatures("Builder");

// 列出控件特有的缺省值。颜色、语言和尺寸由应用配置覆盖时以实际继承值为准。
const defaults = {
    Button: { style: "Gray", font_size: 17 },
    Switch: { font_size: 17, frame: true },
    Slider: { range: "0..=100", segments: "连续", bind_value: "范围下限", frame: true },
    Icon: { icon_size: 24, view_box: "0, 0, 24, 24", pixel_size: 24 },
    Divider: { decorative: true },
    Text: { font_size: 17 },
    FormattedText: { edition: "Java", font_size: 17 },
    Link: { font_size: 16 },
    CardTitle: { font_size: 18 },
    CardSubtitle: { font_size: 13 },
    CardText: { font_size: 15 },
    Form: { validate_on: "Input" },
    TextField: { filter: "Text", font_size: 17 },
    Textarea: { rows: 3, max_length: "不限" },
    Select: { presentation: "Auto" },
    Checkbox: { font_size: 17 },
    Radio: { font_size: 17, option: 0 },
    RadioGroup: { direction: "Horizontal", font_size: 17, gap: 10 },
    FileInput: { variant: "Dropzone" },
    NumberInput: { min: "−∞", max: "+∞", step: 1 },
    Tabs: { direction: "Horizontal", activation: "Automatic", nav_width: 160, font_size: 16 },
    ButtonTabs: { activation: "Automatic", style: "Default", font_size: 16 },
    Sidebar: { style: "Flat", selection_style: "Fill", viewport_height: "由布局分配" },
    List: { mode: "None", show_radio: true, style: "Flat", divider: "None", selection_style: "Outline" },
    ListItem: { style: "继承列表，独立时为 Flat", interactive: true, font_size: 16 },
    Breadcrumbs: { font_size: 16, gap: 8 },
    Pagination: { length: 0, total_visible: 7 },
    ExpansionPanels: { gap: 4 },
    Stepper: { optional_label: "Optional", previous_label: "Previous", next_label: "Next" },
    Layout: { start_width: "220，支持侧栏自动测量", end_width: "220，支持侧栏自动测量", top_height: "按内容测量", bottom_height: "按内容测量", scrollbar_placement: "Reserved" },
    SettingItem: { divider: true },
    Main: { offsets: "四边为 0", scroll_height: "跟随布局", scrollbar_placement: "Reserved" },
    Row: { justify: "Start" },
    Col: { cols: "均分", offset: 0, order: 0 },
    Appbar: { position: "Top", fixed: true, order: 0 },
    Drawer: { mode: "Temporary", location: "Start", drawer_size: 320, collapse_below: 760, close_label: "×" },
    ScrollView: { font_size: 15, scrollbar: "Auto", scrollbar_placement: "Reserved" },
    VirtualScroll: { overscan: 4, scrollbar: "Auto", scrollbar_placement: "Reserved", item_key: "行索引" },
    Table: { row_height: 40 },
    DataTable: { mode: "Client", items_length: 0, items_per_page_options: "10 / 25 / 50 / 100",
        loading_auto_height: true, no_data_text: "No data", loading_text: "Loading…", items_per_page_text: "Items per page" },
    Avatar: { variant: "Elevated", rounded: 0, color: "0xff242425" },
    Badge: { font_size: 11 },
    Chip: { font_size: 14 },
    SkinViewer: { skin: "构造时指定", scale: 6, pose: "Idle", show_second_layer: true,
        interactive: true, auto_rotate: true, pitch: -12, yaw: -20, background: "透明",
        transparent_background: false },
    Overlay: { location: "Center", modal: true, surface_size: "480 × 360", scrim: "0x99000000" },
    Dialog: { show_close: true, surface_size: "520 × 320", body_padding: 16, body_gap: 6, scroll_mode: "Auto",
        action_height: 72, action_padding: 16 },
    Menu: { menu_width: 180, location: "底部起点，间隔 6", close_on_content_click: true },
    Tooltip: { placement: "Top", delay: 0 },
    Alert: { variant: "Info", font_size: 16 },
    Snackbar: { location: "Bottom", timeout: "4000 ms", variant: "Default" },
    Progress: { max: 100, value: 0, variant: "Normal", style: "Matrix", show_value: true },
    Spinner: { diameter: 48, color: "White", animated: true },
    Skeleton: { animated: true },
    LoadingMask: { animated: true, text: "Loading…" },
    PopHost: { surface_width: 360 },
};

function defaultValue({ control, name, args }) {
    if (name === "icon_size") return "24";
    if (name === "stack_actions") return "按可用宽度自动排列";
    const value = defaults[control.replace(/^Minecraft/, "")]?.[name];
    if (value !== undefined) return String(value);
    if (name.startsWith("on_")) return "无回调";
    if (name.startsWith("bind_") || name === "bind") return "内部状态";
    if (name === "close_on_overlay" || name === "close_on_escape") return "true";
    if (name === "elevation" || name === "gap") return "0";
    if (name === "color" || name === "background") return "随样式";
    if (args.includes("Fn(") || args.includes("FnOnce(")) return "未设置";
    if (args.endsWith(": bool") || args.endsWith("Binding<bool>>")) return "false";
    if (args.includes("Vec<")) return "空";
    return "未指定";
}

const missingMethods = [];
const updatedPages = new Map();

function pageInfo(group, file, constant) {
    const path = `${showcase}/pages/${group}/${file}.rs`;
    const source = updatedPages.get(path) ?? read(path);
    const block = source.split(`const ${constant}: ComponentPage = ComponentPage {`)[1]?.split('\n"#,')[0];
    const name = block?.match(/name: "(\w+)"/)?.[1];
    const code = block?.split('dsl: r#"')[1]?.trim();
    const entries = constructors.filter(entry => entry.control === name);
    const api = methods.filter(method => method.control === name);
    if (!code || !entries.length || !api.length) throw new Error(`无法匹配公开 API ${path} ${constant}`);
    for (const language of [messages, english]) {
        for (const key of [name, `${name}.description`, `${name}.usage`]) {
            if (!language[key]) throw new Error(`缺少控件翻译 ${key}`);
        }
    }
    const listed = block.split("properties:")[1].split("dsl:")[0];
    const missing = api.filter(method => !listed.includes(`"${method.name}"`) && !listed.includes(`"${method.name}(`));
    if (missing.length) {
        if (!process.argv.includes("--sync-gallery") || missing.some(method => method.name.startsWith("on_"))) {
            missingMethods.push(`${name} 展示页缺少 ${missing.map(m => m.name).join(", ")}`);
        } else {
            // 保留展示页已有的属性顺序及辅助类型，只补入新发现的公开属性。
            const updated = block.replace(/properties: &\[([\s\S]*?)\],/, (_, list) => {
                const names = Array.from(list.matchAll(/"([^"]+)"/g), item => item[1]);
                names.push(...missing.map(method => method.name));
                return `properties: &[\n${names.map(key => `        "${key}",`).join("\n")}\n    ],`;
            });
            updatedPages.set(path, source.replace(block, () => updated));
        }
    }
    return { name, path, code, entries, api };
}

function methodRow(method) {
    const { name, args, generics } = method;
    const kind = name.startsWith("on_") ? "事件" : name.startsWith("bind_") || name === "bind" ? "绑定"
        : args.includes("&mut Ui") ? "插槽" : "属性";
    const parameters = args.replace(/^value: /, "");
    return `| \`${name}${generics}\` | ${kind} | \`${parameters}\` | ${defaultValue(method)} |`;
}

function pageMarkdown({ name, path, code, entries, api }) {
    const calls = entries.map(entry => `- \`ui.${entry.name}(${entry.args})\``).join("\n");
    return `<a id="api-${name}"></a>
<details>
<summary><strong>${messages[name]} · ${name}</strong></summary>

${messages[`${name}.description`]} ${messages[`${name}.usage`]} [查看展示源码](${path})

${calls}

| 方法 | 用途 | 参数 | 缺省行为或值 |
| --- | --- | --- | --- |
${api.map(methodRow).join("\n")}

\`\`\`rust
${code}
\`\`\`

</details>`;
}

const catalog = read(`${showcase}/catalog.rs`).split("const PAGES:")[1];
const groups = new Map();
const seen = new Set();
for (const [, group, file, constant] of catalog.matchAll(/^\s+(\w+)::(\w+)::(\w+),/gm)) {
    const page = pageInfo(group, file, constant);
    if (seen.has(page.name)) throw new Error(`重复注册 ${page.name}`);
    seen.add(page.name);
    if (!groups.has(group)) groups.set(group, []);
    groups.get(group).push(page);
}
const undocumented = constructors.filter(entry => entry.name !== "component" && entry.control !== "StackContent" && !seen.has(entry.control));
if (missingMethods.length) throw new Error(missingMethods.join("\n"));
if (undocumented.length || !groups.size) throw new Error(`目录未覆盖 ${undocumented.map(entry => entry.name).join(", ")}`);

const sections = [];
const index = [];
for (const [group, pages] of groups) {
    const title = labels[`group_${group}`];
    if (!title) throw new Error(`缺少分类 ${group}`);
    index.push(`| [${title}](#group-${group}) | ${pages.map(page => `[${messages[page.name]}](#api-${page.name})`).join(" · ")} |`);
    sections.push(`<a id="group-${group}"></a>\n\n### ${title}\n\n${pages.map(pageMarkdown).join("\n\n")}`);
}

const readme = read("README.md");
const start = readme.indexOf(apiStart);
const end = readme.indexOf(apiEnd);
if (start < 0 || end <= start) throw new Error("找不到 README 控件接口区块");
const result = `${readme.slice(0, start)}${apiStart}

| 分类 | ${seen.size} 个控件与配置入口 |
| --- | --- |
${index.join("\n")}

${sections.join("\n\n")}

${readme.slice(end)}`;
if (process.argv.includes("--check")) {
    if (result !== readme) throw new Error("README 的 API 区块需要重新生成");
} else {
    for (const [path, source] of updatedPages) writeFileSync(path, source);
    writeFileSync("README.md", result);
}
console.log(`${groups.size} 组，${seen.size} 个页面，${methods.length} 个类型专属方法`);
