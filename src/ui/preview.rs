//! 预览栏：显示当前选中项的详情（yazi 的 preview pane）
use crate::app::App;
use crate::handoff;
use crate::ui::{theme, truncate};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph};
use ratatui::Frame;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::border())
        .title(Span::styled(" 预览 ", Style::default().fg(theme::PURPLE)))
        .style(theme::base());
    let inner = block.inner(area);
    f.render_widget(block, area);

    let w = inner.width as usize;
    let h = inner.height as usize;
    if h == 0 || w == 0 {
        return;
    }

    let lines = match try_image(app, w, h) {
        Some(v) => v,
        None => build(app, w),
    };
    let mut out: Vec<Line> = lines.into_iter().take(h).collect();
    if out.len() == h && out.len() < build(app, w).len() {
        // 内容超出：末尾提示，不提供滚动
        out.pop();
        out.push(Line::from(Span::styled(
            format!(" … 还有 {} 行", build(app, w).len() - h + 1),
            theme::dim(),
        )));
    }
    f.render_widget(Paragraph::new(out).style(theme::base()), inner);
}

fn sep(w: usize, color: ratatui::style::Color) -> Line<'static> {
    Line::from(Span::styled(
        "─".repeat(w),
        Style::default().fg(color).bg(theme::BG),
    ))
}

fn kv(k: &str, v: String, style: Style) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!(" {:<6}", k), theme::dim()),
        Span::styled(v, style),
    ])
}

fn hdr(s: String) -> Line<'static> {
    Line::from(Span::styled(
        s,
        Style::default().fg(theme::BLUE).bg(theme::BG),
    ))
}

fn dim(s: String) -> Line<'static> {
    Line::from(Span::styled(s, theme::dim()))
}

/// 资产是图片时，直接渲染出画面
fn try_image(app: &App, w: usize, h: usize) -> Option<Vec<Line<'static>>> {
    if app.tab != 1 {
        return None;
    }
    let a = app.real_index().and_then(|i| app.ledger.assets.get(i))?;
    if !crate::ui::image::is_image(&a.path) {
        return None;
    }
    let mut v: Vec<Line<'static>> = Vec::new();
    v.push(Line::from(vec![
        Span::styled(format!(" {} ", a.id), theme::accent()),
        Span::styled(a.name.clone(), Style::default().fg(theme::FG)),
        Span::styled(format!("  {}", a.kind), Style::default().fg(theme::AQUA)),
    ]));
    let img = crate::ui::image::render(&a.path, w, h.saturating_sub(1))?;
    v.extend(img);
    Some(v)
}

