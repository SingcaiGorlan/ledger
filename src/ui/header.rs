//! 顶部：lazygit 风格的标签栏（整条带底色，选中项反白）
use crate::app::{App, TABS};
use crate::ui::{dwidth, theme};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let w = area.width as usize;
    let bar = Style::default().fg(theme::FG).bg(theme::PANEL);
    let mut spans: Vec<Span> = Vec::new();
    let mut used = 0usize;

    spans.push(Span::styled(" ", bar));
    used += 1;

    for (i, t) in TABS.iter().enumerate() {
        // 活跃：绿色实心块；非活跃：暗色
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
                    .bg(theme::GREEN)
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            spans.push(Span::styled(label, bar.fg(theme::DIM)));
        }
    }

    // 右侧：里程碑进度
    let right = milestone_text(app);
    let rw = dwidth(&right);
    if w > used + rw {
        spans.push(Span::styled(" ".repeat(w - used - rw), bar));
        spans.push(Span::styled(right, bar.fg(theme::YELLOW)));
    } else if w > used {
        spans.push(Span::styled(" ".repeat(w - used), bar));
    }

    f.render_widget(Paragraph::new(Line::from(spans)).style(bar), area);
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
    format!(
        " {} {}{} {}% ({}/{}) ",
        m.id,
        "█".repeat(full),
        "░".repeat(10 - full),
        pct,
        done,
        total
    )
}
