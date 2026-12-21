# ledger — 工坊台账（Rust 版 · 全局命令）

游戏开发台账：**资产 · 需求 · 任务 · AI 交接包**。
全屏 TUI（布局/风格参考 [yazi](https://github.com/sxyazi/yazi) 与 `top`），另带命令行子命令。

## 安装 / 构建

```bash
cd C:\Users\Gorlan\game-ledger-rs
cargo install --path .        # 安装为全局命令 ledger（~/.cargo/bin/ledger.exe）
```

## 使用

```bash
cd C:\Users\Gorlan\game-ledger-demo    # 含 .wf/ledger.json 的项目目录
ledger                                 # 全屏 TUI（任何目录都能跑）
```

其它子命令：

```
ledger overview                 打印概览
ledger scan [目录]              扫描目录登记资产
ledger asset list | req list | task list
ledger handoff <需求ID>         导出 AI 交接包（Markdown）
ledger dump <tab 1-5> [w] [h]   调试：渲染一帧到 stdout
```

## 键位

| 键 | 作用 |
|---|---|
| `1`–`5` | 切页：概览 / 资产 / 需求 / 任务 / 交接包 |
| `h` `l` / `Tab` `Shift-Tab` | 上一页 / 下一页 |
| `j` `k` / `↑` `↓` | 移动光标 |
| `g` `G` | 首行 / 末行 |
| `x` | 勾选当前需求的下一条验收标准 |
| `s` | 轮转当前项状态（需求→「已完成」受门禁拦截） |
| `r` | 从磁盘重新载入 |
| `q` / `Esc` | 退出 |

## 架构（参考 yazi）

```
src/
  main.rs        入口 + CLI 子命令 + TUI 事件循环（crossterm）
  app.rs         应用状态 + 键位处理（Tab / 光标 / 门禁逻辑）
  data.rs        模型 + JSON 存储 + 派生查询（引用 / 影响 / 缺项）
  handoff.rs     生成 AI 交接包
  ui/
    mod.rs       总布局（header / body / status / hints）
    header.rs    顶部 tab 栏 + 里程碑进度
    body.rs      概览页 / 左右分栏
    list.rs      列表栏（窗口跟随光标，无滚动条）
    preview.rs   预览栏（当前项详情）
    footer.rs    状态栏 + 键位提示
    theme.rs     Catppuccin Mocha 配色
.wf/ledger.json  台账数据文件
```

设计要点：

- **唯一真相源**：`.wf/ledger.json`，TUI 与 CLI 读写同一份。
- **全屏、不滚动**：alternate screen + raw mode；列表只渲染能放下的行，
  超出时窗口跟随光标（相当于 yazi 的滚动行为），不画滚动条。
- **top 式自刷新**：事件循环带 120ms 超时；每 ~3 秒检查磁盘文件变化并重载。
- **门禁写进状态层**：`requirement` 标「已完成」前检查三栏与验收勾选；
  `asset` 改「可用」前检查是否有引用。

## 数据文件

`.wf/ledger.json`（示例，字段同 `src/data.rs`）：

```json
{
  "milestones": [{ "id": "M1", "name": "可玩核心" }],
  "assets": [{ "id": "A-001", "name": "entities.json", "type": "数据",
               "path": "data/entities.json", "state": "草稿",
               "tags": [], "sha": "", "size": 0 }],
  "requirements": [{ "id": "R-001", "title": "...", "do_text": "...",
                     "out_scope": "...", "state": "草稿", "milestone": "M1",
                     "acceptance": [{ "text": "...", "checked": false }] }],
  "tasks": [{ "id": "T-001", "title": "...", "req": "R-001", "state": "待办",
              "produces": ["A-005"], "depends": ["A-002"] }],
  "refs": [{ "src": "A-005", "dst": "A-001" }],
  "reviews": [{ "req": "R-001", "model": "qwen4-max", "text": "...", "created": "..." }]
}
```

## 台账位置（全局命令的关键）

按优先级解析：

1. `$LEDGER_PATH` —— 显式指定
2. 从当前目录向上找 `.wf/ledger.json` —— **项目级**（在项目里跑就是项目台账）
3. `~/.wf/ledger.json` —— **全局**（任何目录跑都有台账）

状态栏左侧会显示当前用的是 `项目` 还是 `全局`。

```bash
ledger init            # 在当前目录建项目台账 .wf/ledger.json
ledger init --global   # 建全局台账 ~/.wf/ledger.json
```

> 注：命令名不用 `wf` 是因为 Windows 系统里有 `C:\Windows\System32\wf.msc`（防火墙），
> cmd/PowerShell 里输入 `wf` 会被它抢走。`ledger` 无冲突。
