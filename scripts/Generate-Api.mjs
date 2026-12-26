// 文档只消费已经编译的 Rust 案例和 rustdoc 展开后的签名。不回写源码或翻译文件。
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

process.chdir(resolve(dirname(fileURLToPath(import.meta.url)), ".."));
const target = resolve(process.env.CARGO_TARGET_DIR || "target");
const output = join(target, "minecraftui-docs");
const manifest = join(target, "gallery-manifest.json");
const gallery = "apps/gallery/ui";
const read = file => readFileSync(file, "utf8").replaceAll("\r\n", "\n");
const json = file => JSON.parse(read(file));
const save = (file, text) => writeFileSync(join(output, file), text.trimEnd() + "\n");
const version = json("ainqh.json").modules.app.android.version_name;
const cargoVersion = read("Cargo.toml").match(/\[workspace.package\]\s+version\s*=\s*"([^"]+)"/)[1];
assert.equal(cargoVersion, /^\d+\.\d+$/.test(version) ? version + ".0" : version, "应用和 Cargo 版本不一致");
mkdirSync(output, { recursive: true });

if (!process.argv.includes("--reuse")) {
    const flags = ["--locked"];
    if (process.argv.includes("--offline")) flags.push("--offline");
    const cargo = (...args) => execFileSync("cargo", [...args, ...flags], {
        stdio: "inherit",
        env: {
            ...process.env,
            MINECRAFTUI_API_MANIFEST: manifest,
            RUSTDOCFLAGS: [process.env.RUSTDOCFLAGS, "-D warnings -D missing_docs"].filter(Boolean).join(" "),
        },
    });
    cargo("test", "-p", "minecraftui-controls", "-p", "minecraftui-gallery", "--lib");
    cargo("doc", "--workspace", "--no-deps", "--all-features");
}

const { pages, views } = json(manifest);
const defaults = json("docs/src/defaults.json");
const locales = ["zh-Hans", "en"].map(lang => ({
    text: json(`${gallery}/locales/components.${lang}.json`),
    group: json(`${gallery}/locales/${lang}.json`),
}));
const byName = new Map(pages.map(page => [page.name, page]));
assert.equal(byName.size, pages.length, "Gallery 页面重名");

function plain(html) {
    return html.replace(/<[^>]+>/g, "").replaceAll("&lt;", "<").replaceAll("&gt;", ">")
        .replaceAll("&#39;", "'").replaceAll("&quot;", '"').replaceAll("&amp;", "&")
        .replace(/\s+/g, " ").replaceAll("( ", "(").replaceAll(", )", ")").trim();
}

