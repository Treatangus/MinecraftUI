// 按 Cargo 实际解析的直接依赖核对分层，同时检查仓库内的开发文档和文件清单。
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

process.chdir(resolve(dirname(fileURLToPath(import.meta.url)), ".."));
/** 按统一换行读取工作区文本。 */
const read = path => readFileSync(path, "utf8").replaceAll("\r\n", "\n");
/** 执行本地检查工具并返回标准输出。 */
const run = (tool, args) => execFileSync(tool, args, { encoding: "utf8" });
/** Cargo 当前解析出的工作区包及其直接依赖。 */
const metadata = JSON.parse(run("cargo", ["metadata", "--format-version", "1", "--no-deps", "--locked", "--offline"]));
/** Ainqh 构建入口和平台配置。 */
const config = JSON.parse(read("ainqh.json"));
/** Android 应用模块与各变种共用的源集。 */
const app = config.modules.app;
/** 生成 Android 原生动态库的 Rust 包。 */
const android = metadata.packages.find(pkg => pkg.name === app.rust.package);
assert(android?.targets.some(target => target.name === app.rust.library && target.crate_types.includes("cdylib")),
    "Ainqh 的 Android 入口与 Cargo 动态库名称不一致");
/** Android 对用户展示的版本号。 */
const displayVersion = app.android.version_name;
/** 与显示版本对应的三段式 Cargo 版本。 */
const packageVersion = /^\d+\.\d+$/.test(displayVersion) ? displayVersion + ".0" : displayVersion;
for (const pkg of metadata.packages) assert.equal(pkg.version, packageVersion, pkg.name + " 版本与 Android 不一致");
/** iOS 应用公开的版本信息。 */
const ios = read("apps/gallery/ios/MinecraftUI/Info.plist");
assert.equal(ios.match(/<key>CFBundleShortVersionString<\/key>\s*<string>([^<]+)/)?.[1], displayVersion, "iOS 显示版本不一致");
assert.equal(read("README.md").split("\n", 1)[0], "# MinecraftUI " + displayVersion, "首页版本已过期");
assert(Number.isSafeInteger(app.android.version_code) && app.android.version_code > 0, "Android 构建号必须为正整数");
assert(metadata.packages.some(pkg => pkg.name === config.rust.package &&
    pkg.targets.some(target => target.kind.includes("bin"))), "Ainqh 桌面入口缺失");
for (const set of Object.values(app.source_sets)) {
    for (const path of [...set.sources, set.manifest, set.res, set.assets].filter(Boolean)) {
        assert(existsSync(path), "Ainqh 源集文件缺失 " + path);
    }
}

/** 工作区包名到仓库相对目录的映射。 */
const locations = new Map(metadata.packages.map(pkg => [
    pkg.name, relative(".", dirname(pkg.manifest_path)).replaceAll("\\", "/"),
]));
assert.equal(locations.get("minecraftui"), "include", "应用的本地包路径必须保持为 include");
for (const pkg of metadata.packages) {
    const source = locations.get(pkg.name);
    const dependencies = pkg.dependencies.filter(dep => !dep.kind);
    if (source === "apps/gallery/ui") {
        assert.deepEqual(dependencies.map(dep => dep.name), ["minecraftui"], "Gallery UI 只需公开入口");
    }
    for (const dep of dependencies) {
        const target = locations.get(dep.name);
        if (!target) continue;
        const edge = source + " → " + target;
        if (!source.startsWith("apps/")) assert(!target.startsWith("apps/"), edge);
        if (source.startsWith("core/")) assert(target.startsWith("core/"), edge);
        if (source === "core/runtime") assert.fail("运行时反向依赖 " + edge);
        if (source === "core/components") assert(["core/runtime", "core/i18n"].includes(target), edge);
    }
}

// Git 工作区只纳入受版本管理或可追踪的文件。源码压缩包也能独立运行检查。
/** 受版本控制的文件清单。 */
const treePath = "docs/PROJECT-TREE.txt";
/** 当前实际存在的源码路径。 */
const paths = existsSync(".git")
    ? run("git", ["ls-files", "--cached", "--others", "--exclude-standard", "-z"])
        .split("\0").filter(path => path && existsSync(path) && statSync(path).isFile())
    : walk(".");
/** 源码压缩包缺少 Git 元数据时遍历可分发文件。 */
function walk(dir) {
    return readdirSync(dir, { withFileTypes: true }).flatMap(item => {
        if (item.isSymbolicLink() || ["target", ".git", ".vs", ".ainqh"].includes(item.name)) return [];
        const path = join(dir, item.name).replaceAll("\\", "/");
        return item.isDirectory() ? walk(path) : [path];
    });
}
/** 按相对路径排序并去重的文件清单。 */
const files = [...new Set([...paths, treePath])].sort();
/** 逐行生成的目录树。 */
const listing = ["MinecraftUI/"];
/** 上一条路径已输出的父目录层级。 */
let parent = [];
for (const file of files) {
    const parts = file.split("/");
    const name = parts.pop();
    parts.forEach((dir, depth) => {
        if (parent[depth] !== dir) {
            parent.length = depth;
            parent.push(dir);
            listing.push("  ".repeat(depth + 1) + dir + "/");
        }
    });
    parent.length = parts.length;
    listing.push("  ".repeat(parts.length + 1) + name);
    if (file.endsWith(".kt")) {
        assert(Object.values(app.source_sets).some(set => set.sources.some(dir => file.startsWith(dir + "/"))),
            "Kotlin 文件未加入 Ainqh 源集 " + file);
    }
    if (file.startsWith("core/components/src/")) {
        assert(!file.startsWith("core/components/src/settings/"), file);
        if (/\/minecraft_[^/]+\.rs$/.test(file)) {
            const type = name.slice(0, -3).replace(/(^|_)([a-z])/g, (_, __, first) => first.toUpperCase());
            assert(read(file).includes(type), file + " 与控件类型不匹配 " + type);
        }
    }
    if (!file.endsWith(".md")) continue;
    const prose = read(file).replace(/^```.*?^```\s*$/gms, "");
    for (const link of prose.matchAll(/\]\((?:<([^>]+)>|([^)\n]+))\)/g)) {
        const url = (link[1] ?? link[2]).split("#")[0];
        if (!url || /^(https?:|mailto:)/i.test(url)) continue;
        const path = resolve(dirname(file), decodeURIComponent(url));
        if (path === resolve(treePath) && process.argv.includes("--write-tree")) continue;
        assert(!relative(".", path).startsWith("..") && !/^[a-z]:/i.test(url) && existsSync(path), file + " 链接失效 " + url);
    }
}
/** 与仓库内目录树进行逐字比较的清单文本。 */
const text = listing.join("\n") + "\n";
if (process.argv.includes("--write-tree")) writeFileSync(treePath, text);
else assert(existsSync(treePath) && read(treePath) === text, "项目目录已变化，请运行 ./scripts/Check.ps1 -WriteTree");
console.log("结构检查通过，" + locations.size + " 个包，" + files.length + " 个文件。");
