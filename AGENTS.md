# AGENTS.md — ledger（工坊台账）

> 本仓库会话专用：游戏开发台账工具。改代码前先读这个文件。

## 一句话

给「矮人要塞式殖民地模拟游戏」做开发过程管理的**本地台账工具**：
**资产台账 + 需求三栏 + 任务跟踪 + AI 交接包**，全屏 TUI，Rust。

## 位置

| 东西 | 路径 |
|---|---|
| 源码 | `C:\Users\Gorlan\game-ledger-rs` |
| 全局命令 | `C:\Users\Gorlan\.cargo\bin\ledger.exe`（`cargo install --path .` 安装） |
| 全局台账 | `C:\Users\Gorlan\.wf\ledger.json` |
| 演示项目 | `C:\Users\Gorlan\game-ledger-demo`（含 `data/` `code/` `.wf/ledger.json`） |
| 旧的 Python 原型 | `game-ledger-demo\wf.py`（已废弃，可删） |

## 命令（全局命令叫 `ledger`，不叫 `wf`）

> ⚠ 不能用 `wf`：Windows 自带 `C:\Windows\System32\wf.msc`（防火墙），会抢走命令名。

```bash
ledger                   # 全屏 TUI
ledger init [--global]   # 建项目台账 / 全局台账
ledger overview          # 概览
ledger scan [目录]       # 扫描登记资产
ledger asset|req|task list
ledger handoff <需求ID>  # 导出 AI 交接包（Markdown）
ledger dump <tab 1-5> [w] [h] [cursor]   # 调试：用 TestBackend 渲染一帧到 stdout
```

台账解析顺序：`$LEDGER_PATH` → 向上找 `.wf/ledger.json`（项目级）→ `~/.wf/ledger.json`（全局）。
状态栏左侧显示 `项目` / `全局`。

## 架构（布局与配色参考 yazi，刷新方式参考 top）

```
src/
  main.rs      入口 · CLI 子命令 · TUI 事件循环（crossterm raw mode + alternate screen）
  app.rs       状态 + 键位处理（Tab / 光标 / 门禁）
  data.rs      模型 + JSON 存储 + 派生查询（引用 / 影响 / 缺项）
  handoff.rs   AI 交接包生成
  ui/
    mod.rs     总布局 header(1) / body(min) / status(1) / hints(1)
    header.rs  tab 栏 + 里程碑进度
    body.rs    概览页 / 左右分栏
    list.rs    列表栏（窗口跟随光标，无滚动条）
    preview.rs 预览栏（当前项详情）
    footer.rs  状态栏 + 键位提示
    theme.rs   Catppuccin Mocha
```

硬性设计约束（别违背）：

1. **全屏、不滚动**：只渲染放得下的行；超出用「窗口跟随光标」，不画滚动条，
   底部显示 `… 还有 N 行`。
2. **唯一真相源**：`.wf/ledger.json`。TUI 和 CLI 读写同一份。
3. **门禁写进数据层**：
   - 需求标「已完成」前必须：三栏非空 + 验收标准全部勾选。
   - 资产改「可用」前：若被引用则拦截（提示被谁引用）。
4. **零 C 依赖**：不用 rusqlite 等需要编译 C 的 crate（本机无 MSVC）。
5. **CJK 宽度**：所有对齐都要用 `unicode_width`（`ui::dwidth/pad_trunc/truncate`），
   否则框会歪。

## 数据模型（`.wf/ledger.json`）

`milestones[] / assets[] / requirements[] / tasks[] / refs[] / reviews[]`
字段定义见 `src/data.rs`。要点：

- `requirement.acceptance[]`：`{text, checked}`，是验收标准。
- `requirement.do_text` / `out_scope`：需求三栏的另两栏。
- `task.produces[]` / `task.depends[]` → 存资产 ID。
- `refs[]`：资产间的引用边（`src` 引用 `dst`）。

## 键位（完整 Vim 模态）

模式：`NORMAL` / `INSERT`(i) / `VISUAL`(v V) / `COMMAND`(:) / `SEARCH`(/) / `MENU`

