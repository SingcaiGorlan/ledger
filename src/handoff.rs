//! 生成给 AI 的交接包（Markdown）
use crate::data::{Ledger, Requirement};

pub fn build(l: &Ledger, rid: &str) -> Option<String> {
    let r: &Requirement = l.req(rid)?;
    let mut s = String::new();
    s.push_str(&format!("# 交接包 {}\n\n", r.id));
    s.push_str("## 目标\n");
    s.push_str(&format!("{}\n\n", r.title));
    s.push_str("## 做什么（需求）\n");
    s.push_str(&format!(
        "{}\n\n",
        if r.do_text.trim().is_empty() { "（未填写）" } else { &r.do_text }
    ));
    s.push_str("## 验收标准\n");
    for (i, a) in r.acceptance.iter().enumerate() {
        s.push_str(&format!(
            "{}. [{}] {}\n",
            i + 1,
            if a.checked { "x" } else { " " },
            a.text
        ));
    }
    if r.acceptance.is_empty() {
        s.push_str("（未填写）\n");
    }
    s.push('\n');
    s.push_str("## 边界 / 不做\n");
    s.push_str(&format!(
        "{}\n\n",
        if r.out_scope.trim().is_empty() { "（未填写）" } else { &r.out_scope }
    ));

    let mut assets: Vec<(String, String)> = vec![];
    for t in l.tasks_of_req(&r.id) {
        for a in &t.produces {
            assets.push((a.clone(), "produces".into()));
        }
        for a in &t.depends {
            assets.push((a.clone(), "depends".into()));
        }
    }
    if !assets.is_empty() {
        s.push_str("## 相关资产\n");
        for (id, kind) in &assets {
            if let Some(a) = l.asset(id) {
                s.push_str(&format!(
                    "- {} {} ({}) [{}]\n",
                    a.id, a.name, a.kind, kind
                ));
            }
        }
        s.push('\n');
    }

    let tasks = l.tasks_of_req(&r.id);
    if !tasks.is_empty() {
        s.push_str("## 任务拆分\n");
        for t in tasks {
            s.push_str(&format!("- {} {} [{}]\n", t.id, t.title, t.state));
        }
        s.push('\n');
    }

    let revs = l.reviews_of_req(&r.id);
    if !revs.is_empty() {
        s.push_str("## 最近审查意见\n");
        for v in revs.iter().rev().take(3) {
            s.push_str(&format!("- [{} {}]\n", v.model, v.created));
            for ln in v.text.lines() {
                s.push_str(&format!("  {}\n", ln));
            }
        }
        s.push('\n');
    }

    s.push_str("---\n请按上面的验收标准逐条实现，并在完成后逐条自查。\n");
    Some(s)
}
