# agent/ — 让 AI agent 直接用 ledger

两样东西，都可以**拷到自己的 pi 配置目录**里用：

| 文件 | 装到哪 | 作用 |
|---|---|---|
| `skills/ledger/SKILL.md` | `~/.agents/skills/ledger/SKILL.md` | 告诉 agent「什么时候用 ledger、有哪些命令/字段/键位」 |
| `extensions/ledger.ts` | `~/.pi/agent/extensions/ledger.ts` | 把 ledger 包成 6 个原生工具 + `/ledger-status` 命令 |

## 安装

```powershell
mkdir -Force "$env:USERPROFILE\.agents\skills\ledger" | Out-Null
copy agent\skills\ledger\SKILL.md "$env:USERPROFILE\.agents\skills\ledger\SKILL.md"

mkdir -Force "$env:USERPROFILE\.pi\agent\extensions" | Out-Null
copy agent\extensions\ledger.ts "$env:USERPROFILE\.pi\agent\extensions\ledger.ts"
```

然后重启 pi，或在会话里 `/reload`。

## 注册的工具

- `ledger_overview` — 里程碑/计数/待办提醒
- `ledger_assets {kind?}` — 资产列表（可按分类过滤）
- `ledger_reqs` — 需求列表（验收进度）
- `ledger_tasks` — 任务列表
- `ledger_handoff {req}` — 导出 AI 交接包（Markdown）
- `ledger_scan {dir?}` — 扫描登记资产

## 验证

```bash
pi -p --no-session "用 ledger_handoff 取 R-001 的交接包，只输出前 6 行"
```
