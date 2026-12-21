//! 内嵌 Vim 编辑器：进程内的行缓冲 + Vim 动作，不调用任何外部程序
use crate::app::{split_ids, App};
use crate::data::*;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EdMode {
    Normal,
    Insert,
    Visual,
    Command,
    Search,
}

impl EdMode {
    pub fn label(&self) -> &'static str {
        match self {
            EdMode::Normal => "NORMAL",
            EdMode::Insert => "INSERT",
            EdMode::Visual => "VISUAL",
            EdMode::Command => "COMMAND",
            EdMode::Search => "SEARCH",
        }
    }
}

pub struct Editor {
    pub title: String,
    pub lines: Vec<String>,
    pub row: usize,
    pub col: usize,
    pub mode: EdMode,
    pub input: String,
    pub top: usize,
    pub message: String,
    pub dirty: bool,
    pub quit: bool,
    /// `:w` 时置位，由 App 取走并回填
    pub save_requested: bool,
    undo: Vec<(Vec<String>, usize, usize)>,
    redo: Vec<(Vec<String>, usize, usize)>,
    op: Option<char>,
    pending_g: bool,
    count: String,
    anchor: Option<(usize, usize)>,
    yank: Vec<String>,
    search: String,
    search_dir: i32,
}

impl Editor {
    pub fn new(title: String, text: &str) -> Self {
        let lines: Vec<String> = text.lines().map(|s| s.to_string()).collect();
        Editor {
            title,
            lines: if lines.is_empty() { vec![String::new()] } else { lines },
            row: 0,
            col: 0,
            mode: EdMode::Normal,
            input: String::new(),
            top: 0,
            message: String::new(),
            dirty: false,
            quit: false,
            save_requested: false,
            undo: Vec::new(),
            redo: Vec::new(),
            op: None,
            pending_g: false,
            count: String::new(),
            anchor: None,
            yank: Vec::new(),
            search: String::new(),
            search_dir: 1,
        }
    }

    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    fn snap(&mut self) {
        self.undo.push((self.lines.clone(), self.row, self.col));
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn cur(&self) -> usize {
        self.col.min(self.line_len())
    }

    fn line_len(&self) -> usize {
        self.lines[self.row].chars().count()
    }

    fn clamp(&mut self) {
        if self.row >= self.lines.len() {
            self.row = self.lines.len().saturating_sub(1);
        }
        let n = self.line_len();
        if self.col > n {
            self.col = n;
        }
    }

    // ---------------------------------------------------------- 按键

    pub fn handle(&mut self, k: KeyEvent) {
        match self.mode {
            EdMode::Insert => self.insert_key(k),
            EdMode::Command => self.command_key(k),
            EdMode::Search => self.search_key(k),
            EdMode::Visual => self.visual_key(k),
            EdMode::Normal => self.normal_key(k),
        }
    }

    fn normal_key(&mut self, k: KeyEvent) {
        // 计数
        if let KeyCode::Char(c @ '0'..='9') = k.code {
            if !(c == '0' && self.count.is_empty()) {
                self.count.push(c);
                return;
            }
        }
        let n: usize = self.count.parse().unwrap_or(0);
        let cnt = if n == 0 { 1 } else { n };

        // 操作符 + 动作
        if let Some(op) = self.op.take() {
            self.count.clear();
            self.with_motion(op, k, cnt);
            return;
        }
        if self.pending_g {
            self.pending_g = false;
            if k.code == KeyCode::Char('g') {
                self.row = 0;
                self.col = 0;
            }
            self.count.clear();
            return;
        }

        match k.code {
            KeyCode::Char('d') | KeyCode::Char('y') | KeyCode::Char('c') => {
                self.op = match k.code {
                    KeyCode::Char('d') => Some('d'),
                    KeyCode::Char('y') => Some('y'),
                    _ => Some('c'),
                };
                return;
            }
            _ => {}
        }

        match k.code {
            KeyCode::Char('h') | KeyCode::Left => {
                self.col = self.col.saturating_sub(cnt);
                self.count.clear();
            }
            KeyCode::Char('l') | KeyCode::Right => {
                self.col = (self.col + cnt).min(self.line_len());
                self.count.clear();
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.row = (self.row + cnt).min(self.lines.len() - 1);
                self.clamp();
                self.count.clear();
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.row = self.row.saturating_sub(cnt);
                self.clamp();
                self.count.clear();
            }
            KeyCode::Char('0') | KeyCode::Home => {
                self.col = 0;
                self.count.clear();
            }
            KeyCode::Char('$') | KeyCode::End => {
                self.col = self.line_len();
                self.count.clear();
            }
            KeyCode::Char('^') => {
                let line = &self.lines[self.row];
                self.col = line.find(|c| c != ' ').map(|b| line[..b].chars().count()).unwrap_or(0);
                self.count.clear();
            }
            KeyCode::Char('g') => {
                self.pending_g = true;
                return;
            }
            KeyCode::Char('G') => {
                if n > 0 {
                    self.row = (n - 1).min(self.lines.len() - 1);
                } else {
                    self.row = self.lines.len() - 1;
                }
                self.clamp();
                self.count.clear();
            }
            KeyCode::Char('w') => {
                for _ in 0..cnt {
                    self.word_forward();
                }
                self.count.clear();
            }
            KeyCode::Char('b') => {
                for _ in 0..cnt {
                    self.word_back();
                }
                self.count.clear();
            }
            KeyCode::Char('e') => {
                for _ in 0..cnt {
                    self.word_end();
                }
                self.count.clear();
            }

            // 进入插入
            KeyCode::Char('i') => {
                self.mode = EdMode::Insert;
                self.count.clear();
            }
            KeyCode::Char('a') => {
                if self.line_len() > 0 {
                    self.col = (self.cur() + 1).min(self.line_len());
                }
                self.mode = EdMode::Insert;
                self.count.clear();
            }
            KeyCode::Char('A') => {
                self.col = self.line_len();
                self.mode = EdMode::Insert;
                self.count.clear();
            }
            KeyCode::Char('I') => {
                self.col = 0;
                self.mode = EdMode::Insert;
                self.count.clear();
            }
            KeyCode::Char('o') => {
                self.snap();
                let at = self.row + 1;
                self.lines.insert(at, String::new());
                self.row = at;
                self.col = 0;
                self.dirty = true;
                self.mode = EdMode::Insert;
                self.count.clear();
            }
            KeyCode::Char('O') => {
                self.snap();
                self.lines.insert(self.row, String::new());
                self.col = 0;
                self.dirty = true;
                self.mode = EdMode::Insert;
                self.count.clear();
            }

            // 删除
            KeyCode::Char('x') | KeyCode::Delete => {
                let len = self.line_len();
                if len > 0 {
                    self.snap();
                    let c = self.cur().min(len - 1);
                    let mut chars: Vec<char> = self.lines[self.row].chars().collect();
                    for _ in 0..cnt.min(chars.len().saturating_sub(c)) {
                        chars.remove(c);
                    }
                    self.lines[self.row] = chars.into_iter().collect();
                    self.dirty = true;
                    self.clamp();
                }
                self.count.clear();
            }
            KeyCode::Char('p') => {
                self.paste(true);
                self.count.clear();
            }
            KeyCode::Char('P') => {
                self.paste(false);
                self.count.clear();
            }
            KeyCode::Char('u') => {
                self.undo();
                self.count.clear();
            }
            KeyCode::Char('v') => {
                self.mode = EdMode::Visual;
                self.anchor = Some((self.row, self.col));
                self.count.clear();
            }
            KeyCode::Char('/') => {
                self.mode = EdMode::Search;
                self.input.clear();
                self.search_dir = 1;
            }
            KeyCode::Char('?') => {
                self.mode = EdMode::Search;
                self.input.clear();
                self.search_dir = -1;
            }
            KeyCode::Char('n') => {
                self.search_next(self.search_dir);
                self.count.clear();
            }
            KeyCode::Char('N') => {
                self.search_next(-self.search_dir);
                self.count.clear();
            }
            KeyCode::Char(':') => {
                self.mode = EdMode::Command;
                self.input.clear();
                self.count.clear();
            }
            KeyCode::Esc => {
                self.count.clear();
                self.op = None;
                self.message.clear();
            }
            _ => self.count.clear(),
        }
        self.clamp();
    }

    /// 操作符 + 动作
    fn with_motion(&mut self, op: char, k: KeyEvent, cnt: usize) {
        let (r0, c0) = (self.row, self.cur());
        let (r1, c1, linewise) = match k.code {
            KeyCode::Char('d') | KeyCode::Char('y') | KeyCode::Char('c') => {
                (r0, c0, true)
            }
            KeyCode::Char('j') | KeyCode::Down => ((r0 + cnt).min(self.lines.len() - 1), c0, true),
            KeyCode::Char('k') | KeyCode::Up => (r0.saturating_sub(cnt), c0, true),
            KeyCode::Char('w') => {
                let mut e = (r0, c0);
                for _ in 0..cnt {
                    let (r, c) = self.find_word_forward(r0, c0);
                    let _ = (r, c);
                    break;
                }
                // 简化：w 作为到词尾
                let l = self.lines[r0].clone();
                let chars: Vec<char> = l.chars().collect();
                let mut c = c0;
                while c < chars.len() && !chars[c].is_whitespace() {
                    c += 1;
                }
                (r0, c, false)
            }
            KeyCode::Char('$') | KeyCode::Char('D') => (r0, self.line_len(), false),
            KeyCode::Char('G') => (self.lines.len() - 1, c0, true),
            KeyCode::Char('g') => {
                self.pending_g = true;
                (r0, c0, true)
            }
            _ => (r0, c0, true),
        };
        match op {
            'd' => {
                self.snap();
                if linewise {
                    let (a, b) = if r0 <= r1 { (r0, r1) } else { (r1, r0) };
                    self.yank = self.lines[a..=b].to_vec();
                    for _ in a..=b {
                        if self.lines.len() > 1 {
                            self.lines.remove(a);
                        } else {
                            self.lines[a].clear();
                        }
                    }
                    self.row = a.min(self.lines.len() - 1);
                    self.col = 0;
                } else {
                    let lo = c0.min(c1);
                    let hi = c0.max(c1);
                    self.yank = vec![self.lines[r0].clone()];
                    let chars: Vec<char> = self.lines[r0].chars().collect();
                    let mut out: Vec<char> = chars[..lo].to_vec();
                    out.extend_from_slice(&chars[hi.min(chars.len())..]);
                    self.lines[r0] = out.into_iter().collect();
                    self.col = lo;
                }
                self.dirty = true;
            }
            'y' => {
                let (a, b) = if r0 <= r1 { (r0, r1) } else { (r1, r0) };
                self.yank = self.lines[a..=b].to_vec();
                self.message = format!("已复制 {} 行", self.yank.len());
            }
            'c' => {
                self.mode = EdMode::Insert;
            }
            _ => {}
        }
        self.clamp();
    }

    fn find_word_forward(&self, r: usize, c: usize) -> (usize, usize) {
        let chars: Vec<char> = self.lines[r].chars().collect();
        let mut i = c;
        while i < chars.len() && !chars[i].is_whitespace() {
            i += 1;
        }
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() && r + 1 < self.lines.len() {
            (r + 1, 0)
        } else {
            (r, i)
        }
    }

    fn word_forward(&mut self) {
        let (r, c) = self.find_word_forward(self.row, self.cur());
        self.row = r;
        self.col = c;
    }

    fn word_back(&mut self) {
        let chars: Vec<char> = self.lines[self.row].chars().collect();
        let mut i = self.cur();
        if i == 0 {
            if self.row > 0 {
                self.row -= 1;
                self.col = self.line_len();
            }
            return;
        }
        i -= 1;
        while i > 0 && chars[i].is_whitespace() {
            i -= 1;
        }
        while i > 0 && !chars[i - 1].is_whitespace() {
            i -= 1;
        }
        self.col = i;
    }

    fn word_end(&mut self) {
        let chars: Vec<char> = self.lines[self.row].chars().collect();
        let mut i = self.cur();
        if i + 1 < chars.len() {
            i += 1;
        }
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        while i + 1 < chars.len() && !chars[i + 1].is_whitespace() {
            i += 1;
        }
        self.col = i.min(chars.len());
    }

    fn paste(&mut self, after: bool) {
        if self.yank.is_empty() {
            self.message = "寄存器为空".into();
            return;
        }
        self.snap();
        let at = if after { self.row + 1 } else { self.row };
        for (i, l) in self.yank.clone().into_iter().enumerate() {
            self.lines.insert(at + i, l);
        }
        self.row = at;
        self.dirty = true;
        self.clamp();
    }

    fn undo(&mut self) {
        if let Some((l, r, c)) = self.undo.pop() {
            self.redo.push((self.lines.clone(), self.row, self.col));
            self.lines = l;
            self.row = r;
            self.col = c;
            self.dirty = true;
            self.clamp();
            self.message = "已撤销".into();
        } else {
            self.message = "没有可撤销的操作".into();
        }
    }

    fn redo(&mut self) {
        if let Some((l, r, c)) = self.redo.pop() {
            self.undo.push((self.lines.clone(), self.row, self.col));
            self.lines = l;
            self.row = r;
            self.col = c;
            self.dirty = true;
            self.clamp();
            self.message = "已重做".into();
        }
    }

    // ---------------------------------------------------------- 插入

    fn insert_key(&mut self, k: KeyEvent) {
        if k.modifiers.contains(KeyModifiers::CONTROL) {
            match k.code {
                KeyCode::Char('c') | KeyCode::Char('[') => self.mode = EdMode::Normal,
                KeyCode::Char('w') => {
                    let chars: Vec<char> = self.lines[self.row].chars().collect();
                    let mut i = self.cur();
                    while i > 0 && chars[i - 1].is_whitespace() {
                        i -= 1;
                    }
                    while i > 0 && !chars[i - 1].is_whitespace() {
                        i -= 1;
                    }
                    let mut out: Vec<char> = chars[..i].to_vec();
                    out.extend_from_slice(&chars[self.cur()..]);
                    self.lines[self.row] = out.into_iter().collect();
                    self.col = i;
                    self.dirty = true;
                }
                KeyCode::Char('u') => {
                    let chars: Vec<char> = self.lines[self.row].chars().collect();
                    self.lines[self.row] = chars[self.cur()..].iter().collect();
                    self.col = 0;
                    self.dirty = true;
                }
                _ => {}
            }
            return;
        }
        match k.code {
            KeyCode::Esc => self.mode = EdMode::Normal,
            KeyCode::Enter => {
                self.snap();
                let chars: Vec<char> = self.lines[self.row].chars().collect();
                let c = self.cur();
                let tail: String = chars[c..].iter().collect();
                self.lines[self.row] = chars[..c].iter().collect();
                self.lines.insert(self.row + 1, tail);
                self.row += 1;
                self.col = 0;
                self.dirty = true;
            }
            KeyCode::Backspace => {
                if self.cur() > 0 {
                    self.snap();
                    let chars: Vec<char> = self.lines[self.row].chars().collect();
                    let c = self.cur();
                    let mut out: Vec<char> = chars[..c - 1].to_vec();
                    out.extend_from_slice(&chars[c..]);
                    self.lines[self.row] = out.into_iter().collect();
                    self.col = c - 1;
                    self.dirty = true;
                } else if self.row > 0 {
                    self.snap();
                    let cur_line = self.lines.remove(self.row);
                    self.row -= 1;
                    self.col = self.line_len();
                    self.lines[self.row].push_str(&cur_line);
                    self.dirty = true;
                }
            }
            KeyCode::Delete => {
                let len = self.line_len();
                if self.cur() < len {
                    self.snap();
                    let chars: Vec<char> = self.lines[self.row].chars().collect();
                    let c = self.cur();
                    let mut out: Vec<char> = chars[..c].to_vec();
                    out.extend_from_slice(&chars[c + 1..]);
                    self.lines[self.row] = out.into_iter().collect();
                    self.dirty = true;
                }
            }
            KeyCode::Left => self.col = self.cur().saturating_sub(1),
            KeyCode::Right => self.col = (self.cur() + 1).min(self.line_len()),
            KeyCode::Home => self.col = 0,
            KeyCode::End => self.col = self.line_len(),
            KeyCode::Up => {
                if self.row > 0 {
                    self.row -= 1;
                    self.clamp();
                }
            }
            KeyCode::Down => {
                if self.row + 1 < self.lines.len() {
                    self.row += 1;
                    self.clamp();
                }
            }
            KeyCode::Char(c) => {
                self.snap();
                let chars: Vec<char> = self.lines[self.row].chars().collect();
                let cur = self.cur();
                let mut out: Vec<char> = chars[..cur].to_vec();
                out.push(c);
                out.extend_from_slice(&chars[cur..]);
                self.lines[self.row] = out.into_iter().collect();
                self.col = cur + 1;
                self.dirty = true;
            }
            _ => {}
        }
        self.clamp();
    }

    // ---------------------------------------------------------- 可视

    fn visual_key(&mut self, k: KeyEvent) {
        let Some((ar, ac)) = self.anchor else {
            self.mode = EdMode::Normal;
            return;
        };
        match k.code {
            KeyCode::Esc | KeyCode::Char('v') => {
                self.mode = EdMode::Normal;
                self.anchor = None;
            }
            KeyCode::Char('h') | KeyCode::Left => self.col = self.cur().saturating_sub(1),
            KeyCode::Char('l') | KeyCode::Right => self.col = (self.cur() + 1).min(self.line_len()),
            KeyCode::Char('j') | KeyCode::Down => {
                self.row = (self.row + 1).min(self.lines.len() - 1);
                self.clamp();
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.row = self.row.saturating_sub(1);
                self.clamp();
            }
            KeyCode::Char('d') | KeyCode::Char('x') | KeyCode::Char('y') => {
                let op = if k.code == KeyCode::Char('y') { 'y' } else { 'd' };
                let (r0, c0, r1, c1) = if (ar, ac) <= (self.row, self.cur()) {
                    (ar, ac, self.row, self.cur())
                } else {
                    (self.row, self.cur(), ar, ac)
                };
                if r0 == r1 {
                    let chars: Vec<char> = self.lines[r0].chars().collect();
                    let lo = c0.min(c1);
                    let hi = c0.max(c1) + 1;
                    self.yank = vec![chars[lo..hi.min(chars.len())].iter().collect()];
                    if op == 'd' {
                        self.snap();
                        let mut out: Vec<char> = chars[..lo].to_vec();
                        out.extend_from_slice(&chars[hi.min(chars.len())..]);
                        self.lines[r0] = out.into_iter().collect();
                        self.dirty = true;
                        self.col = lo;
                    }
                } else {
                    self.yank = self.lines[r0..=r1].to_vec();
                    if op == 'd' {
                        self.snap();
                        for _ in r0..=r1 {
                            if self.lines.len() > 1 {
                                self.lines.remove(r0);
                            } else {
                                self.lines[r0].clear();
                            }
                        }
                        self.row = r0.min(self.lines.len() - 1);
                        self.col = 0;
                        self.dirty = true;
                    }
                }
                self.anchor = None;
                self.mode = EdMode::Normal;
                self.clamp();
            }
            _ => {}
        }
    }

    // ---------------------------------------------------------- 命令行 / 搜索

    fn command_key(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Esc => self.mode = EdMode::Normal,
            KeyCode::Enter => {
                let cmd = self.input.clone();
                self.mode = EdMode::Normal;
                self.input.clear();
                self.run_command(&cmd);
            }
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Char(c) => self.input.push(c),
            _ => {}
        }
    }

