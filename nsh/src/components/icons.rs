//! The app's icon vocabulary on top of `nsh-icon`: one place that says which
//! Lucide glyph stands for what, so a screen never reaches for a loose SVG.

pub use nsh_icon::Icon;
pub use nsh_icon_lucide::Lucide;

// The icons an account or category can store by name, and the sections':
// the ones listed here are the only ones a bundle carries.
nsh_icon::icon_set!(
    pub AppIcons,
    [
        Lucide::Wallet,
        Lucide::Tag,
        Lucide::Receipt,
        Lucide::CreditCard,
        Lucide::CalendarDays,
        Lucide::ChartColumn,
        Lucide::ChartPie,
        Lucide::Settings,
        Lucide::Database,
        Lucide::Bell,
        Lucide::Clock,
        Lucide::TrendingUp,
        Lucide::NotebookPen,
        Lucide::Bot,
        Lucide::Cloud,
        Lucide::Cpu,
        Lucide::Gamepad2,
        Lucide::Globe,
        Lucide::KeyRound,
        Lucide::Lock,
        Lucide::Mail,
        Lucide::Mic,
        Lucide::Monitor,
        Lucide::Smartphone,
        Lucide::Shield,
        Lucide::Star,
        Lucide::Sun,
        Lucide::Upload,
        Lucide::Webhook,
        Lucide::SlidersHorizontal,
        Lucide::Sparkles,
        Lucide::Hash,
        Lucide::Play,
        Lucide::Pause,
        Lucide::Download,
        Lucide::Server,
        Lucide::Info,
        Lucide::House,
        Lucide::Repeat,
        Lucide::ArrowLeftRight,
        Lucide::HandCoins,
        Lucide::Eye,
        Lucide::EyeOff,
        Lucide::Funnel,
        Lucide::LogOut,
        Lucide::Palette,
        Lucide::Send,
        Lucide::LayoutGrid,
        Lucide::SquareDashed
    ]
);

/// Three letters for a month number, as the pickers show them.
pub fn month_short(month: u32) -> &'static str {
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        _ => "Dec",
    }
}
