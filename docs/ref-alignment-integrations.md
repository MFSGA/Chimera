# GitHub Actions、CLI 与智能体集成对齐记录

2026-12-25 以 Chimera `bb3e274d` 为起点，对照上游 `origin/main@e5857988f`。按上游 Git 对象读取源码，未切换开发者的 `ref` 工作树或更新子模块指针。CLI 和技能状态参照 `91fe501a5`，Windows 用户 PATH 参照 `c902f5cbc`。

## 目标与边界

本轮先调整 GitHub Actions，再让主界面和外部智能体通过同一个 Chimera CLI 检查或安装技能。工作流和本机写入属于 L3。按维护者指定的目标分批快进到 master，保留恢复引用。这是远程验证尚未结束时的手动集成，检查结果应按提交分别查看。没有发布、创建标签、修改签名设置、安装本机技能或改动当前主机的 PATH。

- 工作流以 [Actions 清单](../.github/WORKFLOWS.md) 为准。保留六个发布目标、草稿和更新清单流程。推送到 master 运行验证，发布仍需单独授权。前端共享构建通过运行时环境识别平台。比较基线覆盖上次成功检查之后的变更，排队任务被新提交取代时也会重新检查。
- 将上游 `nyanpasu-cli`、`nyanpasu-paths`、`nyanpasu-os` 映射到对应的 `chimera-*` 包。开发启动准备 Service 之后更新开发版 CLI，避免调用缺少新命令的旧 sidecar。正式打包沿用自身配置。
- 桌面设置的「集成」页面复用共享 IPC。保留原有内置 Agent、旧界面、Service 和 E2E。MCP 入口只展示计划状态。未迁移上游依赖其他 RPC 功能的 HTTP 示例弹窗或 API 通知，等对应能力和权限契约齐备后再接入。

## 可核验的行为

`chimera-cli --json install --check` 和 `chimera-cli --json skill status` 只读。后者分别检查 Claude Code、Codex 和共享的 `.agents` 目录。七种状态为未安装、已链接、副本最新、副本过期、链接到其他位置、失效链接和冲突。安装只操作指定智能体的目标，重定向有效的外部链接需要明确确认。普通文件、无法校验的目录和修改过的副本即使使用 `--force` 也会保留。

- Windows 优先创建目录联接，失败后在独立临时目录准备副本，再发布到目标。PATH 开关仅修改 HKCU 中对应应用目录的条目，保留其他条目、原注册表类型及变量。HKLM 只读。每次操作后重新检查，不自动重试写操作。
- AppImage 状态检查不创建持久目录。安装先确认技能目录可用，再替换独立 CLI。没有标记的旧目录仅在内容相同时复用。遇到冲突应先核对、移走或保留现有目录。其他智能体先安装 CLI，再用 `chimera-cli skill path` 获取可长期使用的路径。
- `get_cli_integration`、`install_cli`、`install_agent_skill`、`set_cli_user_path` 走桌面原生命令授权和审计。路径由桌面解析。WebUI 提供手动指引，远程命令从标准输入读取令牌，HTTPS 需匹配格式有效的证书指纹。WebUI 仅查询 `get_core_agent_skills_summary`。含目录的 `get_core_agent_skills` 为敏感查询，即使走 HTTP 也需要 `system:write`。
- 当前七种内核没有随包发布与上游相符的技能，因此返回空列表，页面隐藏内核技能卡片。以后增加支持时应同时核对内核归档、更新器解包路径和 `SKILL.md`，再声明内核能力。
- Specta 重新生成 TypeScript 绑定。现有完整权限导出器会删除尚未迁移的旧命令，本轮用 Chimera 宏单独生成与上游 `backend/tauri/src/ipc/system/os.rs` 对应的三条新增记录并保留旧表。协议测试核对四个桌面命令元数据。等旧命令全部接入统一注册后再恢复整表导出。

## 验收与回退

Linux 使用独立临时 HOME 验证 CLI 安装、更新、冲突和模拟 AppImage，检查 Rust 路径、协议、权限与绑定。运行 `pnpm --filter chimera-ui test:integrations`、本地化、内置 Agent 意图、前端边界、类型检查和共享前端构建。前端用例使用模拟 Windows 状态，不代表真实注册表或桌面端到端验证。

Windows 验收应在新终端检查 PATH 的添加和移除、保留其他条目、无控制台闪烁、技能更新和冲突提示。macOS 需检查 Finder 启动时对终端 PATH 未知的处理。真实 AppImage 应在退出、重新挂载后检查技能链接。工作流以每次推送的 GitHub 记录为准。

需要撤销时先通过集成页面移除本次添加的用户 PATH 条目，核对技能链接的目标并仅撤销本次创建且未被修改的内容。按界面、IPC、CLI 的逆序回退对应提交，重新准备匹配的开发版 sidecar。工作流可单独回退，保持 YAML、锁文件及 Renovate 规则一致。代码回退不会自动清除用户数据。
