//! 内嵌 Vim 编辑器的全屏渲染
use crate::editor::{EdMode, Editor};
use crate::ui::{dwidth, pad_trunc, theme};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph};
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, ed: &Editor) {
    let chunks = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(area);
    render_buffer(f, chunks[0], ed);
    render_status(f, chunks[1], ed);
}

fn render_buffer(f: &mut Frame, area: Rect, ed: &Editor) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::border())
        .title(Span::styled(format!(" {} ", ed.title), theme::panel_title()));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let h = inner.height as usize;
    let w = inner.width as usize;
    if h == 0 || w == 0 {
        return;
    }
    let off = if ed.row >= h { ed.row + 1 - h } else { 0 };

    let mut lines: Vec<Line> = Vec::with_capacity(h);
    for r in off..(off + h).min(ed.lines.len()) {
        let no = format!("{:>4} │ ", r + 1);
        let is_cur = r == ed.row;
        let num_style = Style::default()
            .fg(if is_cur { theme::YELLOW } else { theme::DIM })
            .bg(theme::BG);
        let mut spans: Vec<Span> = vec![Span::styled(
            no.clone(),
            if is_cur { num_style.add_modifier(Modifier::BOLD) } else { num_style },
        )];

        let text = &ed.lines[r];
        let width = w.saturating_sub(dwidth(&no));
        if is_cur {
            let chars: Vec<char> = text.chars().collect();
            let cur = ed.col.min(chars.len());
            let row_style = Style::default().fg(theme::FG).bg(theme::PANEL);
            let head: String = chars[..cur].iter().collect();
            let ctext = chars.get(cur).map(|c| c.to_string()).unwrap_or_else(|| " ".into());
            let tail: String = chars[cur.saturating_add(1).min(chars.len())..].iter().collect();
            let avail = width.saturating_sub(dwidth(&head).min(width.saturating_sub(1)) + 1);
            spans.push(Span::styled(head, row_style));
            spans.push(Span::styled(
                ctext,
                Style::default()
                    .fg(theme::BG)
                    .bg(theme::GREEN)
                    .add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::styled(pad_trunc(&tail, avail), row_style));
        } else {
            spans.push(Span::styled(
                pad_trunc(text, width),
                Style::default().fg(theme::FG).bg(theme::BG),
            ));
        }
        lines.push(Line::from(spans));
    }

    if matches!(ed.mode, EdMode::Command | EdMode::Search) {
        let prefix = if ed.mode == EdMode::Search { "/" } else { ":" };
        if let Some(last) = lines.last_mut() {
            *last = Line::from(Span::styled(
                format!("{prefix}{}", ed.input),
                Style::default().fg(theme::YELLOW).bg(theme::BG),
            ));
        }
    }

    f.render_widget(Paragraph::new(lines).style(theme::base()), inner);
}

fn render_status(f: &mut Frame, area: Rect, ed: &Editor) {
    let w = area.width as usize;
    let (label, color) = match ed.mode {
        EdMode::Normal => (" NORMAL ", theme::GREEN),
        EdMode::Insert => (" INSERT ", theme::AQUA),
        EdMode::Visual => (" VISUAL ", theme::PURPLE),
        EdMode::Command => (" COMMAND ", theme::YELLOW),
        EdMode::Search => (" SEARCH ", theme::BLUE),
    };
    let badge = Span::styled(
        label,
        Style::default().fg(theme::BG).bg(color).add_modifier(Modifier::BOLD),
    );
    let name = Span::styled(
        format!(" {}", ed.title),
        Style::default().fg(theme::FG).bg(theme::PANEL),
    );
    let msg = if ed.message.is_empty() {
        String::new()
    } else {
        format!("  {}", ed.message)
    };
    let right = format!(
        "{} {}/{}:{} ",
        if ed.dirty { "●" } else { "  " },
        ed.row + 1,
        ed.lines.len(),
        ed.col + 1
    );
    let used = dwidth(label) + dwidth(&format!(" {}", ed.title)) + dwidth(&msg);
    let fill = w.saturating_sub(used + dwidth(&right));
    let line = Line::from(vec![
        badge,
        name,
        Span::styled(msg, Style::default().fg(theme::YELLOW).bg(theme::BG)),
        Span::raw(" ".repeat(fill)),
        Span::styled(right, Style::default().fg(theme::BLUE).bg(theme::BG)),
    ]);
    f.render_widget(Paragraph::new(line).style(theme::base()), area);
}
