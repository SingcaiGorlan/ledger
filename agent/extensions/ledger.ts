/**
 * ledger 扩展 —— 把「工坊台账」包成 Pi 原生工具
 *
 * 工具：ledger_overview / ledger_assets / ledger_reqs / ledger_tasks
 *      / ledger_handoff / ledger_scan
 * 底层调用全局命令 `ledger`（~/.cargo/bin/ledger.exe）
 */
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";
import { Type } from "typebox";
import { execFile } from "node:child_process";

function runLedger(args: string[], cwd: string): Promise<string> {
	return new Promise((resolve) => {
		execFile(
			"ledger",
			args,
			{ cwd, windowsHide: true, maxBuffer: 4 * 1024 * 1024, shell: true },
			(err, stdout, stderr) => {
				const out = (stdout || "").toString().trim();
				const errOut = (stderr || "").toString().trim();
				if (err) resolve(`${out}\n${errOut}`.trim() || `ledger 执行失败: ${err.message}`);
				else resolve(out || errOut || "(无输出)");
			},
		);
	});
}

const text = (s: string) => [{ type: "text" as const, text: s }];

export default function ledgerExtension(pi: ExtensionAPI) {
	pi.registerTool({
		name: "ledger_overview",
		label: "Ledger Overview",
		description: "查看游戏开发台账概览：里程碑进度、资产/需求/任务计数、待办提醒",
		promptSnippet: "查看工坊台账概览（里程碑、计数、待办提醒）",
		promptGuidelines: [
			"Use ledger_overview when the user asks about project status, milestone progress, or what is blocked in the ledger.",
		],
		parameters: Type.Object({}),
		async execute(_id, _params, _signal, _onUpdate, ctx: any) {
			const out = await runLedger(["overview"], ctx?.cwd ?? process.cwd());
			return { content: text(out), details: { cmd: "ledger overview" } };
		},
	});

	pi.registerTool({
		name: "ledger_assets",
		label: "Ledger Assets",
		description: "列出资产台账（可按分类过滤：美术/模型/音乐/字体/数据/代码/文本/其他）",
		promptSnippet: "列出游戏资产（可按分类过滤）",
		promptGuidelines: [
			"Use ledger_assets when the user asks about game assets or asset categories in the ledger.",
		],
		parameters: Type.Object({
			kind: Type.Optional(Type.String({ description: "按分类过滤，如 美术/数据/代码/文本" })),
		}),
		async execute(_id, params, _signal, _onUpdate, ctx: any) {
			const cwd = ctx?.cwd ?? process.cwd();
			let out = await runLedger(["asset", "list"], cwd);
			if (params.kind) {
				const k = params.kind;
				out = out
					.split("\n")
					.filter((l) => l.includes(k) || l.includes("编号") || l.includes("───") || l.trim() === "" || l.includes("资产台账"))
					.join("\n");
			}
			return { content: text(out), details: { kind: params.kind ?? null } };
		},
	});

	pi.registerTool({
		name: "ledger_reqs",
		label: "Ledger Requirements",
		description: "列出需求（含验收进度与缺项标记）",
		promptSnippet: "列出需求与验收进度",
		promptGuidelines: [
			"Use ledger_reqs when the user asks which requirements exist, which are done, or which lack acceptance criteria.",
		],
		parameters: Type.Object({}),
		async execute(_id, _params, _signal, _onUpdate, ctx: any) {
			const out = await runLedger(["req", "list"], ctx?.cwd ?? process.cwd());
			return { content: text(out), details: {} };
		},
	});

	pi.registerTool({
		name: "ledger_tasks",
		label: "Ledger Tasks",
		description: "列出任务及其所属需求、产出资产",
		promptSnippet: "列出任务",
		promptGuidelines: [
			"Use ledger_tasks when the user asks about tasks or task breakdown in the ledger.",
		],
		parameters: Type.Object({}),
		async execute(_id, _params, _signal, _onUpdate, ctx: any) {
			const out = await runLedger(["task", "list"], ctx?.cwd ?? process.cwd());
			return { content: text(out), details: {} };
		},
	});

	pi.registerTool({
		name: "ledger_handoff",
		label: "Ledger Handoff",
		description: "导出某个需求的 AI 交接包（Markdown，可直接作为实现 prompt）",
		promptSnippet: "导出需求的 AI 交接包（Markdown）",
		promptGuidelines: [
			"Use ledger_handoff before implementing a requirement so the work follows the recorded 做什么/验收标准/边界.",
		],
		parameters: Type.Object({
			req: Type.String({ description: "需求ID，如 R-001" }),
		}),
		async execute(_id, params, _signal, _onUpdate, ctx: any) {
			const out = await runLedger(["handoff", params.req], ctx?.cwd ?? process.cwd());
			return { content: text(out), details: { req: params.req } };
		},
	});

	pi.registerTool({
		name: "ledger_scan",
		label: "Ledger Scan",
		description: "扫描目录，把文件登记为资产（按扩展名分类，存绝对路径）",
		promptSnippet: "扫描目录并登记资产",
		promptGuidelines: [
			"Use ledger_scan when the user adds new asset files and wants them registered in the ledger.",
		],
		parameters: Type.Object({
			dir: Type.Optional(Type.String({ description: "要扫描的目录，默认 ." })),
		}),
		async execute(_id, params, _signal, _onUpdate, ctx: any) {
			const out = await runLedger(["scan", params.dir ?? "."], ctx?.cwd ?? process.cwd());
			return { content: text(out), details: {} };
		},
	});

	pi.registerCommand("ledger-status", {
		description: "在会话里显示台账概览",
		handler: async (_args, ctx) => {
			const out = await runLedger(["overview"], ctx?.cwd ?? process.cwd());
			ctx.ui.notify(out, "info");
		},
	});
}
