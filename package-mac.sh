#!/usr/bin/env bash
# 在 macOS 上把 Snapo 打成 .app，并压缩成 zip。
# 截取屏幕时，系统会在首次使用时询问录屏权限。
# Dock 和安装包共用 dock.swift 图稿，按目标尺寸直接渲染。
# 用法：./package-mac.sh
# 产物：dist/Snapo.app
#       dist/snapo_<版本>_macos_<架构>.zip
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
if [ -f "$root/app/Cargo.toml" ]; then
  crate="$root/app"
else
  crate="$root"
fi
cd "$crate"

if [ "$(uname -s)" != "Darwin" ]; then
  printf 'package-mac.sh 只能在 macOS 上运行。\n' >&2
  exit 1
fi

for cmd in cargo swift iconutil ditto; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    printf '缺少工具：%s\n' "$cmd" >&2
    exit 1
  fi
done

version=$(awk -F '"' '/^version = / { print $2; exit }' "$crate/Cargo.toml")
if [ -z "$version" ]; then
  printf '无法从 Cargo.toml 读取版本号\n' >&2
  exit 1
fi

arch=$(uname -m)

printf '正在编译发布版本…\n'
cargo build --release --locked
bin="$crate/target/release/snapo"

app="$root/dist/Snapo.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

install -m 0755 "$bin" "$app/Contents/MacOS/snapo"
strip -x "$app/Contents/MacOS/snapo" 2>/dev/null || true

icon_tmp=$(mktemp -d)
trap 'rm -rf "$icon_tmp"' EXIT
iconset="$icon_tmp/AppIcon.iconset"
mkdir -p "$iconset"
swift "$crate/dock.swift" "$iconset"
iconutil -c icns "$iconset" -o "$app/Contents/Resources/AppIcon.icns"

cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>zh_CN</string>
  <key>CFBundleDisplayName</key>
  <string>Snapo</string>
  <key>CFBundleExecutable</key>
  <string>snapo</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>CFBundleIdentifier</key>
  <string>local.snapo.app</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>Snapo</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>$version</string>
  <key>CFBundleVersion</key>
  <string>$version</string>
  <key>LSMinimumSystemVersion</key>
  <string>11.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
EOF
printf 'APPL????' > "$app/Contents/PkgInfo"

if command -v codesign >/dev/null 2>&1; then
  # 临时签名默认的指定要求是二进制的 cdhash，每次重新编译都会变，
  # 「屏幕录制」授权随之失效。改成按标识符匹配，升级后授权仍然有效。
  codesign --force --deep --sign - \
    --identifier local.snapo.app \
    --requirements '=designated => identifier "local.snapo.app"' \
    "$app"
fi

zip="$root/dist/snapo_${version}_macos_${arch}.zip"
rm -f "$zip"
ditto -c -k --keepParent "$app" "$zip"
printf '已生成 %s\n' "$app"
printf '已生成 %s\n' "$zip"
