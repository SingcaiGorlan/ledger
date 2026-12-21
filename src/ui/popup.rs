//! 弹层：模式输入行（INSERT / COMMAND / SEARCH）+ 菜单（状态选择 / 帮助）
use crate::app::{App, Field, FormState, MenuKind, Mode};
use crate::ui::{dwidth, theme, truncate};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    match &app.mode {
        Mode::Normal | Mode::Visual { .. } => {}
        Mode::Insert { buf, pos } => input_line(f, area, " INSERT ", theme::GREEN, buf, *pos, ""),
        Mode::Command { buf, pos } => input_line(f, area, "", theme::YELLOW, buf, *pos, ":"),
        Mode::Search { buf, pos } => input_line(f, area, "", theme::AQUA, buf, *pos, "/"),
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
        .border_style(Style::default().fg(theme::PURPLE).bg(theme::BG))
        .title(Span::styled(title, Style::default().fg(theme::PURPLE).bg(theme::BG)))
        .style(theme::base());
    let inner = block.inner(rect);
    f.render_widget(block, rect);
    f.render_widget(Paragraph::new(lines).style(theme::base()), inner);

    if let Some(buf) = &st.editing {
        input_line(f, area, " INSERT ", theme::GREEN, buf, buf.len(), "");
    }
}

fn input_line(
    f: &mut Frame,
    area: Rect,
    badge: &str,
    color: ratatui::style::Color,
    buf: &str,
    pos: usize,
    prefix: &str,
) {
    let y = area.bottom().saturating_sub(1);
    let rect = Rect::new(area.x, y, area.width, 1);

    let mut spans: Vec<Span> = Vec::new();
    let lead = if !badge.is_empty() {
        spans.push(Span::styled(
            badge.to_string(),
            Style::default().fg(theme::BG).bg(color).add_modifier(Modifier::BOLD),
        ));
        dwidth(badge)
    } else {
        spans.push(Span::styled(prefix.to_string(), Style::default().fg(theme::FG).bg(theme::BG)));
        dwidth(prefix)
    };
    if !prefix.is_empty() {
        spans.push(Span::styled(" ".to_string(), theme::base()));
    }

    // 光标前后切分
    let pos = pos.min(buf.len());
    let before = &buf[..pos];
    let ch = buf[pos..].chars().next();
    let after = match ch {
        Some(c) => &buf[pos + c.len_utf8()..],
        None => "",
    };
    let cursor = match ch {
        Some(c) => c.to_string(),
        None => " ".to_string(),
    };

    // 太长时让窗口跟着光标（保住尾部）
    let avail = (rect.width as usize).saturating_sub(lead + 2);
    let mut shown_before = before.to_string();
    while dwidth(&shown_before) > avail.saturating_sub(1) && !shown_before.is_empty() {
        let mut it = shown_before.chars();
        it.next();
        shown_before = it.as_str().to_string();
    }

    spans.push(Span::styled(shown_before, Style::default().fg(theme::FG).bg(theme::BG)));
    spans.push(Span::styled(
        cursor,
        Style::default().fg(theme::BG).bg(color).add_modifier(Modifier::BOLD),
    ));
    spans.push(Span::styled(after.to_string(), Style::default().fg(theme::FG).bg(theme::BG)));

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
        .border_style(Style::default().fg(theme::PURPLE).bg(theme::BG))
        .title(Span::styled(title, Style::default().fg(theme::PURPLE).bg(theme::BG)))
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
 ══ 列表页（Normal 模式）═══════════════════════════════════════
 移动     j k ↓ ↑      w b(下一项/上一项)    gg G   H M L   Ctrl+d/u/f/b
 计数     3j  5G  2dd  3y  …（数字前缀）      跳行 :<数字>
 切页     h l  Tab  Shift-Tab  1-5  0 $
 操作符   d / y / c + 动作:  dd dj dk dG dgg dw db
 删除     x（整行，可计数）     复制 yy     粘贴 p 后 / P 前（新编号）
 撤销     u 撤销   Ctrl+r 重做    重复 . 重复上次修改
 排序     J 下移   K 上移
 编辑     i / a 打开字段表单     o 下方新建   O 上方新建
 验收     Space 勾选 / 取消（需求页）    状态 :state 选择器
 搜索     / 向前   ? 向后   n / N   * 搜当前项   :noh 清除高亮
 过滤     :filter 词   （空则清除）
 命令     :w 保存  :q 退出  :wq  :q!  :e 重载  :scan  :handoff  :help
 命令行   ↑↓ 历史  ←→ Home End  Ctrl+w 删词  Ctrl+u 清空
 其它     ~ / F1 帮助   R / F5 重载   q 退出（脏状态拒绝）

 ══ 内嵌 Vim 编辑器（Enter / E 打开，进程内运行）═══════════════
 移动     h j k l   w b e   0 ^ $   gg G   计数 3j 5G
 进入     i a A I   插入       o O 新行
 删除     x  X  dd  dw  d$  D   可视 v + d/y    复制 yy 粘贴 p P
 撤销     u   重做 Ctrl+r
 搜索     /pattern  ?pattern   n N
 命令     :w 保存回填   :q 退出   :wq  :q!   :u  :<数字> 跳行
 退出     Esc 回 Normal

 ══ 字段表单（i 打开）══════════════════════════════════════════
 j/k 选行   i / Enter 编辑   x 勾选验收   o 新增验收   dd 删验收   Esc 返回
";
