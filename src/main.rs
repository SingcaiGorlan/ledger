//! wf — 工坊台账 · 游戏开发台账
//! 全屏 TUI（风格参考 yazi / top）+ 命令行子命令
mod app;
mod data;
mod editor;
mod handoff;
mod ui;

use app::App;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::cursor::{Hide, Show};
use crossterm::execute;
use data::*;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // 交互 TUI：`wf` 或 `wf tui`
    match args.first().map(|s| s.as_str()) {
        None | Some("tui") => return run_tui(),
        Some("-h") | Some("--help") => {
            print_help();
            return Ok(());
        }
        Some("-V") | Some("--version") => {
            println!("ledger {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        _ => {}
    }

    match args[0].as_str() {
        "overview" => cli_overview(),
        "init" => cli_init(&args[1..]),
        "scan" => {
            let dir = args.get(1).map(|s| s.as_str()).unwrap_or(".");
            cli_scan(dir)
        }
        "handoff" => match args.get(1) {
            Some(id) => cli_handoff(id),
            None => {
                eprintln!("用法: wf handoff <需求ID>");
                Ok(())
            }
        },
        "asset" => cli_list(&args[1..], "asset"),
        "req" => cli_list(&args[1..], "req"),
        "task" => cli_list(&args[1..], "task"),
        "dump" => cli_dump(&args[1..]),
        other => {
            eprintln!("未知命令: {other}\n");
            print_help();
            Ok(())
        }
    }
}

fn cli_dump(args: &[String]) -> io::Result<()> {
    // 调试用：用 TestBackend 渲染一帧到 stdout（不进入全屏）
    // 用法: ledger dump <tab 1-5> [width] [height] [cursor] [keys]
    let tab: usize = args.first().and_then(|s| s.parse().ok()).unwrap_or(1);
    let w: u16 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(100);
    let h: u16 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(30);
    let cur: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(0);
    let keys: String = args.get(4).cloned().unwrap_or_default();

    let mut app = App::new();
    // 等后台加载完成（dump 不跑主循环）
    for _ in 0..200 {
        app.poll_loader();
        if !app.loading {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.set_tab(tab.clamp(1, 5) - 1);
    app.set_cursor(cur);
    for ch in keys.chars() {
        let code = match ch {
            '\n' => KeyCode::Enter,
            '\x1b' => KeyCode::Esc,
            _ => KeyCode::Char(ch),
        };
        app.on_key(crossterm::event::KeyEvent::new(code, KeyModifiers::NONE));
    }

    let backend = ratatui::backend::TestBackend::new(w, h);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|f| ui::draw(f, &app)).unwrap();
    let buf = terminal.backend().buffer().clone();
    for y in 0..h {
        let mut line = String::new();
        let mut x = 0u16;
        while x < w {
            let sym = buf[(x, y)].symbol();
            if sym.is_empty() {
                x += 1;
                continue;
            }
            line.push_str(sym);
            // 宽字符占两格，跳过后面的占位格
            let cw = unicode_width::UnicodeWidthStr::width(sym).max(1) as u16;
            x += cw;
        }
        println!("{}", line.trim_end());
    }
    Ok(())
}

/// vim 的 runtime 目录（语法/配色）
fn editor_runtime() -> Option<PathBuf> {
    let p = home_dir().join(".vimruntime");
    if p.exists() {
        Some(p)
    } else {
        None
    }
}

fn print_help() {
    println!(
        r#"ledger — 工坊台账 · 游戏开发台账（全局命令）

台账位置（按优先级）:
  1. $LEDGER_PATH              显式指定
  2. 从 cwd 向上找 .wf/ledger.json   项目级
  3. ~/.wf/ledger.json          全局（默认）

用法:
  ledger                      启动全屏 TUI（推荐）
  ledger init                 在当前目录创建项目台账 .wf/ledger.json
  ledger init --global        在 ~/.wf/ledger.json 创建全局台账
  ledger overview             打印概览
  ledger scan [目录]          扫描目录登记资产（默认 .）
  ledger asset list           列出资产
  ledger req list             列出需求
  ledger task list            列出任务
  ledger handoff <需求ID>     导出 AI 交接包（Markdown）

TUI 按键:
  1-5      切换页签（概览/资产/需求/任务/交接包）
  h/l      上一页/下一页          Tab/Shift-Tab 同效
  j/k ↑↓   移动光标               g/G 首行/末行
  x        勾选当前需求的下一条验收标准
  s        轮转当前项状态（需求「已完成」受门禁拦截）
  r        重新载入台账文件
  q/Esc    退出"#
    );
}

fn cli_init(args: &[String]) -> io::Result<()> {
    let global = args.iter().any(|a| a == "--global" || a == "-g");
    let path = if global {
        global_path()
    } else {
        std::env::current_dir()?.join(".wf").join("ledger.json")
    };
    if path.exists() {
        println!("已存在: {}", path.display());
        return Ok(());
    }
    Ledger::default().save(&path)?;
    println!("已创建{}台账: {}", if global { "全局" } else { "项目" }, path.display());
    Ok(())
}

// ------------------------------------------------------------------ TUI

fn run_tui() -> io::Result<()> {
    let mut app = App::new();
    if !app.path.exists() {
        eprintln!(
            "提示: 未找到台账 {}（目录不存在，先运行 `ledger init` 或 `ledger scan`）",
            app.path.display()
        );
    }

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, Hide)?;

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, Show);
        default_hook(info);
    }));

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    let mut tick: u32 = 0;
    loop {
        app.poll_loader();
        terminal.draw(|f| ui::draw(f, &app))?;

        if event::poll(Duration::from_millis(120))? {
            match event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => app.on_key(k),
                Event::Resize(_, _) => terminal.clear()?,
                _ => {}
            }
        }

        // 像 top 一样周期性重绘：只从磁盘重读，绝不自动写盘
        tick += 1;
        if tick % 25 == 0 && !app.dirty {
            let on_disk = Ledger::load(&app.path);
            if serde_json::to_string(&on_disk).ok() != serde_json::to_string(&app.ledger).ok() {
                app.ledger = on_disk;
            }
        }

        if let Some(p) = app.pending_yazi.take() {
            disable_raw_mode()?;
            execute!(io::stdout(), LeaveAlternateScreen, Show)?;
            let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_default();
            let _ = std::process::Command::new("yazi").arg(&dir).status();
            enable_raw_mode()?;
            execute!(io::stdout(), EnterAlternateScreen, Hide)?;
            terminal.clear()?;
        }

        if app.should_quit {
            break;
        }
    }

    // 退出时不保存：未保存的修改只在 :w 时落盘
    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen, Show)?;
    terminal.show_cursor()?;
    Ok(())
}

