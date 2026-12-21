//! 底部：lazygit 风格状态条（模式徽标 + 消息 + 位置）与键位提示
use crate::app::App;
use crate::ui::{dwidth, theme};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn render(f: &mut Frame, status: Rect, hints: Rect, app: &App) {
    let w = status.width as usize;
    let bar = Style::default().fg(theme::FG).bg(theme::PANEL);

    // 模式徽标
    let label = format!(" {} ", app.mode.label());
    let badge_color = match app.mode.label() {
        "INSERT" | "FORM" => theme::AQUA,
        "VISUAL" => theme::PURPLE,
        "COMMAND" => theme::YELLOW,
        "SEARCH" => theme::BLUE,
        "MENU" => theme::ORANGE,
        _ => theme::GREEN,
    };
    let badge = Span::styled(
        label.clone(),
        Style::default()
            .fg(theme::BG)
            .bg(badge_color)
            .add_modifier(Modifier::BOLD),
    );

    // 消息 / 摘要
    let (msg, style) = match &app.message {
        Some((m, true)) => (m.clone(), bar.fg(theme::RED)),
        Some((m, false)) => (m.clone(), bar.fg(theme::GREEN)),
        None if app.loading => ("加载中…".to_string(), bar.fg(theme::YELLOW)),
        None => {
            let l = &app.ledger;
            (
                format!(
                    "{} · 资产 {} · 需求 {} · 任务 {} · 审查 {}",
                    if app.is_global() { "全局" } else { "项目" },
                    l.assets.len(),
                    l.requirements.len(),
                    l.tasks.len(),
                    l.reviews.len()
                ),
                bar.fg(theme::DIM),
            )
        }
    };

    let mut right = String::new();
    if !app.filter.is_empty() {
        right.push_str(&format!("过滤「{}」 ", app.filter));
    }
    if !app.search.is_empty() {
        right.push_str(&format!("/{} ", app.search));
    }
    if app.dirty {
        right.push_str("● 未保存 ");
    }
    right.push_str(&format!(
        "{}{} ",
        if app.list_len() > 0 {
            format!("{}/{}", app.cur() + 1, app.list_len())
        } else {
            "—".to_string()
        },
        if app.is_global() { " 全局" } else { " 项目" }
    ));

    let mstr = format!(" {msg}");
    let mw = dwidth(&mstr);
    let bw = dwidth(&label);
    let rw = dwidth(&right);
    let fill = w.saturating_sub(bw + mw + rw);

    let line = Line::from(vec![
        badge,
        Span::styled(mstr, style),
        Span::styled(" ".repeat(fill), bar),
        Span::styled(right, bar.fg(theme::BLUE)),
    ]);
    f.render_widget(Paragraph::new(line).style(bar), status);

    // 键位提示（暗色）
    let hints_text = match app.tab {
        0 => " j/k 移动   h/l 切页   : 命令   ~ 帮助   q 退出",
        1 | 3 => " i 编辑   Enter 内嵌 Vim   o 新建   dd 删除   yy/p 复制粘贴   u 撤销   / 搜索   : 命令",
        2 => " i 表单   Enter 内嵌 Vim   o 新建   dd 删除   Space 勾选   :state 状态   / 搜索",
        _ => " j/k 选择需求   c 导出交接包   h/l 切页   ~ 帮助   q 退出",
    };
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            hints_text,
            Style::default().fg(theme::DIM).bg(theme::BG),
        )))
        .style(theme::base()),
        hints,
    );
}
