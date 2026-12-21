---
name: ledger
description: 游戏开发台账（资产 · 需求 · 任务 · AI 交接包）。当用户提到台账、资产、需求、任务、验收标准、交接包、影响分析、里程碑、ledger 命令时使用。
---

# ledger — 游戏开发台账

全局命令 `ledger`（**不是 `wf`**，`wf` 会被 Windows 的 `wf.msc` 抢走）。

## 台账位置

按优先级解析：
1. `$LEDGER_PATH`（显式指定）
2. 从 cwd 向上找 `.wf/ledger.json`（项目级）
3. `~/.wf/ledger.json`（全局）

## 常用子命令（给 agent 直接调用）

```bash
ledger                       # 全屏 TUI（人用，agent 不要调）
ledger overview              # 概览：里程碑进度、计数、待办提醒
ledger asset list            # 资产台账（含分类：美术/模型/音乐/字体/数据/代码/文本/其他）
ledger req list              # 需求列表（含验收进度与缺项标记）
ledger task list             # 任务列表
ledger handoff <需求ID>      # 导出 AI 交接包（Markdown，可直接当 prompt 用）
ledger scan [目录]           # 扫描目录登记资产（按扩展名分类，路径存绝对路径）
ledger init [--global]       # 建项目台账 / 全局台账
ledger dump <tab 1-5> [w] [h] [cursor] [keys]   # 调试：渲染一帧到 stdout（TestBackend）
```

## 数据模型（`.wf/ledger.json`）

- `requirement`：`title` / `do_text`（做什么）/ `out_scope`（边界·不做）/ `acceptance[{text,checked}]` / `state` / `milestone`
- `asset`：`id` / `name` / `type`（分类）/ `path`（绝对路径）/ `state` / `tags`
- `task`：`title` / `req`（所属需求）/ `state` / `produces[]` / `depends[]`
- `refs`：资产间引用边（`src` 引用 `dst`）
- `reviews`：审查记录（`req` / `model` / `text` / `created`）

## 门禁（写代码/判断时要注意）

- 需求状态改「已完成」前：**三栏非空 + 验收标准全部勾选**，否则被拦。
- 资产改「可用」前：**若被引用则拦截**（提示被谁引用）。

## TUI 键位（用户会问怎么操作时用）

列表页：`j/k` 移动 · `h/l`、`Tab`、`1-5` 切页 · `gg/G` 首末行 · 计数前缀（`3j`）
`i` 字段表单 · `o/O` 新建 · `dd`/`x` 删除 · `yy`/`p` 复制粘贴 · `u` 撤销 · `.` 重复
`Space` 勾选验收 · `/` 搜索 · `:` 命令（`:w :q :wq :q! :e :scan :handoff :state :cat :filter :noh`）
`Enter`/`E`：资产页 = 用 yazi（若装了）或资源管理器打开文件；其它页 = 内嵌 Vim 编辑器
`~`/`F1` 帮助

内嵌编辑器（Vim 模式）：`h/j/k/l`、`w/b/e`、`0/^/$`、`gg/G`、`i/a/A/I`、`o/O`、`x/X`、`dd/dw/d$`、`yy/p/P`、`u/Ctrl+r`、`v` 可视、`/ ? n N`、`:w` 保存回填、`:q` 退出。

## 典型工作流

```bash
ledger req list                     # 看哪些需求没过
ledger handoff R-001                # 拿交接包 → 直接当 prompt 实现
# 实现并勾掉验收后（TUI 里 Space / :state 已完成）
```

## 何时执行验证

改了 ledger 代码后：`cargo test`（有解析/编辑器的单元测试），
布局用 `ledger dump <tab> 96 20` 看渲染，别靠猜。
