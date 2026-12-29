//! Menu and capture copy. The editor is English. A Chinese catalog is used
//! only when Chinese is the system language ahead of English.

use std::sync::OnceLock;

use crate::capture_prefs::ShotMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    File,
    NewFromClipboard,
    New,
    Save,
    SaveAs,
    Export,
    CopyFlattened,
    Close,
    Quit,
    Edit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Duplicate,
    Delete,
    SelectAll,
    View,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    ActualSize,
    Image,
    Crop,
    ResizeCanvas,
    FlipH,
    FlipV,
    Rotate,
    Tools,
    AlignLeft,
    AlignCenter,
    AlignRight,
    Distribute,
    BringFront,
    SendBack,
    Group,
    Ungroup,
    Lock,
    Window,
    Preferences,
    Help,
    About,
    Shot,
    Video,
    ShotModeTip,
    RecordTip,
    Cursor,
    CursorTip,
    ModeRegion,
    ModeScroll,
    ModeFull,
    ModeFixed,
    ModeFullShort,
    ModeScrollShort,
    ModeFixedShort,
    CaptureRegion,
    CaptureWindow,
    CaptureScroll,
    RecordRegion,
    ScreenshotList,
    ScreenshotsEmpty,
    MoveToTrash,
    Settings,
    Shortcuts,
    Theme,
    AccentColor,
    Magnifier,
    MagnifierHint,
    SavePath,
    SavePathHint,
    SavePathDefault,
    Autostart,
    AutostartHint,
    AutostartFailed,
    MoveRecordsTitle,
    MoveRecordsYes,
    MoveRecordsNo,
    MovingRecords,
    Version,
    Change,
    PressKeys,
    ShortcutHint,
    ThemeSystem,
    ThemeDark,
    ThemeLight,
    Appearance,
    AboutTab,
    ResetDefaults,
    GlobalActive,
    GlobalUnavailable,
    GroupGeneral,
    GroupEdit,
    GroupView,
    GroupTools,
    Platform,
    BuiltWith,
    License,
}

pub fn t(key: Key) -> &'static str {
    text(lang(), key)
}

pub fn move_records_prompt(n: usize) -> String {
    match lang() {
        Lang::En => format!("Move {n} records from the previous folder into the new one?"),
        Lang::Zh => format!("是否把原文件夹的 {n} 条记录移到新目录？"),
    }
}

pub fn moved_records(moved: usize, kept: usize) -> String {
    match lang() {
        Lang::En if kept == 0 => format!("Moved {moved} records into the new folder"),
        Lang::En => format!("Moved {moved} records. {kept} stayed because the new folder already has them."),
        Lang::Zh if kept == 0 => format!("已将 {moved} 条记录移到新目录"),
        Lang::Zh => format!("已移动 {moved} 条记录，{kept} 条在新目录里已存在，仍留在原文件夹"),
    }
}

pub fn move_records_failed(err: &str) -> String {
    match lang() {
        Lang::En => format!("Could not move records: {err}"),
        Lang::Zh => format!("移动记录失败：{err}"),
    }
}

pub fn text(lang: Lang, key: Key) -> &'static str {
    match lang {
        Lang::En => en(key),
        Lang::Zh => zh(key),
    }
}

pub fn shot_mode(mode: ShotMode) -> &'static str {
    let key = match mode {
        ShotMode::Window => Key::Window,
        ShotMode::FullScreen => Key::ModeFull,
        ShotMode::Scrolling => Key::ModeScroll,
        ShotMode::FixedSize => Key::ModeFixed,
        ShotMode::Region => Key::ModeRegion,
    };
    t(key)
}

/// Short name drawn under the toolbar camera.
pub fn shot_button_label(mode: ShotMode) -> &'static str {
    let key = match mode {
        ShotMode::Window => Key::Window,
        ShotMode::FullScreen => Key::ModeFullShort,
        ShotMode::Scrolling => Key::ModeScrollShort,
        ShotMode::FixedSize => Key::ModeFixedShort,
        ShotMode::Region => Key::ModeRegion,
    };
    t(key)
}

