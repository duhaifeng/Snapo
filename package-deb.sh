#!/usr/bin/env bash
# 把 Snapo 打成 linux/amd64 的 .deb。
# 在 Linux x86_64 上直接编译；在 macOS 或其他架构上通过 Docker 编译。
# 用法：./package-deb.sh
# 产物：dist/snapo_<版本>_amd64.deb
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
# 仓库根目录下面是 app/；容器里源码直接铺在 /work。
if [ -f "$root/app/Cargo.toml" ]; then
  crate="$root/app"
else
  crate="$root"
fi
cd "$crate"

version=$(awk -F '"' '/^version = / { print $2; exit }' "$crate/Cargo.toml")
if [ -z "$version" ]; then
  printf '无法从 Cargo.toml 读取版本号\n' >&2
  exit 1
fi

if [ -z "${DEB_MAINTAINER:-}" ]; then
  name=$(git -C "$root" config user.name 2>/dev/null || true)
  email=$(git -C "$root" config user.email 2>/dev/null || true)
  if [ -n "$name" ] && [ -n "$email" ]; then
    DEB_MAINTAINER="$name <$email>"
  else
    DEB_MAINTAINER="snapo maintainers <snapo@localhost>"
  fi
fi

# egui 的窗口和 OpenGL 需要这些系统库。截图本身调用系统工具，不在这里编译。
build_deps='build-essential ca-certificates dpkg-dev file binutils pkg-config libgl1-mesa-dev libegl1-mesa-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libxkbcommon-dev libwayland-dev libxcb1-dev libgtk-3-dev'

install_build_deps() {
  if [ "$(id -u)" -ne 0 ]; then
    printf '缺少编译依赖。请用 root 安装：\n  sudo apt-get install %s\n' "$build_deps" >&2
    exit 1
  fi
  export DEBIAN_FRONTEND=noninteractive
  apt-get update
  # shellcheck disable=SC2086
  apt-get install -y --no-install-recommends $build_deps
}

ensure_native_tools() {
  missing=
  for cmd in cargo dpkg-deb strip file pkg-config; do
    if ! command -v "$cmd" >/dev/null 2>&1; then
      missing="$missing $cmd"
    fi
  done
  if [ -n "$missing" ]; then
    printf '缺少工具：%s\nDebian/Ubuntu 可安装：\n  sudo apt-get install %s\n并安装 Rust：https://rustup.rs\n' "$missing" "$build_deps" >&2
    exit 1
  fi
}

pack_deb() {
  if [ -z "${CARGO_TARGET_DIR:-}" ]; then
    export CARGO_TARGET_DIR="$crate/target"
  fi
  printf '正在为 x86_64-unknown-linux-gnu 编译发布版本…\n'
  cargo build --release --locked --target x86_64-unknown-linux-gnu

  bin="$CARGO_TARGET_DIR/x86_64-unknown-linux-gnu/release/snapo"
  if [ ! -f "$bin" ]; then
    printf '没有找到编译产物：%s\n' "$bin" >&2
    exit 1
  fi
  if command -v file >/dev/null 2>&1 && ! file "$bin" | grep -q 'x86-64'; then
    printf '产物不是 amd64 可执行文件：%s\n' "$(file "$bin")" >&2
    exit 1
  fi

  stage=$(mktemp -d)
  trap 'rm -rf "$stage"' EXIT
  install -d -m 0755 \
    "$stage/DEBIAN" \
    "$stage/usr/bin" \
    "$stage/usr/share/applications" \
    "$stage/usr/share/icons/hicolor/scalable/apps"
  install -m 0755 "$bin" "$stage/usr/bin/snapo"
  strip --strip-unneeded "$stage/usr/bin/snapo"

  cat > "$stage/usr/share/applications/snapo.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Snapo
GenericName=Screen Capture
Comment=截取一块屏幕，标注后再存成图片
Exec=snapo
Icon=snapo
Terminal=false
Categories=Graphics;Utility;
Keywords=screenshot;capture;annotate;
StartupNotify=true
StartupWMClass=snapo
EOF

  install -m 0644 "$root/assets/snapo.svg" \
    "$stage/usr/share/icons/hicolor/scalable/apps/snapo.svg"

  shlibs=
  if command -v dpkg-shlibdeps >/dev/null 2>&1; then
    set +e
    # 日志放在包目录外面：stage 里留下的文件都会被打进 deb。
    shlibs_err=$(mktemp)
    # dpkg-shlibdeps 要求当前目录有一份 debian/control。
    shlibs_dir=$(mktemp -d)
    mkdir "$shlibs_dir/debian"
    printf 'Source: snapo\nSection: graphics\nPriority: optional\nMaintainer: snapo\n\nPackage: snapo\nArchitecture: amd64\nDescription: snapo\n' \
      > "$shlibs_dir/debian/control"
    shlibs_out=$(cd "$shlibs_dir" && dpkg-shlibdeps --ignore-missing-info -O "$stage/usr/bin/snapo" 2>"$shlibs_err")
    shlibs_status=$?
    rm -rf "$shlibs_dir"
    set -e
    if [ "$shlibs_status" -ne 0 ] && [ -s "$shlibs_err" ]; then
      printf 'dpkg-shlibdeps 提示：\n' >&2
      cat "$shlibs_err" >&2
    fi
    rm -f "$shlibs_err"
    shlibs=$(printf '%s\n' "$shlibs_out" | sed -n 's/^shlibs:Depends=//p')
  fi
  if [ -z "$shlibs" ]; then
    shlibs='libc6 (>= 2.31), libgcc-s1, libgl1, libx11-6, libxkbcommon0, libwayland-client0'
  fi
  # 录像直接调用 /usr/bin/ffmpeg 和 ffprobe。它们不是链接进二进制的动态库，
  # dpkg-shlibdeps 查不到，所以必须写进 Depends，apt 安装 deb 时才会自动装上。
  # 顶栏图标用 AppIndicator，运行时 dlopen，链接信息里同样没有。
  depends="$shlibs, ffmpeg, libayatana-appindicator3-1 | libappindicator3-1"

  installed_size=$(du -sk "$stage" | awk '{print $1}')
  cat > "$stage/DEBIAN/control" <<EOF
Package: snapo
Version: $version
Section: graphics
Priority: optional
Architecture: amd64
Maintainer: $DEB_MAINTAINER
Installed-Size: $installed_size
Depends: $depends
Recommends: gnome-screenshot | flameshot | spectacle, xdotool
Description: capture a screen region and mark it up
 截取屏幕上的一块区域，画上矩形、箭头和短标签，再存成 PNG。
 在没有系统截图工具或没有录屏权限时，程序会改用一张示例图并说明原因。
EOF

  mkdir -p "$root/dist"
  out="$root/dist/snapo_${version}_amd64.deb"
  # 清掉所有旧版本的 amd64 deb，dist 里只留这次生成的；不碰 macOS 的产物。
  rm -f "$root"/dist/snapo_*_amd64.deb
  deb_args=
  if dpkg-deb --help 2>&1 | grep -q root-owner-group; then
    deb_args=--root-owner-group
  fi
  # shellcheck disable=SC2086
  dpkg-deb $deb_args --build "$stage" "$out"
  if [ -n "${HOST_UID:-}" ] && [ -n "${HOST_GID:-}" ]; then
    chown "$HOST_UID:$HOST_GID" "$out" "$root/dist" 2>/dev/null || true
  fi
  printf '已生成 %s\n' "$out"
}