fn build(app: &App, w: usize) -> Vec<Line<'static>> {
    let l = &app.ledger;
    let mut v: Vec<Line> = Vec::new();

    match app.tab {
        // ---------------- 资产 ----------------
        1 => {
            let Some(a) = app.real_index().and_then(|i| l.assets.get(i)) else {
                return vec![dim(" 还没有资产".into())];
            };
            v.push(Line::from(vec![
                Span::styled(format!(" {}  ", a.id), theme::accent()),
                Span::styled(truncate(&a.name, w.saturating_sub(8)), Style::default().fg(theme::FG)),
            ]));
            v.push(sep(w, theme::SURFACE));
            v.push(kv("类型", a.kind.clone(), theme::base()));
            v.push(kv("状态", a.state.clone(), theme::state_style(&a.state)));
            v.push(kv("路径", truncate(&a.path, w.saturating_sub(8)), theme::base()));
            v.push(kv("大小", format!("{:.1} KB", a.size as f64 / 1024.0), theme::base()));
            if !a.tags.is_empty() {
                v.push(kv(
                    "标签",
                    a.tags.iter().map(|t| format!("#{t}")).collect::<Vec<_>>().join(" "),
                    Style::default().fg(theme::AQUA),
                ));
            }

            let ins = l.incoming(&a.id);
            v.push(Line::from(""));
            v.push(Line::from(Span::styled(
                format!(" 被引用 ({})", ins.len()),
                Style::default().fg(theme::YELLOW).bg(theme::BG),
            )));
            if ins.is_empty() {
                v.push(dim("   （无）".into()));
            }
            for r in &ins {
                v.push(Line::from(Span::styled(
                    format!("   ← {} ({})", l.asset_name(&r.src), r.src),
                    theme::base(),
                )));
            }
            let outs = l.outgoing(&a.id);
            v.push(Line::from(Span::styled(
                format!(" 引用 ({})", outs.len()),
                Style::default().fg(theme::YELLOW).bg(theme::BG),
            )));
            if outs.is_empty() {
                v.push(dim("   （无）".into()));
            }
            for r in outs {
                v.push(Line::from(Span::styled(
                    format!("   → {} ({})", l.asset_name(&r.dst), r.dst),
                    theme::base(),
                )));
            }

            let ts = l.tasks_of_asset(&a.id);
            if !ts.is_empty() {
                v.push(Line::from(""));
                v.push(hdr(" 关联任务".into()));
                for (t, kind) in ts {
                    v.push(Line::from(vec![
                        Span::styled(format!("   {} ", t.id), theme::dim()),
                        Span::styled(truncate(&t.title, w.saturating_sub(20)), theme::base()),
                        Span::styled(format!(" [{kind}] "), theme::dim()),
                        Span::styled(t.state.clone(), theme::state_style(&t.state)),
                    ]));
                }
            }
            let rs = l.reqs_of_asset(&a.id);
            if !rs.is_empty() {
                v.push(Line::from(""));
                v.push(hdr(" 关联需求".into()));
                for r in &rs {
                    v.push(Line::from(vec![
                        Span::styled(format!("   {} ", r.id), theme::dim()),
                        Span::styled(truncate(&r.title, w.saturating_sub(16)), theme::base()),
                        Span::styled(format!(" {}", r.state), theme::state_style(&r.state)),
                    ]));
                }
                v.push(Line::from(""));
                v.push(Line::from(Span::styled(
                    format!(" ⚠ 被 {} 处引用，涉及 {} 个需求", ins.len(), rs.len()),
                    Style::default().fg(theme::RED).bg(theme::BG),
                )));
            }
        }

        // ---------------- 需求 ----------------
        2 => {
            let Some(r) = app.real_index().and_then(|i| l.requirements.get(i)) else {
                return vec![dim(" 还没有需求".into())];
            };
            v.push(Line::from(vec![
                Span::styled(format!(" {}  ", r.id), theme::accent()),
                Span::styled(truncate(&r.title, w.saturating_sub(8)), Style::default().fg(theme::FG)),
            ]));
            v.push(sep(w, theme::SURFACE));
            v.push(kv("状态", r.state.clone(), theme::state_style(&r.state)));
            if !r.milestone.is_empty() {
                v.push(kv("里程碑", r.milestone.clone(), theme::base()));
            }
            let missing = l.missing_fields(r);
            if !missing.is_empty() {
                v.push(kv(
                    "⚠ 缺项",
                    missing.join("、"),
                    Style::default().fg(theme::RED).bg(theme::BG),
                ));
            }

            v.push(Line::from(""));
            v.push(hdr(" 做什么".into()));
            v.push(Line::from(Span::styled(
                format!("   {}", truncate(if r.do_text.is_empty() { "⚠ 未填写" } else { &r.do_text }, w.saturating_sub(4))),
                if r.do_text.is_empty() {
                    Style::default().fg(theme::RED).bg(theme::BG)
                } else {
                    theme::base()
                },
            )));

            v.push(Line::from(""));
            v.push(hdr(" 验收标准".into()));
            if r.acceptance.is_empty() {
                v.push(Line::from(Span::styled(
                    "   ⚠ 未填写",
                    Style::default().fg(theme::RED).bg(theme::BG),
                )));
            }
            for a in &r.acceptance {
                let (mark, st) = if a.checked {
                    ("☑ ", Style::default().fg(theme::GREEN).bg(theme::BG))
                } else {
                    ("☐ ", Style::default().fg(theme::YELLOW).bg(theme::BG))
                };
                v.push(Line::from(vec![
                    Span::styled(format!("   {mark}"), st),
                    Span::styled(truncate(&a.text, w.saturating_sub(7)), st),
                ]));
            }

            v.push(Line::from(""));
            v.push(hdr(" 边界 / 不做".into()));
            v.push(Line::from(Span::styled(
                format!("   {}", truncate(if r.out_scope.is_empty() { "⚠ 未填写" } else { &r.out_scope }, w.saturating_sub(4))),
                if r.out_scope.is_empty() {
                    Style::default().fg(theme::RED).bg(theme::BG)
                } else {
                    theme::base()
                },
            )));

            let ts = l.tasks_of_req(&r.id);
            if !ts.is_empty() {
                v.push(Line::from(""));
                v.push(hdr(" 关联任务".into()));
                for t in ts {
                    v.push(Line::from(vec![
                        Span::styled(format!("   {} ", t.id), theme::dim()),
                        Span::styled(truncate(&t.title, w.saturating_sub(18)), theme::base()),
                        Span::styled(format!(" {}", t.state), theme::state_style(&t.state)),
                    ]));
                }
            }

            let revs = l.reviews_of_req(&r.id);
            if !revs.is_empty() {
                v.push(Line::from(""));
                v.push(hdr(" 审查记录".into()));
                for rv in revs.iter().rev().take(2) {
                    v.push(Line::from(Span::styled(
                        format!("   [{}] {}", rv.model, rv.created),
                        theme::dim(),
                    )));
                    for ln in rv.text.lines().take(3) {
                        v.push(Line::from(Span::styled(
                            format!("   {}", truncate(ln, w.saturating_sub(5))),
                            theme::base(),
                        )));
                    }
                }
            }
        }

        // ---------------- 任务 ----------------
        3 => {
            let Some(t) = app.real_index().and_then(|i| l.tasks.get(i)) else {
                return vec![dim(" 还没有任务".into())];
            };
            v.push(Line::from(vec![
                Span::styled(format!(" {}  ", t.id), theme::accent()),
                Span::styled(truncate(&t.title, w.saturating_sub(8)), Style::default().fg(theme::FG)),
            ]));
            v.push(sep(w, theme::SURFACE));
            v.push(kv("状态", t.state.clone(), theme::state_style(&t.state)));
            v.push(kv(
                "所属需求",
                if t.req.is_empty() { "—".into() } else { t.req.clone() },
                theme::base(),
            ));
            if let Some(r) = l.req(&t.req) {
                v.push(kv("需求标题", truncate(&r.title, w.saturating_sub(10)), theme::base()));
            }
            v.push(Line::from(""));
            v.push(hdr(" 产出资产".into()));
            if t.produces.is_empty() {
                v.push(dim("   （无）".into()));
            }
            for a in &t.produces {
                v.push(Line::from(Span::styled(
                    format!("   → {} {} ({})", a, l.asset_name(a), a),
                    theme::base(),
                )));
            }
            v.push(Line::from(""));
            v.push(hdr(" 依赖资产".into()));
            if t.depends.is_empty() {
                v.push(dim("   （无）".into()));
            }
            for a in &t.depends {
                v.push(Line::from(Span::styled(
                    format!("   ← {} ({})", l.asset_name(a), a),
                    theme::base(),
                )));
            }
        }

        // ---------------- 交接包 ----------------
        _ => {
            let Some(r) = app.real_index().and_then(|i| l.requirements.get(i)) else {
                return vec![dim(" 还没有需求".into())];
            };
            match handoff::build(l, &r.id) {
                Some(txt) => {
                    for ln in txt.lines() {
                        v.push(Line::from(Span::styled(
                            truncate(ln, w),
                            if ln.starts_with('#') {
                                Style::default().fg(theme::PURPLE).bg(theme::BG)
                            } else if ln.starts_with("---") {
                                theme::dim()
                            } else {
                                theme::base()
                            },
                        )));
                    }
                }
                None => v.push(dim(" 无法生成".into())),
            }
        }
    }
    v
}