// 只读取固有实现，不将派生 trait 或 blanket impl 里的方法误报为可链式设置的属性。
function signatures(type, prefix = "", crate = "minecraftui_controls") {
    const html = read(join(target, "doc", crate, prefix, `struct.${type}.html`));
    const methods = [];
    let owner;
    for (const heading of html.matchAll(/<h([34]) class="code-header">([\s\S]*?)<\/h\1>/g)) {
        const [, level, raw] = heading;
        const signature = plain(raw);
        if (level === "3") {
            owner = type === "Builder"
                ? signature.match(/^impl(?:<[^>]+>)? Builder<'_, (.+)>$/)?.[1]
                : new RegExp("^impl(?:<.*>)? " + type + "(?:<[^>]+>)?$").test(signature) ? type : undefined;
            continue;
        }
        const name = signature.match(/^pub (?:const )?fn (\w+)/)?.[1];
        if (!name || !owner) continue;
        if (type === "Builder" || type === "Ui" || type === "Modifier") {
            // 文档必须实际出现在展开后的固有方法旁，不能借用下一条声明的说明。
            const start = heading.index + heading[0].length;
            const end = html.indexOf("</details>", start);
            const entry = html.slice(start, Math.min(end < 0 ? html.length : end, start + 4096));
            const summary = entry.split('<h4 class="code-header">')[0].match(/class="docblock">([\s\S]*?)<\/div>/)?.[1];
            assert(summary && /[一-龥]/.test(plain(summary)), owner + "." + name + " 缺少展开后的中文说明");
        }
        methods.push({ owner, name, signature });
    }
    assert(methods.length, "无法解析 rustdoc，请检查构建产物及标题格式 " + type);
    return methods;
}

const ui = signatures("Ui");
const builder = signatures("Builder");
const shared = builder.filter(m => m.owner === "T");
const known = new Map([
    ["MinecraftMenuItem", signatures("MinecraftMenuItem", "layers")],
    ["MinecraftPopQueue", signatures("MinecraftPopQueue", "feedback")],
]);
const owned = owner => builder.filter(m => m.owner === owner);
const constructors = owner => ui.filter(m => m.signature.endsWith(`-> Builder<'_, ${owner}>`));
const methods = list => list.map(m => m.signature);
const excerpt = (file, title) => ({ title, code: read(file).trimEnd() });
const controlNames = new Set(pages.map(p => p.name));
const entries = [];
function add(id, group, name, description, note, samples = [], api = [], links = [], verified = []) {
    assert(!entries.some(entry => entry.id === id), "重复标识 " + id);
    const bilingual = value => typeof value === "string" ? [value, value] : value;
    const entry = { id, group: bilingual(group), name: bilingual(name), description: bilingual(description),
        note: bilingual(note), samples, api, links, verified };
    for (const key of ["name", "description", "note", "group"]) {
        assert(entry[key].every(text => text?.trim()), `${id} 缺少 ${key} 翻译`);
    }
    entries.push(entry);
}

const guides = ["开发入口", "Getting started"];
add("Quickstart", guides, ["从一个设置行开始", "Your first setting row"],
    ["用一个 Rust 函数组合图标、文本和原生开关。", "Compose an icon, a label and a switch in one Rust function."],
    ["父级保存开关值。整行只注册一次激活，子开关显示当前状态。示例还演示了如何挂载、捕获事件并恢复轻量状态。",
     "The caller owns the value. The entire row is one action. The example mounts the view, delivers an event and restores state."],
    [excerpt(`${gallery}/examples/quickstart.rs`, "examples/quickstart.rs")], [],
    ["view-notifications", "view-audio", "MinecraftDialog", "Ui", "Modifier", "Application"]);
add("Ui", guides, "Ui", ["声明、状态与局部环境", "Composition, state and local context"],
    ["用 view 声明响应式子树。列表用 items_by_key，局部分组用 key，测试定位用 test_tag。",
     "Use view for reactive content, items_by_key for lists, key for local identity and test_tag for tests."], [],
    methods(ui.filter(m => !m.signature.includes("-> Builder") || ["view", "view_with", "component", "navigation", "navigation_with"].includes(m.name))));
add("Navigator", guides, "Navigator", ["栈式页面导航与独立状态", "Navigation and per-entry state"],
    ["从 ui.navigation 开始。自持栈时用 navigation_with。页面退出时卸载控件，返回时恢复 saveable 登记的值。跨进程恢复由应用显式编码路由。",
     "Start with ui.navigation or pass your own stack to navigation_with. Only the current page is mounted. Save small values with saveable and opt in to route serialization for process restoration."],
    [excerpt("include/examples/navigation.rs", "navigation.rs")],
    [...methods(ui.filter(m => m.name.startsWith("navigation"))), ...methods(signatures("Navigator", "", "minecraftui_core"))],
    ["Ui", "Application", "view-notifications"]);
add("Inspector", guides, "Inspector", ["开发构建的只读控件检查器", "Read-only UI inspection for development builds"],
    ["启用 inspector 特性后通过 Application::with_inspector 安装。点选模式会同时显示装饰节点和实际事件目标。按返回键或 Esc 退出。标准构建不包含此入口。",
     "Enable the inspector feature and call Application::with_inspector. Pick a node to compare its geometry and input owner. Back or Esc closes the inspector. The feature is off by default."],
    [excerpt("include/examples/inspector.rs", "inspector.rs")], methods(signatures("Inspector")), ["Application", "Containers"]);
add("Projection", guides, ["局部更新", "Selective updates"], ["按字段订阅与等价输入复用", "Select fields and reuse equivalent inputs"],
    ["Signal::with 借用读取。select 和 Binding::distinct 对输出去重。ui.view_with 接收完整可比较参数及无捕获函数，普通闭包继续使用 ui.view。",
     "Read by reference using Signal::with. select and Binding::distinct notify only on changed results. Use view_with with comparable inputs and a function pointer, or view for captured closures."],
    [], [...methods(ui.filter(m => m.name === "view_with")), ...["Signal", "Binding"].flatMap(name => methods(signatures(name, "", "minecraftui_core")).map(s => name + " · " + s))], ["Ui", "Navigator"]);
add("Application", guides, "Application", ["接入应用和自定义宿主", "Application and host lifecycle"],
    ["每个逻辑窗口独立挂载。宿主负责传入尺寸、转交输入并呈现绘制结果。",
     "Mount one application per logical window. Forward bounds and input, then present the rendered frame."],
    [], methods(signatures("Application", "", "minecraftui")), ["Quickstart", "Ui", "Navigator", "Inspector", "Projection"]);
add("Modifier", guides, "Modifier", ["尺寸、装饰、输入和命中", "Sizing, decoration and hit testing"],
    ["可复用的 Modifier 与 Builder 上的公共方法都作用于当前节点。用装饰标记移除子控件的独立操作。",
     "Apply reusable modifiers or common builder methods on a node. A decorative child does not create its own action."],
    [], [...methods(signatures("Modifier")).map(s => "Modifier · " + s), ...methods(shared).map(s => "Builder · " + s)]);
add("Containers", guides, "Row · Column · Stack", ["普通容器也可以响应交互", "Interactive layout containers"],
    ["整行切换使用 bind_toggle，独立动作保留自己的处理函数。临时面板通过 on_back 在页面之前处理返回。", "Use bind_toggle for a row and keep separate handlers for independent actions. A temporary panel can handle Back with on_back before the page is popped."],
    [], methods([...constructors("StackContent"), ...owned("StackContent")]), ["view-notifications", "Modifier"]);
add("Layers", guides, "Popup · Cover", ["锚点弹层与范围覆盖", "Anchored popups and covers"],
    ["用 layer 创建控制器。popup_anchor 可将弹层定位到已有控件。", "Use layer to create a controller. Attach popup_anchor to an existing target."],
    [], methods([...constructors("Layer"), ...owned("Layer")]), ["MinecraftDialog", "MinecraftMenu"]);
add("Lazy", guides, "LazyColumn · LazyRow", ["只挂载可见窗口及预加载条目", "Bounded lazy lists"],
    ["列表变化时用 item_key 保持滚动锚点。离屏状态保留需要显式设置上限。", "Use stable item keys to preserve scroll anchors. Offscreen state retention is opt-in and bounded."],
    [], methods([...constructors("LazyColumn"), ...constructors("LazyRow"), ...owned("LazyList<H>")]), ["MinecraftVirtualScroll", "MinecraftList"]);

for (const v of views) {
    for (const type of v.controls) assert(controlNames.has(type), `${v.id} 引用了未知页面 ${type}`);
    const [usage, source] = [v.usage, v.source].map(s => s.replaceAll("\r\n", "\n").trimEnd());
    assert.equal(source, read(`${gallery}/src/${v.path}`).trimEnd(), "View 构建产物已过期 " + v.id);
    const file = `showcase/combinations/${v.id}.rs`;
    assert.equal(usage, read(`${gallery}/src/${file}`).trimEnd(), "用法构建产物已过期 " + v.id);
    const samples = [{ title: file, code: usage }, { title: v.path, code: source }];
    if (v.id === "audio") samples.push(excerpt(`${gallery}/src/views/audio.rs`, "views/audio.rs"));
    add("view-" + v.id, ["组合控件", "Custom views"], v.names.toReversed(), v.instructions.toReversed(),
        v.concepts.toReversed(), samples, [], v.controls);
}

let eventCount = 0;
for (const page of pages) {
    const { name, properties, events, code } = page;
    const start = constructors(name);
    const specific = owned(name);
    const settings = name === "SettingsExamples";
    if (!settings) assert(start.length, "没有 Ui 入口 " + name);

    const helpers = [];
    for (const property of properties) {
        const [type, method] = property.split(".");
        if (method) {
            const actual = known.get(type)?.find(m => m.name === method);
            assert(actual, `${name} 无法解析 ${property}`);
            helpers.push(type + " · " + actual.signature);
        } else {
            assert([...specific, ...shared].some(m => m.name === property), `${name} 没有 ${property}`);
        }
    }
    const callbacks = specific.filter(m => m.name.startsWith("on_")).map(m =>
        m.signature.replace(/^pub fn (\w+)\(self, \w+: impl (.*?) \+ 'static\) -> Self$/, "$1($2)"));
    assert.deepEqual(events.toSorted(), callbacks.toSorted(), "事件签名不一致 " + name);
    eventCount += callbacks.length;
    const verified = [];
    for (const [key, item] of Object.entries(defaults)) {
        const [type, method] = key.split(".");
        if (type !== name) continue;
        assert(specific.some(m => m.name === method) && properties.includes(method), "缺失文档属性 " + key);
        verified.push({ method, value: String(item.value), note: [item.when, item.en] });
    }
    const text = suffix => locales.map(locale => locale.text[name + suffix]);
    const context = page.function ? "Rust · " + page.function.slice(7, -1)
        : settings ? "settings/mod.rs" : "dialogs/audio.rs";
    add(name, settings ? ["应用示例", "App examples"] : locales.map(locale => locale.group[page.group]),
        text(""), text(".description"), text(".usage"), [{ title: context, code: code.replaceAll("\r\n", "\n").trimEnd() }],
        [...methods(start), ...methods(specific), ...helpers],
        views.filter(v => v.controls.includes(name)).map(v => "view-" + v.id)
            .concat(settings ? ["Containers", "MinecraftSwitch"] : ["Modifier"]), verified);
}

for (const entry of entries) {
    for (const id of entry.links) assert(entries.some(other => other.id === id), `${entry.id} 链接失效 ${id}`);
}
assert.equal(entries.flatMap(entry => entry.verified).length, Object.keys(defaults).length);
assert(!builder.some(method => method.name === "id"), "不要给常规控件重新增加 id 属性");
assert(!ui.some(method => method.name === "setting_item"), "设置行应留在 Gallery 中");

const data = { version, entries };
const encoded = JSON.stringify(data).replaceAll("<", "\\u003c");
const template = read("docs/src/api.html");
assert(template.includes("<!--catalog-->"));
save("index.html", template.replace("<!--catalog-->", () => encoded));

const md = ["# MinecraftUI " + version + " 开发参考", "",
    "控件签名来自本次构建的 rustdoc。代码与 Gallery 一同编译。完整业务示例保留所在模块的依赖。",
    "", ...entries.map(e => `- [${e.name[0]} · ${e.id}](#${e.id})`)];
for (const entry of entries) {
    md.push("", `<a id="${entry.id}"></a>`, "", "## " + entry.name[0] + " · " + entry.id,
        "", entry.description[0], "", entry.note[0]);
    for (const sample of entry.samples) md.push("", "### " + sample.title, "", "```rust", sample.code, "```");
    for (const item of entry.verified) md.push("", "`" + item.method + " = " + item.value + "` " + item.note[0]);
    if (entry.api.length) md.push("", "### 公开签名", "", "```rust", ...entry.api, "```");
}
save("API.md", md.join("\n"));
console.log(`已验证 ${pages.length} 个 Gallery 页面、${views.length} 个组合示例、${eventCount} 个事件签名。${output}`);
