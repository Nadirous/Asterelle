//! Icônes (Lucide, trait 1,5) et polices embarquées dans le binaire.

use std::borrow::Cow;

use anyhow::Result;
use gpui::{App, AssetSource, SharedString};

macro_rules! embed {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../assets/", $name)) as &[u8])),*]
    };
}

const FILES: &[(&str, &[u8])] = embed![
    "icons/book-heart.svg",
    "icons/layout-grid.svg",
    "icons/folder-open.svg",
    "icons/download.svg",
    "icons/upload.svg",
    "icons/refresh-cw.svg",
    "icons/archive.svg",
    "icons/music.svg",
    "icons/circle-alert.svg",
    "icons/shield-check.svg",
    "icons/key-round.svg",
    "icons/keyboard.svg",
    "icons/palette.svg",
    "icons/inbox.svg",
    "icons/file-plus.svg",
    "icons/folder-input.svg",
    "icons/hard-drive.svg",
    "icons/history.svg",
    "icons/lightbulb.svg",
    "icons/gamepad-2.svg",
    "icons/graduation-cap.svg",
    "icons/brush.svg",
    "icons/clapperboard.svg",
    "icons/wallet.svg",
    "icons/briefcase.svg",
    "icons/bot.svg",
    "icons/terminal.svg",
    "icons/send.svg",
    "icons/square.svg",
    "icons/target.svg",
    "icons/globe.svg",
    "icons/brain.svg",
    "icons/share-2.svg",
    "icons/arrow-left.svg",
    "icons/info.svg",
    "icons/external-link.svg",
    "icons/rotate-ccw.svg",
    "icons/sliders-horizontal.svg",
    "icons/smile.svg",
    "icons/chevron-down.svg",
    "icons/chevron-up.svg",
    "icons/log-out.svg",
    "icons/hammer.svg",
    "icons/square-check-big.svg",
    "icons/archive-restore.svg",
    "icons/arrow-up-right.svg",
    "icons/book-open.svg",
    "icons/calendar-days.svg",
    "icons/check.svg",
    "icons/chevron-left.svg",
    "icons/chevron-right.svg",
    "icons/circle-check.svg",
    "icons/clock.svg",
    "icons/command.svg",
    "icons/copy.svg",
    "icons/corner-down-left.svg",
    "icons/ellipsis.svg",
    "icons/eye.svg",
    "icons/file-text.svg",
    "icons/folder.svg",
    "icons/git-compare-arrows.svg",
    "icons/house.svg",
    "icons/link-2.svg",
    "icons/list-checks.svg",
    "icons/messages-square.svg",
    "icons/moon.svg",
    "icons/network.svg",
    "icons/notebook-pen.svg",
    "icons/orbit.svg",
    "icons/panels-top-left.svg",
    "icons/pause.svg",
    "icons/pencil.svg",
    "icons/play.svg",
    "icons/plus.svg",
    "icons/search.svg",
    "icons/settings-2.svg",
    "icons/sun.svg",
    "icons/trash-2.svg",
    "icons/users-round.svg",
    "icons/x.svg",
];

/// Police des titres posés sur les miniatures du kit de sortie.
pub const TITLE_FONT: &[u8] = include_bytes!("../assets/fonts/Manrope-SemiBold.ttf");

const FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/Manrope-Regular.ttf"),
    include_bytes!("../assets/fonts/Manrope-Medium.ttf"),
    TITLE_FONT,
    include_bytes!("../assets/fonts/Fraunces-Regular.ttf"),
    include_bytes!("../assets/fonts/Fraunces-Italic.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf"),
];

/// Source d’assets embarquée : aucune lecture disque pour l’interface.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(FILES.iter().find(|(p, _)| *p == path).map(|(_, b)| Cow::Borrowed(*b)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(FILES.iter().filter(|(p, _)| p.starts_with(path)).map(|(p, _)| SharedString::from(*p)).collect())
    }
}

/// Charge les trois familles dans le système de texte.
pub fn load_fonts(cx: &App) -> Result<()> {
    cx.text_system().add_fonts(FONTS.iter().map(|f| Cow::Borrowed(*f)).collect())
}

/// Les icônes disponibles, nommées comme les fichiers Lucide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    ArrowUpRight,
    BookOpen,
    Calendar,
    Check,
    ChevronLeft,
    ChevronRight,
    CircleCheck,
    Clock,
    Command,
    Copy,
    Enter,
    Ellipsis,
    Eye,
    File,
    Folder,
    Compare,
    House,
    Link,
    ListChecks,
    Messages,
    Moon,
    Network,
    NotebookPen,
    Orbit,
    Panels,
    Pause,
    Pencil,
    Play,
    Plus,
    Minus,
    Search,
    Settings,
    Sun,
    Trash,
    Users,
    X,
    Journal,
    Spaces,
    FolderOpen,
    Download,
    Upload,
    RefreshCw,
    Archive,
    Music,
    Alert,
    ShieldCheck,
    KeyRound,
    Keyboard,
    Palette,
    Inbox,
    FilePlus,
    FolderInput,
    HardDrive,
    History,
    Lightbulb,
    Gamepad,
    GraduationCap,
    Brush,
    Clapperboard,
    Wallet,
    Briefcase,
    Bot,
    Terminal,
    Send,
    Stop,
    Globe,
    Brain,
    Share,
    ArrowLeft,
    Info,
    ExternalLink,
    RotateCcw,
    SlidersHorizontal,
    Smile,
    ChevronDown,
    ChevronUp,
    LogOut,
    Hammer,
    Square,
    Target,
    SquareCheck,
    ArchiveRestore,
}