// ------------------------------------------------------------------ CLI

fn cli_overview() -> io::Result<()> {
    let l = Ledger::load(&find_ledger_path());
    println!("\n 🛠  工坊台账 · 概览\n");
    for m in &l.milestones {
        let reqs: Vec<_> = l.requirements.iter().filter(|r| r.milestone == m.id).collect();
        let done = reqs.iter().filter(|r| r.state == "已完成").count();
        let pct = if reqs.is_empty() { 0 } else { done * 100 / reqs.len() };
        println!(
            "  {}  {:<16} {}{} {}%  ({}/{})",
            m.id,
            m.name,
            "█".repeat(pct / 10),
            "░".repeat(10 - pct / 10),
            pct,
            done,
            reqs.len()
        );
    }
    println!(
        "\n  资产 {}   需求 {}   任务 {}   审查 {}\n",
        l.assets.len(),
        l.requirements.len(),
        l.tasks.len(),
        l.reviews.len()
    );
    let kc: Vec<String> = l.kind_counts().iter().map(|(k, n)| format!("{k} {n}")).collect();
    if !kc.is_empty() {
        println!("  资产分类: {}\n", kc.join(" · "));
    }
    let w = l.warnings();
    if w.is_empty() {
        println!("  ✓ 没有待办提醒");
    } else {
        println!("  ⚠ 待办提醒");
        for x in w {
            println!("    · {x}");
        }
    }
    println!();
    Ok(())
}

fn cli_handoff(id: &str) -> io::Result<()> {
    let l = Ledger::load(&find_ledger_path());
    match handoff::build(&l, id) {
        Some(s) => {
            println!("{s}");
            Ok(())
        }
        None => {
            eprintln!("找不到需求 {id}");
            Ok(())
        }
    }
}

