//! 顶部：tab 栏（yazi 风格的 header bar）
use crate::app::{App, TABS};
use crate::ui::theme;
use crate::ui::dwidth;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let w = area.width as usize;
    let mut spans: Vec<Span> = Vec::new();
    let mut used = 0usize;

    spans.push(Span::styled(" ", theme::base()));
    used += 1;

    for (i, t) in TABS.iter().enumerate() {
        let label = format!(" {} {} ", i + 1, t);
        let lw = dwidth(&label);
        if used + lw > w {
            break;
        }
        used += lw;
        if i == app.tab {
            spans.push(Span::styled(
                label,
                Style::default()
                    .fg(theme::BG)
                    .bg(theme::BLUE)
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            spans.push(Span::styled(label, theme::dim()));
        }
    }

    // 右侧：里程碑进度
    let right = milestone_text(app);
    let rw = dwidth(&right);
    if w > used + rw {
        spans.push(Span::styled(" ".repeat(w - used - rw), theme::base()));
        spans.push(Span::styled(right, theme::dim()));
    }

    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn milestone_text(app: &App) -> String {
    let Some(m) = app.ledger.milestones.first() else {
        return String::new();
    };
    let reqs: Vec<_> = app
        .ledger
        .requirements
        .iter()
        .filter(|r| r.milestone == m.id)
        .collect();
    let total = reqs.len();
    let done = reqs.iter().filter(|r| r.state == "已完成").count();
    let pct = if total > 0 { done * 100 / total } else { 0 };
    let full = pct / 10;
    let bar = format!("{}{}", "█".repeat(full), "░".repeat(10 - full));
    format!(" {} {} {}% ({}/{}) ", m.id, bar, pct, done, total)
}