| 类 | 键 | 作用 |
|---|---|---|
| 移动 | `j k` `↑↓` | 上下 |
| | `h l` `Tab` `Shift-Tab` `1-5` | 切页签（`0` 首页 `$` 末页） |
| | `gg` `G` | 首行 / 末行 |
| | `H` `M` `L` | 屏首 / 屏中 / 屏末 |
| | `Ctrl+d/u` `Ctrl+f/b` | 半页 / 整页 |
| 编辑 | `i` `a` | 进 INSERT（编辑当前项标题/名称），Enter 提交 Esc 取消 |
| | `o` `O` | 当前项下方 / 上方新建（进 INSERT 输标题） |
| 删除 | `dd` | 删除当前项（可 `u` 撤销，无需确认弹窗） |
| | `v`/`V` + `d` | 选区删除 |
| 复制 | `yy` | 复制当前项到寄存器 |
| | `p` | 粘贴（自动分配新编号） |
| 撤销 | `u` / `Ctrl+r` | 撤销 / 重做（快照栈，200 步） |
| 验收 | `x` | 勾选/取消验收标准（需求页） |
| 状态 | `:state` | 弹状态选择器，可任意选（含退回草稿） |
| | `:state 可用` | 直接按名字设状态（受门禁拦截） |
| 搜索 | `/pattern` | 搜索并跳到首个匹配，匹配行高亮；`n` `N` 下一个/上一个；`:noh` 清除 |
| 过滤 | `:filter 词` | 过滤当前列表；`:filter` 清除 |
| 命令 | `:w :q :wq :q! :e :scan :handoff :help` | 保存/退出/重载/扫描/导出/帮助 |
| | `:<数字>` | 跳到第 N 行 |
| 其他 | `~` `F1` | 帮助弹层 |
| | `q` | 退出 |

> **绝不自动保存**：只有显式 `:w` / `:wq` 才写盘。周期刷新只从磁盘重读（且仅在未修改时）。`q` 在脏状态下拒绝退出并提示。
> 状态切换不再是循环键（旧版 `s` 轮转 + 门禁导致回不去）：改 `:state` 选择器。
> 误操作有 `u` 撤销，所以 `dd` 不再弹确认。

调试：`ledger dump <tab> <w> <h> <cursor> <keys>` 可模拟按键渲染一帧，
例如 `ledger dump 3 92 14 0 ":state\n"`（Windows 下先 `export MSYS2_ARG_CONV_EXCL='*'`）。

## 数据模型（`.wf/ledger.json`）

`milestones[] / assets[] / requirements[] / tasks[] / refs[] / reviews[]`
字段定义见 `src/data.rs`。要点：

- `requirement.acceptance[]`：`{text, checked}`，是验收标准。
- `requirement.do_text` / `out_scope`：需求三栏的另两栏。
- `task.produces[]` / `task.depends[]` → 存资产 ID。
- `refs[]`：资产间的引用边（`src` 引用 `dst`）。

## 键位（对齐 yazi）

| 键 | 作用 |
|---|---|
| `j/k` `↑/↓` | 移动光标 |
| `h/l` / `Tab` `Shift-Tab` | 上一页 / 下一页 |
| `1`-`5` | 直接跳页签 |
| `gg` / `G` | 首行 / 末行 |
| **`r`** | **重命名当前项**（yazi: rename） |
| **`a`** | **新建**需求 / 任务（yazi: create） |
| **`d`** | **删除**当前项（弹确认，yazi: trash） |
| **`/`** | **过滤**当前列表，`Esc` 清除（yazi: filter） |
| `Space` | 勾选/取消验收标准（需求页） |
| `:` | 命令行：`:state` `:reload` `:scan` `:handoff` `:help` `:q` |
| `c` | 导出交接包到 `.wf/handoff-<需求ID>.md` |
| `R` / `F5` | 重新载入台账 |
| `~` / `F1` | 帮助弹层 |
| `q` | 退出 |

> 状态切换不再是循环键（之前 `s` 轮转 + 门禁导致回不去）：
> 改为 `:state` 弹出状态选择器，可选任意状态，门禁只在不可逆操作上拦。

调试：`ledger dump <tab> <w> <h> <cursor> <keys>` 可模拟按键渲染一帧，
例如 `ledger dump 3 92 12 0 ":state\njj\n"`（Windows 下先 `set MSYS2_ARG_CONV_EXCL=*`）。

