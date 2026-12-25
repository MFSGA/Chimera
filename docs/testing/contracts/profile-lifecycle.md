# 配置创建、改名、启用和删除的任务结果

## 目标及边界

任务基于主线 `6bb9d3ab01e2c327f27375cbeedb91e1bc41dd7b`，固定只读 `ref@beddab47874580f81b70664d37dd92d0a626d428` 和 `backend/chimera-runtime@9267c866d3a02ea9e5942941a866b861b55db5ac`，初始工作区均干净。按 L2 处理。目标是被拒绝的操作标为失败，取消和无效表单不提交，提交后的附加操作失败不会诱导重复提交。沿用旧界面、Agent 和主界面共用的查询和变更接口。不改共享任务状态类型、IPC、配置格式、权限、工作流或主机设置。若涉及架构或治理变更需另行批准。整体回退本次前端、文案和回归用例即可撤销，无数据迁移。

## 验收计划

使用 Vitest Chromium 真实输入和点击，测试新建、本地校验、远程导入确认及取消、拒绝后重试、导入后描述补丁、改名、激活和连接清理、删除确认和删除后的导航回调。对照请求次数、当前显示的配置和任务状态。运行类型检查、前端边界检查、静态检查、前端测试和构建。仅用独立合成数据和模拟 Tauri 边界，不操作真实配置或主机网络。

## 上游对应和保留差异

从 `ref/frontend/nyanpasu/src` 映射到 `frontend/chimera/src`。沿用同名文件、组件、任务键和职责划分。查询沿用 `@chimera/interface` 提供的 `useProfile`、`useCurrentProfileUid` 与 `useDeleteClashConnections`。旧版 UI 和 Agent 无新命令。没有替换协议字段、存储键或第三方身份。

| 位置和符号                                                                             | 结果与必要差异                                                                                                                                                                                     |
| -------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `pages/(main)/main/profiles/_modules/create-profile-modal.tsx` 的 `CreateProfileModal` | 保留上游请求构造、文件和目录判断。手动创建由 `create-profile` 跟踪，校验在任务外。远程导入由确认对话框的 `import-url` 跟踪，表单提交状态在等待期间禁止重复提交。                                   |
| `components/profile-import/import-url-dialog.tsx` 的 `ImportUrlConfirm`                | 保留上游 `commit(kind)` 和 Chimera 的尝试编号、提交互斥、取消返回 null 约定。只在确认且允许导入后创建任务。已返回 UID 时描述保存失败仅警告，不触发再次导入。修正五种语言的描述提示，保留原消息键。 |
| `profiles/$type/detail/_modules/profile-name-editor.tsx` 的 `ProfileNameEditorForm`    | 复用上游 `ProfileFieldDialog` 和本地动画。保留去空白校验。无效名称直接在字段下显示本地化错误。react-hook-form 在发布字段错误前等待异步无效回调，等待原生弹窗关闭会拖住提示。                       |
| `profiles/_modules/use-active-profile.ts` 的 `useActiveProfile`                        | 沿用上游独立清理 hook，清理仅在激活提交后执行。激活已提交时清理失败不推翻激活。保留本地成功提示，遇到 `committed_degraded` 交由根组件的降级处理器报告。                                            |
| `profiles/_modules/use-delete-profile.ts` 的 `useDeleteProfile`                        | 沿用确认框和详情回调，取消或确认框故障不提交。删除拒绝不调用回调。提交后导航失败只警告。                                                                                                           |
| `utils/profile-message.ts`                                                             | 只负责本地通知和未确认结果的回读。隐藏通知中的 HTTP(S) 地址，原生弹窗异常时使用现有 Notice。IPC 回复丢失时调用共享查询的 refetch，不根据查询成功推断命令成功，不重放写入。                         |

在固定 ref 中，上述任务仍有在回调内处理错误后正常返回的路径。Chimera 的 `createBlockTaskStore.run` 将正常返回记为成功。此次保留任务先记录拒绝、界面再反馈的修正。升级 ref 后用下列回归复核，若上游已修复则重新对齐。共享 API 从 `frontend/interface/src/ipc/use-profile.ts` 经现有生成绑定进入 `backend/tauri/src/ipc.rs` 的 `create_profile`、`import_profile`、`patch_profile_metadata`、`activate_profile` 和 `delete_profile`。连接清理复用 `clash_api_delete_connections`。未修改 Rust、持久化或连接清理策略。

## profile-lifecycle-browser

- `pnpm test:frontend profile-lifecycle` 在真实 Chromium 中运行。每例新建 QueryClient、RPC、任务存储、合成配置、IPC 记录和弹窗替身。主界面真实创建表单、URL 确认、改名和删除区域通过点击和输入驱动。启用使用绑定真实 hook 的测试按钮。任务观察器只读。模拟原生交互、传输、导航回调和连接清理，不连接真实内核。
- 拒绝更新时检查原值、任务错误、通知和重试请求。无效表单、确认失败或用户取消不能产生成功任务。延迟中的保存和导入必须锁定输入或提交按钮。返回 UID 后的描述补丁分别注入拒绝和丢失回复，两条路径都应关闭表单并只导入一次。
- 启用后清理失败、降级提交和原生成功提示出错均不能推翻已提交的操作。删除后导航失败应报告独立警告。模拟写入完成但回复丢失时，直接核对回读结果及写入次数，不把网络错误当成明确拒绝。未挂载真实全局降级通知器。
- 基线 `6bb9d3ab` 上激活、删除、手动创建和 URL 导入被拒后实际记录 success，空白改名和取消导入也产生 success。描述写入失败说成名称失败，导航失败说成删除失败。回归过程还验证了原生弹窗、降级结果和丢失回复。沿用 Vitest 期限、失败轨迹和本地截图，释放延迟操作、卸载视图、清理缓存、传输和模拟。

## profile-name-desktop

- `tauri-e2e/specs/profiles-detail-main.e2e.ts` 注册在 profiles 和 hermetic。PR 的 Windows Desktop 选择 hermetic。沿用专属运行目录及配置，记录原选择。准备阶段创建本地文件配置、打开 main 窗口并定位详情。WDIO 通过可见编辑按钮、输入框和按本地化文本识别的保存按钮，提交与旧值不同的名称。轮询仅观察，不点击、不刷新。要求弹窗关闭、页面标题及相同 UID 的 `get_profiles` 回读同时符合新名称。
- 再次打开应读到新值。清空后保存，要求本地化字段错误可见，保留原有宽度和动画断言，并验证标题和后端仍保留上次接受值。界面等待 15 秒、动画 5 秒，沿用现有会话上限及失败时取证。超时输出最近观测值。测试后按 UID 恢复选择、删除专属配置并回读确认。仅检查当前页面和权威文档，无冷启动或真实订阅网络结论。
- 依据[测试标准](../README.md)及[锁定依赖说明](../upstream-evidence.md)。桌面通过情况以实际运行结果为准。框架单元测试、浏览器夹具和类型检查均不能替代桌面验收。
