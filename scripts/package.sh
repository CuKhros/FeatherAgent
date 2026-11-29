#!/usr/bin/env bash
# 三产物打包（设计文档 §8）：core / webui / plugins。
# 用法: scripts/package.sh [--skip-build]
# 产物: dist/featheragent-<product>-<version>-linux-x64.tar.gz + MANIFEST + sha256
set -euo pipefail
cd "$(dirname "$0")/.."

SKIP_BUILD=0
for a in "$@"; do
  case "$a" in
    --skip-build) SKIP_BUILD=1 ;;
    *) echo "未知参数: $a" >&2; exit 2 ;;
  esac
done

VERSION=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -1)
[ -n "$VERSION" ] || { echo "读不到 Cargo.toml version" >&2; exit 1; }
# 资产/目录名可用正式版标签（如 ov1.2.1-IV），二进制版本仍取 Cargo.toml。
LABEL=${PACKAGE_LABEL:-$VERSION}
[ -n "$LABEL" ] || { echo "PACKAGE_LABEL 为空" >&2; exit 1; }
ARCH=linux-x64
DIST=dist
STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT

scripts/version-check.sh
if [ "$SKIP_BUILD" -eq 0 ]; then
  scripts/build-linux.sh
fi
BIN=target/release

[ -x "$BIN/featheragent" ] || { echo "缺少 $BIN/featheragent，先 cargo build --release" >&2; exit 1; }
for e in featheragent-en feather-plugin-en feather-storage-en featheragent-tui-en featheragent-webui-en; do
  [ -x "$BIN/$e" ] || { echo "缺少英文版 $BIN/$e，先 cargo build --release --bins" >&2; exit 1; }
done

# ---------- core ----------
CORE="$STAGE/featheragent-core"
mkdir -p "$CORE/plugins"
cp "$BIN/featheragent" "$BIN/feather-plugin" "$BIN/feather-storage" "$BIN/featheragent-tui" "$CORE/"
# 每个顶层可执行文件都提供英文版；-en 后缀触发英文界面。
cp "$BIN/featheragent-en" "$BIN/feather-plugin-en" "$BIN/feather-storage-en" "$BIN/featheragent-tui-en" "$CORE/"
cp -r plugins/* "$CORE/plugins/"
cp README.md README.zh-CN.md LICENSE SECURITY.md SECURITY.zh-CN.md CONTRIBUTING.md CONTRIBUTING.zh-CN.md CODE_OF_CONDUCT.md CODE_OF_CONDUCT.zh-CN.md CHANGELOG.md CHANGELOG.zh-CN.md "$CORE/"
mkdir -p "$CORE/docs"
cp docs/*.md "$CORE/docs/" 2>/dev/null || true

# ---------- webui ----------
WEBUI="$STAGE/featheragent-webui"
mkdir -p "$WEBUI/web"
cp "$BIN/featheragent-webui" "$BIN/featheragent-webui-en" "$WEBUI/"
cp web/index.html web/app.js web/style.css web/index.en.html web/app.en.js "$WEBUI/web/"
cp README.md README.zh-CN.md LICENSE SECURITY.md SECURITY.zh-CN.md CONTRIBUTING.md CONTRIBUTING.zh-CN.md CODE_OF_CONDUCT.md CODE_OF_CONDUCT.zh-CN.md CHANGELOG.md CHANGELOG.zh-CN.md "$WEBUI/"
mkdir -p "$WEBUI/docs" && cp docs/*.md "$WEBUI/docs/" 2>/dev/null || true

# ---------- plugins ----------
PLUG="$STAGE/featheragent-plugins"
mkdir -p "$PLUG/plugins"
cp -r plugins/* "$PLUG/plugins/"
cp README.md README.zh-CN.md LICENSE SECURITY.md SECURITY.zh-CN.md CONTRIBUTING.md CONTRIBUTING.zh-CN.md CODE_OF_CONDUCT.md CODE_OF_CONDUCT.zh-CN.md CHANGELOG.md CHANGELOG.zh-CN.md "$PLUG/"

# 体积门禁：内核二进制 ≤ 8 MiB（§2.3；未测不写数字，超了直接失败）
CORE_BIN_BYTES=$(stat -c %s "$CORE/featheragent")
CORE_LIMIT=$((8 * 1024 * 1024))
if [ "$CORE_BIN_BYTES" -gt "$CORE_LIMIT" ]; then
  echo "FAIL: featheragent 内核 $CORE_BIN_BYTES bytes > 8 MiB" >&2
  exit 1
fi

mkdir -p "$DIST"
rm -f "$DIST"/featheragent-*-"$LABEL"-"$ARCH".tar.gz "$DIST"/featheragent-*-"$LABEL"-"$ARCH".tar.gz.sha256

manifest="$DIST/featheragent-manifest-$LABEL-$ARCH.json"
{
  echo "{"
  echo "  \"version\": \"$LABEL\","
  echo "  \"binary_version\": \"$VERSION\","
  echo "  \"arch\": \"$ARCH\","
  echo "  \"core_bin_bytes\": $CORE_BIN_BYTES,"
  echo "  \"products\": ["
  first=1
  for name in featheragent-core featheragent-webui featheragent-plugins; do
    d="$STAGE/$name"
    sz=$(du -sb "$d" | cut -f1)
    tar -C "$STAGE" -czf "$DIST/$name-$LABEL-$ARCH.tar.gz" "$name"
    sum=$(sha256sum "$DIST/$name-$LABEL-$ARCH.tar.gz" | cut -d' ' -f1)
    echo "$sum  $name-$LABEL-$ARCH.tar.gz" > "$DIST/$name-$LABEL-$ARCH.tar.gz.sha256"
    [ "$first" -eq 1 ] || echo ","
    first=0
    printf '    {"name":"%s","bytes":%s,"sha256":"%s","tarball":"%s"}' \
      "$name" "$sz" "$sum" "$name-$LABEL-$ARCH.tar.gz"
  done
  echo ""
  echo "  ]"
  echo "}"
} > "$manifest"

for name in featheragent-core featheragent-webui featheragent-plugins; do
  echo "$name: $(du -sh "$STAGE/$name" | cut -f1) unpacked, $(stat -c %s "$DIST/$name-$LABEL-$ARCH.tar.gz") bytes tar.gz"
done
echo "kernel bin: $CORE_BIN_BYTES bytes (limit $CORE_LIMIT)"
echo "manifest: $manifest"