    fn search_key(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Esc => {
                self.mode = EdMode::Normal;
                self.input.clear();
            }
            KeyCode::Enter => {
                self.search = self.input.clone();
                self.input.clear();
                self.mode = EdMode::Normal;
                self.search_next(self.search_dir);
            }
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Char(c) => self.input.push(c),
            _ => {}
        }
    }

    fn run_command(&mut self, cmd: &str) {
        let c = cmd.trim();
        if c.is_empty() {
            return;
        }
        if let Ok(n) = c.parse::<usize>() {
            self.row = (n.saturating_sub(1)).min(self.lines.len() - 1);
            self.col = 0;
            self.clamp();
            return;
        }
        match c {
            "w" => {
                self.save_requested = true;
                self.message = "已保存".into();
            }
            "q" => {
                if self.dirty {
                    self.message = "有未保存修改：:q! 放弃".into();
                } else {
                    self.quit = true;
                }
            }
            "wq" | "x" => {
                self.save_requested = true;
                self.quit = true;
            }
            "q!" => self.quit = true,
            "u" => self.undo(),
            "redo" => self.redo(),
            other => self.message = format!("未知命令: {other}"),
        }
    }

    fn search_next(&mut self, dir: i32) {
        if self.search.is_empty() {
            self.message = "无用搜索词（/ 搜索）".into();
            return;
        }
        let total = self.lines.len();
        for step in 1..=total {
            let step = step as i32;
            let r = ((self.row as i32 + dir * step) % total as i32 + total as i32) % total as i32;
            let r = r as usize;
            if let Some(byte_idx) = self.lines[r].find(&self.search) {
                let col = self.lines[r][..byte_idx].chars().count();
                self.row = r;
                self.col = col;
                return;
            }
        }
        self.message = format!("未找到「{}」", self.search);
    }
}