impl Icon {
    pub fn path(self) -> &'static str {
        match self {
            Icon::ArrowUpRight => "icons/arrow-up-right.svg",
            Icon::BookOpen => "icons/book-open.svg",
            Icon::Calendar => "icons/calendar-days.svg",
            Icon::Check => "icons/check.svg",
            Icon::ChevronLeft => "icons/chevron-left.svg",
            Icon::ChevronRight => "icons/chevron-right.svg",
            Icon::CircleCheck => "icons/circle-check.svg",
            Icon::Clock => "icons/clock.svg",
            Icon::Command => "icons/command.svg",
            Icon::Copy => "icons/copy.svg",
            Icon::Enter => "icons/corner-down-left.svg",
            Icon::Ellipsis => "icons/ellipsis.svg",
            Icon::Eye => "icons/eye.svg",
            Icon::File => "icons/file-text.svg",
            Icon::Folder => "icons/folder.svg",
            Icon::Compare => "icons/git-compare-arrows.svg",
            Icon::House => "icons/house.svg",
            Icon::Link => "icons/link-2.svg",
            Icon::ListChecks => "icons/list-checks.svg",
            Icon::Messages => "icons/messages-square.svg",
            Icon::Moon => "icons/moon.svg",
            Icon::Network => "icons/network.svg",
            Icon::NotebookPen => "icons/notebook-pen.svg",
            Icon::Orbit => "icons/orbit.svg",
            Icon::Panels => "icons/panels-top-left.svg",
            Icon::Pause => "icons/pause.svg",
            Icon::Pencil => "icons/pencil.svg",
            Icon::Play => "icons/play.svg",
            Icon::Plus => "icons/plus.svg",
            Icon::Minus => "icons/minus.svg",
            Icon::Search => "icons/search.svg",
            Icon::Settings => "icons/settings-2.svg",
            Icon::Sun => "icons/sun.svg",
            Icon::Trash => "icons/trash-2.svg",
            Icon::Users => "icons/users-round.svg",
            Icon::X => "icons/x.svg",
            Icon::Journal => "icons/book-heart.svg",
            Icon::Spaces => "icons/layout-grid.svg",
            Icon::FolderOpen => "icons/folder-open.svg",
            Icon::Download => "icons/download.svg",
            Icon::Upload => "icons/upload.svg",
            Icon::RefreshCw => "icons/refresh-cw.svg",
            Icon::Archive => "icons/archive.svg",
            Icon::Music => "icons/music.svg",
            Icon::Alert => "icons/circle-alert.svg",
            Icon::ShieldCheck => "icons/shield-check.svg",
            Icon::KeyRound => "icons/key-round.svg",
            Icon::Keyboard => "icons/keyboard.svg",
            Icon::Palette => "icons/palette.svg",
            Icon::Inbox => "icons/inbox.svg",
            Icon::FilePlus => "icons/file-plus.svg",
            Icon::FolderInput => "icons/folder-input.svg",
            Icon::HardDrive => "icons/hard-drive.svg",
            Icon::History => "icons/history.svg",
            Icon::Lightbulb => "icons/lightbulb.svg",
            Icon::Gamepad => "icons/gamepad-2.svg",
            Icon::GraduationCap => "icons/graduation-cap.svg",
            Icon::Brush => "icons/brush.svg",
            Icon::Clapperboard => "icons/clapperboard.svg",
            Icon::Wallet => "icons/wallet.svg",
            Icon::Briefcase => "icons/briefcase.svg",
            Icon::Bot => "icons/bot.svg",
            Icon::Terminal => "icons/terminal.svg",
            Icon::Send => "icons/send.svg",
            Icon::Stop => "icons/square.svg",
            Icon::Globe => "icons/globe.svg",
            Icon::Brain => "icons/brain.svg",
            Icon::Share => "icons/share-2.svg",
            Icon::ArrowLeft => "icons/arrow-left.svg",
            Icon::Info => "icons/info.svg",
            Icon::ExternalLink => "icons/external-link.svg",
            Icon::RotateCcw => "icons/rotate-ccw.svg",
            Icon::SlidersHorizontal => "icons/sliders-horizontal.svg",
            Icon::Smile => "icons/smile.svg",
            Icon::ChevronDown => "icons/chevron-down.svg",
            Icon::ChevronUp => "icons/chevron-up.svg",
            Icon::LogOut => "icons/log-out.svg",
            Icon::Hammer => "icons/hammer.svg",
            Icon::Square => "icons/square.svg",
            Icon::Target => "icons/target.svg",
            Icon::SquareCheck => "icons/square-check-big.svg",
            Icon::ArchiveRestore => "icons/archive-restore.svg",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_embedded_with_a_thin_stroke() {
        for (path, bytes) in FILES {
            let svg = std::str::from_utf8(bytes).expect("svg utf-8");
            assert!(svg.contains("stroke-width=\"1.5\""), "{path}");
        }
        assert!(Assets.load(Icon::Search.path()).unwrap().is_some());
    }
}
