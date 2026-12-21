//! 外接 Vim 编辑：把当前条目导出成 Markdown，用真 Vim 改完后回读
use crate::app::App;
use crate::app::split_ids;
use crate::data::*;
use std::path::PathBuf;

/// 找一个可用的 vim
pub fn find_vim() -> Option<PathBuf> {
    if let Ok(v) = std::env::var("LEDGER_EDITOR") {
        let p = PathBuf::from(&v);
        if p.exists() {
            return Some(p);
        }
    }
    // PATH 里的 vim
    if let Ok(paths) = std::env::var("PATH") {
        for dir in std::env::split_paths(&paths) {
            for name in ["vim.exe", "vim", "nvim.exe", "nvim"] {
                let p = dir.join(name);
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    // 兜底：~/.cargo/bin/vim.exe
    let fallback = home_dir().join(".cargo").join("bin").join("vim.exe");
    if fallback.exists() {
        return Some(fallback);
    }
    None
}

/// 当前条目 -> 临时文件内容
pub fn render_doc(app: &App) -> Option<(String, String)> {
    let i = app.real_index()?;
    match app.tab {
        1 => {
            let a = app.ledger.assets.get(i)?;
            Some((
                format!("{}.md", a.id),
                format!(
                    "# {}\n\n## 类型\n{}\n\n## 路径\n{}\n",
                    a.name, a.kind, a.path
                ),
            ))
        }
        2 | 4 => {
            let r = app.ledger.requirements.get(i)?;
            let mut s = String::new();
            s.push_str(&format!("# {}\n\n", r.title));
            s.push_str("## 做什么\n");
            s.push_str(&format!("{}\n\n", r.do_text));
            s.push_str("## 边界 / 不做\n");
            s.push_str(&format!("{}\n\n", r.out_scope));
            s.push_str("## 验收标准\n");
            for a in &r.acceptance {
                s.push_str(&format!("- [{}] {}\n", if a.checked { "x" } else { " " }, a.text));
            }
            s.push_str("\n<!-- 保存并退出（:wq）即回填；验收标准用 - [ ] / - [x] -->\n");
            Some((format!("{}.md", r.id), s))
        }
        3 => {
            let t = app.ledger.tasks.get(i)?;
            Some((
                format!("{}.md", t.id),
                format!(
                    "# {}\n\n## 状态\n{}\n\n## 所属需求\n{}\n\n## 产出资产\n{}\n\n## 依赖资产\n{}\n",
                    t.title,
                    t.state,
                    t.req,
                    t.produces.join(", "),
                    t.depends.join(", ")
                ),
            ))
        }
        _ => None,
    }
}

/// 解析 "## 段落" 形式的文档
pub fn parse_sections(text: &str) -> (String, Vec<(String, Vec<String>)>) {
    let mut sections: Vec<(String, Vec<String>)> = Vec::new();
    let mut title = String::new();
    let mut cur: Option<(String, Vec<String>)> = None;
    for line in text.lines() {
        if line.starts_with("## ") {
            if let Some(c) = cur.take() {
                sections.push(c);
            }
            cur = Some((line[3..].trim().to_string(), Vec::new()));
        } else if line.starts_with("# ") && title.is_empty() {
            title = line[2..].trim().to_string();
        } else if let Some((_, v)) = cur.as_mut() {
            v.push(line.to_string());
        }
    }
    if let Some(c) = cur.take() {
        sections.push(c);
    }
    (title, sections)
}

/// 解析验收标准清单
pub fn parse_acceptance(lines: &[String]) -> Vec<Acceptance> {
    lines
        .iter()
        .filter_map(|l| {
            let t = l.trim();
            let checked = t.starts_with("- [x]") || t.starts_with("- [X]") || t.starts_with("* [x]");
            let unchecked = t.starts_with("- [ ]") || t.starts_with("* [ ]");
            if !checked && !unchecked {
                return None;
            }
            Some(Acceptance {
                text: t[5..].trim().to_string(),
                checked,
            })
        })
        .collect()
}

/// 回读 vim 里改完的内容
pub fn apply_doc(app: &mut App, text: &str) -> bool {
    let Some(i) = app.real_index() else { return false };
    let (title, sections) = parse_sections(text);
    let sec = |name: &str| -> String {
        sections
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.join("\n").trim().to_string())
            .unwrap_or_default()
    };

    app.snapshot_public();
    match app.tab {
        1 => {
            if let Some(a) = app.ledger.assets.get_mut(i) {
                if !title.is_empty() {
                    a.name = title;
                }
            }
        }
        2 | 4 => {
            let acc: Vec<Acceptance> = sections
                .iter()
                .find(|(k, _)| k == "验收标准")
                .map(|(_, v)| parse_acceptance(v))
                .unwrap_or_default();
            if let Some(r) = app.ledger.requirements.get_mut(i) {
                if !title.is_empty() {
                    r.title = title;
                }
                r.do_text = sec("做什么");
                r.out_scope = sec("边界 / 不做");
                r.acceptance = acc;
            }
        }
        3 => {
            if let Some(t) = app.ledger.tasks.get_mut(i) {
                if !title.is_empty() {
                    t.title = title;
                }
                let st = sec("状态");
                if !st.is_empty() {
                    t.state = st;
                }
                t.req = sec("所属需求");
                t.produces = split_ids(&sec("产出资产"));
                t.depends = split_ids(&sec("依赖资产"));
            }
        }
        _ => return false,
    }
    app.mark_dirty();
    true
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_sections() {
        let doc = "# 矮人饥饿时自动找吃的\n\n## 做什么\n饥饿值<30 时找吃的\n\n## 边界 / 不做\n不做食物品质\n\n## 验收标准\n- [x] 触发寻粮\n- [ ] 无存粮处理\n";
        let (title, secs) = parse_sections(doc);
        assert_eq!(title, "矮人饥饿时自动找吃的");
        let acc = parse_acceptance(
            &secs.iter().find(|(k, _)| k == "验收标准").unwrap().1,
        );
        assert_eq!(acc.len(), 2);
        assert!(acc[0].checked);
        assert!(!acc[1].checked);
        assert_eq!(acc[1].text, "无存粮处理");
        let do_sec = secs.iter().find(|(k, _)| k == "做什么").unwrap();
        assert_eq!(do_sec.1.join("\n").trim(), "饥饿值<30 时找吃的");
    }

    #[test]
    fn parse_ignores_plain_lines() {
        let lines = vec!["- [ ] a".to_string(), "随便一行".to_string(), "- [x] b".to_string()];
        let acc = parse_acceptance(&lines);
        assert_eq!(acc.len(), 2);
    }
}
