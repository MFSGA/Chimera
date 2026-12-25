# 构建后 WebUI 浏览器测试契约

## 目标与边界

在 Chimera `c33a3ba5` 上恢复 `1221latest@13cedcf0d451ec0e389f9d41ce096afcaa49ccfb` 的 16 个 WebUI 场景。对照 `ref@beddab47874580f81b70664d37dd92d0a626d428` 的 `scripts/src/testing/test-http-ui.ts`，保留真实 Chromium、可见控件和 HTTP 请求断言。复用现有 Playwright 依赖。使用打包后的 WebUI 和一次性回环 HTTP、RPC、SSE 夹具，按每例独立的权限、后端值和租约检查，覆盖拒绝与恢复。

仅增加测试、测试类型检查和可选命令 `pnpm test:webui:browser`，风险 L1。产品 UI、鉴权、真实网络配置、桌面 E2E、CI 和发布均不变。此次不合并历史分支，不写入真实用户设置。若发现产品缺陷或需要 CI 门禁，另行记录和审查。回退可整体撤回测试、入口、类型检查和本文。

验收要求为独立构建成功、16 个原场景逐项可定位、操作只执行一次、断言真实页面和夹具观测、失败时留证并回收服务和浏览器。额外验证写入被拒后原值保持。以单项、全量和临时故障注入验证发现及回归敏感性。

## 来源和实现

- 历史清单来自 `13cedcf0:scripts/src/testing/browser-webui-smoke.mjs` 。`statuses` 和 `exercise` 对应 [Playwright 场景](../../../scripts/src/testing/browser-webui-smoke.spec.ts)，`fixture` 对应[回环服务](../../../scripts/src/testing/webui-fixture.ts)和 [RPC 响应](../../../scripts/src/testing/webui-rpc.ts)。用例标题的首词保留原 ID。旧脚本的进程管理、CDP 轮询点击和宽松的模拟响应不再使用。
- 参考 `ref/scripts/src/testing/test-http-ui.ts` 的 Chromium 上下文、角色定位和请求观测。该参考依赖真实服务。这里保留历史脚本的模拟边界，便于在无桌面应用、无账号的环境执行。浏览器测试专用扩展，无共享产品代码或品牌标识变更。
- 以 `frontend/chimera/src/browser/` 的页面、`frontend/chimera/src/components/auth/browser-rpc-session.ts` 的 `createBrowserRpcSession`、`frontend/interface/src/ipc/use-rpc-file-logs.ts` 的 `useRpcFileLogs` 和 `frontend/interface/src/ipc/rpc-transport/client.ts` 的 `createRpcClient` 为被测路径。类型对照 `bindings.ts`，只返回页面需要的设置子集。权限与敏感响应对照 `backend/chimera-rpc-protocol/src/permission/generated.rs` 和 `backend/chimera-rpc/src/redaction.rs`。自定义权限以 `role: null` 描述。原文场景持有 `logs:write`，同时允许摘要与原文查询，验证前端选择。
- 入口与环境见[前端测试指南](../../frontend-testing.md)。使用锁文件中的 Playwright 1.66.1 和 Chromium，固定 `en-US`。按安装包 `playwright/types/test.d.ts`、`playwright/lib/index.js` 和 `playwright/lib/worker/workerProcessEntry.js` 核对用例隔离、输出路径和截图时机。仅在 `pnpm test:webui:browser` 中运行这些断言。

## 验收场景

每例以新上下文和独立的模拟会话进入指定路径。服务检查 RPC 请求头与事件流的客户端标识一致，拒绝清单外的命令。未声明的请求或页面脚本异常即使用例中的界面断言成功也会使测试失败。

