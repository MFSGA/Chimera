# E2E 动态目标、路由退场与失败证据

## 目标与边界

基线 `fdb7b8a66`。修正主界面退场页的路由快照，避免测试继续等待脱离的元素，在清理前抓取失败现场，并让长路径工作区能启动隔离的 Unix 控制器。工作流为 L3，维护者已明确批准。原分组、触发条件、失败传播、权限与检查名称不变。不改变 IPC、持久化格式、内核和服务配置、宿主网络或发布行为。依次回退 CI、测试工具和路由提交即可恢复。

## 对照与已知证据

- [端口页 f774aa3c](https://github.com/MFSGA/Chimera/actions/runs/52029167703/job/160871182264) 首次已找到可见元素，随后同一引用等待超时。另见 [混合端口卡片](https://github.com/MFSGA/Chimera/actions/runs/51696683108/job/159807959435)。
- [仪表盘 3fb9592f](https://github.com/MFSGA/Chimera/actions/runs/51971594394/job/160687530578) 同一文件树，另一个目标超时。两轮各 61/62。已查看日志、截图与 HTML。afterTest 时各有一个目标，无法据此推断超时前的节点身份或可操作性。
- 固定的 WebdriverIO 9.32.0 在当前元素上轮询 waitForDisplayed。hasElementId 对缺失的 ID 会重新查找。内置驱动 1.4.0 的 execute_script 可以返回缓存中已脱离的对象，每次查找也可能分配新 ID。不能通过 ID 变化推断元素被替换。@wdio/mocha-framework 9.32.0 实际解析 Mocha 10.8.2。
- 上游基线为干净的本地 `ref@beddab47874580f81b70664d37dd92d0a626d428`。从 `frontend/nyanpasu` 映射到 `frontend/chimera`，移植 `src/components/router/animated-outlet.tsx` 的冻结逻辑和 `tests/animated-outlet.browser.test.tsx` 的六个用例。沿用 Chimera 接口包、既有退场时序、嵌套动画隔离、路由键和流冻结边界。保持主 UI、legacy 和 Agent 使用同一套业务 API，无 E2E 上游移植。
- TanStack Router 1.170.46 的 Outlet 和 Match 按路由 ID 读取 `ids` 和 `getMatchStore`。旧字段没有冻结这些读取。Chromium 复现退场页渲染新子路由及设置链接不活动。改用上游的 `byRoute`、`ids`、`getMatchStore`、位置、状态和 `__store` 快照。六个上游用例从五个失败变为全部通过。第七个用例点击进入设置后验证活动链接，旧实现失败，修复后通过。该复现不能解释所有 Windows 超时。
- 两侧的 `src/pages/(main)/main/settings/clash/network/index.tsx` 和 `dashboard/index.tsx` 保留 `port-settings-container`、`dashboard-widget-container`。Chimera 另有组合设置页。两侧 `src/components/widgets/widget-config-control.tsx` 退出时会短暂保留禁用的控件。macOS 清理前 HTML 中六个按钮均已禁用，父层 inert、aria-hidden 且仍有透明度。见 [仪表盘恢复合同](dashboard-widget-config-retry.md)。

## 用户操作与验收

- Windows embedded 的 hermetic 覆盖 settings、main 等分组。沿用各用例初始窗口、语言、主题、配置和实际控件。设置侧栏点击一次，确认目标路径与活动链接，再验证唯一可见的当前页容器和控件。仪表盘验证主窗口中的卡片、图标和交互。结束时恢复主题与窗口大小并读回。保留旧版 UI、Profile 数据和原业务断言。
- 仅对能通过选择器重新定位的唯一目标重复查找。要求仍在页面内且不处于退场路由。原先需要点击就绪的控件还要通过 isClickable，其检查可能滚动视口。只重查陈旧的元素，不重放点击或写入。退出节点、重复目标、错误页面、遮挡、驱动异常和恢复失败均不能冒充成功。保留反向等待、多元素和指定子节点身份断言。
- 观察到尚未移除的配置或重置控件时，任一启用、缺少 inert 或缺少隐藏标志的样本都必须立即失败。只允许保护完整的按钮完成退出，五秒内必须全部移除。仍断言保存被禁用、重试可见和原始值未被重写。采样无法证明每一帧的状态。Chromium 的 `widget-config-control.browser.test.tsx` 使用真实菜单、Motion 与合成存储，点击退出后检查禁用和隐藏、原节点脱离且没有存储写入。测试预构建入口覆盖 `subscription-quota-wave.tsx`，避免组件注册表首次加载 D3 触发浏览器重载。
- 通过 test:unit 检查反例、错误原因保留、失效会话、钩子、文件归属、短路径和摘要。macOS/Linux 默认目录只允许创建它的 launcher 清理。显式路径和 worker 都没有清理权。Windows 保持原有目录。中断可能遗留临时目录，禁止扫描清理共享临时根。
- 当前元素与路由等待超时时在抛错前采证，仪表盘另有清理前采证。afterTest 和 afterHook 分别保存后续现场。驱动请求失败不能吞掉首个错误，已知会话无效时停止采证。摘要只列各步骤结果、受认可的失败文件名和诊断链接。原始截图、HTML 与日志仅限合成配置，可能含应用内容，分享前须人工检查。

执行浏览器测试、harness 单测、类型、工作流和格式检查。桌面以实际二进制、用例顺序、窗口是否可见和完整 Windows hermetic 首轮分别记录。锁屏时的隐藏 WebView 不能证明可见桌面上的控件行为。真实 TUN、系统代理、Service 和外部网络不在验收范围。实际执行及未覆盖项见 PR。

## 布局用例之间的语言与窗口隔离

适用于 main 和 Windows hermetic 中的 `about-main-layout`、`connections-main-layout` 和 `logs-main-layout`。三个用例均以已保存的应用语言和当前主题运行。布局、可见控件、输入和路由断言不依赖特定译文，不应替用户改写下一次加载的语言。语言切换流程仍由专门的语言用例覆盖。

- 默认从 legacy 启动。选中主窗口，记录原尺寸与语言缓存原值（包括键不存在），只调整主窗口至 1240×638。打开目标路由后等待字体就绪，执行原有可见控件交互与布局断言。未增加等待期限或操作重试。
- 清理时重新选中主窗口，恢复并读回尺寸，确认缓存原值未变。任何准备步骤在调整尺寸后失败也必须尝试恢复。缓存读回只验证测试隔离，不证明用户切换语言成功。
- 在同一进程依次执行 `proxies-node-main`、`logs-main-layout`、`settings-main-layout`、`dashboard-main-layout`。使用英文初始配置，设置页应读到原始英文缓存，仪表盘刷新后必须完成窄窗和宽窗断言及 KV 恢复。另以关于、连接、仪表盘、日志、设置的顺序验证。两组都是精选用例，不能代替完整 hermetic 或冷启动验证。
- 检查 WebDriver 命令中的窗口选择、缓存和尺寸读回。失败时对比清理前的 JSON、截图与 afterTest。只使用测试自有数据，原始页面和日志不得提交。

该 L1 修复只涉及上述三个布局测试及其共用准备和清理步骤，不改变产品语言同步、驱动或其他测试的语言契约。可单独回退该测试提交。

## 菜单、输入框和 Tooltip 之间的弹层隔离

契约 `main-layout-popup` 覆盖 main 和 Windows hermetic 的 `main-dropdown-menu`、`main-input` 和 `main-tooltip`。同一轮内切换 worker 仍可能复用主窗口。L1 改动仅限 E2E 和事实记录，不改产品、驱动、CI 或配置接口。可单独回退本次修复。

- 主窗口 1240×638。菜单使用仪表盘的设置入口，输入框使用 Web UI 设置的外部控制器入口。保留输入框的浅色、字体和原有语言准备，菜单和提示按当前应用语言运行。菜单按 Enter 打开，输入框点击打开后聚焦。检查原有布局，无需提交配置。调用前要求唯一触发器为关闭且无对应弹层，拒绝接管已有弹层。
- 在动作前登记 afterEach 清理。触发器仍打开时按一次 Escape，即使布局断言失败也要执行。最多等 5 秒，只读检查触发器关闭和内容卸载。弹窗必须同时卸载遮罩。超时保留末次层数、触发器状态和原始错误。afterTest 保留测试失败现场，afterHook 另存清理失败，不用后一个用例按键补救。
- 连接页等待唯一可交互的列设置按钮，沿用 15 秒预算。按实际动作使用的整数坐标再次检查中心点，记录命中元素、弹窗状态和遮罩。执行一次 WebDriver 鼠标进入，核对目标收到的合成事件、可见提示文案与内外层样式，再移出并确认卸载。WDIO 9.32.0 和 vendored 插件 1.4.0 仅证明 WebView 合成事件。无原生输入、刷新、冷启动和网络承诺。
- 在同一会话按菜单、全局样式、输入框、Tooltip 的顺序执行，另跑独立 Tooltip 和 main。对照输入框结束后、任何跳转前的主窗口。旧版本仍有打开的对话框，修复后应无内容和遮罩。模拟测试随 test:unit 运行，验证分步卸载、遮罩不退出和已有弹层，不能替代桌面验收。诊断存入每次运行独立的 CHIMERA_E2E_ARTIFACT_DIR，仅用隔离配置，不提交截图和原始日志。
