# 规则提供者详情测试契约

对照 [迁移记录](../../ref-alignment-clash-api.md)。固定上游 `beddab478`，测试工具以本仓锁文件和[依赖证据](../upstream-evidence.md)为准。所有样本均为合成数据或上游测试向量。新增读取不持久化内容，不用刷新或重启充当同步证明。

## rule-provider-content-read

- 通过 `pnpm test:backend` 运行 Core 的 `client::rule_provider_content::tests`、`chimera-profile-io` 的文件读取测试和 RPC 准入、注册表及导出一致性检查。单独的生成命令按设计标为忽略，见迁移记录。
- 使用内存端口、临时数据树及 Mihomo 样本。核对经典规则类型、参数、文本、内联、MRS 域名和网段、UTF-8 截断、35,000 条分页搜索和更换文件内容后的缓存失效。默认每页 200 条，上限 500。未下载、缺失、格式错误、过大和越界均不得冒充可读结果。检查独立内核目录、配置与数据目录重叠、受保护文件及平台支持的链接类型。临时目录由测试持有并释放。
- 用实际元数据和 `Authority` 分别验证桌面、HTTP、本地传输的未认证、无权限及允许读取状态，核对敏感标记。`rule_provider_content_discovery_and_dispatch_require_full_proxy_visibility` 在真实注册表比较三种传输的描述结果。仅有 `proxy:read` 时命令不可用，传入缺少 query 的请求应先被拒绝。拥有 `proxy:write` 才能通过敏感层并得到参数错误，测试不向真实内核转发。这条检查不能替代一次成功读取。此处没有启动真实服务或授予权限。可读样本和允许读取的会话提供正向对照。

## rule-provider-content-ui

- `pnpm test:frontend` 运行 `providers-detail.browser.test.tsx`、`providers-batch.browser.test.tsx` 和 RPC 钩子回归。Vitest 5.1.2 Chromium 使用真实组件、内存路由和模拟传输。点击复制后核对插件参数，不能据此认定系统剪贴板已写入。筛选、键盘 End、更新、调整窗口和模拟后端提交事件后核对可见内容与后续页请求。断言初始数据、引用、空结果、缺失和不支持状态、受限访问、失败恢复及同名规则源替换。卸载组件、清空本例的查询与事件、恢复视口和模拟。
- 桌面组件回归从提供者列表点入真实详情，只模拟原生 RPC 及事件，不预装权限。检查发现成功、拒绝、失败后点击重试，敏感正文查询只能在获准后触发。延迟旧请求，先完成更新，新结果必须先出现，旧响应随后到达不得回退。只命中第二条时仍显示 `#2`，读屏位置为第 1 条，共 1 条。
- `pnpm web:build` 后用 `pnpm test:webui:browser` 运行 Playwright 1.66.1 的 `providers-summary`、`providers-content`。使用生产构建、Chromium、英语、新浏览器上下文和仅监听回环地址的 HTTP 夹具。先看到摘要且没有内容请求。仅有 `proxy:read` 的会话没有展开按钮或正文请求。完整可见的 `proxy:write` 会话通过按钮展开、键入网段、折叠，分别核对两条规则、仅剩目标与修饰符、视图移除。夹具检查实际请求参数，无写入。用例 30 秒、断言和交互各 5 秒，不重试。由现有夹具释放连接并按运行 ID 保存脱敏失败证据。这是独立的可选浏览器命令。

## rule-provider-content-desktop

- `tauri-e2e/specs/providers-detail-main.e2e.ts` 通过 `main` 注册到 `hermetic`。仅运行该契约可用 `pnpm --filter @chimera/tauri-e2e exec wdio run ./wdio.conf.ts --spec ./specs/providers-detail-main.e2e.ts`，需要对应 E2E 二进制、驱动、可交互的桌面和隔离目录。PR 检查由 Windows 桌面任务运行，实际结论以对应提交的任务为准。
- 在独立运行目录准备本地文件和临时配置，保留原选择。通过夹具应用配置，等待本地内核运行，准备阶段刷新一次并确认列表中两项均可见。禁用夹具 TUN 和健康检查，不拨号、不执行更新。WebdriverIO 9.32.0 通过 WebDriver 点击列表项。代理详情检查可用操作和本地化健康检查名称。规则详情核对更新按钮、时间、无健康检查、两条规则与参数。使用 `setValue` 输入 `198.51.100`，核对只剩目标网段，点击清除后两条恢复。驱动的 `get_element_text` 使用 `textContent`，因此逐行逐字段检查 `isDisplayed({ withinViewport: true })`、编号、类型、正文与修饰符。时间值单独检查，允许文件源没有时间时显示占位符。验证过程不刷新、不改写缓存或 DOM，不重发业务操作。旧页面只有摘要，将在详情与规则断言失败。
- 运行框架按用例设 120 秒，内核与列表准备观察各至多 30 秒，控件查找 15 秒，规则文本每次观察 10 秒。保留最后的可见结果摘要、失败时截图和日志，仅发布脱敏证据。清理按顺序恢复原选择、删除本轮配置与文件、读回确认无残留，独立动作收集错误。布局夹具还原窗口尺寸并核对语言。对外网络、真实服务、冷启动、跨内核矩阵与宿主设置均不在此契约范围内。
