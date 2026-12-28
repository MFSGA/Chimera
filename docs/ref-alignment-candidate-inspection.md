# 失败配置诊断的移植记录

2026-12-28 从 Chimera `2b9a654176483403e430a030409da75db7f0d580` 开始。只读基线为 `ref@beddab47874580f81b70664d37dd92d0a626d428` 和 `backend/chimera-runtime@9267c866d3a02ea9e5942941a866b861b55db5ac`，核对时两者工作区干净。维护者批准在独立分支移植桌面诊断。按 L2 审查配置提交、运行时、临时文件及 IPC 边界。

## 目标和验收

发生失败时，用户能从错误详情或配置状态打开**引发这次失败的配置**，核对执行步骤、输出、差异和日志。中断时能看到尚未执行的步骤和原因。关闭窗口后可继续修正草稿。过期的 ID 显示不可用。查看操作不写入源文件，不触发重试、切核或连接中断。

构建失败、预检拒绝、源提交失败、等待运行时、应用失败、已生效但派生文件发布失败要分别处理。以源版本、实际 Core 收据和运行状态判断生效情况。查看到档案本身不能证明提交成功或失败。没有可以保存的产物、超限或保存出错时仍保留原始错误，不生成无效的查看操作。

不改用户存储格式、订阅协议、运行时所有者、系统代理或 TUN 权限。范围不含完整的上游活动系统、远端诊断下载、Agent 新工具、工作流、发布或本分支合入主线。

## 路径与符号

下表左侧路径以 `ref/` 为根。后端包名按 `nyanpasu-*` → `chimera-*`、Rust 模块按 `nyanpasu_*` → `chimera_*`、产品类型按 `NyanpasuClient` → `ChimeraClient` 映射。前端应用目录用 `frontend/chimera`，保留现有 `@chimera/interface`、`@chimera/ui` 与翻译生成入口。保留非品牌枚举、协议字段与第三方名称，不更改上游许可和署名。

| 参考实现                                                                                                                                     | Chimera 对应实现及边界                                                                                                                                                                                                          |
| -------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `backend/nyanpasu-config/src/runtime/{executor,snapshot.rs}`、`nyanpasu-profile-transform/src/runtime_builder.rs`                            | 对应 crate 的 `PartialArtifact`、`PipelineHalt`、`BuildFailure` 和 `CandidateArchive`。保留组合、局部和全局执行图及分步日志，候选档案单独版本化。                                                                               |
| `backend/nyanpasu-runtime-values/src/candidate.rs`、`nyanpasu-core/src/client/{candidate_inspection,runtime_inspection.rs}`                  | 沿用 `CandidateSnapshotId`、`CandidateEvidence`、`CandidateStore` 与 `CandidateInspection`。Chimera 的错误类型归 `chimera-contracts` 所有，ID 放在同一 crate，`chimera-runtime-values` 重导出，避免循环依赖。                   |
| `backend/nyanpasu-core/src/client/reconciler/{check,apply,workflow}.rs`、`refused_changes.rs`、`configuration_status.rs`                     | `CandidateCheck`、`RuntimeSnapshotStore` 和现有单个调度器共享会话。`state/profiles`、`clash_operations`、桌面旧校验路径沿用该会话。源事务和 Core 仍分别拥有提交与执行结果。托盘、快捷键等后台拒绝与前台状态使用同一套观察结果。 |
| `backend/nyanpasu-rpc/src/commands/profile/runtime.rs`、`backend/tauri/src`                                                                  | 同名 `inspect_candidate_runtime`、`inspect_candidate_node` 桌面敏感命令，`open_candidate_config_window` 打开 `CandidateConfigWindow`。本地窗口权限、RPC 元数据、Specta 绑定与查询使用现有生成链。                               |
| `frontend/nyanpasu/src/pages/(inspector)/candidate-config`、`(main)/main/profiles/inspect`、`components/{activity,providers}`、`frontend/ui` | 复用 `InspectViewer`、`CandidateNotice`、`StepDetail`、`FeedbackProvider`、`ErrorDetailsDialog` 与浮层组件。主界面、编辑器和旧版保留各自入口，调用相同的配置 API 和诊断窗口。实时视图保留 Chimera 字段与跳转，候选视图只读。    |

## 数据和恢复

