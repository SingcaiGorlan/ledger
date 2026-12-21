//! 主题：Gruvbox Dark（lazygit 默认配色）
use ratatui::style::{Color, Modifier, Style};

pub const BG: Color = Color::Rgb(29, 32, 33); // #1d2021
pub const PANEL: Color = Color::Rgb(40, 40, 40); // #282828
pub const FG: Color = Color::Rgb(235, 219, 178); // #ebdbb2
pub const DIM: Color = Color::Rgb(146, 131, 116); // #928374
pub const BLUE: Color = Color::Rgb(131, 165, 152); // #83a598
pub const GREEN: Color = Color::Rgb(184, 187, 38); // #b8bb26
pub const YELLOW: Color = Color::Rgb(250, 189, 47); // #fabd2f
pub const RED: Color = Color::Rgb(251, 73, 52); // #fb4934
pub const AQUA: Color = Color::Rgb(142, 192, 124); // #8ec07c
pub const PURPLE: Color = Color::Rgb(211, 134, 155); // #d3869b
pub const ORANGE: Color = Color::Rgb(254, 128, 25); // #fe8019
pub const SURFACE: Color = Color::Rgb(60, 56, 54); // #3c3836
pub const BORDER: Color = Color::Rgb(80, 73, 69); // #504945

pub fn base() -> Style {
    Style::default().fg(FG).bg(BG)
}

pub fn dim() -> Style {
    Style::default().fg(DIM).bg(BG)
}

pub fn accent() -> Style {
    Style::default().fg(GREEN).bg(BG).add_modifier(Modifier::BOLD)
}

/// 选中行：整行反白（lazygit 风格）
pub fn selected() -> Style {
    Style::default()
        .fg(BG)
        .bg(GREEN)
        .add_modifier(Modifier::BOLD)
}

pub fn state_color(s: &str) -> Color {
    match s {
        "可用" | "完成" | "已完成" => GREEN,
        "进行中" => YELLOW,
        "废弃" | "已取消" | "阻塞" => RED,
        _ => DIM,
    }
}

pub fn state_style(s: &str) -> Style {
    Style::default().fg(state_color(s)).bg(BG)
}

pub fn border() -> Style {
    Style::default().fg(BORDER).bg(BG)
}

/// 面板标题
pub fn panel_title() -> Style {
    Style::default()
        .fg(AQUA)
        .bg(BG)
        .add_modifier(Modifier::BOLD)
}