| ID                       | 初始状态和操作                             | 当前界面和独立的 HTTP 观测                                                                     |
| ------------------------ | ------------------------------------------ | ---------------------------------------------------------------------------------------------- |
| `settings`               | 只读进入 `/main/settings`                  | 读取设置，显示核心和已勾选但禁用的流量图开关                                                   |
| `home`                   | 只读进入 `/`                               | 跳转至设置，检查同一开关和核心                                                                 |
| `main-home`              | 只读进入 `/main`                           | 跳转至设置，检查同一开关和核心                                                                 |
| `no-pages`               | 无权限进入 `/`                             | 提示没有可用页面，仅请求一次会话描述                                                           |
| `direct-denied`          | 只有设置权限，直接访问 `/main/proxies`     | 提示页面不可用，仅请求一次会话描述                                                             |
| `write`                  | 已勾选，点击一次流量图开关                 | 仅提交一次关闭补丁，成功后回读。当前页取消勾选且可操作，重载后再次读取并保持                   |
| `write-rejected`（新增） | 同一操作，服务拒绝写入并返回 403           | 出现未确认提示，回读后开关可用且保持勾选，重载仍为旧值，无自动重试                             |
| `logout`                 | 已显示设置，点击退出                       | 一次退出请求后进入模拟登录页，事件流关闭                                                       |
| `unauthorized`           | 首次会话描述返回 401                       | 进入模拟登录页，无业务请求和重试                                                               |
| `revoked`                | 设置已加载，撤销授权并发送一次状态变化事件 | 新的设置读取返回 401，流关闭并进入模拟登录页                                                   |
| `logs-summary`           | 只授予核心日志摘要权限，进入日志页         | 在记录行看到 warn，禁止读取原文和完整状态                                                      |
| `profiles-viewer`        | 只授予配置列表权限，进入配置页             | 显示 Safe profile 标题，禁止读取配置正文或完整设置                                             |
| `file-summary`           | 只授予文件日志摘要权限，进入日志页         | 应用行显示 warn 与目标存在提示，准确查询当前租约，不调用原文命令或显示私有标记                 |
| `file-raw`               | 同时授予原文与摘要权限                     | 使用应用租约请求原文并显示合成消息，无摘要查询                                                 |
| `file-service`           | 应用摘要已显示，点击 Service               | 原租约关闭，切换到服务租约并显示不同的 info 行，应用列表卸载                                   |
| `file-logout`            | 应用摘要已显示，点击退出                   | 成功关闭当前租约后才提交退出，进入模拟登录页                                                   |
| `file-revoked`           | 应用摘要已显示，撤销授权                   | 下次轮询收到 401，随后尝试关闭当前租约也收到 401，进入模拟登录页。无法据此证明服务端已回收租约 |

## 失败、清理和验证边界

Playwright 每例限时 30 秒，导航 10 秒，操作和异步断言各 5 秒，默认不重试。轮询只观察记录或界面。只在写入场景的当前页状态已经核对后重载。服务仅监听 `127.0.0.1` 的临时端口，使用同一构建内的入口和静态资源，阻断跨源请求、WebSocket 与 Service Worker。退出时关闭 SSE、HTTP 连接以及监听器，等待服务关闭。浏览器上下文和浏览器进程由 Playwright 释放。

失败证据位于 `.tmp/webui-smoke/<运行 ID>/<用例>/`。在服务关闭前写入 `bridge.json`，含平台、浏览器版本、入口哈希、路由、视口、命令名、状态码与异常，不记录请求头或 RPC 参数。Playwright 捕获断言失败截图。只有清理阶段才报告的请求错误另存关闭服务前的 `bridge-failed.png`。构建副本中分别模拟配置页额外请求 `get_app_config` 和隐藏流量图开关，应分别触发越权请求检查和可见性断言。正常构建不带注入。

这是构建后的浏览器集成验证。真实服务授权、TLS、磁盘持久化、冷启动、系统代理、TUN、桌面主界面与旧界面、Agent 的运行行为均在本套件范围外。

## 本次验证

基于 `c33a3ba5`，在 macOS arm64 上使用 Node 24.21.0、pnpm 12.9.1、Chromium 161.0.8219.4。未切换参考子模块。独立审查覆盖了 16 个旧场景和新增拒绝场景的映射、权限与退出清理。审查发现的 Windows 路径比较、失败记录落盘和客户端标识检查均已修正，Windows 和 Linux 尚未实机验证。

- 普通构建和 `CHIMERA_CI_SHARED_FRONTEND=1` 构建均使用 `pnpm web:build --outDir` 分目录输出。`pnpm test:webui:browser` 在普通构建上通过 17 项，共享构建加 `--repeat-each=5` 全部通过 85 次。指定 `CHIMERA_BROWSER_BIN` 单跑 `-g write-rejected` 通过。
- 两个临时构建副本分别触发额外 RPC 和隐藏开关的预期失败，命令均退出 1。查看了截图与 `bridge.json`，前者页面仍显示安全配置标题，后者保留流量图标签但失去复选框。
- `pnpm test:frontend` 通过 139 个文件共 666 项。`pnpm typecheck`、`pnpm lint:frontend-boundaries`、`pnpm lint:prettier` 和 `pnpm lint:oxlint` 通过。仓库 Oxlint 默认排除 `scripts/`，另用去掉排除项的临时配置检查了四个新脚本。
