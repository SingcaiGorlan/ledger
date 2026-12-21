//! 主区：概览页 / 列表+预览双栏
use crate::app::{App, TABS};
use crate::ui::{list, preview, theme, truncate};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph};
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    if app.tab == 0 {
        overview(f, area, app);
        return;
    }
    let cols = Layout::horizontal([Constraint::Percentage(58), Constraint::Percentage(42)])
        .split(area);
    list::render(f, cols[0], app);
    preview::render(f, cols[1], app);
}

fn overview(f: &mut Frame, area: Rect, app: &App) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::border())
        .title(Span::styled(
            format!(" {} ", TABS[0]),
            theme::panel_title(),
        ))
        .style(theme::base());
    let inner = block.inner(area);
    f.render_widget(block, area);

    let w = inner.width as usize;
    let mut lines: Vec<Line> = Vec::new();

    // 里程碑
    for m in &app.ledger.milestones {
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
        lines.push(Line::from(vec![
            Span::styled(format!(" {} ", m.id), theme::accent()),
            Span::styled(
                crate::ui::pad_trunc(&m.name, 14),
                Style::default().fg(theme::FG),
            ),
            Span::styled(bar, Style::default().fg(theme::GREEN)),
            Span::styled(
                format!(" {:>3}%  ({}/{})", pct, done, total),
                theme::dim(),
            ),
        ]));
    }

    lines.push(Line::from(""));

    // 计数
    let l = &app.ledger;
    lines.push(Line::from(vec![
        Span::styled(" 资产 ", theme::dim()),
        Span::styled(
            format!("{:<5}", l.assets.len()),
            Style::default().fg(theme::BLUE),
        ),
        Span::styled("需求 ", theme::dim()),
        Span::styled(
            format!("{:<5}", l.requirements.len()),
            Style::default().fg(theme::BLUE),
        ),
        Span::styled("任务 ", theme::dim()),
        Span::styled(
            format!("{:<5}", l.tasks.len()),
            Style::default().fg(theme::BLUE),
        ),
        Span::styled("审查 ", theme::dim()),
        Span::styled(
            format!("{:<5}", l.reviews.len()),
            Style::default().fg(theme::BLUE),
        ),
    ]));

    // 资产分类
    let kc = l.kind_counts();
    if !kc.is_empty() {
        lines.push(Line::from(""));
        let mut spans: Vec<Span> = vec![Span::styled(" 分类 ", theme::dim())];
        for (k, n) in kc {
            spans.push(Span::styled(
                format!("{k} {n}"),
                Style::default().fg(theme::AQUA),
            ));
            spans.push(Span::styled("  ", theme::dim()));
        }
        lines.push(Line::from(spans));
    }

    lines.push(Line::from(""));

    // 待办提醒
    let warns = l.warnings();
    if warns.is_empty() {
        lines.push(Line::from(Span::styled(
            " ✓ 没有待办提醒",
            Style::default().fg(theme::GREEN),
        )));
    } else {
        lines.push(Line::from(Span::styled(
            " ⚠ 待办提醒",
            Style::default().fg(theme::YELLOW),
        )));
        let room = inner.height.saturating_sub(lines.len() as u16 + 1).max(0) as usize;
        for (i, wmsg) in warns.iter().enumerate() {
            if i >= room {
                lines.push(Line::from(Span::styled(
                    format!("  … 还有 {} 条", warns.len() - i),
                    theme::dim(),
                )));
                break;
            }
            lines.push(Line::from(Span::styled(
                format!("  · {}", truncate(wmsg, w.saturating_sub(6))),
                Style::default().fg(theme::YELLOW),
            )));
        }
    }

    f.render_widget(Paragraph::new(lines).style(theme::base()), inner);
}