// ------------------------------------------------------------------ 与 App 对接

/// 当前条目 -> 文档（供内嵌编辑器打开）
pub fn render_doc(app: &App) -> Option<(String, String)> {
    let i = app.real_index()?;
    match app.tab {
        1 => {
            let a = app.ledger.assets.get(i)?;
            Some((
                format!("{}.md", a.id),
                format!("# {}\n\n## 类型\n{}\n\n## 路径\n{}\n", a.name, a.kind, a.path),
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

/// 回填：编辑器文本 -> ledger 条目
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

    fn key(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
    }

    #[test]
    fn insert_and_delete() {
        let mut e = Editor::new("t".into(), "abc\ndef");
        e.handle(key('j'));
        e.handle(key('x'));
        assert_eq!(e.lines[1], "ef");
        e.handle(key('i'));
        e.handle(key('Z'));
        e.handle(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(e.lines[1], "Zef");
    }

    #[test]
    fn dd_and_undo() {
        let mut e = Editor::new("t".into(), "a\nb\nc");
        e.handle(key('d'));
        e.handle(key('d'));
        assert_eq!(e.lines, vec!["b", "c"]);
        e.handle(key('u'));
        assert_eq!(e.lines, vec!["a", "b", "c"]);
    }

    #[test]
    fn roundtrip_sections() {
        let doc = "# 标题\n\n## 做什么\n做事\n\n## 边界 / 不做\n不做X\n\n## 验收标准\n- [x] A\n- [ ] B\n";
        let (title, secs) = parse_sections(doc);
        assert_eq!(title, "标题");
        let acc = parse_acceptance(secs.iter().find(|(k, _)| k == "验收标准").unwrap().1.as_slice());
        assert_eq!(acc.len(), 2);
        assert!(acc[0].checked);
        assert!(!acc[1].checked);
    }
}
