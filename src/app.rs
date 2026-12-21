//! 应用状态 + 键位处理（完整 Vim 模态：Normal / Insert / Visual / Command / Search）
use crate::data::*;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::path::PathBuf;

pub const TABS: [&str; 5] = ["概览", "资产", "需求", "任务", "交接包"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKind {
    State,
    Help,
}

/// 表单里的一行
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Title,
    Do,
    Scope,
    Acc(usize),
    AccAdd,
    Req,
    Produces,
    Depends,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FormState {
    pub sel: usize,
    pub editing: Option<String>,
    pub pending_d: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Mode {
    Normal,
    Form(FormState),
    Insert { buf: String, pos: usize },
    Command { buf: String, pos: usize },
    Search { buf: String, pos: usize },
    Visual { anchor: usize, linewise: bool },
    Menu { kind: MenuKind, sel: usize },
}

impl Mode {
    /// 状态栏左下角的模式标记
    pub fn label(&self) -> &'static str {
        match self {
            Mode::Normal => "NORMAL",
            Mode::Form(_) => "FORM",
            Mode::Insert { .. } => "INSERT",
            Mode::Command { .. } => "COMMAND",
            Mode::Search { .. } => "SEARCH",
            Mode::Visual { .. } => "VISUAL",
            Mode::Menu { .. } => "MENU",
        }
    }
}

pub struct App {
    pub ledger: Ledger,
    pub path: PathBuf,
    pub tab: usize,
    pub cursor: [usize; 5],
    pub should_quit: bool,
    pub message: Option<(String, bool)>,
    pub dirty: bool,
    pub filter: String,
    pub search: String,
    pub mode: Mode,
    pending_g: bool,
    pending_op: Option<char>,
    pending_count: String,
    last_change: Option<LastChange>,
    pub search_dir: i32,
    pub editor: Option<crate::editor::Editor>,
    pub loading: bool,
    pub loader: Option<std::sync::mpsc::Receiver<Ledger>>,
    pub pending_yazi: Option<std::path::PathBuf>,
    history: Vec<String>,
    history_pos: usize,
    yank: Option<String>,
    undo: Vec<String>,
    redo: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InputAction {
    Continue,
    Submit,
    Cancel,
}

/// 用 `.` 重复的上一次修改
#[derive(Clone, Debug)]
enum LastChange {
    Delete(usize),
    Toggle,
}

impl App {
    pub fn new() -> Self {
        let path = find_ledger_path();
        // 启动先出界面，台账在后台线程里读
        let (tx, rx) = std::sync::mpsc::channel();
        let p2 = path.clone();
        std::thread::spawn(move || {
            let l = Ledger::load(&p2);
            let _ = tx.send(l);
        });
        let ledger = Ledger::default();
        App {
            ledger,
            path,
            tab: 0,
            cursor: [0; 5],
            should_quit: false,
            message: None,
            dirty: false,
            filter: String::new(),
            search: String::new(),
            mode: Mode::Normal,
            pending_g: false,
            pending_op: None,
            pending_count: String::new(),
            last_change: None,
            search_dir: 1,
            editor: None,
            pending_yazi: None,
            loading: true,
            loader: Some(rx),
            history: Vec::new(),
            history_pos: 0,
            yank: None,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// 主循环每帧调用：后台加载好了就接上
    pub fn poll_loader(&mut self) {
        if let Some(rx) = &self.loader {
            if let Ok(l) = rx.try_recv() {
                self.ledger = l;
                self.loading = false;
                self.loader = None;
            }
        }
    }

    pub fn is_global(&self) -> bool {
        self.path == global_path()
    }

    // ---------------------------------------------------------- 撤销

    pub fn snapshot_public(&mut self) {
        self.snapshot();
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn apply_external(&mut self, p: &std::path::Path) {
        match std::fs::read_to_string(p) {
            Ok(txt) => {
                if crate::editor::apply_doc(self, &txt) {
                    self.message = Some(("已从 Vim 回填".into(), false));
                }
            }
            Err(e) => self.message = Some((format!("读取失败: {e}"), true)),
        }
        let _ = std::fs::remove_file(p);
    }

    /// Enter / E：打开内嵌 Vim 编辑器（进程内）
    pub fn open_external(&mut self) {
        // 资产页：Enter 用系统文件管理器打开（选中该文件）
        if self.tab == 1 {
            if let Some(a) = self.real_index().and_then(|i| self.ledger.assets.get(i)).cloned() {
                // 相对路径按「台账文件所在项目根目录」解析（.wf/..）
                let root = self
                    .path
                    .parent()
                    .and_then(|p| p.parent())
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
                let mut abs = if std::path::Path::new(&a.path).is_absolute() {
                    std::path::PathBuf::from(&a.path)
                } else {
                    root.join(&a.path)
                };
                if !abs.exists() {
                    if let Ok(d) = std::env::current_dir() {
                        let alt = d.join(&a.path);
                        if alt.exists() {
                            abs = alt;
                        }
                    }
                }
                if !abs.exists() {
                    self.message = Some((format!("文件不存在: {}", abs.display()), true));
                    return;
                }
                // 优先 yazi（若在 PATH 里），否则用资源管理器
                let has_yazi = std::env::var("PATH")
                    .map(|p| {
                        std::env::split_paths(&p).any(|d| {
                            d.join("yazi.exe").exists() || d.join("yazi").exists()
                        })
                    })
                    .unwrap_or(false);
                if has_yazi {
                    self.pending_yazi = Some(abs.clone());
                } else {
                    let win = abs.to_string_lossy().replace('/', "\\");
                    let _ = std::process::Command::new("explorer")
                        .arg(format!("/select,{}", win))
                        .spawn();
                    self.message = Some((format!("已在文件管理器打开 {}", a.path), false));
                }
            }
            return;
        }
        if self.tab == 0 || self.tab == 4 {
            self.message = Some(("当前页不能编辑".into(), true));
            return;
        }
        let Some((name, doc)) = crate::editor::render_doc(self) else {
            self.message = Some(("没有可编辑的项".into(), true));
            return;
        };
        let title = format!("{} · {}", name.trim_end_matches(".md"), self.current_label().map(|(_, n)| n).unwrap_or_default());
        self.editor = Some(crate::editor::Editor::new(title, &doc));
    }

    /// 关闭内嵌编辑器并回填
    pub fn close_editor(&mut self) {
        if let Some(ed) = self.editor.take() {
            if ed.dirty {
                let txt = ed.text();
                if crate::editor::apply_doc(self, &txt) {
                    self.message = Some(("已从编辑器回填（:w 生效）".into(), false));
                }
            }
        }
    }

    fn snapshot(&mut self) {
        if let Ok(s) = serde_json::to_string(&self.ledger) {
            self.undo.push(s);
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }

    pub fn undo(&mut self) {
        if let Some(s) = self.undo.pop() {
            if let Ok(cur) = serde_json::to_string(&self.ledger) {
                self.redo.push(cur);
            }
            if let Ok(l) = serde_json::from_str::<Ledger>(&s) {
                self.ledger = l;
                self.dirty = true;
                self.message = Some(("已撤销".into(), false));
            }
        } else {
            self.message = Some(("没有可撤销的操作".into(), true));
        }
    }

    pub fn redo(&mut self) {
        if let Some(s) = self.redo.pop() {
            if let Ok(cur) = serde_json::to_string(&self.ledger) {
                self.undo.push(cur);
            }
            if let Ok(l) = serde_json::from_str::<Ledger>(&s) {
                self.ledger = l;
                self.dirty = true;
                self.message = Some(("已重做".into(), false));
            }
        } else {
            self.message = Some(("没有可重做的操作".into(), true));
        }
    }

    // ---------------------------------------------------------- 存取

    pub fn reload(&mut self) {
        self.ledger = Ledger::load(&self.path);
        for c in self.cursor.iter_mut() {
            *c = 0;
        }
        self.dirty = false;
        self.undo.clear();
        self.redo.clear();
        self.message = Some(("已重新载入".into(), false));
    }

    pub fn flush(&mut self) {
        if self.dirty {
            if let Err(e) = self.ledger.save(&self.path) {
                self.message = Some((format!("保存失败: {e}"), true));
            } else {
                self.dirty = false;
                self.message = Some((format!("已写入 {}", self.path.display()), false));
            }
        } else {
            self.message = Some(("没有需要保存的修改".into(), true));
        }
    }

    // ---------------------------------------------------------- 视图

    pub fn visible(&self) -> Vec<usize> {
        let f = self.filter.to_lowercase();
        let hit = |s: &str| f.is_empty() || s.to_lowercase().contains(&f);
        match self.tab {
            1 => (0..self.ledger.assets.len())
                .filter(|&i| {
                    let a = &self.ledger.assets[i];
                    hit(&a.id) || hit(&a.name) || hit(&a.kind) || hit(&a.state)
                })
                .collect(),
            2 | 4 => (0..self.ledger.requirements.len())
                .filter(|&i| {
                    let r = &self.ledger.requirements[i];
                    hit(&r.id) || hit(&r.title) || hit(&r.state)
                })
                .collect(),
            3 => (0..self.ledger.tasks.len())
                .filter(|&i| {
                    let t = &self.ledger.tasks[i];
                    hit(&t.id) || hit(&t.title) || hit(&t.state)
                })
                .collect(),
            _ => vec![],
        }
    }

    pub fn list_len(&self) -> usize {
        self.visible().len()
    }

    pub fn cur(&self) -> usize {
        self.cursor[self.tab].min(self.list_len().saturating_sub(1))
    }

    pub fn real_index(&self) -> Option<usize> {
        self.visible().get(self.cur()).copied()
    }

    /// 某可见行是否命中搜索词（用于高亮）
    pub fn is_match(&self, vis_pos: usize) -> bool {
        if self.search.is_empty() {
            return false;
        }
        let q = self.search.to_lowercase();
        let Some(&i) = self.visible().get(vis_pos) else {
            return false;
        };
        match self.tab {
            1 => {
                let a = &self.ledger.assets[i];
                a.name.to_lowercase().contains(&q) || a.id.to_lowercase().contains(&q)
            }
            2 | 4 => {
                let r = &self.ledger.requirements[i];
                r.title.to_lowercase().contains(&q) || r.id.to_lowercase().contains(&q)
            }
            3 => {
                let t = &self.ledger.tasks[i];
                t.title.to_lowercase().contains(&q) || t.id.to_lowercase().contains(&q)
            }
            _ => false,
        }
    }

    pub fn move_cursor(&mut self, delta: i32) {
        let n = self.list_len();
        if n == 0 {
            self.cursor[self.tab] = 0;
            return;
        }
        let cur = self.cur() as i32;
        self.cursor[self.tab] = (cur + delta).clamp(0, n as i32 - 1) as usize;
    }

    pub fn set_cursor(&mut self, v: usize) {
        let n = self.list_len();
        self.cursor[self.tab] = if n == 0 { 0 } else { v.min(n - 1) };
    }

    pub fn set_tab(&mut self, t: usize) {
        self.tab = t % TABS.len();
        self.filter.clear();
        self.message = None;
    }

    pub fn state_options(&self) -> &'static [&'static str] {
        match self.tab {
            1 => &ASSET_STATES,
            2 => &REQ_STATES,
            3 => &TASK_STATES,
            _ => &[],
        }
    }

    pub fn current_label(&self) -> Option<(String, String)> {
        let i = self.real_index()?;
        match self.tab {
            1 => self.ledger.assets.get(i).map(|a| (a.id.clone(), a.name.clone())),
            2 | 4 => self.ledger.requirements.get(i).map(|r| (r.id.clone(), r.title.clone())),
            3 => self.ledger.tasks.get(i).map(|t| (t.id.clone(), t.title.clone())),
            _ => None,
        }
    }

    // ---------------------------------------------------------- 按键入口

    pub fn on_key(&mut self, k: KeyEvent) {
        // 内嵌编辑器优先接管按键
        if let Some(ed) = self.editor.as_mut() {
            ed.handle(k);
            if ed.quit {
                self.close_editor();
            }
            return;
        }
        match self.mode.clone() {
            Mode::Form(f) => return self.on_form(k, f),
            Mode::Insert { buf, pos } => return self.on_insert(k, buf, pos),
            Mode::Command { buf, pos } => return self.on_command(k, buf, pos),
            Mode::Search { buf, pos } => return self.on_search(k, buf, pos),
            Mode::Visual { anchor, linewise } => return self.on_visual(k, anchor, linewise),
            Mode::Menu { kind, sel } => return self.on_menu(k, kind, sel),
            Mode::Normal => {}
        }
        self.on_normal(k);
    }

    fn on_normal(&mut self, k: KeyEvent) {
        // Ctrl 组合
        if k.modifiers.contains(KeyModifiers::CONTROL) {
            match k.code {
                KeyCode::Char('c') => self.should_quit = true,
                KeyCode::Char('d') => self.move_cursor(10),
                KeyCode::Char('u') => self.move_cursor(-10),
                KeyCode::Char('f') => self.move_cursor(20),
                KeyCode::Char('b') => self.move_cursor(-20),
                KeyCode::Char('r') => self.redo(),
                KeyCode::Char('o') => { /* 简化：无 jumplist */ }
                _ => {}
            }
            return;
        }

        // 数字前缀
        if let KeyCode::Char(c @ '0'..='9') = k.code {
            // `0` 在无计数时是「跳到首页签」
            if c == '0' && self.pending_count.is_empty() && self.pending_op.is_none() {
                self.set_tab(0);
                return;
            }
            if !(c == '0' && self.pending_count.is_empty()) {
                self.pending_count.push(c);
                return;
            }
        }
        let count: usize = self.pending_count.parse().unwrap_or(0);
        let cnt = if count == 0 { 1 } else { count };

        // ---------- 操作符 + 动作 ----------
        if let Some(op) = self.pending_op.take() {
            self.pending_count.clear();
            self.run_operator(op, k, cnt);
            return;
        }

        // gg
        if self.pending_g {
            self.pending_g = false;
            if k.code == KeyCode::Char('g') {
                self.set_cursor(0);
            }
            self.pending_count.clear();
            return;
        }

        // 操作符起始
        match k.code {
            KeyCode::Char('d') | KeyCode::Char('y') | KeyCode::Char('c') => {
                self.pending_op = Some(match k.code {
                    KeyCode::Char('d') => 'd',
                    KeyCode::Char('y') => 'y',
                    _ => 'c',
                });
                return;
            }
            _ => {}
        }

        match k.code {
            // 计数 + 移动
            KeyCode::Char('j') | KeyCode::Down => {
                self.move_cursor(cnt as i32);
                self.pending_count.clear();
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.move_cursor(-(cnt as i32));
                self.pending_count.clear();
            }
            KeyCode::Char('w') => {
                // word = 下一项（vim 的 w）
                self.move_cursor(cnt as i32);
                self.pending_count.clear();
            }
            KeyCode::Char('b') => {
                self.move_cursor(-(cnt as i32));
                self.pending_count.clear();
            }
            KeyCode::Char('h') | KeyCode::Left => {
                self.set_tab(self.tab + TABS.len() - 1);
                self.pending_count.clear();
            }
            KeyCode::Char('l') | KeyCode::Right => {
                self.set_tab(self.tab + 1);
                self.pending_count.clear();
            }
            KeyCode::Char('$') | KeyCode::End => {
                self.set_tab(TABS.len() - 1);
                self.pending_count.clear();
            }
            KeyCode::Tab => self.set_tab(self.tab + 1),
            KeyCode::BackTab => self.set_tab(self.tab + TABS.len() - 1),
            KeyCode::Char(c @ '1'..='5') if count == 0 => {
                self.set_tab(c as usize - '1' as usize);
            }
            KeyCode::Char('g') => {
                self.pending_g = true;
                return;
            }
            KeyCode::Char('G') => {
                if count > 0 {
                    self.set_cursor(count.saturating_sub(1));
                } else {
                    self.set_cursor(usize::MAX);
                }
                self.pending_count.clear();
            }
            KeyCode::Char('H') => {
                self.move_cursor(-10 * cnt as i32);
                self.pending_count.clear();
            }
            KeyCode::Char('M') => {
                self.set_cursor(self.list_len() / 2);
                self.pending_count.clear();
            }
            KeyCode::Char('L') => {
                self.set_cursor(usize::MAX);
                self.pending_count.clear();
            }

            // x = 删除当前行（vim: 删除字符）
            KeyCode::Char('x') => {
                self.delete_range(self.cur(), self.cur() + cnt - 1);
                self.last_change = Some(LastChange::Delete(cnt));
                self.pending_count.clear();
            }
            // 验收勾选（类 vim 插件里的 toggle）
            KeyCode::Char(' ') => {
                self.toggle_acceptance();
                self.last_change = Some(LastChange::Toggle);
                self.pending_count.clear();
            }
            KeyCode::Char('u') => self.undo(),
            KeyCode::Char('p') => self.paste(true),
            KeyCode::Char('P') => self.paste(false),
            KeyCode::Char('.') => self.repeat_change(),
            KeyCode::Char('*') => self.search_under_cursor(),
            KeyCode::Char('n') => self.search_next(self.search_dir),
            KeyCode::Char('N') => self.search_next(-self.search_dir),

            // 编辑
            KeyCode::Char('i') | KeyCode::Char('a') => {
                self.open_form();
                self.pending_count.clear();
            }
            // 外接 Vim 编辑（yazi 的 Enter 语义）
            KeyCode::Enter | KeyCode::Char('E') => {
                self.open_external();
                self.pending_count.clear();
            }
            KeyCode::Char('o') => { self.new_item(true); self.pending_count.clear(); }
            KeyCode::Char('O') => { self.new_item(false); self.pending_count.clear(); }
            KeyCode::Char('J') => { self.move_item(1); self.pending_count.clear(); }
            KeyCode::Char('K') => { self.move_item(-1); self.pending_count.clear(); }

            // 可视
            KeyCode::Char('v') | KeyCode::Char('V') => {
                if self.list_len() == 0 {
                    self.message = Some(("当前页没有可选择的项".into(), true));
                } else {
                    self.mode = Mode::Visual {
                        anchor: self.cur(),
                        linewise: k.code == KeyCode::Char('V'),
                    };
                }
                self.pending_count.clear();
            }
            // 搜索 / 命令
            KeyCode::Char('/') => {
                self.search_dir = 1;
                self.mode = Mode::Search { buf: String::new(), pos: 0 };
            }
            KeyCode::Char('?') => {
                self.search_dir = -1;
                self.mode = Mode::Search { buf: String::new(), pos: 0 };
            }
            KeyCode::Char(':') => self.mode = Mode::Command { buf: String::new(), pos: 0 },

            // 其他
            KeyCode::Char('~') | KeyCode::F(1) => {
                self.mode = Mode::Menu { kind: MenuKind::Help, sel: 0 };
            }
            KeyCode::Char('R') | KeyCode::F(5) => self.reload(),
            KeyCode::Char('q') => self.request_quit(),
            KeyCode::Esc => {
                if !self.search.is_empty() && self.search_dir != 1 {
                    self.search_dir = 1;
                } else if !self.search.is_empty() {
                    self.search.clear();
                } else if !self.filter.is_empty() {
                    self.filter.clear();
                } else {
                    self.request_quit();
                }
                self.pending_count.clear();
                self.pending_op = None;
            }
            KeyCode::Char(_) | _ => {
                self.pending_count.clear();
            }
        }
    }

    /// 操作符 + 动作：dd / dj / dk / dG / dgg / dw / yy / cc ...
    fn run_operator(&mut self, op: char, k: KeyEvent, cnt: usize) {
        let cur = self.cur();
        let n = self.list_len();
        if n == 0 {
            return;
        }
        let (lo, hi, is_line) = match k.code {
            KeyCode::Char('d') | KeyCode::Char('y') | KeyCode::Char('c') => {
                // d/x 在 vim 里是整行；这里 d 后跟 d 也是整行
                if k.code == KeyCode::Char('c') && op != 'c' {
                    return;
                }
                (cur, (cur + cnt - 1).min(n - 1), true)
            }
            KeyCode::Char('j') | KeyCode::Down => (cur, (cur + cnt).min(n - 1), true),
            KeyCode::Char('k') | KeyCode::Up => (cur.saturating_sub(cnt), cur, true),
            KeyCode::Char('w') => (cur, (cur + cnt - 1).min(n - 1), true),
            KeyCode::Char('b') => (cur.saturating_sub(cnt - 1), cur, true),
            KeyCode::Char('G') => (cur, n - 1, true),
            KeyCode::Char('g') => {
                // dgg：需要第二下 g
                self.pending_g = true;
                (cur, cur, true)
            }
            KeyCode::Char('$') => (cur, n - 1, true),
            _ => (cur, cur, true),
        };
        let _ = is_line;
        match op {
            'd' => {
                self.delete_range(lo, hi);
                self.last_change = Some(LastChange::Delete(hi - lo + 1));
            }
            'y' => self.yank_range(lo, hi),
            'c' => {
                self.open_form();
            }
            _ => {}
        }
    }

    fn repeat_change(&mut self) {
        match self.last_change.clone() {
            Some(LastChange::Delete(n)) => {
                let cur = self.cur();
                self.delete_range(cur, cur + n - 1);
            }
            Some(LastChange::Toggle) => self.toggle_acceptance(),
            None => self.message = Some(("没有可重复的修改".into(), true)),
        }
    }

    /// `*` 搜索当前项标题
    fn search_under_cursor(&mut self) {
        let Some((_, name)) = self.current_label() else { return };
        self.search = name;
        self.search_dir = 1;
        if !self.jump_to_match(1) {
            self.message = Some((format!("未找到「{}」", self.search), true));
        }
    }

    /// J / K：把当前项下移 / 上移
    fn move_item(&mut self, dir: i32) {
        if self.tab == 0 || self.tab == 4 || self.list_len() == 0 {
            self.message = Some(("当前页不能移动".into(), true));
            return;
        }
        let Some(i) = self.real_index() else { return };
        let j = i as i32 + dir;
        if j < 0 {
            return;
        }
        let j = j as usize;
        self.snapshot();
        match self.tab {
            1 => {
                if j < self.ledger.assets.len() {
                    self.ledger.assets.swap(i, j);
                }
            }
            2 | 4 => {
                if j < self.ledger.requirements.len() {
                    self.ledger.requirements.swap(i, j);
                }
            }
            3 => {
                if j < self.ledger.tasks.len() {
                    self.ledger.tasks.swap(i, j);
                }
            }
            _ => {}
        }
        self.dirty = true;
        self.move_cursor(dir);
    }

    // ---------------------------------------------------------- Insert

    /// `i` 打开字段编辑表单（第一行直接进入编辑态）
    fn open_form(&mut self) {
        if self.tab == 0 || self.tab == 4 || self.list_len() == 0 {
            self.message = Some(("当前页没有可编辑的项".into(), true));
            return;
        }
        let first = self.field_text(self.form_fields()[0]);
        self.mode = Mode::Form(FormState {
            sel: 0,
            editing: Some(first),
            pending_d: false,
        });
    }

    // ---------------------------------------------------------- Form

    pub fn form_fields(&self) -> Vec<Field> {
        match self.tab {
            1 => vec![Field::Title],
            2 | 4 => {
                let mut v = vec![Field::Title, Field::Do, Field::Scope];
                let n = self
                    .real_index()
                    .and_then(|i| self.ledger.requirements.get(i))
                    .map(|r| r.acceptance.len())
                    .unwrap_or(0);
                for i in 0..n {
                    v.push(Field::Acc(i));
                }
                v.push(Field::AccAdd);
                v
            }
            3 => vec![Field::Title, Field::Req, Field::Produces, Field::Depends],
            _ => vec![],
        }
    }

    pub fn field_text(&self, f: Field) -> String {
        let Some(i) = self.real_index() else { return String::new() };
        match (f, self.tab) {
            (Field::Title, 1) => self.ledger.assets.get(i).map(|a| a.name.clone()).unwrap_or_default(),
            (Field::Title, 2) | (Field::Title, 4) => {
                self.ledger.requirements.get(i).map(|r| r.title.clone()).unwrap_or_default()
            }
            (Field::Title, 3) => self.ledger.tasks.get(i).map(|t| t.title.clone()).unwrap_or_default(),
            (Field::Do, _) => self.ledger.requirements.get(i).map(|r| r.do_text.clone()).unwrap_or_default(),
            (Field::Scope, _) => self.ledger.requirements.get(i).map(|r| r.out_scope.clone()).unwrap_or_default(),
            (Field::Acc(k), _) => self
                .ledger
                .requirements
                .get(i)
                .and_then(|r| r.acceptance.get(k))
                .map(|a| a.text.clone())
                .unwrap_or_default(),
            (Field::Req, _) => self.ledger.tasks.get(i).map(|t| t.req.clone()).unwrap_or_default(),
            (Field::Produces, _) => self.ledger.tasks.get(i).map(|t| t.produces.join(", ")).unwrap_or_default(),
            (Field::Depends, _) => self.ledger.tasks.get(i).map(|t| t.depends.join(", ")).unwrap_or_default(),
            _ => String::new(),
        }
    }

    pub fn field_checked(&self, f: Field) -> bool {
        if let Field::Acc(k) = f {
            if let Some(i) = self.real_index() {
                if let Some(r) = self.ledger.requirements.get(i) {
                    return r.acceptance.get(k).map(|a| a.checked).unwrap_or(false);
                }
            }
        }
        false
    }

    fn set_field(&mut self, f: Field, v: String) {
        let Some(i) = self.real_index() else { return };
        let v = v.trim().to_string();
        match (f, self.tab) {
            (Field::Title, 1) => {
                if let Some(a) = self.ledger.assets.get_mut(i) {
                    a.name = v;
                }
            }
            (Field::Title, 2) | (Field::Title, 4) => {
                if let Some(r) = self.ledger.requirements.get_mut(i) {
                    r.title = v;
                }
            }
            (Field::Title, 3) => {
                if let Some(t) = self.ledger.tasks.get_mut(i) {
                    t.title = v;
                }
            }
            (Field::Do, _) => {
                if let Some(r) = self.ledger.requirements.get_mut(i) {
                    r.do_text = v;
                }
            }
            (Field::Scope, _) => {
                if let Some(r) = self.ledger.requirements.get_mut(i) {
                    r.out_scope = v;
                }
            }
            (Field::Acc(k), _) => {
                if let Some(r) = self.ledger.requirements.get_mut(i) {
                    if let Some(a) = r.acceptance.get_mut(k) {
                        a.text = v;
                    }
                }
            }
            (Field::AccAdd, _) => {
                if let Some(r) = self.ledger.requirements.get_mut(i) {
                    r.acceptance.push(Acceptance { text: v, checked: false });
                }
            }
            (Field::Req, _) => {
                if let Some(t) = self.ledger.tasks.get_mut(i) {
                    t.req = v;
                }
            }
            (Field::Produces, _) => {
                if let Some(t) = self.ledger.tasks.get_mut(i) {
                    t.produces = split_ids(&v);
                }
            }
            (Field::Depends, _) => {
                if let Some(t) = self.ledger.tasks.get_mut(i) {
                    t.depends = split_ids(&v);
                }
            }
            _ => {}
        }
    }

    fn on_form(&mut self, k: KeyEvent, mut f: FormState) {
        let fields = self.form_fields();
        if fields.is_empty() {
            self.mode = Mode::Normal;
            return;
        }
        // --- 正在编辑某一行 ---
        if let Some(mut buf) = f.editing.take() {
            match k.code {
                KeyCode::Esc => {
                    f.editing = None;
                }
                KeyCode::Enter => {
                    let field = fields[f.sel.min(fields.len() - 1)];
                    self.snapshot();
                    if field == Field::AccAdd {
                        // 新增验收标准：插入后把光标移到新行
                        let before = self
                            .real_index()
                            .and_then(|i| self.ledger.requirements.get(i))
                            .map(|r| r.acceptance.len())
                            .unwrap_or(0);
                        self.set_field(field, buf);
                        f.editing = None;
                        f.sel = 3 + before; // 指向刚加的那条
                    } else {
                        self.set_field(field, buf);
                        f.editing = None;
                        self.dirty = true;
                    }
                    self.mode = Mode::Form(f);
                    return;
                }
                KeyCode::Backspace => {
                    buf.pop();
                    f.editing = Some(buf);
                }
                KeyCode::Char(c) => {
                    buf.push(c);
                    f.editing = Some(buf);
                }
                _ => {
                    f.editing = Some(buf);
                }
            }
            self.mode = Mode::Form(f);
            return;
        }

        // --- 表单导航 ---
        match k.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.mode = Mode::Normal;
                return;
            }
            KeyCode::Char('j') | KeyCode::Down => {
                f.sel = (f.sel + 1).min(fields.len() - 1);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                f.sel = f.sel.saturating_sub(1);
            }
            KeyCode::Char('i') | KeyCode::Char('a') | KeyCode::Enter => {
                let field = fields[f.sel];
                f.editing = Some(match field {
                    Field::AccAdd => String::new(),
                    _ => self.field_text(field),
                });
            }
            KeyCode::Char('x') | KeyCode::Char(' ') => {
                if let Field::Acc(idx) = fields[f.sel] {
                    self.snapshot();
                    if let Some(i) = self.real_index() {
                        if let Some(r) = self.ledger.requirements.get_mut(i) {
                            if let Some(a) = r.acceptance.get_mut(idx) {
                                a.checked = !a.checked;
                                self.dirty = true;
                            }
                        }
                    }
                }
            }
            KeyCode::Char('o') => {
                // 在验收标准区域新增一条
                let add_at = fields.iter().position(|x| *x == Field::AccAdd).unwrap_or(fields.len() - 1);
                f.sel = add_at;
                f.editing = Some(String::new());
            }
            KeyCode::Char('d') => {
                if f.pending_d {
                    f.pending_d = false;
                    if let Field::Acc(idx) = fields[f.sel] {
                        self.snapshot();
                        if let Some(i) = self.real_index() {
                            if let Some(r) = self.ledger.requirements.get_mut(i) {
                                if idx < r.acceptance.len() {
                                    r.acceptance.remove(idx);
                                    self.dirty = true;
                                    f.sel = f.sel.min(fields.len().saturating_sub(2));
                                }
                            }
                        }
                    }
                } else {
                    f.pending_d = true;
                }
            }
            _ => {
                f.pending_d = false;
            }
        }
        self.mode = Mode::Form(f);
    }


    /// 单行输入的通用编辑（返回新的 buf/pos）
    fn edit_input(&mut self, k: KeyEvent, mut buf: String, mut pos: usize) -> (String, usize, InputAction) {
        if k.modifiers.contains(KeyModifiers::CONTROL) {
            match k.code {
                KeyCode::Char('w') => {
                    // 删掉前一个词
                    let mut i = pos;
                    while i > 0 && buf.as_bytes()[i - 1] == b' ' { i -= 1; }
                    while i > 0 && buf.as_bytes()[i - 1] != b' ' { i -= 1; }
                    buf.replace_range(i..pos, "");
                    pos = i;
                }
                KeyCode::Char('u') => {
                    buf.replace_range(0..pos, "");
                    pos = 0;
                }
                KeyCode::Char('a') => pos = 0,
                KeyCode::Char('e') => pos = buf.len(),
                _ => {}
            }
            return (buf, pos, InputAction::Continue);
        }
        match k.code {
            KeyCode::Esc => return (buf, pos, InputAction::Cancel),
            KeyCode::Enter => return (buf, pos, InputAction::Submit),
            KeyCode::Backspace => {
                if pos > 0 {
                    buf.remove(pos - 1);
                    pos -= 1;
                }
            }
            KeyCode::Delete => {
                if pos < buf.len() {
                    buf.remove(pos);
                }
            }
            KeyCode::Left => pos = pos.saturating_sub(1),
            KeyCode::Right => pos = (pos + 1).min(buf.len()),
            KeyCode::Home => pos = 0,
            KeyCode::End => pos = buf.len(),
            KeyCode::Char(c) => {
                buf.insert(pos, c);
                pos += c.len_utf8();
            }
            _ => {}
        }
        (buf, pos, InputAction::Continue)
    }

    fn on_insert(&mut self, k: KeyEvent, buf: String, pos: usize) {
        let (buf, pos, act) = self.edit_input(k, buf, pos);
        match act {
            InputAction::Submit => {
                self.mode = Mode::Normal;
                self.apply_rename(buf);
            }
            InputAction::Cancel => self.mode = Mode::Normal,
            InputAction::Continue => self.mode = Mode::Insert { buf, pos },
        }
    }

    fn apply_rename(&mut self, new_name: String) {
        let name = new_name.trim().to_string();
        if name.is_empty() {
            self.message = Some(("名字不能为空".into(), true));
            return;
        }
        let Some(i) = self.real_index() else { return };
        self.snapshot();
        match self.tab {
            1 => {
                if let Some(a) = self.ledger.assets.get_mut(i) {
                    a.name = name.clone();
                }
            }
            2 | 4 => {
                if let Some(r) = self.ledger.requirements.get_mut(i) {
                    r.title = name.clone();
                }
            }
            3 => {
                if let Some(t) = self.ledger.tasks.get_mut(i) {
                    t.title = name.clone();
                }
            }
            _ => return,
        }
        self.dirty = true;
        self.message = Some((format!("已重命名为「{name}」"), false));
    }

    // ---------------------------------------------------------- Command

    fn on_command(&mut self, k: KeyEvent, buf: String, pos: usize) {
        // 上下翻命令历史
        if k.code == KeyCode::Up || k.code == KeyCode::Down {
            self.cmd_history(k.code == KeyCode::Up);
            return;
        }
        let (buf, pos, act) = self.edit_input(k, buf, pos);
        match act {
            InputAction::Submit => {
                self.mode = Mode::Normal;
                if !buf.trim().is_empty() {
                    self.history.push(buf.clone());
                    self.history_pos = self.history.len();
                }
                self.run_command(&buf);
            }
            InputAction::Cancel => self.mode = Mode::Normal,
            InputAction::Continue => self.mode = Mode::Command { buf, pos },
        }
    }

    fn cmd_history(&mut self, up: bool) {
        if self.history.is_empty() {
            return;
        }
        if up {
            self.history_pos = self.history_pos.saturating_sub(1);
        } else {
            self.history_pos = (self.history_pos + 1).min(self.history.len());
        }
        let buf = if self.history_pos >= self.history.len() {
            String::new()
        } else {
            self.history[self.history_pos].clone()
        };
        let pos = buf.len();
        self.mode = Mode::Command { buf, pos };
    }

    fn run_command(&mut self, line: &str) {
        let cmd = line.trim();
        if cmd.is_empty() {
            return;
        }
        // 数字 → 跳到第 N 行
        if let Ok(n) = cmd.parse::<usize>() {
            self.set_cursor(n.saturating_sub(1));
            return;
        }
        let mut it = cmd.splitn(2, char::is_whitespace);
        let c = it.next().unwrap_or("");
        let arg = it.next().unwrap_or("").trim();
        match c {
            "w" => self.flush(),
            "q" => self.request_quit(),
            "wq" | "x" => {
                self.flush();
                self.should_quit = true;
            }
            "q!" => self.should_quit = true,
            "e" | "e!" => self.reload(),
            "state" => {
                if arg.is_empty() {
                    self.mode = Mode::Menu { kind: MenuKind::State, sel: 0 };
                } else {
                    let opts = self.state_options();
                    match opts.iter().position(|s| *s == arg) {
                        Some(i) => self.apply_state(i),
                        None => {
                            self.message = Some((
                                format!("未知状态「{arg}」，可选: {}", opts.join(" / ")),
                                true,
                            ));
                        }
                    }
                }
            }
            "scan" => {
                let n = crate::scan_and_register(".", &self.path);
                match n {
                    Ok((a, u)) => {
                        self.ledger = Ledger::load(&self.path);
                        self.message = Some((format!("扫描完成：新增 {a}，变更 {u}"), false));
                    }
                    Err(e) => self.message = Some((format!("扫描失败: {e}"), true)),
                }
            }
            "handoff" => self.set_tab(4),
            "help" => self.mode = Mode::Menu { kind: MenuKind::Help, sel: 0 },
            "cat" | "kinds" => {
                if arg.is_empty() {
                    let kc: Vec<String> = self
                        .ledger
                        .kind_counts()
                        .iter()
                        .map(|(k, n)| format!("{k} {n}"))
                        .collect();
                    self.message = Some((format!("分类: {}", kc.join(" · ")), false));
                } else {
                    self.tab = 1;
                    self.filter = arg.to_string();
                    self.set_cursor(0);
                    self.message = Some((format!("按分类过滤「{arg}」"), false));
                }
            }
            "filter" => {
                self.filter = arg.to_string();
                self.set_cursor(0);
                if arg.is_empty() {
                    self.message = Some(("已清除过滤".into(), false));
                } else {
                    self.message = Some((format!("过滤「{arg}」"), false));
                }
            }
            "noh" => {
                self.search.clear();
                self.message = Some(("已清除搜索高亮".into(), false));
            }
            other => self.message = Some((format!("未知命令: {other}"), true)),
        }
    }

    // ---------------------------------------------------------- Search

    fn on_search(&mut self, k: KeyEvent, buf: String, pos: usize) {
        let (buf, pos, act) = self.edit_input(k, buf, pos);
        match act {
            InputAction::Submit => {
                self.mode = Mode::Normal;
                self.search = buf.clone();
                if buf.is_empty() {
                    return;
                }
                // incsearch 语义：边输边高亮；回车时跳到首个命中
                if !self.jump_to_match(self.search_dir) {
                    self.message = Some((format!("未找到「{buf}」"), true));
                }
            }
            InputAction::Cancel => self.mode = Mode::Normal,
            InputAction::Continue => {
                // 边输边高亮当前输入
                self.search = buf.clone();
                self.mode = Mode::Search { buf, pos };
            }
        }
    }

    fn jump_to_match(&mut self, dir: i32) -> bool {
        let n = self.list_len() as i32;
        if n == 0 || self.search.is_empty() {
            return false;
        }
        let start = self.cur() as i32;
        for step in 1..=n {
            let pos = ((start + dir * step) % n + n) % n;
            if self.is_match(pos as usize) {
                self.cursor[self.tab] = pos as usize;
                return true;
            }
        }
        false
    }

    fn search_next(&mut self, dir: i32) {
        if self.search.is_empty() {
            self.message = Some(("先用 / 搜索".into(), true));
            return;
        }
        if !self.jump_to_match(dir) {
            self.message = Some(("没有更多匹配".into(), true));
        }
    }

    // ---------------------------------------------------------- Visual

    fn on_visual(&mut self, k: KeyEvent, anchor: usize, linewise: bool) {
        match k.code {
            KeyCode::Esc | KeyCode::Char('v') | KeyCode::Char('V') => self.mode = Mode::Normal,
            KeyCode::Char('j') | KeyCode::Down => self.move_cursor(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_cursor(-1),
            KeyCode::Char('d') | KeyCode::Char('x') => {
                self.mode = Mode::Normal;
                self.delete_range(anchor, self.cur());
            }
            KeyCode::Char('y') => {
                self.mode = Mode::Normal;
                self.yank_range(anchor, self.cur());
            }
            KeyCode::Char(':') => {
                self.mode = Mode::Command { buf: String::new(), pos: 0 };
            }
            _ => {
                let _ = linewise;
            }
        }
    }

    // ---------------------------------------------------------- Menu

    /// 退出前检查未保存（类 vim：:q 不放行，:q! 才强退）
    fn request_quit(&mut self) {
        if self.dirty {
            self.message = Some(("有未保存修改：:w 保存  :wq 保存并退出  :q! 放弃".into(), true));
        } else {
            self.should_quit = true;
        }
    }

    fn on_menu(&mut self, k: KeyEvent, kind: MenuKind, sel: usize) {
        let n = match kind {
            MenuKind::State => self.state_options().len(),
            MenuKind::Help => 0,
        };
        match k.code {
            KeyCode::Esc | KeyCode::Char('q') => self.mode = Mode::Normal,
            KeyCode::Char('j') | KeyCode::Down if n > 0 => {
                self.mode = Mode::Menu { kind, sel: (sel + 1) % n };
            }
            KeyCode::Char('k') | KeyCode::Up if n > 0 => {
                self.mode = Mode::Menu { kind, sel: (sel + n - 1) % n };
            }
            KeyCode::Enter => {
                self.mode = Mode::Normal;
                if kind == MenuKind::State {
                    self.apply_state(sel);
                }
            }
            _ if kind == MenuKind::Help => self.mode = Mode::Normal,
            _ => {}
        }
    }

    // ---------------------------------------------------------- 动作

    fn delete_current(&mut self) {
        if self.tab == 0 || self.tab == 4 || self.list_len() == 0 {
            self.message = Some(("当前页没有可删除的项".into(), true));
            return;
        }
        let c = self.cur();
        self.delete_range(c, c);
    }

    fn delete_range(&mut self, a: usize, b: usize) {
        if self.tab == 0 || self.tab == 4 || self.list_len() == 0 {
            self.message = Some(("当前页没有可删除的项".into(), true));
            return;
        }
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        let vis = self.visible();
        let mut real: Vec<usize> = vis.get(lo..=hi).unwrap_or(&[]).to_vec();
        real.sort_unstable();
        if real.is_empty() {
            return;
        }
        self.snapshot();
        let n = real.len();
        for (removed, &i) in real.iter().rev().enumerate() {
            let idx = i - removed;
            match self.tab {
                1 => {
                    if let Some(a) = self.ledger.assets.get(idx).cloned() {
                        self.ledger.assets.remove(idx);
                        self.ledger.refs.retain(|r| r.src != a.id && r.dst != a.id);
                        for t in self.ledger.tasks.iter_mut() {
                            t.produces.retain(|x| x != &a.id);
                            t.depends.retain(|x| x != &a.id);
                        }
                    }
                }
                2 | 4 => {
                    if let Some(r) = self.ledger.requirements.get(idx).cloned() {
                        self.ledger.requirements.remove(idx);
                        for t in self.ledger.tasks.iter_mut() {
                            if t.req == r.id {
                                t.req.clear();
                            }
                        }
                        self.ledger.reviews.retain(|v| v.req != r.id);
                    }
                }
                3 => {
                    self.ledger.tasks.remove(idx);
                }
                _ => {}
            }
        }
        self.dirty = true;
        let after = self.list_len();
        self.set_cursor(lo.min(after.saturating_sub(1)));
        self.message = Some((format!("已删除 {n} 项  (u 撤销)"), false));
    }

    fn yank_current(&mut self) {
        self.yank_range(self.cur(), self.cur());
    }

    fn yank_range(&mut self, a: usize, b: usize) {
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        let vis = self.visible();
        let Some(sel) = vis.get(lo..=hi) else { return };
        let i = sel[0];
        let kind = self.tab;
        let json = match kind {
            1 => serde_json::to_string(&self.ledger.assets[i]).ok(),
            2 | 4 => serde_json::to_string(&self.ledger.requirements[i]).ok(),
            3 => serde_json::to_string(&self.ledger.tasks[i]).ok(),
            _ => None,
        };
        if let Some(j) = json {
            self.yank = Some(format!("{kind}:{j}"));
            self.message = Some(("已复制到寄存器（p 粘贴）".into(), false));
        }
    }

    fn paste(&mut self, after: bool) {
        let Some(y) = self.yank.clone() else {
            self.message = Some(("寄存器为空".into(), true));
            return;
        };
        let (kind, json) = match y.split_once(':') {
            Some((k, j)) => (k.parse::<usize>().unwrap_or(0), j.to_string()),
            None => return,
        };
        if kind != self.tab {
            self.message = Some(("寄存器内容与当前页类型不一致".into(), true));
            return;
        }
        let at = if after {
            self.real_index().map(|i| i + 1).unwrap_or(0)
        } else {
            self.real_index().unwrap_or(0)
        };
        self.snapshot();
        match kind {
            1 => {
                if let Ok(mut a) = serde_json::from_str::<Asset>(&json) {
                    let id = self.ledger.next_id("A");
                    a.id = id;
                    self.ledger.assets.insert(at, a);
                }
            }
            2 | 4 => {
                if let Ok(mut r) = serde_json::from_str::<Requirement>(&json) {
                    let id = self.ledger.next_id("R");
                    r.id = id;
                    self.ledger.requirements.insert(at, r);
                }
            }
            3 => {
                if let Ok(mut t) = serde_json::from_str::<Task>(&json) {
                    let id = self.ledger.next_id("T");
                    t.id = id;
                    self.ledger.tasks.insert(at, t);
                }
            }
            _ => {}
        }
        self.dirty = true;
        self.message = Some(("已粘贴（新编号）".into(), false));
    }

    /// o / O 新建
    fn new_item(&mut self, below: bool) {
        match self.tab {
            2 | 4 => {
                let id = self.ledger.next_id("R");
                self.snapshot();
                let at = if below {
                    self.real_index().map(|i| i + 1).unwrap_or(self.ledger.requirements.len())
                } else {
                    self.real_index().unwrap_or(self.ledger.requirements.len())
                };
                let r = Requirement {
                    id: id.clone(),
                    title: String::new(),
                    do_text: String::new(),
                    out_scope: String::new(),
                    state: "草稿".into(),
                    milestone: self
                        .ledger
                        .milestones
                        .first()
                        .map(|m| m.id.clone())
                        .unwrap_or_default(),
                    acceptance: vec![],
                };
                self.ledger.requirements.insert(at, r);
                self.filter.clear();
                self.dirty = true;
                self.set_cursor(at);
                self.mode = Mode::Form(FormState {
                    sel: 0,
                    editing: Some(String::new()),
                    pending_d: false,
                });
                self.message = Some((format!("新建 {id}：输入标题，回车确认"), false));
            }
            3 => {
                let id = self.ledger.next_id("T");
                self.snapshot();
                let at = if below {
                    self.real_index().map(|i| i + 1).unwrap_or(self.ledger.tasks.len())
                } else {
                    self.real_index().unwrap_or(self.ledger.tasks.len())
                };
                self.ledger.tasks.insert(
                    at,
                    Task {
                        id: id.clone(),
                        title: String::new(),
                        req: String::new(),
                        state: "待办".into(),
                        produces: vec![],
                        depends: vec![],
                    },
                );
                self.filter.clear();
                self.dirty = true;
                self.set_cursor(at);
                self.mode = Mode::Form(FormState {
                    sel: 0,
                    editing: Some(String::new()),
                    pending_d: false,
                });
                self.message = Some((format!("新建 {id}：输入标题"), false));
            }
            _ => {
                self.message = Some(("资产由 :scan 登记，这里不能新建".into(), true));
            }
        }
    }

    fn toggle_acceptance(&mut self) {
        if self.tab != 2 {
            self.message = Some(("验收标准只在「需求」页可勾选".into(), true));
            return;
        }
        let Some(i) = self.real_index() else { return };
        let Some(req) = self.ledger.requirements.get(i) else { return };
        if req.acceptance.is_empty() {
            let id = req.id.clone();
            self.message = Some((format!("{id} 没有验收标准"), true));
            return;
        }
        let rid = req.id.clone();
        self.snapshot();
        let Some(req) = self.ledger.requirements.get_mut(i) else { return };
        let msg = if let Some(a) = req.acceptance.iter_mut().find(|a| !a.checked) {
            a.checked = true;
            format!("{rid} ☑ {}", a.text)
        } else if let Some(a) = req.acceptance.last_mut() {
            a.checked = false;
            format!("{rid} ☐ {}", a.text)
        } else {
            return;
        };
        self.message = Some((msg, false));
        self.dirty = true;
    }

    fn apply_state(&mut self, sel: usize) {
        let opts = self.state_options();
        let Some(nxt) = opts.get(sel).copied() else { return };
        let Some(i) = self.real_index() else { return };
        match self.tab {
            1 => {
                let (id, name, cur) = {
                    let a = &self.ledger.assets[i];
                    (a.id.clone(), a.name.clone(), a.state.clone())
                };
                if nxt == "可用" && !self.ledger.incoming(&id).is_empty() {
                    let n = self.ledger.incoming(&id).len();
                    self.message = Some((
                        format!("✗ {id} {name} 被 {n} 处引用，不能直接改「可用」"),
                        true,
                    ));
                    return;
                }
                self.snapshot();
                if let Some(a) = self.ledger.assets.get_mut(i) {
                    a.state = nxt.to_string();
                }
                self.dirty = true;
                self.message = Some((format!("{id} 状态: {cur} → {nxt}"), false));
            }
            2 => {
                let (id, cur) = {
                    let r = &self.ledger.requirements[i];
                    (r.id.clone(), r.state.clone())
                };
                if nxt == "已完成" {
                    if let Some(reason) = self.ledger.block_done(&self.ledger.requirements[i]) {
                        self.message = Some((format!("✗ {id} 不能标记完成：{reason}"), true));
                        return;
                    }
                }
                self.snapshot();
                if let Some(r) = self.ledger.requirements.get_mut(i) {
                    r.state = nxt.to_string();
                }
                self.dirty = true;
                self.message = Some((format!("{id} 状态: {cur} → {nxt}"), false));
            }
            3 => {
                let (id, cur) = {
                    let t = &self.ledger.tasks[i];
                    (t.id.clone(), t.state.clone())
                };
                self.snapshot();
                if let Some(t) = self.ledger.tasks.get_mut(i) {
                    t.state = nxt.to_string();
                }
                self.dirty = true;
                self.message = Some((format!("{id} 状态: {cur} → {nxt}"), false));
            }
            _ => {}
        }
    }
}

/// 把 "A-001, A-002" / "A-001、A-002" 拆成 ID 列表
pub fn split_ids(s: &str) -> Vec<String> {
    s.split(|c| c == ',' || c == '、' || c == ' ')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}
