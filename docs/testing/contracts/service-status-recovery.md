# service-status-recovery

## 范围与依据

L2。让主界面、旧版设置根据 ServiceActor 阶段和内核宿主呈现服务状态、模式开关及恢复动作。保留原有启动、停止、安装、卸载、重建配置及持久化接口。无新增权限、宿主操作、Agent 分支、存储迁移、CI 或后台健康探针。需要改变系统授权、架构、宿主网络或部署时另行评审。单独撤销本次提交即可回退界面，不会撤回用户执行的服务操作。

基线为 master 76d96b28，干净 ref beddab47874580f81b70664d37dd92d0a626d428。frontend/query 的 hooks/use-service-view.ts、ipc/use-service-status.ts、tests/service-view.test.ts 映射到 frontend/interface。frontend/nyanpasu 设置页的 system-service-card、system-service-switch、service-actions-menu 映射到 frontend/chimera 现有 features/system-service 和主、旧版控件。保留 deriveServiceView 的分类和字段。服务品牌 nyanpasu-service 对应 chimera-service。

- ServiceActor 在探测失败后发布 unknown，可能保留旧 status 和 server。旧界面按 running 仍可显示停止、卸载。读取状态失败也不能继续用缓存开放操作。
- 临时适配：原始 RPC 摘要未包含 Chimera 目录归属检查。桌面复用 status_service → client.service_status → project_actor_service_status_with_ownership，投影到 ServiceStatusSummary。只在详情使用原始字段。coreHost 来自 get_core_actor_status。普通读取和定时刷新只读缓存快照，不触发真实探测。待 RPC 查询和事件一致保留归属判断时再统一传输。
- 沿用 enable_service_mode 补丁和显式安装、启动。没有引入 ref 尚未在本地暴露的自动安装或版本升级命令。待对应事务和确认流程具备后再对齐。切换模式与操作只使用现有 API，Agent 继续使用同一后端投影。

## 验收契约

- Vitest 单元测试按阶段、兼容性、内核位置和偏好交叉检查。Chromium 组件测试用隔离查询、模拟 IPC 和真实控件验证主、旧版设置。使用 pnpm test:frontend 注册入口。
- 未知、探测、忙碌和归属不符时不得按上次运行状态执行操作。服务托管内核时不能卸载。重试耗尽后手动启动，服务就绪但内核仍在本地时可显式重启服务。缺少服务时允许关闭已保存的偏好。失败时重新读取服务和内核状态，禁止把旧结果当作成功。
- 各用例独立挂载，点击一次，通过可见文本、按钮状态和命令记录核实当前界面，不刷新页面。按框架既有超时等待只读观察，失败保留断言和测试日志，结束解除挂载、清空模拟和缓存。
- T01–T14 按组件边界应用。无真实权限、外部网络、服务安装、磁盘、重启和宿主恢复证明。实际运行结果和缺口见 PR。

## 补充回归证据

- 在两个设置界面模拟写入后 get_app_config 失败，旧实现均在开关禁用断言失败。useTypedConfigField 增加 isError。读失败时保留最后显示值，提示刷新并禁止依据旧偏好切换模式或触发回退重启。刷新需重新读取偏好，守护进程没有应答时不提示版本升级。停止或卸载失败不自动弹出可能绕开 TUN 拒绝的手动命令。
- 全量首轮 Vitest 在运行中发现手动命令弹窗的 ContentPaste、jotai、Shiki 依赖并重新加载，settings-link-row 中断，editor-draft 两项失败。将该模块加入现有依赖扫描入口。使用独立缓存完整重跑，不修改断言、重试次数或超时。运行中动态扫描不再触发重新加载时可移除该入口并复验。

## 模式保存与宿主交接

从 Chimera `2453f6530` 和固定 ref `beddab478` 核对，两个版本都可能在保存偏好后过早报告本地回退。对照上游 [#7113](https://github.com/libnyanpasu/clash-nyanpasu/pull/7113) 的 `useServiceModeSwitching`、`deriveServiceView` 和 `hostSwitching`。Chimera 的两个设置界面共享 `useServiceView`，仪表盘单独显示 CoreActor 的交接状态，没有上游的第二个 `useCoreView` 回退推导入口。

保留现有的 `patch_app_config` 和 `useServiceOperation`。模式写入使用服务操作键的子键，同一 QueryClient 内仍互斥，等待设置和宿主查询完成。其他窗口依赖后端发布的 `handing_off` 状态。将来切换至专用服务模式命令时，应继续等待其设置与宿主刷新，并用该命令的 mutation key 替代本地子键。

- 前端 Vitest 单测固定开启偏好和本地宿主，只改变切换标志，证明稳定本地回退与过渡状态有不同的投影。
- Chromium 下主版与旧版分别从服务就绪、模式关闭、内核在本地开始。点击一次开关，让模拟偏好写入成功并暂缓宿主读取。开关已打开、停止仍禁用时，不应提示失败或提供重启。随后让宿主返回从本地交接至服务的状态，操作解锁后仍不应提示回退。
- 通过模拟的状态变更事件通知真实查询重新读取。保持页面打开，最终托管成功时显示卸载受限，回到本地时显示回退提示和可用的重启操作。每个用例只产生一次模式写入，不调用真实服务。结束时释放未完成的响应并清理组件、查询和模拟。
- 原实现的单测和两种界面各两个终态的点击用例都会在错误回退断言失败。使用 Vitest 原有时限，不以重试或页面刷新恢复。此范围不覆盖跨进程事件投递、真实宿主权限、磁盘或冷启动。撤销该修复只影响前端状态投影与写入标记。