/// Hover text for the toolbar camera, before the shortcut.
pub fn shot_hover_label(mode: ShotMode) -> &'static str {
    match mode {
        ShotMode::Window => t(Key::CaptureWindow),
        ShotMode::Scrolling => t(Key::CaptureScroll),
        ShotMode::FullScreen | ShotMode::FixedSize => shot_mode(mode),
        ShotMode::Region => t(Key::CaptureRegion),
    }
}

pub fn lang() -> Lang {
    static LANG: OnceLock<Lang> = OnceLock::new();
    *LANG.get_or_init(detect_lang)
}

/// The first recognized tag wins, so `en-CN` before `zh-Hans` stays English.
pub fn lang_from_tags<'a>(tags: impl IntoIterator<Item = &'a str>) -> Lang {
    for tag in tags {
        let tag = tag.trim().trim_matches('"').to_ascii_lowercase();
        if tag.is_empty() || tag == "c" || tag.starts_with("c.") {
            continue;
        }
        if tag.starts_with("zh") {
            return Lang::Zh;
        }
        if tag.starts_with("en") {
            return Lang::En;
        }
    }
    Lang::En
}

fn detect_lang() -> Lang {
    // Tests must not follow the machine, or an English assertion flips on a Chinese desktop.
    if cfg!(test) {
        return Lang::En;
    }
    lang_from_tags(system_tags().iter().map(String::as_str))
}

fn system_tags() -> Vec<String> {
    #[cfg(target_os = "macos")]
    if let Some(tags) = apple_languages() {
        return tags;
    }
    // 调用 win.rs ui_language
    #[cfg(windows)]
    return vec![crate::win::ui_language()];
    #[cfg(not(windows))]
    env_tags()
}

#[cfg(not(windows))]
fn env_tags() -> Vec<String> {
    if let Ok(list) = std::env::var("LANGUAGE") {
        let tags: Vec<String> = list.split(':').map(|s| s.to_string()).filter(|s| !s.is_empty()).collect();
        if !tags.is_empty() {
            return tags;
        }
    }
    std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .or_else(|_| std::env::var("LANG"))
        .map(|s| vec![s])
        .unwrap_or_default()
}

