#!/bin/sh
# 为 Xcode 的当前构建配置生成 Gallery 的 Rust 静态库。
set -eu

# 从 Xcode 工程目录回到 Cargo 工作区。
workspace="$(cd "$SRCROOT/../../.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
# 将 Rust 构建缓存放在 Xcode 临时目录中。
target_dir="$PROJECT_TEMP_DIR/rust-target"
# Debug 配置使用默认开发模式，其他配置启用发布优化。
profile=debug
profile_option=
locked_option=
if [ "$CONFIGURATION" != Debug ]; then
    profile=release
    profile_option=--release
fi
# 存在工作区锁文件时禁止构建过程改写依赖版本。
if [ -f "$workspace/Cargo.lock" ]; then
    locked_option=--locked
fi

mkdir -p "$DERIVED_FILE_DIR"
set --
# 按 Xcode 的目标架构分别生成 Rust 静态库。
for arch in $ARCHS; do
    case "$PLATFORM_NAME/$arch" in
        iphoneos/arm64) target=aarch64-apple-ios ;;
        iphonesimulator/arm64) target=aarch64-apple-ios-sim ;;
        iphonesimulator/x86_64) target=x86_64-apple-ios ;;
        *) printf 'Unsupported iOS toolchain: %s/%s\n' "$PLATFORM_NAME" "$arch" >&2; exit 1 ;;
    esac
    cargo build --manifest-path "$workspace/Cargo.toml" \
        --package minecraftui-gallery-ios --target "$target" --target-dir "$target_dir" $profile_option $locked_option
    set -- "$@" "$target_dir/$target/$profile/libminecraftui_ios.a"
done

# 单架构直接复制，多架构使用 lipo 合并。
if [ "$#" = 1 ]; then
    cp "$1" "$DERIVED_FILE_DIR/libminecraftui_ios.a"
elif [ "$#" -gt 1 ]; then
    xcrun lipo -create "$@" -output "$DERIVED_FILE_DIR/libminecraftui_ios.a"
else
    printf 'Xcode did not provide a target architecture\n' >&2
    exit 1
fi
