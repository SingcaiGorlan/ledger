//! 弹层：模式输入行（INSERT / COMMAND / SEARCH）+ 菜单（状态选择 / 帮助）
use crate::app::{App, Field, FormState, MenuKind, Mode};
use crate::ui::{theme, truncate};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    match &app.mode {
        Mode::Normal | Mode::Visual { .. } => {}
        Mode::Insert { buf } => input_line(f, area, " INSERT ", theme::GREEN, buf, ""),
        Mode::Command { buf } => input_line(f, area, "", theme::YELLOW, buf, ":"),
        Mode::Search { buf } => input_line(f, area, "", theme::TEAL, buf, "/"),
        Mode::Menu { kind, sel } => menu(f, area, app, *kind, *sel),
        Mode::Form(st) => form(f, area, app, st),
    }
}

/// 字段编辑表单（i / o 打开的）
fn form(f: &mut Frame, area: Rect, app: &App, st: &FormState) {
    let fields = app.form_fields();
    if fields.is_empty() {
        return;
    }
    let (id, name) = app
        .current_label()
        .unwrap_or_else(|| ("".into(), "".into()));
    let title = format!(" 编辑 {id}  {name} ");

    let w = 66.min(area.width.saturating_sub(2)).max(24);
    let h = (fields.len() as u16 + 2).min(area.height.saturating_sub(2)).max(4);
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    let rect = Rect::new(x, y, w, h);

    let mut lines: Vec<Line> = Vec::new();
    for (i, fld) in fields.iter().enumerate() {
        let selected = i == st.sel;
        let mark = if selected { "▶ " } else { "  " };
        let label = match fld {
            Field::Title => "标题      ",
            Field::Do => "做什么    ",
            Field::Scope => "边界/不做 ",
            Field::Req => "所属需求  ",
            Field::Produces => "产出资产  ",
            Field::Depends => "依赖资产  ",
            Field::Acc(_) | Field::AccAdd => "",
        };
        let value = match fld {
            Field::AccAdd => "+ 新增验收标准".to_string(),
            Field::Acc(_) => format!(
                "{} {}",
                if app.field_checked(*fld) { "☑" } else { "☐" },
                app.field_text(*fld)
            ),
            _ => {
                let t = app.field_text(*fld);
                if t.is_empty() {
                    "（未填）".to_string()
                } else {
                    t
                }
            }
        };
        let text = format!("{mark}{label}{}", truncate(&value, (w as usize).saturating_sub(14)));
        let style = if selected {
            theme::selected()
        } else if matches!(fld, Field::Acc(_)) && app.field_checked(*fld) {
            Style::default().fg(theme::GREEN).bg(theme::BG)
        } else {
            theme::base()
        };
        lines.push(Line::from(Span::styled(text, style)));
    }

    f.render_widget(Clear, rect);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::MAUVE).bg(theme::BG))
        .title(Span::styled(title, Style::default().fg(theme::MAUVE).bg(theme::BG)))
        .style(theme::base());
    let inner = block.inner(rect);
    f.render_widget(block, rect);
    f.render_widget(Paragraph::new(lines).style(theme::base()), inner);

    if let Some(buf) = &st.editing {
        input_line(f, area, " INSERT ", theme::GREEN, buf, "");
    }
}

fn input_line(f: &mut Frame, area: Rect, badge: &str, color: ratatui::style::Color, buf: &str, prefix: &str) {
    let y = area.bottom().saturating_sub(1);
    let rect = Rect::new(area.x, y, area.width, 1);
    let mut spans: Vec<Span> = Vec::new();
    if !badge.is_empty() {
        spans.push(Span::styled(
            badge.to_string(),
            Style::default().fg(theme::BG).bg(color).add_modifier(Modifier::BOLD),
        ));
    } else {
        spans.push(Span::styled(prefix.to_string(), Style::default().fg(theme::FG).bg(theme::BG)));
    }
    if !prefix.is_empty() {
        spans.push(Span::styled(" ".to_string(), theme::base()));
    }
    spans.push(Span::styled(
        buf.to_string(),
        Style::default().fg(theme::FG).bg(theme::BG),
    ));
    spans.push(Span::styled("▏", Style::default().fg(color).bg(theme::BG)));
    f.render_widget(Clear, rect);
    f.render_widget(Paragraph::new(Line::from(spans)).style(theme::base()), rect);
}

fn menu(f: &mut Frame, area: Rect, app: &App, kind: MenuKind, sel: usize) {
    let (title, lines, w_req, h_req) = match kind {
        MenuKind::State => {
            let opts = app.state_options();
            let cur_state = current_state(app);
            let mut lines: Vec<Line> = Vec::new();
            for (i, o) in opts.iter().enumerate() {
                let mark = if i == sel { "▶ " } else { "  " };
                let style = if i == sel {
                    theme::selected()
                } else if Some(*o) == cur_state.as_deref() {
                    Style::default().fg(theme::GREEN).bg(theme::BG)
                } else {
                    theme::base()
                };
                lines.push(Line::from(Span::styled(format!("{mark}{o}"), style)));
            }
            (
                format!(" 切换状态 (当前: {}) ", cur_state.as_deref().unwrap_or("—")),
                lines,
                32,
                opts.len() as u16 + 2,
            )
        }
        MenuKind::Help => {
            let text = HELP.lines().map(Line::from).collect::<Vec<_>>();
            (" 帮助 · 键位 ".into(), text, 72, (HELP.lines().count() as u16) + 2)
        }
    };

    let w = w_req.min(area.width.saturating_sub(2)).max(20);
    let h = h_req.min(area.height.saturating_sub(2)).max(4);
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    let rect = Rect::new(x, y, w, h);

    f.render_widget(Clear, rect);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::MAUVE).bg(theme::BG))
        .title(Span::styled(title, Style::default().fg(theme::MAUVE).bg(theme::BG)))
        .style(theme::base());
    let inner = block.inner(rect);
    f.render_widget(block, rect);
    f.render_widget(Paragraph::new(lines).style(theme::base()), inner);
}

fn current_state(app: &App) -> Option<String> {
    let i = app.real_index()?;
    match app.tab {
        1 => app.ledger.assets.get(i).map(|a| a.state.clone()),
        2 => app.ledger.requirements.get(i).map(|r| r.state.clone()),
        3 => app.ledger.tasks.get(i).map(|t| t.state.clone()),
        _ => None,
    }
}

const HELP: &str = "\
 模态     NORMAL / FORM(i) / INSERT / VISUAL(v V) / COMMAND(:) / SEARCH(/)
 移动     j k           gg  G          H  M  L
 切页     h l  0 $      Tab  Shift-Tab  1-5
 翻页     Ctrl+d Ctrl+u Ctrl+f Ctrl+b
 编辑     i 打开字段表单      o 下方新建   O 上方新建
 表单     j/k 选行  i/Enter 编辑  x 勾选  o 新增验收  dd 删验收  Esc 返回
 删除     dd 删除当前行       V 选区 + d   (均可 u 撤销)
 复制     yy 复制             p 粘贴（新编号）
 撤销     u      重做 Ctrl+r
 验收     x 勾选 / 取消验收标准（需求页）
 状态     :state        弹出状态选择器（可任意回退）
 搜索     /pattern      n 下一个   N 上一个   :noh 清除
 过滤     :filter 词      :filter 清除
 命令     :w  :q  :wq  :q!  :e  :scan  :handoff  :help
 命令行里输入数字可直接跳到第 N 行
 ~/F1    本帮助        q 退出
";