#[cfg(target_os = "macos")]
fn apple_languages() -> Option<Vec<String>> {
    let out = std::process::Command::new("defaults")
        .args(["read", "-g", "AppleLanguages"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let tags: Vec<String> = text
        .split('"')
        .filter(|s| s.contains('-') || s.contains('_'))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    (!tags.is_empty()).then_some(tags)
}

fn en(key: Key) -> &'static str {
    match key {
        Key::File => "File",
        Key::NewFromClipboard => "New from Clipboard",
        Key::New => "New",
        Key::Save => "Save",
        Key::SaveAs => "Save As",
        Key::Export => "Export",
        Key::CopyFlattened => "Copy Flattened",
        Key::Close => "Close",
        Key::Quit => "Quit",
        Key::Edit => "Edit",
        Key::Undo => "Undo",
        Key::Redo => "Redo",
        Key::Cut => "Cut",
        Key::Copy => "Copy",
        Key::Paste => "Paste",
        Key::Duplicate => "Duplicate",
        Key::Delete => "Delete",
        Key::SelectAll => "Select All",
        Key::View => "View",
        Key::ZoomIn => "Zoom In",
        Key::ZoomOut => "Zoom Out",
        Key::ZoomFit => "Zoom to Fit",
        Key::ActualSize => "Actual Size",
        Key::Image => "Image",
        Key::Crop => "Crop",
        Key::ResizeCanvas => "Resize Canvas",
        Key::FlipH => "Flip Horizontal",
        Key::FlipV => "Flip Vertical",
        Key::Rotate => "Rotate",
        Key::Tools => "Tools",
        Key::AlignLeft => "Align Left",
        Key::AlignCenter => "Align Center",
        Key::AlignRight => "Align Right",
        Key::Distribute => "Distribute",
        Key::BringFront => "Bring to Front",
        Key::SendBack => "Send to Back",
        Key::Group => "Group",
        Key::Ungroup => "Ungroup",
        Key::Lock => "Lock",
        Key::Window => "Window",
        Key::Preferences => "Preferences",
        Key::Help => "Help",
        Key::About => "About Snapo",
        Key::Shot => "Shot",
        Key::Video => "Video",
        Key::ShotModeTip => "Screenshot mode",
        Key::RecordTip => "Record the screen",
        Key::Cursor => "Cursor",
        Key::CursorTip => "Include the pointer in the picture.",
        Key::ModeRegion => "Region",
        Key::ModeScroll => "Scrolling",
        Key::ModeFull => "Full screen screenshot",
        Key::ModeFixed => "Fixed size",
        Key::ModeFullShort => "Full",
        Key::ModeScrollShort => "Scroll",
        Key::ModeFixedShort => "Fixed",
        Key::CaptureRegion => "Region capture",
        Key::CaptureWindow => "Window capture",
        Key::CaptureScroll => "Scrolling capture",
        Key::RecordRegion => "Region recording",
        Key::ScreenshotList => "Screenshot List",
        Key::ScreenshotsEmpty => "Your screenshots will appear here",
        Key::MoveToTrash => "Move to Trash",
        Key::Settings => "Settings",
        Key::Shortcuts => "Shortcuts",
        Key::Theme => "Theme",
        Key::AccentColor => "Accent",
        Key::Magnifier => "Magnifier",
        Key::MagnifierHint => "Show it beside the crosshair while capturing",
        Key::SavePath => "Save location",
        Key::SavePathHint => "Screenshots are stored in this folder",
        Key::SavePathDefault => "Default",
        Key::Autostart => "Launch at login",
        Key::AutostartHint => "Open Snapo when you log in",
        Key::AutostartFailed => "Could not change launch at login.",
        Key::MoveRecordsTitle => "Move existing records?",
        Key::MoveRecordsYes => "Move",
        Key::MoveRecordsNo => "Don't move",
        Key::MovingRecords => "Moving records",
        Key::Version => "Version",
        Key::Change => "Change",
        Key::PressKeys => "Press keys",
        Key::ShortcutHint => "Click Change, then press a shortcut or tap Shift, Alt, Ctrl or Cmd twice. Esc cancels.",
        Key::ThemeSystem => "System",
        Key::ThemeDark => "Dark",
        Key::ThemeLight => "Light",
        Key::Appearance => "Appearance",
        Key::AboutTab => "About",
        Key::ResetDefaults => "Reset to defaults",
        Key::GlobalActive => "Global screenshot shortcut is active",
        Key::GlobalUnavailable => "Global shortcut unavailable. Another app may be using it.",
        Key::GroupGeneral => "General",
        Key::GroupEdit => "Edit",
        Key::GroupView => "View",
        Key::GroupTools => "Tools",
        Key::Platform => "Platform",
        Key::BuiltWith => "Built with",
        Key::License => "License",
    }
}

fn zh(key: Key) -> &'static str {
    match key {
        Key::File => "文件",
        Key::NewFromClipboard => "从剪贴板新建",
        Key::New => "新建",
        Key::Save => "保存",
        Key::SaveAs => "另存为",
        Key::Export => "导出",
        Key::CopyFlattened => "复制整图",
        Key::Close => "关闭",
        Key::Quit => "退出",
        Key::Edit => "编辑",
        Key::Undo => "撤销",
        Key::Redo => "重做",
        Key::Cut => "剪切",
        Key::Copy => "复制",
        Key::Paste => "粘贴",
        Key::Duplicate => "制作副本",
        Key::Delete => "删除",
        Key::SelectAll => "全选",
        Key::View => "视图",
        Key::ZoomIn => "放大",
        Key::ZoomOut => "缩小",
        Key::ZoomFit => "适合窗口",
        Key::ActualSize => "实际大小",
        Key::Image => "图像",
        Key::Crop => "裁剪",
        Key::ResizeCanvas => "调整画布",
        Key::FlipH => "水平翻转",
        Key::FlipV => "垂直翻转",
        Key::Rotate => "旋转",
        Key::Tools => "工具",
        Key::AlignLeft => "左对齐",
        Key::AlignCenter => "居中对齐",
        Key::AlignRight => "右对齐",
        Key::Distribute => "分布",
        Key::BringFront => "置于顶层",
        Key::SendBack => "置于底层",
        Key::Group => "编组",
        Key::Ungroup => "取消编组",
        Key::Lock => "锁定",
        Key::Window => "窗口",
        Key::Preferences => "偏好设置",
        Key::Help => "帮助",
        Key::About => "关于 Snapo",
        Key::Shot => "截屏",
        Key::Video => "录屏",
        Key::ShotModeTip => "切换默认截屏模式",
        Key::RecordTip => "录制屏幕",
        Key::Cursor => "鼠标",
        Key::CursorTip => "截图时带上鼠标指针。",
        Key::ModeRegion => "区域",
        Key::ModeScroll => "滚动",
        Key::ModeFull => "全屏截屏",
        Key::ModeFixed => "固定尺寸",
        Key::ModeFullShort => "全屏",
        Key::ModeScrollShort => "滚动",
        Key::ModeFixedShort => "固定",
        Key::CaptureRegion => "区域截屏",
        Key::CaptureWindow => "窗口截屏",
        Key::CaptureScroll => "滚动截屏",
        Key::RecordRegion => "区域录屏",
        Key::ScreenshotList => "截图列表",
        Key::ScreenshotsEmpty => "截图会显示在这里",
        Key::MoveToTrash => "移入回收站",
        Key::Settings => "设置",
        Key::Shortcuts => "快捷键",
        Key::Theme => "主题",
        Key::AccentColor => "主题颜色",
        Key::Magnifier => "放大镜",
        Key::MagnifierHint => "截图时在十字准星旁边显示",
        Key::SavePath => "保存路径",
        Key::SavePathHint => "截图会保存到这个文件夹",
        Key::SavePathDefault => "默认",
        Key::Autostart => "开机启动",
        Key::AutostartHint => "登录系统后自动启动 Snapo",
        Key::AutostartFailed => "无法更改开机启动。",
        Key::MoveRecordsTitle => "移动原有记录？",
        Key::MoveRecordsYes => "移动",
        Key::MoveRecordsNo => "不移动",
        Key::MovingRecords => "正在移动记录",
        Key::Version => "版本",
        Key::Change => "更改",
        Key::PressKeys => "请按键",
        Key::ShortcutHint => "点击「更改」后按下组合键，或连按两次 Shift、Alt、Ctrl/Cmd。Esc 取消。",
        Key::ThemeSystem => "跟随系统",
        Key::ThemeDark => "深色",
        Key::ThemeLight => "浅色",
        Key::Appearance => "外观",
        Key::AboutTab => "关于",
        Key::ResetDefaults => "恢复默认",
        Key::GlobalActive => "全局截屏快捷键已生效",
        Key::GlobalUnavailable => "全局快捷键不可用，可能被其他应用占用",
        Key::GroupGeneral => "通用",
        Key::GroupEdit => "编辑",
        Key::GroupView => "视图",
        Key::GroupTools => "工具",
        Key::Platform => "平台",
        Key::BuiltWith => "技术栈",
        Key::License => "许可证",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: [Key; 98] = [
        Key::File,
        Key::NewFromClipboard,
        Key::New,
        Key::Save,
        Key::SaveAs,
        Key::Export,
        Key::CopyFlattened,
        Key::Close,
        Key::Quit,
        Key::Edit,
        Key::Undo,
        Key::Redo,
        Key::Cut,
        Key::Copy,
        Key::Paste,
        Key::Duplicate,
        Key::Delete,
        Key::SelectAll,
        Key::View,
        Key::ZoomIn,
        Key::ZoomOut,
        Key::ZoomFit,
        Key::ActualSize,
        Key::Image,
        Key::Crop,
        Key::ResizeCanvas,
        Key::FlipH,
        Key::FlipV,
        Key::Rotate,
        Key::Tools,
        Key::AlignLeft,
        Key::AlignCenter,
        Key::AlignRight,
        Key::Distribute,
        Key::BringFront,
        Key::SendBack,
        Key::Group,
        Key::Ungroup,
        Key::Lock,
        Key::Window,
        Key::Preferences,
        Key::Help,
        Key::About,
        Key::Shot,
        Key::Video,
        Key::ShotModeTip,
        Key::RecordTip,
        Key::Cursor,
        Key::CursorTip,
        Key::ModeRegion,
        Key::ModeScroll,
        Key::ModeFull,
        Key::ModeFixed,
        Key::ModeFullShort,
        Key::ModeScrollShort,
        Key::ModeFixedShort,
        Key::CaptureRegion,
        Key::CaptureWindow,
        Key::CaptureScroll,
        Key::RecordRegion,
        Key::ScreenshotList,
        Key::ScreenshotsEmpty,
        Key::MoveToTrash,
        Key::Settings,
        Key::Shortcuts,
        Key::Theme,
        Key::AccentColor,
        Key::Magnifier,
        Key::MagnifierHint,
        Key::SavePath,
        Key::SavePathHint,
        Key::SavePathDefault,
        Key::Autostart,
        Key::AutostartHint,
        Key::AutostartFailed,
        Key::MoveRecordsTitle,
        Key::MoveRecordsYes,
        Key::MoveRecordsNo,
        Key::MovingRecords,
        Key::Version,
        Key::Change,
        Key::PressKeys,
        Key::ShortcutHint,
        Key::ThemeSystem,
        Key::ThemeDark,
        Key::ThemeLight,
        Key::Appearance,
        Key::AboutTab,
        Key::ResetDefaults,
        Key::GlobalActive,
        Key::GlobalUnavailable,
        Key::GroupGeneral,
        Key::GroupEdit,
        Key::GroupView,
        Key::GroupTools,
        Key::Platform,
        Key::BuiltWith,
        Key::License,
    ];

    fn is_han(ch: char) -> bool {
        matches!(ch as u32, 0x3400..=0x9FFF | 0xF900..=0xFAFF)
    }

    #[test]
    fn the_toolbar_camera_names_region_and_scrolling() {
        assert_eq!(shot_button_label(ShotMode::Region), "Region");
        assert_eq!(shot_button_label(ShotMode::Window), "Window");
        assert_eq!(shot_button_label(ShotMode::Scrolling), "Scroll");
        assert_ne!(shot_button_label(ShotMode::Region), shot_button_label(ShotMode::Scrolling));
        assert_eq!(shot_hover_label(ShotMode::Region), "Region capture");
        assert_eq!(shot_hover_label(ShotMode::Window), "Window capture");
        assert_eq!(shot_hover_label(ShotMode::Scrolling), "Scrolling capture");
        assert_eq!(text(Lang::Zh, Key::CaptureWindow), "窗口截屏");
        assert_eq!(text(Lang::Zh, Key::ModeScrollShort), "滚动");
        assert_eq!(text(Lang::Zh, Key::CaptureScroll), "滚动截屏");
        assert_eq!(text(Lang::Zh, Key::CaptureRegion), "区域截屏");
    }

    #[test]
    fn english_is_chosen_when_it_is_listed_first() {
        assert_eq!(lang_from_tags(["en-CN", "zh-Hans-CN"]), Lang::En);
        assert_eq!(lang_from_tags(["zh-Hans-CN", "en-CN"]), Lang::Zh);
        assert_eq!(lang_from_tags(["fr-FR"]), Lang::En);
        assert_eq!(lang_from_tags(["C.UTF-8"]), Lang::En);
    }

    #[test]
    fn the_english_catalog_has_no_han_characters() {
        assert_eq!(lang(), Lang::En);
        for key in KEYS {
            let line = text(Lang::En, key);
            assert!(line.chars().all(|ch| !is_han(ch)), "{key:?} is {line}");
            assert!(!text(Lang::Zh, key).is_empty());
        }
    }
}
