use gpui::{Rgba, Styled, Svg, px, svg};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Record,
    Play,
    Stop,
    Replay,
    Display,
    Region,
    Cursor,
    Mic,
    VolumeUp,
    VolumeOff,
    Tune,
    Bookmarks,
    Terminal,
    Refresh,
    Copy,
    Videocam,
    Folder,
    Delete,
    Add,
    Check,
    Close,
    LightMode,
    DarkMode,
    Palette,
}

impl Icon {
    pub const fn bytes(self) -> &'static [u8] {
        match self {
            Self::Record => include_bytes!("../assets/icons/record.svg"),
            Self::Play => include_bytes!("../assets/icons/play_arrow.svg"),
            Self::Stop => include_bytes!("../assets/icons/stop.svg"),
            Self::Replay => include_bytes!("../assets/icons/replay.svg"),
            Self::Display => include_bytes!("../assets/icons/display.svg"),
            Self::Region => include_bytes!("../assets/icons/region.svg"),
            Self::Cursor => include_bytes!("../assets/icons/cursor.svg"),
            Self::Mic => include_bytes!("../assets/icons/mic.svg"),
            Self::VolumeUp => include_bytes!("../assets/icons/volume_up.svg"),
            Self::VolumeOff => include_bytes!("../assets/icons/volume_off.svg"),
            Self::Tune => include_bytes!("../assets/icons/tune.svg"),
            Self::Bookmarks => include_bytes!("../assets/icons/bookmarks.svg"),
            Self::Terminal => include_bytes!("../assets/icons/terminal.svg"),
            Self::Refresh => include_bytes!("../assets/icons/refresh.svg"),
            Self::Copy => include_bytes!("../assets/icons/copy.svg"),
            Self::Videocam => include_bytes!("../assets/icons/videocam.svg"),
            Self::Folder => include_bytes!("../assets/icons/folder.svg"),
            Self::Delete => include_bytes!("../assets/icons/delete.svg"),
            Self::Add => include_bytes!("../assets/icons/add.svg"),
            Self::Check => include_bytes!("../assets/icons/check.svg"),
            Self::Close => include_bytes!("../assets/icons/close.svg"),
            Self::LightMode => include_bytes!("../assets/icons/light_mode.svg"),
            Self::DarkMode => include_bytes!("../assets/icons/dark_mode.svg"),
            Self::Palette => include_bytes!("../assets/icons/palette.svg"),
        }
    }

    pub fn render(self, size_px: f32, color: Rgba) -> Svg {
        svg()
            .size(px(size_px))
            .data(self.bytes())
            .text_color(color)
    }
}
