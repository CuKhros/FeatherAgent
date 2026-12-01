#!/usr/bin/env bash
# Windows x64 单包（用户解压即测）：10 个 exe（5 中文 + 5 英文 -en）+ plugins + web + docs。
# 用法: scripts/package-windows.sh [--skip-build]
# 产物: dist/FeatherAgent-<version>-windows-x64.zip + .sha256 + manifest.json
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
ARCH=windows-x64
TARGET=x86_64-pc-windows-gnu
BIN=target/$TARGET/release
DIST=dist
NAME=FeatherAgent-$LABEL-$ARCH
STAGE=$DIST/.stage-$NAME

scripts/version-check.sh
[ "$SKIP_BUILD" -eq 1 ] || scripts/build-windows.sh

for e in featheragent featheragent-tui featheragent-webui feather-plugin feather-storage featheragent-en featheragent-tui-en featheragent-webui-en feather-plugin-en feather-storage-en; do
  [ -f "$BIN/$e.exe" ] || { echo "缺少 $BIN/$e.exe，先跑 scripts/build-windows.sh" >&2; exit 1; }
done

rm -rf "$STAGE"
mkdir -p "$STAGE/$NAME"
cp "$BIN"/*.exe "$STAGE/$NAME/"
# 每个顶层可执行文件都提供英文版；-en 后缀触发英文界面。
cp -r plugins "$STAGE/$NAME/plugins"
cp -r web "$STAGE/$NAME/web"
mkdir -p "$STAGE/$NAME/tools"
cp tools/*.py "$STAGE/$NAME/tools/" 2>/dev/null || true
# rc.5.10H：发布包 docs/ 只保留运行/测试必需的文档。
# 历史版本说明、架构、审计与 36 份模型报告留在仓库，不再塞进每个 zip。
RELEASE_DOCS=(
  docs/Windows-Test-Guide.md
  docs/Windows测试说明.zh-CN.md
  docs/Verification-Report.md
  docs/验证报告.zh-CN.md
  docs/Troubleshooting.md
  docs/排查手册.zh-CN.md
  "docs/v${VERSION}-Changes.md"
  "docs/v${VERSION}-变更说明.zh-CN.md"
)
copy_release_docs() {
  local dest="$1"
  mkdir -p "$dest"
  for f in "${RELEASE_DOCS[@]}"; do
    [ -f "$f" ] || { echo "缺少发布文档 $f" >&2; exit 1; }
    cp "$f" "$dest/"
  done
  cat > "$dest/README.md" <<'EOF'
# Release docs

This package carries only the docs needed to run and test this build:
the Windows test guide, troubleshooting, verification report, and the
current version's change notes. Full version history, architecture notes,
audits and model test reports are in the repository:

https://github.com/CuKhros/FeatherAgent/tree/main/docs
EOF
}
copy_release_docs "$STAGE/$NAME/docs"
cp README.md README.zh-CN.md LICENSE SECURITY.md SECURITY.zh-CN.md CONTRIBUTING.md CONTRIBUTING.zh-CN.md CODE_OF_CONDUCT.md CODE_OF_CONDUCT.zh-CN.md CHANGELOG.md CHANGELOG.zh-CN.md "$STAGE/$NAME/"
# 包内文档已精简：把根 README 的 `docs/...` 相对链接改到公开仓库，
# 避免解压后点开历史版本/架构/报告链接得到 404。
rewrite_readme_docs_links() {
  python3 - "$1" <<'PY'
import re, sys
p = sys.argv[1]
s = open(p, encoding="utf-8").read()
s = re.sub(r"\]\((docs/[^)\s]+)\)", r"](https://github.com/CuKhros/FeatherAgent/blob/main/\1)", s)
open(p, "w", encoding="utf-8").write(s)
PY
}
rewrite_readme_docs_links "$STAGE/$NAME/README.md"
rewrite_readme_docs_links "$STAGE/$NAME/README.zh-CN.md"
cp docs/Windows-Test-Guide.md "$STAGE/$NAME/START-HERE.md"
cp docs/Windows测试说明.zh-CN.md "$STAGE/$NAME/START-HERE.zh-CN.md"

# 体积门禁：内核 exe ≤ 8 MiB
CORE_BYTES=$(stat -c %s "$STAGE/$NAME/featheragent.exe")
LIMIT=$((8 * 1024 * 1024))
[ "$CORE_BYTES" -le "$LIMIT" ] || { echo "FAIL: featheragent.exe $CORE_BYTES > 8 MiB" >&2; exit 1; }

# 依赖检查：不能出现 mingw 运行时 DLL
if command -v x86_64-w64-mingw32-objdump >/dev/null; then
  for e in "$STAGE/$NAME"/*.exe; do
    if x86_64-w64-mingw32-objdump -p "$e" | grep -qiE 'DLL Name: (libgcc|libwinpthread|libstdc++)'; then
      echo "FAIL: $(basename "$e") 依赖 mingw 运行时 DLL" >&2
      exit 1
    fi
  done
fi

mkdir -p "$DIST"
rm -f "$DIST/$NAME.zip" "$DIST/$NAME.zip.sha256"
( cd "$STAGE" && zip -r -9 -q "$NAME.zip" "$NAME" )
mv "$STAGE/$NAME.zip" "$DIST/$NAME.zip"
rm -rf "$STAGE"
SUM=$(sha256sum "$DIST/$NAME.zip" | cut -d' ' -f1)
echo "$SUM  $NAME.zip" > "$DIST/$NAME.zip.sha256"

python3 - "$DIST/$NAME.zip" "$LABEL" "$VERSION" "$ARCH" "$CORE_BYTES" <<'PY'
import hashlib, json, os, sys, zipfile
zpath, version, binary_version, arch, core_bytes = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], int(sys.argv[5])
files = []
with zipfile.ZipFile(zpath) as z:
    for n in z.namelist():
        if n.endswith('/'):
            continue
        data = z.read(n)
        files.append({"path": n, "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()})
manifest = {
    "version": version,
    "binary_version": binary_version,
    "arch": arch,
    "target": "x86_64-pc-windows-gnu",
    "package": os.path.basename(zpath),
    "package_bytes": os.path.getsize(zpath),
    "package_sha256": hashlib.sha256(open(zpath, 'rb').read()).hexdigest(),
    "core_bin_bytes": core_bytes,
    "files": files,
}
out = os.path.join(os.path.dirname(zpath), "FeatherAgent-%s-%s.manifest.json" % (version, arch))
json.dump(manifest, open(out, 'w', encoding='utf-8'), ensure_ascii=False, indent=2)
print("manifest:", out)
PY

echo "$NAME: $(du -h "$DIST/$NAME.zip" | cut -f1) zip, kernel exe $CORE_BYTES bytes"
echo "sha256: $SUM"
