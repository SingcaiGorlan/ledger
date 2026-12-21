//! 主题：Catppuccin Mocha（yazi 默认配色风格）
use ratatui::style::{Color, Modifier, Style};

pub const BG: Color = Color::Rgb(30, 30, 46);
pub const FG: Color = Color::Rgb(205, 214, 244);
pub const DIM: Color = Color::Rgb(108, 112, 134);
pub const BLUE: Color = Color::Rgb(137, 180, 250);
pub const GREEN: Color = Color::Rgb(166, 227, 161);
pub const YELLOW: Color = Color::Rgb(249, 226, 175);
pub const RED: Color = Color::Rgb(243, 139, 168);
pub const TEAL: Color = Color::Rgb(148, 226, 213);
pub const MAUVE: Color = Color::Rgb(203, 166, 247);
pub const SURFACE: Color = Color::Rgb(49, 50, 68);

pub fn base() -> Style {
    Style::default().fg(FG).bg(BG)
}

pub fn dim() -> Style {
    Style::default().fg(DIM).bg(BG)
}

pub fn accent() -> Style {
    Style::default().fg(BLUE).bg(BG).add_modifier(Modifier::BOLD)
}

pub fn selected() -> Style {
    Style::default().fg(BG).bg(BLUE).add_modifier(Modifier::BOLD)
}

pub fn state_color(s: &str) -> Color {
    match s {
        "可用" | "完成" | "已完成" => GREEN,
        "进行中" => YELLOW,
        "废弃" | "已取消" | "阻塞" => RED,
        _ => DIM, // 草稿 / 待办
    }
}

pub fn state_style(s: &str) -> Style {
    Style::default().fg(state_color(s)).bg(BG)
}

pub fn border() -> Style {
    Style::default().fg(SURFACE).bg(BG)
}
