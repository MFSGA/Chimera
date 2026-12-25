# 前端测试迁移与验收

## 范围

目标是让现有前端测试在本地和 CI 使用同一入口，新增用例自动发现，并移植上游的单元与 Chromium 组件测试。保留主界面、旧界面、Agent 的测试和独立的 Tauri E2E。此次不改产品 API、用户数据、系统配置或发布流程，不切换参考子模块。

按 L3 审查。维护者已委托迁移测试体系并统一 CI 入口。工作流变更需独立复核与维护者审查，未授权合入主线、手动触发工作流或发布。回退时一起还原测试代码、脚本、依赖与锁文件、测试配置和工作流，避免两套运行器混用。

## 基线与验收

Chimera 起点为 `50364f93`，只读参考为 `beddab47874580f81b70664d37dd92d0a626d428`，两者工作区在开始时均干净。对照根目录的 Vitest 配置、前端测试指南和前端 CI 步骤。将 nyanpasu 映射到 chimera，将 query 和 rpc 的现有职责映射到 interface。保留协议名称、存储键和模拟边界。

验证所有已跟踪前端测试均被自动发现且仅属于一个项目，原 37 个 WebUI 与 RPC 用例执行，测试类型检查通过，浏览器交互覆盖成功与失败。使用独立假数据和组件级 IPC 模拟，不读写真实配置。断言检查用户可观察状态或公开契约，失败留存 Vitest 输出并在测试结束时释放资源。手动验证失败用例能让统一命令失败。另跑桌面测试框架单元测试，不能据此宣称桌面 E2E、真实网络或系统授权通过。

## 发现机制与迁移清单

契约 `frontend-vitest-discovery`。旧版 `50364f93` 的 108 个文件中，67 个被前端包或根脚本点名，Ubuntu 前端测试步骤直接调用的脚本涉及 46 个。按文件路径去重，两个包内的 `proxy-group-layout.test.ts` 分别计数。此处统计脚本引用，不推断某个历史 CI 作业通过或失败。

统一入口 `pnpm test:frontend` 从各包 `tests/` 递归发现用例。7 个原位于 `src/` 的文件迁入 `frontend/chimera/tests/`，其中 `deep-link/{parser,settings}.test.ts` 使用 `deep-link-` 前缀保留语义。UI 的 `ref-modal-layout` 和 `ref-slider-contract` 从 CommonJS 改为 ESM，保留模拟 React 依赖的契约和原有断言。这两个 JavaScript 文件执行运行时检查，未开启 `checkJs`。其余测试通过 `tsconfig.test.json` 做静态检查。

| 工作区    | Node 文件 | Node 用例 | Chromium 文件 | Chromium 用例 |
| --------- | --------: | --------: | ------------: | ------------: |
| chimera   |        78 |       388 |             8 |            47 |
| interface |        28 |       137 |             1 |             5 |
| ui        |        15 |        52 |             8 |            36 |
| hooks     |         0 |         0 |             1 |             1 |
| 合计      |       121 |       577 |            18 |            89 |

原先关注的 37 条均在 Node 项目执行。应用层的 `browser-logs-policy`、`browser-profile-model`、`browser-traffic-policy`、`remote-access-policy` 各有 4、4、3、4 条。接口层的 `rpc-business-hooks`、`rpc-file-logs`、`rpc-transport` 各有 9、4、9 条。文件名里的 `browser-` 表示被测功能，只有 `.browser.test.*` 后缀选择真实浏览器。

## 对照与取舍

固定参考在 `ref/frontend/*/tests/` 有 354 个测试文件。本次移植和适配 31 个文件，共新增 158 条用例。13 个 Node 文件有 69 条，18 个浏览器文件有 89 条。测试框架和原有测试迁移完成，参考用例覆盖仍为部分对齐。相同文件名不能证明用例等价。

| 参考基线                                                                                                   | Chimera 路径及对应内容                                                                                                                                                                                                                                                                                                                                  |
| ---------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `vitest.config.ts`、`tsconfig.{browser,test}.json`、`docs/frontend-testing.md`、`.github/workflows/ci.yml` | 根目录同名配置、[使用说明](../../frontend-testing.md)、`.github/workflows/ci.yaml`。保留单独的 Tauri 框架测试。测试类型检查纳入 `desktop-entry.tsx` 提供的 TanStack Router 类型注册，未在浏览器中启动桌面入口。                                                                                                                                         |
| `frontend/nyanpasu/tests`                                                                                  | `frontend/chimera/tests`。复用 `icon-stub.tsx`，覆盖跨页导航、查找、权限标签、条件拆分、YAML、编辑器、代理分组、设置链接、Agent 技能卡、能力限制及远程访问。设置链接使用本项目已有的开源声明路由。                                                                                                                                                      |
| `frontend/rpc/tests`                                                                                       | `frontend/interface/tests`。使用 `src/ipc/rpc-transport` 的 `getClientId`、`createHttpEventTransport`、`createTauriEventTransport`、`createDefaultRpcTransport`、`createConnectionDetailsTransport` 和 `src/ipc/icon-transport` 的 `createIconTransport`。检验现有 `chimera-client-id` 与 `chimera-icons`。无传输的预览保留原 URL，运行时无 LuCI 类型。 |
| `frontend/query/tests`                                                                                     | `frontend/interface/tests`。移植 `log-viewer-state`、`core-log-viewer-state`，并通过 `useKvStorage` 和 `KvStorageProvider` 覆盖真实 React Query 生命周期。按本项目生成的 Tauri 接口模拟读写和事件，现有 `nyanpasu-kv-:` 缓存前缀保持不变。                                                                                                              |
| `frontend/{ui,hooks}/tests`                                                                                | 同名包。覆盖 Collapsible、CopyButton、HCT、Menubar、NavigationList、NumberStepper、SearchField、Slider、断点变化。                                                                                                                                                                                                                                      |

