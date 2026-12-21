//! 数据层：模型 + JSON 存储 + 派生查询
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Acceptance {
    pub text: String,
    #[serde(default)]
    pub checked: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Asset {
    pub id: String,
    pub name: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    pub path: String,
    pub state: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub sha: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Requirement {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub do_text: String,
    #[serde(default)]
    pub out_scope: String,
    pub state: String,
    #[serde(default)]
    pub milestone: String,
    #[serde(default)]
    pub acceptance: Vec<Acceptance>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Task {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub req: String,
    pub state: String,
    #[serde(default)]
    pub produces: Vec<String>,
    #[serde(default)]
    pub depends: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Ref {
    pub src: String,
    pub dst: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Review {
    pub req: String,
    pub model: String,
    pub text: String,
    pub created: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Milestone {
    pub id: String,
    pub name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Ledger {
    #[serde(default)]
    pub milestones: Vec<Milestone>,
    #[serde(default)]
    pub assets: Vec<Asset>,
    #[serde(default)]
    pub requirements: Vec<Requirement>,
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub refs: Vec<Ref>,
    #[serde(default)]
    pub reviews: Vec<Review>,
}

pub const ASSET_STATES: [&str; 4] = ["草稿", "进行中", "可用", "废弃"];
pub const REQ_STATES: [&str; 4] = ["草稿", "进行中", "已完成", "已取消"];
pub const TASK_STATES: [&str; 4] = ["待办", "进行中", "完成", "阻塞"];

impl Ledger {
    pub fn load(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => Ledger::default(),
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(path, serde_json::to_string_pretty(self).unwrap_or_default())
    }

    // ---- 资产派生 ----
    pub fn asset(&self, id: &str) -> Option<&Asset> {
        self.assets.iter().find(|a| a.id == id)
    }
    pub fn asset_name(&self, id: &str) -> String {
        self.asset(id).map(|a| a.name.clone()).unwrap_or_else(|| id.to_string())
    }
    /// 谁引用了这个资产（入边）
    pub fn incoming(&self, id: &str) -> Vec<&Ref> {
        self.refs.iter().filter(|r| r.dst == id).collect()
    }
    /// 这个资产引用了谁（出边）
    pub fn outgoing(&self, id: &str) -> Vec<&Ref> {
        self.refs.iter().filter(|r| r.src == id).collect()
    }
    /// 产出/依赖某资产的任务
    pub fn tasks_of_asset(&self, id: &str) -> Vec<(&Task, &'static str)> {
        let mut out = vec![];
        for t in &self.tasks {
            if t.produces.iter().any(|x| x == id) {
                out.push((t, "产出"));
            }
            if t.depends.iter().any(|x| x == id) {
                out.push((t, "依赖"));
            }
        }
        out
    }
    /// 与某资产相关的需求（经由任务）
    pub fn reqs_of_asset(&self, id: &str) -> Vec<&Requirement> {
        let mut ids: Vec<&str> = vec![];
        for (t, _) in self.tasks_of_asset(id) {
            if !t.req.is_empty() && !ids.contains(&t.req.as_str()) {
                ids.push(&t.req);
            }
        }
        self.requirements.iter().filter(|r| ids.contains(&r.id.as_str())).collect()
    }

    // ---- 需求派生 ----
    pub fn req(&self, id: &str) -> Option<&Requirement> {
        self.requirements.iter().find(|r| r.id == id)
    }
    pub fn tasks_of_req(&self, id: &str) -> Vec<&Task> {
        self.tasks.iter().filter(|t| t.req == id).collect()
    }
    pub fn reviews_of_req(&self, id: &str) -> Vec<&Review> {
        self.reviews.iter().filter(|v| v.req == id).collect()
    }
    /// 缺项：返回缺失的栏目名
    pub fn missing_fields(&self, r: &Requirement) -> Vec<&'static str> {
        let mut m = vec![];
        if r.do_text.trim().is_empty() {
            m.push("做什么");
        }
        if r.out_scope.trim().is_empty() {
            m.push("边界/不做");
        }
        if r.acceptance.is_empty() {
            m.push("验收标准");
        }
        m
    }
    /// 完成门禁：不满足则返回原因
    pub fn block_done(&self, r: &Requirement) -> Option<String> {
        let miss = self.missing_fields(r);
        if !miss.is_empty() {
            return Some(format!("三栏缺项：{}", miss.join("、")));
        }
        let un = r.acceptance.iter().filter(|a| !a.checked).count();
        if un > 0 {
            return Some(format!("{un} 条验收标准未勾选"));
        }
        None
    }

    pub fn next_id(&self, prefix: &str) -> String {
        let mut max = 0u32;
        let ids: Vec<&str> = match prefix {
            "A" => self.assets.iter().map(|x| x.id.as_str()).collect(),
            "R" => self.requirements.iter().map(|x| x.id.as_str()).collect(),
            "T" => self.tasks.iter().map(|x| x.id.as_str()).collect(),
            _ => vec![],
        };
        for id in ids {
            if let Some(n) = id.split('-').nth(1).and_then(|s| s.parse::<u32>().ok()) {
                if n > max {
                    max = n;
                }
            }
        }
        format!("{prefix}-{:03}", max + 1)
    }

    /// 概览页的待办提醒
    pub fn warnings(&self) -> Vec<String> {
        let mut w = vec![];
        for r in &self.requirements {
            if r.state == "已完成" || r.state == "已取消" {
                continue;
            }
            let m = self.missing_fields(r);
            if !m.is_empty() {
                w.push(format!("{} 三栏缺项: {}", r.id, m.join("、")));
            }
        }
        for a in &self.assets {
            if a.state != "草稿" {
                continue;
            }
            let n = self.incoming(&a.id).len();
            if n > 0 {
                w.push(format!("{} {} 被 {} 处引用，状态仍是草稿", a.id, a.name, n));
            }
        }
        w
    }
}

/// 用户主目录
pub fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 全局台账：~/.wf/ledger.json
pub fn global_path() -> PathBuf {
    home_dir().join(".wf").join("ledger.json")
}

/// 解析顺序：
///   1. $LEDGER_PATH（显式指定）
///   2. 从 cwd 向上找 .wf/ledger.json（项目级）
///   3. ~/.wf/ledger.json（全局）
pub fn find_ledger_path() -> PathBuf {
    if let Some(p) = std::env::var_os("LEDGER_PATH") {
        return PathBuf::from(p);
    }
    if let Ok(cwd) = std::env::current_dir() {
        for dir in cwd.ancestors() {
            let p = dir.join(".wf").join("ledger.json");
            if p.exists() {
                return p;
            }
        }
    }
    global_path()
}

/// 资产大类（游戏资产分类）
pub const ASSET_KINDS: [&str; 8] = ["美术", "模型", "音乐", "字体", "数据", "代码", "文本", "其他"];

/// 按扩展名判断资产类别
pub fn guess_kind(p: &Path) -> &'static str {
    match p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp" | "svg" | "psd" | "ase" | "aseprite"
        | "tga" | "ico" => "美术",
        "fbx" | "obj" | "glb" | "gltf" | "blend" | "dae" | "3ds" => "模型",
        "wav" | "ogg" | "mp3" | "flac" | "mid" | "aiff" | "opus" => "音乐",
        "ttf" | "otf" | "ttc" | "woff" | "woff2" => "字体",
        "json" | "csv" | "tsv" | "yaml" | "yml" | "toml" | "ini" | "xlsx" => "数据",
        "py" | "ts" | "js" | "cs" | "rs" | "go" | "lua" | "c" | "cpp" | "h" => "代码",
        "md" | "txt" | "rst" => "文本",
        _ => "其他",
    }
}

impl Ledger {
    /// 各类别资产数量（按 ASSET_KINDS 顺序，未出现的略过）
    pub fn kind_counts(&self) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = Vec::new();
        for k in ASSET_KINDS {
            let n = self.assets.iter().filter(|a| a.kind == k).count();
            if n > 0 {
                out.push((k.to_string(), n));
            }
        }
        // 未知类别兜底
        for a in &self.assets {
            if !ASSET_KINDS.contains(&a.kind.as_str()) {
                match out.iter_mut().find(|(k, _)| k == &a.kind) {
                    Some((_, n)) => *n += 1,
                    None => out.push((a.kind.clone(), 1)),
                }
            }
        }
        out
    }
}