fn cli_list(args: &[String], kind: &str) -> io::Result<()> {
    let l = Ledger::load(&find_ledger_path());
    let _ = args;
    match kind {
        "asset" => {
            println!("\n 资产台账");
            println!(" {:<7}{:<20}{:<6}{:<8}{:<8}", "编号", "名称", "类型", "状态", "引用");
            println!(" {}", "─".repeat(54));
            for a in &l.assets {
                println!(
                    " {:<7}{:<20}{:<6}{:<8}{}/{}",
                    a.id,
                    a.name,
                    a.kind,
                    a.state,
                    l.incoming(&a.id).len(),
                    l.outgoing(&a.id).len()
                );
            }
            println!();
        }
        "req" => {
            println!("\n 需求");
            println!(" {}", "─".repeat(54));
            for r in &l.requirements {
                let d = r.acceptance.iter().filter(|a| a.checked).count();
                let warn = if l.missing_fields(r).is_empty() { "" } else { " ⚠缺项" };
                println!(
                    " {:<7}{:<22}{:<8}{}/{}{}",
                    r.id,
                    r.title,
                    r.state,
                    d,
                    r.acceptance.len(),
                    warn
                );
            }
            println!();
        }
        _ => {
            println!("\n 任务");
            println!(" {}", "─".repeat(54));
            for t in &l.tasks {
                println!(
                    " {:<7}{:<22}{:<8}{:<8}{}",
                    t.id,
                    t.title,
                    if t.req.is_empty() { "—" } else { &t.req },
                    t.state,
                    t.produces.join(",")
                );
            }
            println!();
        }
    }
    Ok(())
}

fn cli_scan(dir: &str) -> io::Result<()> {
    let path = find_ledger_path();
    let (added, updated) = scan_and_register(dir, &path)?;
    let l = Ledger::load(&path);
    println!(
        "扫描 {dir} → 登记 {} 个资产（新增 {}，内容变更 {}）",
        l.assets.len(),
        added,
        updated
    );
    let kc: Vec<String> = l.kind_counts().iter().map(|(k, n)| format!("{k} {n}")).collect();
    if !kc.is_empty() {
        println!(" 分类统计: {}", kc.join(" · "));
    }
    io::stdout().flush().ok();
    Ok(())
}

/// 扫描目录，把文件登记为资产（供 CLI 与 `:scan` 命令共用）
pub fn scan_and_register(dir: &str, ledger_path: &Path) -> io::Result<(usize, usize)> {
    let mut l = Ledger::load(ledger_path);
    let cwd = std::env::current_dir()?;
    let root: PathBuf = cwd.join(dir);

    let mut added = 0usize;
    let mut updated = 0usize;
    let mut files: Vec<PathBuf> = Vec::new();
    collect(&root, &mut files)?;

    for f in files {
        let Ok(bytes) = fs::read(&f) else { continue };
        let mut h = DefaultHasher::new();
        bytes.hash(&mut h);
        let sha = format!("{:012x}", h.finish());
        // 存绝对路径：无论从哪个目录、用哪份台账打开都不会找不到文件
        let rel = f
            .canonicalize()
            .unwrap_or_else(|_| f.clone())
            .to_string_lossy()
            .replace('\\', "/")
            .trim_start_matches("//?/")
            .to_string();
        let name = f.file_name().unwrap_or_default().to_string_lossy().to_string();
        match l.assets.iter_mut().find(|a| a.path == rel) {
            Some(a) => {
                if a.sha != sha {
                    a.sha = sha;
                    a.size = bytes.len() as u64;
                    updated += 1;
                }
            }
            None => {
                let id = l.next_id("A");
                l.assets.push(Asset {
                    id,
                    name,
                    kind: guess_type(&f).to_string(),
                    path: rel,
                    state: "草稿".into(),
                    tags: vec![],
                    sha,
                    size: bytes.len() as u64,
                });
                added += 1;
            }
        }
    }

    l.save(ledger_path)?;
    Ok((added, updated))
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    let skip = [".wf", ".git", "node_modules", "target", "__pycache__", ".venv"];
    for e in fs::read_dir(dir)? {
        let e = e?;
        let p = e.path();
        let nm = e.file_name().to_string_lossy().to_string();
        if skip.contains(&nm.as_str()) {
            continue;
        }
        if p.is_dir() {
            collect(&p, out)?;
        } else if p.is_file() {
            out.push(p);
        }
    }
    Ok(())
}

fn guess_type(p: &Path) -> &'static str {
    data::guess_kind(p)
}
