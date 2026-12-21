//! 列表栏：只显示能放下的行（窗口跟随光标，无滚动条、无上下滑动）
use crate::app::{App, Mode, TABS};
use crate::ui::{pad_trunc, theme};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph};
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::border())
        .title(Span::styled(
            format!(
                " {} ({}{}) ",
                TABS[app.tab],
                app.list_len(),
                if app.filter.is_empty() {
                    String::new()
                } else {
                    format!(" / 过滤「{}」", app.filter)
                }
            ),
            theme::panel_title(),
        ))
        .style(theme::base());
    let inner = block.inner(area);
    f.render_widget(block, area);

    let h = inner.height as usize;
    let vis = app.visible();
    let n = vis.len();
    if h == 0 || n == 0 {
        return;
    }

    let cur = app.cur();
    // 窗口跟随光标：保证选中的行始终在可见范围内（不用滚动）
    let off = if cur >= h { cur + 1 - h } else { 0 };

    // 可视模式选区（可见行下标）
    let vrange = match &app.mode {
        Mode::Visual { anchor, .. } => {
            Some(if *anchor <= cur { (*anchor, cur) } else { (cur, *anchor) })
        }
        _ => None,
    };

    let mut lines: Vec<Line> = Vec::with_capacity(h);
    for pos in off..(off + h).min(n) {
        let in_visual = vrange.map(|(a, b)| pos >= a && pos <= b).unwrap_or(false);
        lines.push(row(
            app,
            vis[pos],
            inner.width as usize,
            pos == cur,
            app.is_match(pos),
            in_visual,
        ));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

fn row<'a>(
    app: &'a App,
    i: usize,
    w: usize,
    selected: bool,
    matched: bool,
    in_visual: bool,
) -> Line<'a> {
    let base = if selected {
        theme::selected()
    } else if in_visual {
        Style::default().fg(theme::FG).bg(theme::SURFACE)
    } else if matched {
        Style::default().fg(theme::YELLOW).bg(theme::BG)
    } else {
        theme::base()
    };
    let muted = if selected || in_visual || matched {
        base
    } else {
        theme::dim()
    };
    let stl = |s: &str| -> Style {
        if selected || in_visual || matched {
            base
        } else {
            theme::state_style(s)
        }
    };

    let mut spans: Vec<Span> = Vec::new();
    spans.push(Span::styled(
        if selected { "▶ " } else { "  " }.to_string(),
        base,
    ));
    let pad_row = selected || in_visual;

    match app.tab {
        1 => {
            let a = &app.ledger.assets[i];
            let rus = app.ledger.incoming(&a.id).len();
            let rout = app.ledger.outgoing(&a.id).len();
            // 2 + 6 + 1 + kind 4 + 1 + state 7 + 1 + refs 5
            let name_w = w.saturating_sub(27);
            spans.push(Span::styled(pad_trunc(&a.id, 6), base));
            spans.push(Span::styled(pad_trunc(&a.name, name_w), base));
            spans.push(Span::styled(format!(" {}", pad_trunc(&a.kind, 4)), muted));
            spans.push(Span::styled(
                format!(" {}", pad_trunc(&a.state, 7)),
                stl(&a.state),
            ));
            spans.push(Span::styled(format!(" {rus}/{rout}"), muted));
        }
        2 => {
            let r = &app.ledger.requirements[i];
            let done = r.acceptance.iter().filter(|a| a.checked).count();
            let missing = !app.ledger.missing_fields(r).is_empty();
            // 2 + 6 + 1 + state 7 + 1 + acc 3 + warn 2
            let title_w = w.saturating_sub(22);
            spans.push(Span::styled(pad_trunc(&r.id, 6), base));
            spans.push(Span::styled(pad_trunc(&r.title, title_w), base));
            spans.push(Span::styled(
                format!(" {}", pad_trunc(&r.state, 7)),
                stl(&r.state),
            ));
            spans.push(Span::styled(
                format!(" {}/{}", done, r.acceptance.len()),
                muted,
            ));
            if missing {
                spans.push(Span::styled(
                    " ⚠",
                    if selected || in_visual || matched {
                        base
                    } else {
                        Style::default().fg(theme::RED).bg(theme::BG)
                    },
                ));
            }
        }
        3 => {
            let t = &app.ledger.tasks[i];
            let prod = t.produces.join(",");
            // 2 + 6 + 1 + req 6 + 1 + state 7 + 1 + prod 7
            let title_w = w.saturating_sub(31);
            spans.push(Span::styled(pad_trunc(&t.id, 6), base));
            spans.push(Span::styled(pad_trunc(&t.title, title_w), base));
            spans.push(Span::styled(
                format!(" {}", pad_trunc(if t.req.is_empty() { "—" } else { &t.req }, 6)),
                muted,
            ));
            spans.push(Span::styled(
                format!(" {}", pad_trunc(&t.state, 7)),
                stl(&t.state),
            ));
            spans.push(Span::styled(
                format!(" {}", pad_trunc(if prod.is_empty() { "—" } else { &prod }, 7)),
                muted,
            ));
        }
        _ => {
            let r = &app.ledger.requirements[i];
            let title_w = w.saturating_sub(16);
            spans.push(Span::styled(pad_trunc(&r.id, 6), base));
            spans.push(Span::styled(pad_trunc(&r.title, title_w), base));
            spans.push(Span::styled(
                format!(" {}", pad_trunc(&r.state, 7)),
                stl(&r.state),
            ));
        }
    }
    if pad_row {
        let used: usize = spans.iter().map(|s| crate::ui::dwidth(&s.content)).sum();
        if used < w {
            spans.push(Span::styled(" ".repeat(w - used), base));
        }
    }
    Line::from(spans)
}