## 约定

- 中文注释/文案；UI 文案用中文。
- 构建：`cargo build`（dev）/ `cargo install --path .`（装命令）。
- 验证布局不要靠猜：用 `ledger dump <tab> 96 20` 看渲染结果。
- crates 源已在 `~/.cargo/config.toml` 配了 `rsproxy` 镜像（crates.io 直连不通）。

## 待办 / 下一步

- [ ] 把 `ledger` 接进 Pi：写 `SKILL.md`，让 agent 能直接调 `ledger handoff <id>`
- [ ] 再考虑 Pi 扩展 `registerTool` 原生工具
- [ ] 游戏本体（矮人要塞式 MVP）还没开工，工具是它的副产品


## 内嵌 Vim 编辑器

- 不调用外部进程：编辑器在 ledger 进程内运行（`src/editor.rs` + `src/ui/vimview.rs`）。
- `Enter`/`E` 打开当前条目的 Markdown 文档，编辑器内 `:w` 保存并回填到台账，`:q` 关闭。
- 编辑器键位见 `~` 帮助弹层（h/j/k/l、w/b/e、0/^/$、gg/G、i/a/A/I、o/O、x/X/dd/dw/d$、yy/p/P、u/Ctrl+r、v 可视、/ ? n N、:w :q :wq :q!）。

## 外观

lazygit 风格，Gruvbox Dark（`src/ui/theme.rs`）：顶部标签条（激活项绿色实心）、左右面板圆角框、
选中行整行反白、底部状态条（模式徽标 + 消息 + 位置）与暗色键位提示。

## （历史）外接 Vim

- 源码：`curl` 从 gitee 镜像 `https://gitee.com/mirrors/vim/repository/archive/master.tar.gz` 下载
  （github.com 在本机直连不通，仅 git over HTTPS 可用）。
- 构建：msys2 的 `gcc`（mingw64）+ `make`（`pacman -Sy make`），
  `cd src && make -f Make_ming.mak GUI=no FEATURES=huge` → `vim.exe`（Vim 9.2, 4.4MB）。
- 安装：`vim.exe` → `~/.cargo/bin/vim.exe`；runtime → `~/.vimruntime`（代码里会把它设成 `VIMRUNTIME`）。
- 用法：`ledger` 里按 `Enter`/`E` → TUI 暂停 → vim 打开临时 Markdown（`.wf/edit/<ID>.md`）
  → `:wq` 后解析回填（标题 / 做什么 / 边界 / 验收勾选 / 任务字段）。
- 可用 `LEDGER_EDITOR` 环境变量指定别的编辑器。
- 源码目录：`C:\Users\Gorlan\vimbuild\vim-master`（20MB 下载 + 构建产物，可删）


## 产品定位（已确认）

- demo（`game-ledger-demo`）只保留 ASCII 游戏资产；通用 8 分类只存在于产品代码里。

- 目标：做成**通用游戏资产管理**的开源项目（不只服务于 ASCII 游戏）。
- 资产分类保留通用的 8 大类：`美术 / 模型 / 音乐 / 字体 / 数据 / 代码 / 文本 / 其他`
  （`data.rs: guess_kind` + `ASSET_KINDS`），不要为了 ASCII 游戏收窄。
- ASCII 游戏的资产（符号表 glyph map、实体表、术语表）只是这个通用体系下的一个小分支：
  符号映射表用 `.tsv` → 归「数据」，字符画/文档 → 归「文本」。
- demo 项目：`C:\Users\Gorlan\game-ledger-demo`（含 `assets/glyph/dwarves.tsv` 等 8 个资产）。


## Agent 集成（已做）

- **Skill**：`~/.agents/skills/ledger/SKILL.md`（什么时候该用 ledger、子命令、数据模型、键位）
- **Pi 扩展**：`~/.pi/agent/extensions/ledger.ts` → 注册原生工具
  `ledger_overview / ledger_assets / ledger_reqs / ledger_tasks / ledger_handoff / ledger_scan`
  + 命令 `/ledger-status`
- 验证方式：`pi -p "用 ledger_handoff 取 R-001 的交接包"` → 能直接拿到 Markdown