- 每个客户端会话最多保留 8 份候选，包含被当前状态引用的档案。按来源替换近期自动刷新失败，优先保留当前故障。使用私有缓存中的匿名临时文件，MessagePack 和 zstd 编码，单份压缩上限 16 MiB、解码上限 64 MiB。关闭时停止接收写入，释放后旧 ID 不再可读。
- `Built` 标记已构建的失败产物，`Prechecked` 标记预检通过但源提交或后续文件处理未完成，`AppliedUnpublished` 提醒用户运行时已经生效。失败检查器不代替当前配置，也不从已应用配置补齐缺失节点。配置和差异沿用检查器的脱敏规则。步骤日志可能包含用户内容，限定桌面查看。
- ID 是会话内索引。HTTP、本地外部 RPC 与 Agent 无候选读取入口，包含写权限的非桌面调用也不传回私有诊断。窗口只用已校验的 ID 定位，不传路径或配置正文。窗口关闭即销毁。淘汰后下一次读取会报告过期，已显示的内容不会被远程擦除。
- Chimera 有多个并发源事务，保留按域和请求匹配的预检收据。写失败仅撤销本次收据。停核、交接、队列满和缺少来源权威时，已提交请求不能继续占用 32 个预检名额。恢复时读取最新已提交来源。原有不带令牌的显式提交仍按目标核对。
- 构建后检查 Core 状态及收据失败时保留原始错误分类。等待同一目标时复用首个候选，来源推进后不得将旧 ID 归到新提交。确认当前目标前不执行连接中断。

## 保留的差异与复核

1. 上游在中断时按展示顺序回退到末项。组合配置展示为 `0, 1, 3, 2` 时，末项可能是成员的局部变换。按 `snapshot.final_id` 选择最后完成的主链输出，不生成虚假的最终步骤。回归见 `candidate-config-window.browser.test.tsx`。上游处理相同顺序后重新对照。
2. 上游候选提示不限制高度，工具栏在窄屏固定换行，堆叠图形和详情未保留最小可用空间。最小窗口 `400 × 500` 可复现长解析错误挤掉内容、俄语图例遮住所有节点。仅候选窗口压成一行工具栏，整段错误可聚焦滚动，图形和详情在空间不足时一起滚动。`candidate-config-window.browser.test.tsx` 验证中文和俄语界面中的长错误滚动、日志切换、选择图形节点及对应输出。上游支持最小窗口后复核这三处布局差异。
3. 上游 `frontend/theme/src/styles/theme.css` 在每个窗口都有五级容器色。Chimera 的运行时调色板只给出基础表面色，旧版和独立编辑器不使用主界面的样式标记。共享这五个静态色阶，保留主界面的独立排版。按上游 `theme/src/styles/tokens.css` 的明暗状态色和两种查看器的 `bg-surface-container-lowest` 补齐新增行、告警及代码区样式。旧版切换失败后立即解除加载层的点击拦截，保留原动画。统一主题和加载组件后复核。
4. 上游 `ErrorDetailsDialog` 的标题区不可收缩。编辑器最小尺寸 `600 × 400` 下，长解析错误会将操作按钮挤出弹窗。正文改为可用键盘滚动，已包含在消息中的完整详情仅显示一次，保留复制。修复前明暗两种主题下底部操作均不可见。上游具备同等长错误处理后复核。浏览器测试见 `editor-save-failure.browser.test.tsx` 和 `legacy-profile-failure.browser.test.tsx`。
5. 使用现有 `ActivityProvider` 的窗口内历史承载候选通知，保留普通错误的原对话框。历史仅提供重新打开入口，可能早于或晚于档案失效。完整的下载、更新、认证等活动面板及跨窗口协同待相应模块对齐。旧版与主界面只在展示边界适配。后续统一共享事务时复核按请求收据和旧校验适配，保留旧版入口及 Client/Service 支持。
6. 用 `pnpm test:backend` 验证归档、脱敏、拒绝、收据、恢复和权限。用 `pnpm test:frontend` 验证主界面、旧版、编辑器、五种语言、状态与过期。浏览器夹具使用模拟 IPC，无法证明原生窗口交互。实际桌面步骤与限制见[拒绝及恢复契约](testing/contracts/profile-transform-candidate-rejection.md)。主机授权、真实订阅、服务提权和重启后的端到端行为需要独立环境验证。

按完整功能提交回退前后端、生成文件及测试，退出应用释放会话文件。没有需要降级转换的持久化候选数据。回退不会撤销用户已成功提交的配置或已生效的运行时变更。
