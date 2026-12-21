//! Menu and capture copy. The editor is English. A Chinese catalog is used
//! only when Chinese is the system language ahead of English.

use std::sync::OnceLock;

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
    ShotMenu,
    RecordMenu,
    ShotModeTip,
    RecordTip,
    ModeRegion,
    ModeScroll,
    ModeFull,
    ModeFixed,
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

pub fn text(lang: Lang, key: Key) -> &'static str {
    match lang {
        Lang::En => en(key),
        Lang::Zh => zh(key),
    }
}

pub fn shot_mode(selection: u8) -> &'static str {
    let key = match selection {
        2 => Key::ModeFull,
        3 => Key::ModeScroll,
        4 => Key::ModeFixed,
        _ => Key::ModeRegion,
    };
    t(key)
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
        Key::ShotMenu => "Screenshot",
        Key::RecordMenu => "Recording",
        Key::ShotModeTip => "Screenshot mode",
        Key::RecordTip => "Record the screen",
        Key::ModeRegion => "Region",
        Key::ModeScroll => "Scrolling",
        Key::ModeFull => "Full screen screenshot",
        Key::ModeFixed => "Fixed size",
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
        Key::Version => "Version",
        Key::Change => "Change",
        Key::PressKeys => "Press keys",
        Key::ShortcutHint => "Click Change, then press a shortcut. Esc cancels.",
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
        Key::ShotMenu => "截屏",
        Key::RecordMenu => "录屏",
        Key::ShotModeTip => "切换默认截屏模式",
        Key::RecordTip => "录制屏幕",
        Key::ModeRegion => "区域",
        Key::ModeScroll => "滚动",
        Key::ModeFull => "全屏截屏",
        Key::ModeFixed => "固定尺寸",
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
        Key::Version => "版本",
        Key::Change => "更改",
        Key::PressKeys => "请按键",
        Key::ShortcutHint => "点击「更改」后按下新的快捷键，Esc 取消。",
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

    const KEYS: [Key; 81] = [
        Key::File,
        Key::NewFromClipboard,
        Key::New,
        Key::Save,
        Key::SaveAs,
        Key::Export,
        Key::CopyFlattened,
        Key::Close,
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
        Key::ShotMenu,
        Key::RecordMenu,
        Key::ShotModeTip,
        Key::RecordTip,
        Key::ModeRegion,
        Key::ModeScroll,
        Key::ModeFull,
        Key::ModeFixed,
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
