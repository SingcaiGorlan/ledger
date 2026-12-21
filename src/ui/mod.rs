//! 渲染层：顶部 tab 栏 / 主区（列表 + 预览）/ 底部状态栏
pub mod body;
pub mod footer;
pub mod header;
pub mod image;
pub mod list;
pub mod popup;
pub mod preview;
pub mod theme;
pub mod vimview;

use crate::app::App;
use ratatui::layout::{Constraint, Layout};
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

pub fn draw(f: &mut Frame, app: &App) {
    let area = f.area();
    if let Some(ed) = &app.editor {
        f.render_widget(ratatui::widgets::Block::new().style(theme::base()), area);
        vimview::render(f, area, ed);
        return;
    }
    f.render_widget(
        ratatui::widgets::Block::new().style(theme::base()),
        area,
    );

    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .split(area);

    header::render(f, chunks[0], app);
    body::render(f, chunks[1], app);
    footer::render(f, chunks[2], chunks[3], app);
    popup::render(f, area, app);
}

/// 计算显示宽度
pub fn dwidth(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// 截断到显示宽度 w（超出加 …）
pub fn truncate(s: &str, w: usize) -> String {
    if dwidth(s) <= w {
        return s.to_string();
    }
    let mut out = String::new();
    let mut used = 0;
    for ch in s.chars() {
        let cw = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
        if used + cw + 1 > w {
            break;
        }
        out.push(ch);
        used += cw;
    }
    out.push('…');
    out
}

/// 截断后右侧补空格到恰好 w
pub fn pad_trunc(s: &str, w: usize) -> String {
    let t = truncate(s, w);
    let d = dwidth(&t);
    format!("{}{}", t, " ".repeat(w.saturating_sub(d)))
}