run_in_docker() {
  if ! command -v docker >/dev/null 2>&1; then
    printf '当前系统不是 Linux amd64，需要 Docker 才能打 amd64 deb。\n' >&2
    exit 1
  fi
  if ! docker info >/dev/null 2>&1; then
    printf 'Docker 没有在运行。请先启动 Docker 后再执行 ./package-deb.sh\n' >&2
    exit 1
  fi
  printf '使用 Docker（linux/amd64）打包…\n'
  mkdir -p "$root/dist"
  # 只挂载源码和产物目录，避免把本机 target 送进容器。
  docker run --rm --platform linux/amd64 \
    -e IN_DOCKER=1 \
    -e DEB_MAINTAINER="$DEB_MAINTAINER" \
    -e HOST_UID="$(id -u)" \
    -e HOST_GID="$(id -g)" \
    -e CARGO_TARGET_DIR=/tmp/snapo-target \
    -v "$crate/Cargo.toml:/work/Cargo.toml:ro" \
    -v "$crate/Cargo.lock:/work/Cargo.lock:ro" \
    -v "$crate/src:/work/src:ro" \
    -v "$crate/record.py:/work/record.py:ro" \
    -v "$root/assets:/work/assets:ro" \
    -v "$root/package-deb.sh:/work/package-deb.sh:ro" \
    -v "$root/dist:/work/dist" \
    -v snapo-cargo-registry:/usr/local/cargo/registry \
    -v snapo-cargo-git:/usr/local/cargo/git \
    -w /work \
    rust:1-bookworm \
    bash /work/package-deb.sh --inside
}

if [ "${1:-}" = "--inside" ] || [ "${IN_DOCKER:-}" = "1" ]; then
  if [ "$(uname -s)" != "Linux" ] || [ "$(uname -m)" != "x86_64" ]; then
    printf '打包步骤必须在 Linux x86_64 环境中运行。\n' >&2
    exit 1
  fi
  if [ "${IN_DOCKER:-}" = "1" ]; then
    install_build_deps
  else
    ensure_native_tools
  fi
  if command -v rustup >/dev/null 2>&1; then
    rustup target add x86_64-unknown-linux-gnu
  fi
  pack_deb
  exit 0
fi

if [ "$(uname -s)" = "Linux" ] && [ "$(uname -m)" = "x86_64" ]; then
  ensure_native_tools
  if command -v rustup >/dev/null 2>&1; then
    rustup target add x86_64-unknown-linux-gnu
  fi
  pack_deb
else
  run_in_docker
fi