本轮没有移植本项目尚未提供的证书颁发机构导出页面、授权可调用命令清单、启动器样式菜单和参考版 Accordion 布局契约。存储写入在首次读取成功前受保护，保留此失败路径。后续按产品接口对齐进度复核这些差异，并逐项比对其他共享页面与 Hook。现有主界面、旧界面、Agent 和桌面测试保留独立覆盖边界。

## 关键回归与判定

- `frontend-browser-access`。使用独立的查询客户端、模拟的桌面命令、对话框与剪贴板。通过实际路由分别渲染网页和桌面场景。网页只能看到提示，不能请求令牌。桌面可以读取配置并点击切换，失败后保留原开关状态并显示错误。取消撤销时不能调用删除命令。只显示一次的合成令牌经确认后消失。未声明的 IPC 调用在清理时也会使测试失败。
- `frontend-browser-storage`。每个测试单独生成键并初始化内存值。延迟 A 的提交时切换到 B，解除等待后检查 A 的写入字节、B 的原值以及切回 A 的读数。读取失败阻止覆盖，刷新成功后才能写入。写入失败保留草稿，已确认视图保持原值，重试成功后再收敛。同步事件应同时重读已隐藏的键。测试释放等待中的写入、卸载 Hook、清理查询与模拟及本次拥有的缓存键。
- `frontend-rpc-stream`。模拟 EventSource 和请求结果，检查流重连、重复通知、连接释放、探测失败后的下一次探测，以及流关闭后收到 401 的回调和请求内容。无真实会话或网络请求。
- `frontend-browser-controls`。使用合成数据和可见控件，验证查找循环、折叠与展开、复制反馈、输入校验、键盘导航、可见状态和窄窗口布局。布局断言使用真实 Chromium 几何信息。图标占位和模拟剪贴板不能证明原生表现。

异步检查使用测试运行器默认期限内的可重试断言或显式 Promise。浏览器失败截图由 Vitest 生成，可能早于或晚于组件局部清理，看图时需核对采集点。已核对锁定的 Vitest 5.1.2、对应 Playwright provider、Playwright 1.66.1、vitest-browser-react 2.3.0、Tauri API 2.12.4。可在安装包的 `vitest/dist/chunks/run.*.js` 查看收尾回调顺序，在 `@vitest/browser` 的 tester 模块查看截图路径，在 `vitest-browser-react/dist/index.js` 查看清理注册，在 Tauri 的 `mocks.js`、`core.js` 查看 IPC 与桌面标志。

## 本地证据

- 迁移前以 `pnpm exec tsx --tsconfig frontend/chimera/tsconfig.json --test --test-concurrency=4` 加全部 108 个已跟踪的前端测试路径运行，508 条均通过。按标题及出现次数和 Vitest JSON 报告比对，原有用例全部保留。139 个文件均被收集一次，未发现跳过或重复文件。
- 正常执行及 `pnpm test:frontend --sequence.shuffle --sequence.seed=50364` 都通过 666 条。在临时目录无前端构建产物、无生成的语言文件，执行 `pnpm install --offline --ignore-scripts --frozen-lockfile --package-import-method=hardlink` 后复跑，666 条通过。移除临时目录内的生成语言文件后，`pnpm lint:ts:tests` 独立通过。
- 临时嵌套目录中放入一个 Node 和一个 Chromium 失败断言，以统一命令按目录筛选。两项都在指定项目报告断言失败，退出码为 1，浏览器产生 PNG。移除临时目录后再跑完整套件。
- `pnpm typecheck`、`pnpm lint:frontend-boundaries`、`pnpm lint:oxlint`、`pnpm lint:styles`、`pnpm test:changed-parts`（5 条）、`pnpm --filter @chimera/tauri-e2e test:unit`（48 条）、`actionlint .github/workflows/ci.yaml` 通过。聚焦命令 `test:integrations`、`@chimera/ui test:unit`、`test:agent:intent`、`test:providers` 分别通过 55、52、5、9 条。
- 独立静态复核已完成。工作流复用已锁定的上传 Action。当前 GitHub CLI 没有 `actions-lock` 子命令，已静态核对该工作流的 9 个 Action 和版本与基线及锁文件一致。维护者审查、托管 CI、截图上传与桌面 E2E 未验证。
