# Snapo

截取屏幕、标注后再导出的桌面工具。用 Rust + egui 写成，支持区域截图、滚动长图、录屏，以及箭头、文字、气泡、形状等标注。

![Snapo 编辑器](docs/screenshots/editor.png)

## 功能

- **截图**：框选区域后立刻进入编辑器；支持全屏/窗口选择、滚动拼接长图
- **录屏**：区域录像，可暂停、倒计时、导出到本地
- **标注**：箭头、文字、Callout、形状、图章、填充、模糊、裁剪等
- **素材库**：本地保存截图与录像，Recent / Library 快速打开
- **快捷键**：`Opt + A`（macOS）/ `Alt + A`（Linux / Windows）按当前默认模式开始截屏

## 运行

需要 [Rust](https://rustup.rs)。macOS 上录屏与滚动截图还需系统「屏幕录制」「辅助功能」权限。

```bash
./restart.sh                 # 调试构建并启动
./restart.sh --release       # 发布构建后再启动
```

或手动：

```bash
cd app
cargo run
```

Windows 上用 PowerShell 运行（`restart.sh` 只支持 macOS 和 Linux）：

```powershell
cd app
cargo run --release
```

录屏需要 `ffmpeg` 和 `ffprobe` 在 `PATH` 里，截图和标注不需要。窗口截图与滚动截图目前只在 macOS 上提供。

常用参数：

```bash
cargo run -- --screenshot out.png   # 写出当前编辑器窗口
cargo run -- --bench                # 大图帧耗时基准
```

## 打包

| 平台 | 命令 | 产物 |
|------|------|------|
| macOS | `./package-mac.sh` | `dist/Snapo.app` 与 zip |
| Linux amd64 | `./package-deb.sh` | `dist/snapo_<version>_amd64.deb` |

## 目录

```
app/           # Rust 工程与源码
assets/        # Linux 桌面图标等
docs/          # 文档与截图
tools/ui-drive # macOS 实机 UI 驱动脚本
restart.sh     # 本地编译启动
```

## 许可

[MIT](LICENSE)
