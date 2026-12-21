//! 底部：模式状态栏 + 键位提示（vim 风格）
use crate::app::App;
use crate::ui::{dwidth, theme};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn render(f: &mut Frame, status: Rect, hints: Rect, app: &App) {
    let w = status.width as usize;

    // ---- 模式徽标 ----
    let label = format!(" {} ", app.mode.label());
    let badge_color = match app.mode.label() {
        "INSERT" => theme::GREEN,
        "VISUAL" => theme::MAUVE,
        "COMMAND" => theme::YELLOW,
        "SEARCH" => theme::TEAL,
        "MENU" => theme::MAUVE,
        _ => theme::BLUE,
    };
    let badge = Span::styled(
        label.clone(),
        Style::default()
            .fg(theme::BG)
            .bg(badge_color)
            .add_modifier(Modifier::BOLD),
    );

    // ---- 消息 / 摘要 ----
    let (msg, style) = match &app.message {
        Some((m, true)) => (m.clone(), Style::default().fg(theme::RED).bg(theme::BG)),
        Some((m, false)) => (m.clone(), Style::default().fg(theme::GREEN).bg(theme::BG)),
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
                theme::dim(),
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
        Span::raw(" ".repeat(fill)),
        Span::styled(right, theme::dim()),
    ]);
    f.render_widget(Paragraph::new(line).style(theme::base()), status);

    // ---- 提示行 ----
    let hints_text = match app.tab {
        0 => " j/k 移动   h/l 切页   : 命令   ~ 帮助   q 退出",
        1 | 3 => " i 编辑   o 新建   dd 删除   yy/p 复制粘贴   u 撤销   . 重复   / 搜索   : 命令   ~ 帮助",
        2 => " i 表单编辑   Enter/E 真 Vim 编辑   o 新建   dd 删除   Space 勾选   :state 状态   ~ 帮助",
        _ => " j/k 选择需求   :handoff 导出   h/l 切页   ~ 帮助   q 退出",
    };
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(hints_text, theme::dim()))).style(theme::base()),
        hints,
    );
}
