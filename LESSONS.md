# Chimera Engineering Lessons / 已验证工程经验库

供维护者和编码/审查 Agent 在相关模块工作前阅读。本文件记录**已证实的工程失败及其防复发措施**，不是 TODO 或推测清单。

- 遵循 [AGENTS.md](AGENTS.md)、[AI 治理规范](docs/ai-development-governance.md)、[ref 对齐](docs/ref-alignment-guide.md)、[测试验收规范](docs/testing/README.md)；经验记录不能自行放宽已有门禁。
- 只收录真实复现、已确定根因、有可核对的 Issue/PR/CI/commit 的缺陷。仅凭一次失败、CI 红灯或猜测不等于上游/本地已确诊。
- 区分“真正的产品回归”“参考实现缺陷”“测试边界/驱动限制”“环境/平台问题”；对于 ref 缺陷给出对应 SHA/路径和最小复现，记录必要的偏离与复查条件。
- 不收录密钥、完整订阅、用户配置、真实个人信息、未经脱敏的截图/日志；发生 host TUN/Service 副作用时注明所在隔离 VM 和恢复证明。
- 已验证问题优先补能检出旧实现的回归测试，并注册测试执行入口，确保 CI/独立审查能发现复发。
- 再次出现时审查重复原因、是否需要添加 CI 检查；修改 AGENTS/CI/Review 门禁属于 L3，只有维护者可批准。
- 对尚无根因的问题开 Issue 标记“待核实”，**不得填写本文件为已确认事故**。

## 已确认条目索引

| 编号                | 日期       | 模块                | 问题与证据                                                                                                                     | 状态      |
| ------------------- | ---------- | ------------------- | ------------------------------------------------------------------------------------------------------------------------------ | --------- |
| LESSON-20261014-001 | 2026-10-14 | Rust / CI           | macOS epoch PID 集成用例第二次 spawn 收到 `NotFound`；PID 文件读取竞态是候选根因，PR #479 远端复验待完成                       | Open      |
| LESSON-20261014-002 | 2026-10-14 | Proxies / E2E       | Windows 桌面 E2E 激活配置后仍显示旧代理组图标；后端缓存未随 profile 刷新事件失效，PR #479 新 SHA 远端复验待完成                | Open      |
| LESSON-20261014-003 | 2026-10-14 | Profile / E2E       | PR #481 的 Linux 定时刷新测试和 Windows 流量菜单 E2E 未等待异步状态收敛；修复待新 SHA 复验                                     | Open      |
| LESSON-20261014-004 | 2026-10-14 | Development         | PR #481 首次提交钩子未使用外接盘 Cargo target，写满主卷；显式传入 target 后 hooks 通过                                         | Mitigated |
| LESSON-20261015-001 | 2026-10-15 | E2E                 | main-first 套件误用仅存在于 main UI 的 `app-root` 作为 legacy 就绪标记；本地隔离 WebKit 运行复现并修正                         | Verified  |
| LESSON-20261015-002 | 2026-10-15 | E2E                 | PR #481 Windows 规则图标用例的路由就绪等待超时，具体条件未定位；目标用例已缩小等待范围，待新 SHA 复验                          | Open      |
| LESSON-20261015-003 | 2026-10-15 | Development         | PR #481 本地验证误用了 PR #482 Cargo target，混入另一分支类型产物；已确认并隔离构建目录                                        | Mitigated |
| LESSON-20261016-001 | 2026-10-16 | Development         | 在未准备好的 worktree 调用 `pnpm exec` 触发依赖安装；已中断，须先核对依赖状态并用已安装工具运行检查                            | Mitigated |
| LESSON-20261016-002 | 2026-10-16 | Frontend / CI       | PR #484 transform-chain 行组件首次遗漏 `isLast` 解构，提交钩子的类型检查在提交前发现并阻止了错误                               | Mitigated |
| LESSON-20261017-001 | 2026-10-17 | E2E / CI            | Windows Edge 154 对 `data:` no-cors fetch 返回 `basic`；兼容 readable `basic` 与标准 `opaque` 响应                             | Verified  |
| LESSON-20261017-002 | 2026-10-17 | Profile / Rust      | `start_producers()` 原先只投递 actor cast；await actor 回复后 Profile 测试 72/72、PR #485 CI/E2E 通过并已合入                  | Verified  |
| LESSON-20261017-003 | 2026-10-17 | E2E                 | Traffic 路由 E2E 修正窗口准备及侧栏状态读取；精确 PR SHA 的 Windows hermetic 和隔离套件通过                                    | Verified  |
| LESSON-20261017-004 | 2026-10-17 | CI / Linux          | 前端-only job 误跑依赖 GTK/GLib 的 Rust 测试；已移入后端门禁，PR #489 的 Ubuntu 测试通过                                       | Verified  |
| LESSON-20261017-005 | 2026-10-17 | E2E / Windows       | PR #484 的平滑滚动在 Windows Edge 154 只到达 49/820px；改用即时定位并在清理时复位视口                                          | Verified  |
| LESSON-20261017-006 | 2026-10-17 | E2E / Windows       | PR #490 Dashboard 右键 E2E 漏发 `pointerdown`；驱动已补合成 PointerEvent，待 Windows 复验                                      | Open      |
| LESSON-20261017-007 | 2026-10-17 | E2E / Windows       | PR #490 的 invoke 属性不可改写且测试插件未获 capability；改为 E2E-only app IPC 故障注入，待 Windows 复验                       | Open      |
| LESSON-20261018-001 | 2026-10-18 | E2E / Windows       | PR #477 E2E 等待现逐轮重新查询元素；精确 SHA 的 Windows E2E 通过                                                               | Verified  |
| LESSON-20261018-002 | 2026-10-18 | E2E / Windows       | PR #490 Dashboard 用例假设中文 UI；当前英文菜单被误判为未打开并再次右键关闭，改用稳定选择器待新 SHA 复验                       | Open      |
| LESSON-20261019-001 | 2026-10-19 | E2E / Windows       | PR #490 主题断言检查错 DOM 节点；主题类位于 `#root` 而非内部 app-root，已改用真实主题根节点待复验                              | Open      |
| LESSON-20261019-002 | 2026-10-19 | E2E / Windows       | PR #490 成功重试后配置弹层关闭；测试先重开弹层再核验控件状态                                                                   | Open      |
| LESSON-20261019-005 | 2026-10-19 | E2E / Localization  | 语言切换需先应用本地 locale，再独立验证 typed 配置、持久化与 legacy 页面；PR #499 的复现已修复，当前分支待验证                 | Mitigated |
| LESSON-20261019-006 | 2026-10-19 | Rust / Windows      | PR #494 取消刷新测试对 `Notify` 的时序未受控；新增确定性屏障覆盖通知先于 waiter 登记的情况，历史 CI 根因未证实                 | Mitigated |
| LESSON-20261019-007 | 2026-10-19 | Git / Delivery      | PR #494 首次 push 使用的 SSH 凭据无仓库写权限；改用活动 GitHub CLI 凭据的 HTTPS push 成功，提交 verified                       | Mitigated |
| LESSON-20261020-001 | 2026-10-20 | E2E / Localization  | PR #501 locale cache 受前置 spec 影响；路由标记需比较每层 outlet 的 child match key，不依赖动画透明度                          | Open      |
| LESSON-20261020-002 | 2026-10-20 | E2E / Dashboard     | PR #501 的 Popover 需等待打开状态与控件；本机 WebKit 路由动画前置偶发超时，Windows 新 SHA 待复验                               | Open      |
| LESSON-20261020-003 | 2026-10-20 | E2E / WebDriver     | PR #507 的 refresh 不等待新文档加载；需验证文档身份变化、再等 React 挂载                                                       | Open      |
| LESSON-20261021-001 | 2026-10-21 | Governance / Review | 历史重写规则修改遗漏审查清单与 PR 模板中的旧禁令；须同步所有规范副本并交叉检查                                                 | Mitigated |
| LESSON-20261021-002 | 2026-10-21 | E2E / WebDriver     | 跨平台焦点/布局快照需对应真实状态；PR #515 新 SHA E2E 复验待完成                                                               | Open      |
| LESSON-20261022-001 | 2026-10-22 | E2E / WebDriver     | `executeAsync` 完成不会自动清除页面定时器；路由轮询须停止并清除所有待执行 timer，PR #515 新 SHA 待复验                         | Open      |
| LESSON-20261023-001 | 2026-10-23 | CI / Linux          | PR #518 ARM64 target image fix; dedicated cross-build run 39623084868 passed                                                   | Verified  |
| LESSON-20261023-002 | 2026-10-23 | CI / Linux          | PR #518 preserves JSON quoting in non-nightly cross builds; dedicated ARM64 run 39623084868 passed                             | Verified  |
| LESSON-20261023-003 | 2026-10-23 | E2E / macOS         | Legacy Connections UI run stopped before assertions because embedded WebKit remained hidden; UI interaction unverified         | Open      |
| LESSON-20261025-001 | 2026-10-26 | CI / Release        | Draft Release visibility and updater signature resolution fixed; v0.27.1 build and manifest regeneration verified              | Verified  |
| LESSON-20261026-001 | 2026-10-26 | CI / Dependencies   | Alpha stable version outran rolling assets; macOS prepare 404 in run 40315139018; v0.27.1 build passed                         | Verified  |
| LESSON-20261026-002 | 2026-10-26 | Updater / Alpha     | Alpha updater asset-version regression; source fix present but Rust assertions still need a recorded run                       | Open      |
| LESSON-20261026-003 | 2026-10-26 | Updater / Release   | Draft asset URLs contained temporary `untagged-*` paths; stable tag URLs and downloads verified after regeneration             | Verified  |
| LESSON-20261026-007 | 2026-10-26 | E2E / Dashboard     | Resize E2E hid a JSON key-order assertion defect behind cleanup; capture pre-cleanup evidence and compare objects structurally | Mitigated |
| LESSON-20261027-001 | 2026-10-27 | E2E / Dashboard     | Resize E2E requested 680px but kept an 8-column grid; assert the measured four-column grid interval                            | Open      |
| LESSON-20261027-002 | 2026-10-27 | Rust / concurrency  | Agent proxy rollback and stale-port repair must serialize with newer user settings                                             | Verified  |
| LESSON-20261028-001 | 2026-10-28 | CI / Linux          | Ubuntu runner image dropped `webkit2gtk-driver`; choose the available WebKit driver package and verify against fresh CI        | Mitigated |

| LESSON-20261029-001 | 2026-10-29 | Shared KV / IPC | ref 在事件监听注册失败后仍开放读取；Chimera 增加重试与就绪门控，并用 23 项前端测试覆盖 | Mitigated |
| LESSON-20261029-002 | 2026-10-29 | E2E / Storage | PR #548 新 IPC 返回 value/revision；Dashboard 用例仍按旧字符串合同读写，Windows hermetic 失败 | Mitigated |
| LESSON-20261029-003 | 2026-10-29 | CI / Dependencies | PR #550 首次选中的 TanStack 版本仍在 24 小时 release-age 窗口；本地复用旧 pnpm store 未能替代新鲜验证，调整版本后精确 SHA CI/E2E 通过 | Verified |
| LESSON-20261030-001 | 2026-10-30 | Rust / macOS testing | `muda::Menu` 在普通 Rust 测试线程 panic；用共享的纯菜单模型测试，原生托盘仍需桌面验证 | Mitigated |
| LESSON-20261031-001 | 2026-10-31 | Profiles / ref | ref 布局函数允许未知 UID 插入；新增失败复现与最小存在性验证，21 项测试通过 | Mitigated |
| LESSON-20261031-002 | 2026-10-31 | Rust / Development | 无范围的 Cargo fmt 扫到 vendor 和 runtime 子模块；已仅还原非目标差异，改用指定包的格式检查 | Mitigated |
| LESSON-20261031-003 | 2026-10-31 | NixOS / Rust tests | Nix glibc 2.42 测试解释器混用 GTK/WebKit glibc ≥2.43 导致测试进程启动失败；隔离新 loader 复验 80/80 | Mitigated |
| LESSON-20261031-004 | 2026-10-31 | Profiles / DnD / TypeScript | 通用 DragDropProvider sensors 联合类型和 useSortable 数组类型不兼容，推导数组又触发 TS2883；显式取 Sortable hook 参数数组类型，完整 typecheck 通过 | Mitigated |
| LESSON-20261031-005 | 2026-10-31 | Frontend / CI / i18n | 国际化测试把复数消息误当字符串，Ubuntu CI localization 失败；改为解析各分支并验证五语占位符 | Mitigated |
| LESSON-20261031-006 | 2026-10-31 | CI / Linux RPM nightly | 夜间应用版本含 `-alpha`，RPM Version 字段不接受 `-`；按 ref 单独生成 Linux SemVer metadata 版本并纳入 CI | Mitigated |
| LESSON-20261031-007 | 2026-10-31 | CI / macOS Deno | 夜间构建产物重命名因远程 JSR `@std/path` manifest 无法读取失败；本步骤改原生 `node:path` 并覆盖产物命名 | Mitigated |
| LESSON-20261031-008 | 2026-10-31 | Profiles / Router / Windows E2E | 共享 ProfileCard 在独立 folder route 调用 `$type.useParams()` 导致主窗口 Invariant/Error Boundary；依 ref 从 item 推导详情类型 | Mitigated |
| LESSON-20261031-009 | 2026-10-31 | Profile detail / E2E | 名称编辑校验动画测试寻找不存在的 `card-root`，实机 DOM 为 `w-96` 无稳定标记；使用 `profile-field-dialog` 并保留动画尺寸门禁 | Mitigated |
| LESSON-20261031-010 | 2026-10-31 | Profiles / URL / ref alignment | `new URL()` 接受 FTP/File/JavaScript 等非订阅协议；共享 ref 的 HTTP(S) Zod schema 并加 CI 回归 | Mitigated |
| LESSON-20261031-011 | 2026-10-31 | Profiles / Actor / remote import | 未知文件夹的远程导入曾先 Fetch 后拒绝；按 ref 在下载前校验，测试严格断言 Fetch 0 次 | Mitigated |
| LESSON-20261031-012 | 2026-10-31 | NixOS / Btrfs / Rust tests | Tauri 测试二进制链接在 Btrfs `reserve_bytes` 阻塞；Cargo check 成功，完整 Client 测试待环境复验 | Open |
| LESSON-20261103-001 | 2026-11-03 | Runtime / Windows / ref | 原样迁入原生存储路径测试在 Windows 将 `/data/ui` 错判为正确路径；改为 `Utf8Path::join` 生成预期值，重新运行 12/12 通过 | Mitigated |
| LESSON-20261104-001 | 2026-11-04 | Rust workspace / Cargo target / pnpm store | 默认 D 盘耗尽导致完整测试链接失败；恢复空间后在默认位置完成全量测试，pnpm 元数据策略检查仍告警 | Mitigated |
| LESSON-20261109-001 | 2026-11-09 | Application config / updater channel | 启动渠道归一化若替换 symlink 别名会丢失链接节点；写入解析后的目标并加入回归 | Mitigated |
| LESSON-20261110-001 | 2026-11-10 | Clash config / nested patch | 新增嵌套 transparent_proxy patch 未标记 serde default，稀疏历史 patch 反序列化失败；补默认并由旧配置 patch 回归检出 | Mitigated |
| LESSON-20261110-002 | 2026-11-10 | Runtime builder / platform tests | Linux-only runtime builder 用例在 macOS 请求 Linux 配置并失败 `UnsupportedTarget`；将用例限制到 Linux target，macOS 不再误报但仍需 Linux 执行 | Mitigated |
| LESSON-20261110-003 | 2026-11-10 | Effects / test expectations | 新增 transparent proxy effect 后两个完整 effect 序列断言漏加新 effect；更新 plan/executor 顺序断言并由 45 项测试覆盖 | Mitigated |
| LESSON-20261110-004 | 2026-11-10 | Service / ref defect | pinned ref 配置允许 Mihomo Alpha，Service 仅允许 Mihomo；复现后统一 stable/alpha 判定并加入回归，Linux runtime 仍待实测 | Mitigated |
| LESSON-20261111-001 | 2026-11-11 | Updater / mainline integration | 按旧分支拆批次 Rebase 后没有更新 `client/mod.rs` 构造依赖，lib check 11 处错误、test 另 3 处缺参；补齐 actor 启动注入与 Stable 测试参数，并重跑真实用例 | Mitigated |
| LESSON-20261113-001 | 2026-11-13 | Tauri startup / Windows E2E | Push E2E run 43432488787: 原生 Tauri setup 线程调用 `TaskTracker::spawn` 触发 no reactor panic；改 `spawn_on(handle().inner())`，同步线程回归与 844 项 Rust lib 测试通过，待远端 E2E 复验 | Mitigated |
| LESSON-20261113-002 | 2026-11-13 | Application config / CI | Push CI run 43432488898: 嵌套 `window_close` 新字段缺少顶层 patch 的 `serde(default)`，三平台 2 项稀疏 patch 测试失败；依 ref 补属性，233 项配置测试通过，待新 SHA CI 复验 | Mitigated |
| LESSON-20261114-003 | 2026-11-14 | Service owner fencing / supervisor | 独立复核发现 CoreManager 锁不能阻止 Instance supervisor 自主 respawn；在 supervisor current-child 锁内校验 UUID/PID、恢复 DNS 并取消，Core Manager 全套 137 通过、2 忽略 | Mitigated |
| LESSON-20261115-001 | 2026-11-15 | Startup retry / Rust tests | 退避测试将调用前采样时间误当调度基准，出现 1.000033459s 与 1s 的微小差异；为调度策略注入显式 Instant 后精确验证 ref 延迟 | Mitigated |
| LESSON-20261115-002 | 2026-11-15 | Service owner fencing | `submit_v2` 仍将旧版无身份 `Recover` 直接送入 manager，可绕过新增 installation fence；拒绝旧命令并验证 config/data/无身份三种 admission 均失败关闭 | Mitigated |
| LESSON-20261115-003 | 2026-11-15 | Rust test authoring | 新共享启动状态测试模块首次漏掉本地 `Arc`/`Mutex`/`HashMap` imports，测试编译时发现；补充显式 imports 后目标测试通过 | Mitigated |
| LESSON-20261115-005 | 2026-11-15 | Tauri startup / local runtime | CI run 43720593308 显示 Local runtime 监视器在同步 setup 线程调用 `TaskTracker::spawn` 并 panic；同步线程回归覆盖该入口 | Mitigated |
| LESSON-20261115-006 | 2026-11-15 | Tauri startup / Windows E2E | PR #638 run 43724729524 证明只修 Local runtime 漏了 `setup.rs:300` 快捷键泵、facade monitor 与 Clash setup forwarders；同步 setup 中的 tracked task 必须统一走 Tauri runtime scheduler | Mitigated |
| LESSON-20261116-002 | 2026-11-16 | Startup recovery / Actor admission | LiveAttempt 隔离误挡纯设置保存，放行后又会覆盖未解决尝试；保留 source-only patch 并由生产 actor 回归覆盖 | Mitigated |
| LESSON-20261116-003 | 2026-11-16 | Startup recovery / Actor admission | unresolved attempt 拒绝 deferred retry 时必须恢复 deadline；source / lifecycle recovery 需要从正常 reconcile 入口可达，shutdown 不覆盖原 attempt | Mitigated |
| LESSON-20261116-004 | 2026-11-16 | Startup recovery / committed target | 成功的 Reconcile 已应用当前 Profiles 后，恢复不能再写回旧 baseline；需让实际 actor 回归确认最终运行配置 | Mitigated |
| LESSON-20261116-005 | 2026-11-16 | Development / test workflow | 新增 actor 回归后才补读测试规范；随后按 T01/T02 复核并明确真实 actor 边界 | Mitigated |
| LESSON-20261116-008 | 2026-11-16 | Startup / Service readiness | ready 与 unavailable 的 readiness 变化都要触发 owner follow-up；同代探测恢复断言需同步覆盖新语义 | Mitigated |
| LESSON-20261119-001 | 2026-11-19 | CI / Signature | Daily Manifest bot 未签名提交被 GH013 拒绝；GitHub Verified GraphQL 修复待 CI 复验 | Mitigated |
| LESSON-20261119-002 | 2026-11-19 | E2E / Linux viewport | 外窗 1240px 实际 WebKit 内窗 1189px；维持 ≥1200px 内窗断言，增加请求的窗口尺寸并重跑 WebKit 2/2 | Verified |
| LESSON-20261119-003 | 2026-11-19 | E2E / Runtime / Proxies | 隔离 UID=root 让 Service probe 变 Unknown；首个 Config 自动激活后重选只产生 unchanged；真实 Core+13 项 WebKit E2E 复验通过 | Verified |
| LESSON-20261119-004 | 2026-11-19 | E2E / Router | 点击导航后漏等嵌套动画导致几何和 Tooltip 误失败；旧路径重定向不能用 pathname 恒等辅助函数验证 | Verified |
| LESSON-20261120-001 | 2026-11-20 | Proxies / Delay UI | Native Core 已解析实时测试参数；UI 漏捕获延迟请求失败，沿 ref 五语文案补可见反馈并由真实 WebKitGTK 验证 | Verified |
| LESSON-20261120-002 | 2026-11-20 | Providers / E2E / Task | 实测 Core SAFE_PATHS 拒绝 config 目录下的 Provider；改用隔离 data，Native 更新失败必须让 Task 保持 rejected | Verified |
| LESSON-20261120-003 | 2026-11-20 | Providers / HTTP E2E / Dialog | 列表批量更新吞错误成功；真实 loopback HTTP 验证 1→2→3、503 时 Task error，X11 原生弹窗必须先聚焦 | Verified |
| LESSON-20261120-004 | 2026-11-20 | Connections / Main UI / Legacy E2E | ref DataPage 底部 dock 与虚拟表格留白；Legacy 分离；控件 data-slot、X11 子像素边界按真实 UI 验证 | Verified |
| LESSON-20261120-005 | 2026-11-20 | Connections / Core / Virtualization E2E | ref 44px + 物理 spacer；48 条真实 Core 长流；Guard 有效 mixed-port 与 WebKit 双击驱动限制 | Verified |
| LESSON-20261120-006 | 2026-11-20 | Connections / RPC Auth / Closed History | 不伪造 ref RPC proxy:write；详情本地化 formatBytes；真实 48 流归档 Closed/All 只读 E2E | Verified |
| LESSON-20261120-007 | 2026-11-20 | Migration / child_result / macOS | 完整 arm64 binary 复现 result 路径软链接被原子 rename 替换（外部目标字节未改）；写前拒绝已有节点/链接/缺失父目录，独立实机 smoke 复验通过 | Mitigated |

### LESSON-20261120-007：独立 Migration 子进程必须先验证私有结果文件

- **复现证据**：`DIFF-104` 的 `backend/tauri/src/migration_child.rs::execute_to_file` 原先先运行生产 Runner，再调用 `chimera_persistence::write::atomic_write` 提交 JSON。`DIFF-105` 首次使用已链接 arm64 Mach-O binary 验收时，向 CLI 提供已存在的 `result.json` 符号链接，子进程报告成功并将原子写入重命名到该路径（软链接节点消失）；**链接目标的原始文件未被写入**。这不是用户配置丢失，但不满足内部一次性结果必须由父进程事先预留的语义。
- **根因和修复**：通用 `atomic_write` 的语义是安全原子替换现有文件，而不是“仅创建新文件”。结果路径是独立的协议输出，不能直接沿用允许替换的持久化合同。`execute_to_file` 现于启动迁移前使用 `symlink_metadata` 拒绝任何已存在节点、父目录缺失/链接或非目录；写报告时再校验，改用共享 Migration 原子文件入口。父进程仍限定独立私有 TempDir，避免不可控目录的并发替换。
- **防复发与范围**：`migration_child::tests::{occupied_result_node_rejects_migration_before_any_user_data_writes,existing_result_file_or_missing_parent_rejects_migration_before_running}` 和 `scripts/ci/verify-migration-binary.py` 的实际命令行场景核验外部节点字节与迁移状态均不改变。该手动 binary 验收未等同 Windows/Linux/GUI E2E 或 CI 通过；发布包另需验证签名和平台入口。

### LESSON-20261113-001/002：架构迁移要覆盖原生运行时与稀疏配置

- **Windows 启动证据**：GitHub Actions [Tauri E2E push 43432488787](https://github.com/MFSGA/Chimera/actions/runs/43432488787)，原生 setup 执行 `TaskTracker::spawn` 在 `resolve.rs:213` panic：`there is no reactor running`。该作业的诊断 ZIP 只有启动日志，没有失败时截图，因此结论限于日志所确定的 Tokio 上下文问题。修复使用已有 `core/storage.rs` 的 `spawn_on(..., tauri::async_runtime::handle().inner())` 调度方式，并新增普通线程中调度与排空的回归测试。当前本地 `chimera --lib` 844/844 通过、1 ignored；远端实际桌面 E2E 尚未重跑。
- **配置 CI 证据**：GitHub Actions [CI push 43432488898](https://github.com/MFSGA/Chimera/actions/runs/43432488898)，Ubuntu、Windows、macOS 的 `chimera-config` 都有 2 项测试失败（`missing field window_close`）。原因是迁入 `#[patch(nesting)]` 后，Chimera 顶层 Patch 缺少 ref 的 `#[patch(attribute(serde(default)))]`。补齐后旧字段别名与发布渠道稀疏 Patch 回归通过，并新增嵌套覆盖不触碰其他字段的测试；配置全库 233/233 本地通过。尚未以新 SHA 重跑三平台 CI。
- **防复发**：从原生应用启动回调安排 Tokio 任务必须明确运行时上下文；引入嵌套 `struct_patch` 字段时必须验证完全缺失的稀疏补丁以及仅更新一个子字段的场景。不要只凭 `cargo check` 认定操作系统 GUI 启动和配置兼容行为已验证。

### LESSON-20261115-005/006：同步 setup 中所有跟踪任务必须显式选择 runtime

- **证据**：PR #638 的 Windows Desktop run [43724729524](https://github.com/MFSGA/Chimera/actions/runs/43724729524) 在 WebDriver 就绪前退出。下载并打开失败附件 `tauri-e2e-diagnostics-43724729524` 后，三个启动尝试都在 `setup.rs:300` 报 `there is no reactor running`；无截图/视频，因为 app 未启动 WebDriver。首个修复只将 `LocalRuntimeHost` 监视器改为 Tauri runtime，未覆盖随后同步调用的快捷键 pump 与 Service API monitor。
- **修正**：抽出 `utils::task::spawn_tracked_on_tauri_runtime`，供 `setup`、facade monitor、Local runtime、Clash event forwarders 和 window resolution 复用。此函数在 Tauri runtime handle 上调用 `TaskTracker::spawn_on`，同时保留统一 shutdown drain。
- **防复发**：原生 Tauri `setup` 回调及其同步调用链不得使用裸 `TaskTracker::spawn`。逐项检查 setup 阶段所有 task tracker 调度点；在普通测试线程验证共享 helper 不依赖当前 Tokio context，并以 Windows desktop startup E2E 确认实际启动路径。

### LESSON-20261103-001：原生路径重写测试不能假定 Unix 分隔符

- 证据：在 Windows Rust stable 1.99.0，初次运行 `cargo test -p chimera-core-manager --lib native_store::`，12 项中 2 项因预期 `/data/ui`、`/data/providers/local.yaml` 与实际 `/data\\ui` 等平台路径不同而失败；存储租约/迁移测试 10 项通过。
- 修正：只调整 `crates/chimera-core-manager/src/native_store/paths.rs` 中的测试预期，使用 `Utf8Path::join` 生成同平台路径，未改变 `rewrite_paths` 生产逻辑。重新运行原生存储测试 12/12 通过，随后 Runtime 全库 121 通过、1 忽略。
- 防复发：跨平台迁移参考用例要区分文件系统路径（平台分隔符）与 URL/代理传输路径（协议分隔符）；保留测试对 `/ws`、证书 PEM 和凭证字段不重写的断言。本轮未执行 Linux/macOS 真实桌面 E2E。

### LESSON-20261031-001：Profile Layout 未知 UID 不能静默插入文件夹

- 日期：2026-10-31；状态：Mitigated；模块：Profiles / ref 迁移。基线 `ref` `1b5d73c53a7141d216a8a0a7751be38a295be059`，路径 `frontend/nyanpasu/src/pages/(main)/main/profiles/_modules/profile-layout.ts::moveProfileInLayout`。
- 复现证据：在 Chimera 直接迁入 ref 函数后执行 `pnpm --filter=chimera-ui test:profile-layout`，21 项中 1 项失败：未知 UID `not-loaded` 被加入有效文件夹，与源代码注释的未知配置 no-op 约定不符；后端 `Profiles::apply_layout` 则拒绝未知配置。
- 修正和防复发：只在纯函数中增加 folders/ungrouped 中存在 UID 的短路检查，保留其余上游实现及路径；同一测试集修复后 21/21 通过，Rust 配置领域 172/172 通过。测试入口 `frontend/chimera/tests/profile-layout.test.ts`，退回原函数会触发目标断言失败。
- 限制与复查：当前尚未接通文件夹 UI 和 IPC，不能用此单测推断持久化/桌面拖拽正确；后续 ref 修改该函数时复核差异并在等价修正后收敛。

### LESSON-20261031-002：格式化 Rust 时应限定包，避免触碰 vendor 与子模块

- 日期：2026-10-31；状态：Mitigated；模块：Rust / Development。初始 `git status` 表明 vendor 与 runtime 子模块均干净。运行 `cargo fmt --all` 后，6 个 vendored WebDriver 文件和 `backend/chimera-runtime` 内 5 个 Rust 文件出现纯格式差异。
- 已确认原因与恢复：`--all` 跨工作区格式化了本轮 Folder Layout 以外的源文件；通过精确 `git restore -- <path>` 和子模块内精确 restore 还原这些差异，随后 `git status`、`git -C backend/chimera-runtime status --porcelain` 验证它们干净。
- 预防和验收：以后仅用 `cargo fmt --manifest-path backend/Cargo.toml -p chimera -p chimera-config -- --check` 检查受影响的包，修改范围在 Git diff 中逐项复核。该命令本轮已通过；未改变 vendor、子模块 gitlink、CI 或发布配置。

### LESSON-20261031-003：混合 glibc 版本影响 Tauri 测试二进制启动

- 日期：2026-10-31；状态：Mitigated（本机隔离复验成功，环境源配置未修改）；模块：NixOS / Rust / Test runner。基线 `master` `1ec76701` + Folder Layout 本地待提交改动，ref `1b5d73c53a7141d216a8a0a7751be38a295be059`。
- **可复现故障**：`nix develop --command cargo test --manifest-path backend/Cargo.toml -p chimera --lib client::profiles::tests::set_layout_` 可完成 Rust 编译，但执行产物时报告 `/nix/store/...glibc-2.42.../lib/libc.so.6: version GLIBC_2.43/2.44 not found`，加载目标来自当前 Nix shell 中 GLib 2.88 / WebKitGTK 2.54 等动态库。属于测试启动器动态库不一致，而非业务断言失败。
- **隔离缓解及证据**：只对测试进程以同机已有 `glibc-2.44` 的 `ld-linux-x86-64.so.2 --library-path <glibc-2.44-lib>:$LD_LIBRARY_PATH` 执行已编译 `chimera_lib` 测试二进制，原 Folder Layout Client 集合 80/80、随后添加 folder-scoped import 后 85/85 通过。Specta 生成/一致性测试在某次手动 loader 启动时子进程 `pnpm` spawn ENOENT；`strace -e trace=execve` 证实失败进程遍历的 PATH 不包含当前 Nix shell 下 Node/Corepack store `bin` 路径，故找不到 `pnpm`（与 TypeScript 输出无关）。在同一隔离测试进程中显式 `export PATH=<corepack-bin>:<node-bin>:$PATH` 后 `specta_export::tests::typescript_bindings_are_fresh` 1/1 通过；手动格式化本机生成的 `bindings.ts` 后官方一致性测试确认完全匹配。**未修改宿主 PATH、生成器代码和 devShell 配置，也不把之前 ENOENT 的导出测试记为通过。**
- **限制与复查**：修复应是使 Nix dev-shell 所有运行时依赖统一 glibc ABI 的独立环境变更；本次不修改 flake/derivation、系统动态链接器或宿主设置，也不修改 CI 门禁。上述测试不能替代全平台 CI 或真实桌面 E2E；下次修改运行环境后复测原命令与子进程 Prettier，而不是长期依赖手动 loader。

### LESSON-20261031-004：Dnd-kit Sortable 的传感器配置类型需与 Hook 对齐

- 日期：2026-10-31；状态：Mitigated；模块：Profiles Folder UI / TypeScript / DnD。固定 `ref` `1b5d73c53a7141d216a8a0a7751be38a295be059`；对应本地 `frontend/chimera/src/utils/dnd-sensors.ts` 与 `.../$type/_modules/sortable-profile-item.tsx`、`.../_modules/folder-nav-item.tsx`。
- **复现**：首次将现有 `WHOLE_ITEM_DRAG_SENSORS` 与新增 `FOLDER_ITEM_DRAG_SENSORS` 直接传给 `useSortable` 时执行 `pnpm typecheck`，TS2322/TS2345 指出此前按 `DragDropProvider['sensors']` 声明的类型还允许 `(defaults) => sensors` 工厂，不符合 Sortable 的数组参数。移除注解依赖推断后编译又报 TS2883：推导涉及未公开的 dnd-kit abstract Plugin/PluginDescriptor 包路径，声明导出不稳定。
- **修复与门禁**：从公开 `useSortable` Hook 签名取精确数组类型：`type SortableSensors = NonNullable<Parameters<typeof useSortable>[0]['sensors']>`，两个传感器常量显式标注此类型；保留 ref 的鼠标/笔 8px 距离和触摸默认激活约束。修改后 `pnpm typecheck`、前端生产构建、Oxlint、前端边界与现有 Profile 专项单测通过。
- **限制**：代码级检查不能证明真实 WebDriver Pointer/Keyboard DnD 的触发距离、文件夹定位和侧栏导航；须在隔离桌面 Runner 上按 `docs/ref-alignment-progress.md` 所列流程复核。勿通过类型断言 `as any` 或删掉传感器检查绕过 TS 错误。

### LESSON-20261031-005：国际化测试应兼容 Inlang 结构化复数消息

- 日期：2026-10-31；状态：Mitigated（本地修复复验通过，远端新提交待验证）；模块：Frontend / CI / i18n。GitHub Actions [CI #41157996750](https://github.com/MFSGA/Chimera/actions/runs/41157996750) 的 `Lint (ubuntu-latest)` → `Test E2E harness and frontend models` 在 commit `98fb1d2a` 失败。
- **可复现故障与根因**：`pnpm --filter=chimera-ui test:localization` 本地复现 `TypeError: message.matchAll is not a function`，原因是 `frontend/chimera/tests/localization.test.ts` 将整个 `messages/en.json` 断言为 `Record<string, string>`。新迁入的 `profile_folder_delete_description` 英文和俄文为 Paraglide/Inlang 有效的结构化 plural/select 分支数组，日文和中文为字符串；测试只处理字符串而非产品翻译非法，CI 在该步提前停止，后续 Linux Backend 测试未执行。
- **最小修复、门禁与证据**：`placeholders` 对字符串直接扫描，对 plural/select 数组逐个 `match` 变体提取插值字段，使用集合去重排序。新增专用多分支用例，并核对日语、俄语、简体和繁体中文的全部 990 个键与英文插值一致。旧版测试本地复现 3/4，修改后 `test:localization` 6/6，通过完整 Ubuntu `Test E2E harness and frontend models` 脚本、TypeScript、Oxlint/边界检查和 Web 生产构建。未更改任何 locale 文案、CI 工作流或 Paraglide 配置。
- **边界与后续**：本地通过不意味着原提交 `98fb1d2a` 的远程 CI 变绿；修复待单独提交、推送后由新 SHA 的 Ubuntu CI 验收。自动 Windows `smoke` E2E 并未选中 `profiles-main-layout.e2e.ts`，需用专门 `profiles` 运行验证文件夹 UI。

### LESSON-20261031-006：RPM 版本字段不能直接使用 nightly 的 prerelease 连字符

- 日期：2026-10-31；状态：Mitigated（源码与隔离回归通过，新 SHA 的实机打包待验证）；模块：CI / Linux RPM。`[Entire] Build Developer Version` 的 [手动 #41166406031](https://github.com/MFSGA/Chimera/actions/runs/41166406031)、[定时 #41173121067](https://github.com/MFSGA/Chimera/actions/runs/41173121067) 同一 SHA `311c75c5` 在 Linux x86_64 和 Linux aarch64 报 `failed to bundle project: invalid version "0.15.3-alpha+311c75c"`，RPM 打包器限定字符排除了 `-`。Rust Release 编译及 `.deb` 阶段此前已到达，不能归因为 Rust/前端源码编译失败。
- 参考 `ref` `1b5d73c53a7141d216a8a0a7751be38a295be059` 的 `scripts/src/release/prepare-nightly.ts`、`.github/workflows/deps-build-linux.yaml`：`--linux` 在 Tauri 生成配置中用 `0.15.3+alpha.<SHA7>`，而 `package.json` 保留原 updater 使用的 `-alpha+<SHA7>`；完整 Git SHA 固定切 7 位。该方案保留跨平台签名/updater 版本约定，且不触碰 stable 配置。
- 本地 `scripts/prepare-nightly_test.ts` 使用临时 Git 仓库并调用真实脚本，对 Linux/default/NSIS 版本及 RPM 字符规则进行独立断言，旧代码会在 `--linux` 目标版本上失败；`pnpm test:nightly-build` 已通过。新的 `.github/workflows/ci.yaml` Ubuntu 脚本门禁执行这个测试，不能替代 GitHub Linux RPM/DEB 真正打包；交付后须查看新 SHA 的 Developer 构建和包安装/版本排序。

### LESSON-20261031-007：macOS updater 后处理避免对 JSR 路径模块的非必要网络依赖

- 日期：2026-10-31；状态：Mitigated（静态/单元验证通过，macOS runner 待复验）；模块：CI / macOS / Deno。2026-10-31 定时 [#41173121067](https://github.com/MFSGA/Chimera/actions/runs/41173121067) 中 macOS x86_64 的 `Rename updater files` 步骤在 `scripts/deno/upload-macos-updater.ts:1` 因 `JSR package version manifest for '@std/path@1.1.4' failed to load` 退出 1；同 SHA 手动 #41166406031 此步骤成功，明确为外部模块加载波动而非 Tauri 构建失败，不能据此认定 jsr.io 整体宕机。
- 保留 ref `scripts/src/artifacts/upload-macos-updater.ts` 的 globby 遍历、`.app` 命名/架构插入和 `Deno.rename`，但路径 API 适配为 Deno 2 原生 `node:path`，移除此步骤的 `@std/path` JSR 网络请求。测试通过注入临时 build 目录复核 `.app.tar.gz`、`.sig`、`.dmg`、非 app 文件的重命名与保留；按该脚本**实际锁文件** `scripts/deno/deno.lock` 用 `deno test --frozen` 通过。其他 `npm:globby` 与 logger 网络依赖保留，独立发布后处理尚非完全离线；如其他外部服务错误再次发生，应独立归因，禁止把所有网络问题合并为同一种缺陷。

### LESSON-20261031-008：跨兄弟路由复用的组件不能依赖其中一个子路由的严格 `useParams`

- 日期：2026-10-31；状态：Mitigated（本地代码修复，Windows Profiles E2E 待复验）；模块：Profiles Router / Folder。证据：[Windows Profiles E2E #41158693777](https://github.com/MFSGA/Chimera/actions/runs/41158693777)，提交 `98fb1d2a`；`opens an actor-created folder route` 用例进入 `/main/profiles/folder/f...` 得到 `Invariant failed`，堆栈 `matchContext → useMatch`。该 spec 后续卡片/图标/渐进加载失败是页面落在错误边界后的连锁现象，不应通过放宽超时来掩盖。
- `frontend/chimera/src/pages/(main)/main/profiles/_modules/profile-card.tsx::ProfileCard` 曾调用 `IndexRoute.useParams()`，该 hook 只在 `/main/profiles/$type/` 子路由激活时有效，但共享卡片还在独立文件夹 `$folderId` 视图使用。ref `1b5d73c53a7141d216a8a0a7751be38a295be059` 的 `profile-card.tsx` 用 `profileTypeOf(profile)` 推导详情路由。修复沿用此数据驱动方式并移除严格 hook；在实际文件夹 E2E 增详情链接 UID/类型路径断言。TS/生产构建不能证明挂载行为已通过，必须在新 SHA Windows suite 复验。

### LESSON-20261031-009：E2E 定位必须对应真实渲染的稳定标记

- 日期：2026-10-31；状态：Mitigated（本地修复完成，新 Windows runner 待复验）；模块：Profile Detail / Windows E2E。证据：同一 Profiles suite 的 `profiles-detail-main.e2e.ts` 在 5 秒内等不到字段动画；运行上传的诊断 HTML 显示错误 `.overflow-hidden.text-error` 已渲染、`height:auto; opacity:1`，但名称编辑器卡片只有 `w-96` 样式，没有测试查询的 `data-slot="card-root"`，因此旧断言必然失败，不是动画超时。
- 参考 ref 的 `ProfileFieldDialog` 稳定 `data-slot="profile-field-dialog"`，给名称编辑器真实 `Card` 增加同名标记并更新 E2E 两处定位。保留 384px、错误高度、overflow、opacity 和原始 Profile 名持久化断言；无视觉、保存、业务 IPC 变更。需由实际 Windows E2E 复验，不能报告本机测试已覆盖渲染动画。

### LESSON-20261031-010：URL 可解析不等于可作为远程订阅

- 日期：2026-10-31；状态：Mitigated（纯单测及前端门禁通过，桌面 GUI 待验）；模块：Profiles / URL。参考固定 `ref` `1b5d73c53a7141d216a8a0a7751be38a295be059` 的 `subscription-url-schema.ts`，只允许 HTTP/HTTPS。`new URL('ftp://...')`、`new URL('file:///...')` 等依然能解析，不等于允许远程订阅；Chimera 快捷导入和 deep-link 之前用了过宽的语法验证。
- 迁入共享 Zod 约束给快捷导入、URL 深链、现有新建/编辑 Profile 对话框；专项 `subscription-url-schema.test.ts` **3/3** 通过，并已注册 Ubuntu 前端 CI。**纠正安全事实**：Chimera 后端领域本已通过 `Profiles::validate` 拒绝 `UnsupportedRemoteUrlScheme`，因此原前端 URL 解析差异不构成后端任意协议落盘的证据，也不代表完整 SSRF 防护；HTTP(S) URL 的网络目标仍需由既有安全策略处理。

### LESSON-20261031-011：远程导入目标文件夹必须在 Fetch 前检查

- 日期：2026-10-31；状态：Mitigated（已实现 preflight，真实 Windows 网络流程待验）；模块：Profiles Actor / ImportRemote。旧 `validate_import_request` 验证远程 URL/Options，但缺少请求的 `folder` 参数；新 Profile 只能在 `CommitImported` 下载返回后调用 `join_folder`。因此无效文件夹不会落盘，但会发生不必要的远程抓取。
- 固定 ref 的 `validate_import_request(...,folder:Option<&FolderId>)` 对候选 Config 先 `join_folder` 再 `next.validate()`，Chimera 补齐并在 Actor 注册 pending request/Fetch 前传入 `folder.as_ref()`；保留 `CommitImported` 二次校验以防期间文件夹被删除。将原负向 Client 测试中的 Mock Fetch 调整为 `expect_fetch().times(0)`，并核验 `FolderNotFound`、revision、Profile 集合及磁盘状态不变，构成“旧实现无法通过”的回归门禁。

### LESSON-20261031-012：Btrfs 元数据紧张时，链接阻塞不等于 Rust 测试失败

- 日期：2026-10-31；状态：Open（环境资源需维护者单独处理）；模块：NixOS / Btrfs / Rust 链接。`nix develop --command cargo test --manifest-path backend/Cargo.toml -p chimera --lib --no-run` 已完成 Rust 源码编译阶段，但新测试二进制的 `rust-lld` 链接长时间卡在 `D reserve_bytes` 内核等待。`/home` Btrfs 907GiB 总量、870GiB 已用（96%）；Metadata DUP 16.51GiB 分配、15.89GiB 已使用。Rust 编译输出未见本次源码错误，只有已有 warnings。
- 已仅中止此次启动的 Cargo/Rustc/LLD（命令退出 143），本次不完整 `.tmp` 链接文件随进程退出消失；没有清理其他缓存、改 Btrfs balance 或系统配置。随后 `nix develop --command cargo check --manifest-path backend/Cargo.toml -p chimera --lib` 以及 `cargo check --tests --manifest-path backend/Cargo.toml -p chimera` 均以退出码 0 通过（后者包括新增 Rust 测试代码的编译验证），scoped Rustfmt 同样通过。
- **限制**：`cargo check` 不能证明运行时 Actor/Client 事务正确。新增的 `expect_fetch().times(0)` 回归断言以及完整 Client 测试 86 项，在这次修改后尚未真正运行。需在空间充足的隔离 CI/Runner 完成复验；不能用先前编译的旧测试二进制冒充本次结果，也不可为了测试任意删除用户存量构建产物。

## 单条模板

```markdown
### LESSON-YYYYMMDD-001：简短标题

- 日期与时区：
- 状态：Open / Mitigated / Verified
- 严重度：Critical / High / Medium / Low
- 模块：main UI / legacy UI / agent / IPC / Rust / Profile / Core / Service / TUN / E2E / CI / 发布
- master commit / ref gitlink SHA / 平台与测试环境：
- 关联 Issue / PR / CI / 运行日志（脱敏）：
- 预期行为：
- 真实异常、复现步骤与证据：
- 确认的根因与排除项：
- 修复提交、差异映射及保留的兼容性边界：
- 原实现失败、新实现通过的回归测试，及测试注册位置：
- 验证命令、实际用例数量、结果、未覆盖/跳过项：
- 风险/回滚和清理证据（如涉及宿主状态）：
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：
```

_历史条目只按可追溯证据收录，不从既有 Git 历史自动推断事实。_

### LESSON-20261027-003：非视觉 smoke 不应等待隐藏 WebKit 窗口的路由动画

- 日期：2026-10-27
- 状态：Mitigated（CSP smoke 已单独通过；默认 smoke 仍有其他两个 macOS WebKit 用例失败）
- 模块：桌面 E2E
- 证据：macOS WebKit 的 `smoke.e2e.ts` 在访问 main 窗口 fetch policy 前等待路由动画；诊断显示文档为 hidden，动画 `currentTime` 持续为 0，超时 15 秒。该契约只检查两个窗口中的 fetch 能力，不检查布局或动画。
- 修复：`openMainRoute` 允许调用者明确跳过路由动画等待；仅非视觉 fetch smoke 使用此选项，主 UI 布局测试保留默认动画等待。
- 回归测试：`pnpm --filter @chimera/tauri-e2e typecheck`；`CHIMERA_E2E_ARTIFACT_DIR=/tmp/chimera-e2e-artifacts pnpm --filter @chimera/tauri-e2e exec wdio run ./wdio.conf.ts --spec ./specs/smoke.e2e.ts`，1 个 spec 中 5/5 用例通过。
- 验证限制：完整 `pnpm --filter @chimera/tauri-e2e test:smoke` 仍为 2 个 spec 通过、2 个失败；proxy localization 的新增配置按钮 30 秒不可点击，legacy connections 页面在 hidden 文档下动画停在 0。它们尚未在隔离的可见 macOS runner 上复现；不能把整个 smoke suite 报告为通过。
- 后续：在允许真实桌面窗口前台运行的 macOS runner 上重跑完整 smoke；只有当用例不验证视觉布局/动画时，才可跳过动画稳定等待。

### LESSON-20261028-001：Ubuntu runner 更新后应选择可用的 WebKit 驱动包

- 日期与时区：2026-10-28 America/Los_Angeles
- 状态：Mitigated（工作流已改为按 apt 候选包选择驱动；新提交的 Ubuntu CI 尚待验证）
- 严重度：Medium（Linux CI 在依赖安装阶段失败，阻止整轮 CI）
- 模块：GitHub Actions / Linux Tauri dependencies
- 关联证据：[PR #540 CI run 40632079560](https://github.com/MFSGA/Chimera/actions/runs/40632079560)，失败 job `122631703884`；同一 SHA 的 [Windows Desktop E2E run 40632079689](https://github.com/MFSGA/Chimera/actions/runs/40632079689) 通过。
- 预期行为：Ubuntu runner 镜像更新后仍安装当前发行版提供的 WebKit WebDriver，并继续执行 Linux CI。
- 确认根因：GitHub Ubuntu runner 已更新到 Ubuntu 26.04，apt 源不再提供 `webkit2gtk-driver`；依赖安装在运行源码检查之前以 package-not-found 失败。Ubuntu 24.04 仍使用旧包名，不能对所有 Ubuntu runner 固定采用新名字。
- 修复与回归覆盖：`.github/workflows/ci.yaml` 先读取 `apt-cache policy webkit2gtk-driver` 的候选版本；有候选时安装旧包，无候选时安装 `webkitgtk-webdriver`。本地从实际 YAML 提取两个安装脚本并通过 ShellCheck、`bash -n`，用“旧包有候选”“候选为 none”“旧包不存在”三类 apt 元数据模拟确认选出的包名及安装参数；actionlint（关闭仓库中既有 shellcheck 集成告警）、Prettier 和 `git diff --check` 通过。该 CI 门禁仍需在推送后的 Ubuntu runner 上完成端到端验证。
- 风险与回滚：只影响 Linux CI 测试依赖选择，不改变发布或产品二进制；若 Ubuntu 仓库更改包名，CI 依赖安装仍会明确失败并由最新 runner 输出诊断。回滚为恢复原固定包名，但不适用于已升级的 runner。
- 后续：以更新提交 SHA 核对 Linux CI；通过后将本条状态更新为 Verified。

### LESSON-20261027-002：代理动作回滚与 stale-proxy 修复要串行化

- 日期：2026-10-27
- 状态：Verified（本地定向及全量 Rust lib 测试通过；远程 CI 尚待本批提交后验证）
- 模块：系统代理 / Agent / 生命周期
- 证据：独立复核发现 stale 修复遇到偏好 CAS 冲突时可能恢复过期 OS 配置；Agent 回滚在保存旧偏好与恢复 OS 之间可能被新用户偏好穿插；mixed-port 更新在 stale 修复期间也未受同一互斥保护。后续复核发现随机端口把 fallback 误当作运行端口、stale 修复失败回滚可能覆盖外部宿主改动、Agent 在 Android/iOS 引用被 cfg 排除的类型，以及 effects 将 `ClashInfo::port`（controller）误当成 mixed listener。最新复核发现核心在 Agent 快照校验后停止时，启用代理动作仍可能仅凭最后一次 receipt 端口报告成功；AllowFallback 也可能选择不同于 start port 的备用端口。
- 修复：typed/legacy 代理偏好、mixed-port 更新和 Agent 设置/验证/回滚共用 client 级互斥；legacy `patch_clash_core_config` 经 `feat::patch_clash` 到达带锁的 client mapping writer；stale 生命周期在 OS 写入前复核有效 mixed-port；effects 只使用与当前 host 状态匹配的 `RuntimeApplyReceipt.ports.bindings.mixed_port`。Agent 启用要求活动 runtime receipt，effect 后和最终快照都确认核心仍运行；Agent 和停止后 stale 修复优先使用当前 host 最近一次 receipt。Random/AllowFallback 策略无 receipt 时端口不可知，Agent 不提供依赖该端口的开关或 stale 修复；不使用可能在启动时被覆盖的 Verge 镜像猜测旧运行端口。只有 Fixed 策略缺少 receipt 时才以配置端口作为确定值。stale 回滚重新读取 OS，仅在代理仍等于本次禁用写入时恢复，并在状态未知/已变化时清除旧所有权；移动平台不暴露不支持的 Agent 系统代理提案和执行。CAS 冲突时发布最新偏好，不恢复过期 OS 状态。普通设置与 stale 修复共用 legacy Verge 镜像持久化入口。
- 回归测试：五个 `client::core_lifecycle::tests::stale_proxy_lifecycle_*` 用例覆盖核心状态/端口拒绝、成功提交与镜像持久化、镜像失败、偏好版本冲突不重新启用旧代理；`client::tests::system_proxy_mutation_guard_serializes_competing_transactions` 验证同一 client 的代理事务互斥；raw mapping guard 判定测试、`client::ports::tests::effective_random_mixed_port_prefers_the_confirmed_runtime_binding`（含 Random、AllowFallback 无回执和 Fixed fallback）、`client::application::tests::effects_receive_the_confirmed_mixed_port_not_the_controller_port`、`features::agent::actions::tests::new_action_verification_requires_desired_and_observed_state` 和 `client::system_proxy::tests::stale_proxy_rollback_does_not_overwrite_a_concurrent_host_change` 覆盖旧 IPC 锁入口、runtime receipt、controller/mixed 区分、未知端口拒绝、核心停止后的最终验证与宿主并发修改。
- 验证：`cargo test --locked --manifest-path backend/Cargo.toml -p chimera --lib -- --test-threads=1` 为 659 passed、0 failed、1 ignored。测试使用 fake OS port，不证明真实桌面代理设置行为；本机未运行生产 adapter 或代理/TUN/Service 宿主副作用 E2E。Android target 下载停滞后中止，移动 cfg 尚未交叉编译验证。当前最终 SHA 的远程 CI 待本批提交后验证。
- 覆盖缺口：单测确认最终快照在核心停止时拒绝将启用代理报告为成功；没有确定性动作级测试在同一次执行中断言核心停止后 OS 代理和偏好均已恢复。
- 后续：远程 CI 需在本批提交 SHA 上验证。若移除 CAS/互斥或改变 legacy 镜像所有权，应重审这些冲突与持久化断言。

### LESSON-20261014-001：epoch PID 记录可能在检查后、读取前被并发清理

- 日期与时区：2026-10-14 UTC
- 状态：Open（本地已修复，等待 PR CI/E2E 在新 SHA 上复验）
- 严重度：Low
- 模块：Rust / CI
- master commit / ref gitlink SHA / 平台与测试环境：master 基线 `e9e3fab1913773a1ecd6ad6a689175e523208cc2` 的 ref gitlink 为 `69353fc9a7d7e4e427211a85cdaa0b9c07a4f01a`；失败 PR SHA `ef96125f05584bf2dce017ce2e2266c10bdee372` 的 ref gitlink 为 `813673a8e84b51265467f02277fc7e739837f61e`，runtime 子模块为 `e9f44e68b0c88981160f5b986f7ffcc9fb5b20a7` / macOS GitHub Actions、Apple Silicon 本地开发机
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #479](https://github.com/MFSGA/Chimera/pull/479)、[macOS CI job 115762372590](https://github.com/MFSGA/Chimera/actions/runs/38536302199/job/115762372590)；日志显示 `residual_process_is_killed_before_spawn` 在第二次 `spawn().unwrap()` 收到 `Io(NotFound)`，旧 SHA 上该集成目标 11 passed、1 failed。
- 预期行为：旧 epoch 的 PID 记录在回收或旧进程退出时消失，应按“无记录”继续启动新 epoch。
- 真实异常、复现步骤与证据：旧实现先调用 `symlink_metadata`，再 `read_to_string`。macOS CI 的第二次启动失败，错误为 OS code 2；日志没有指出产生错误的具体系统调用。进程清理路径可以并发移除同一记录；若删除发生在元数据检查成功后、读取前，`read_to_string` 会把 `NotFound` 传播为启动错误。
- 最可能根因与排除项：检查与读取之间的文件生命周期竞态与 CI 错误及并发清理路径一致，但 CI 日志没有证明 `NotFound` 确实来自该次 `read_to_string`。测试没有确定性地钩住两个文件系统调用之间的间隔，因此不能声称已在本机重现该窄竞态。
- 修复提交、差异映射及保留的兼容性边界：PR #479 在 `backend/chimera-utils/src/process/pid_file.rs::read_epoch_pid_file` 将读取阶段的 `NotFound` 映射为 `Ok(None)`，其他 I/O 错误仍传播。ref `backend/nyanpasu-runtime/crates/nyanpasu-utils/src/process/pid_file.rs::read_epoch_pid_file` 在基线 SHA `e9f44e68b0c88981160f5b986f7ffcc9fb5b20a7` 有相同检查/读取顺序；这里保留最小本地修正，不改变符号链接检查、进程身份验证、kill 权限或记录格式。详见 [DIFF-051](docs/ref-alignment-progress.md#diff-051-修正-epoch-pid-文件检查与读取之间的删除竞态)。
- 原实现失败、新实现通过的回归测试，及测试注册位置：原实现失败证据为上述 macOS `process_pid_file::residual_process_is_killed_before_spawn`；新实现本地同一集成目标 12/12 通过，位置 `backend/chimera-utils/tests/process_pid_file.rs`。新 SHA 的 macOS 远端复验尚待执行。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：`cargo test --locked --manifest-path backend/Cargo.toml -p chimera-utils --features process --test process_pid_file`，12 passed、0 failed、0 ignored；`rustfmt --check backend/chimera-utils/src/process/pid_file.rs` 通过。未运行全量 `cargo fmt --all --check`（会报告既有 vendor/runtime 子模块格式差异），不声称该全量检查通过。
- 风险/回滚和清理证据（如涉及宿主状态）：不修改宿主状态；回滚为还原 `read_epoch_pid_file` 的读取错误分支及本条记录。CI 新 SHA 通过后将状态更新为 Verified。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：无；不改变治理门禁。

### LESSON-20261014-002：profile 刷新事件未使后端代理快照缓存失效

- 日期与时区：2026-10-14 UTC
- 状态：Open（本地已修复，等待 PR #479 新 SHA 的 Windows Desktop E2E 复验）
- 严重度：Low
- 模块：Proxies / IPC / E2E
- master commit / ref gitlink SHA / 平台与测试环境：PR #479 旧 SHA `2188073f4ee0f749777e3a8c21e1c7aef54520c3`，ref gitlink SHA `813673a8e84b51265467f02277fc7e739837f61e`；GitHub Actions Windows Desktop E2E；本机 macOS WebKit 定向复跑
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #479 Desktop E2E run](https://github.com/MFSGA/Chimera/actions/runs/38544336107)，52 项中 1 项失败；归档截图显示 Rules 页的新 profile 导航已显示，但 proxy-group icon 使用无图标 fallback。
- 预期行为：profile 激活后，已挂载的 main UI 及时取得新运行时代理组快照并展示对应图标。
- 真实异常、复现步骤与证据：`rules-main-proxy-icon.e2e.ts` 先打开 Rules 页面、再激活含原始 SVG 图标的本地 profile。Windows CI 在 30 秒等待后仍观察到该 group 存在但 `<img>` 缺失；直接 runtime 查询已确认新 profile 的代理组已激活。相同定向用例在 macOS 上通过，因此此处保留 Windows 失败为回归证据，不声称本机可稳定复现。
- 确认的根因与排除项：Chimera profile 事件会使前端代理 query 失效，但 `get_proxies` 可能在 3 秒 TTL 内从 `ProxiesGuard` 返回旧快照。该 IPC 读取路径刷新缓存时不广播新的 proxies 事件，因此该次旧 query 没有后续 UI 刷新信号。另有跨越失效点的旧快照请求可能在稍后写回缓存；generation 栅栏现会拒绝这类响应。检查截图和事件/IPC 实现后确认该竞态路径；不是 SVG 图片尺寸或测试选择器问题。
- 修复提交、差异映射及保留的兼容性边界：Chimera 在 `ChimeraClient::refresh_profiles` 中递增 `ProxiesGuard` generation、标记缓存过期，再发 profile mutation；写回前核对 generation，IPC 查询在检测到并发失效时重试。后台刷新在 API 解析前捕获 generation；代理选择在 API 获取后、HTTP 选择前检查 generation，并将同一 token 用于后续缓存写回。profile 在 API 获取期间变化时选择会被拒绝；若 profile 在 HTTP 选择请求进行中切换，该请求仍可能作用于正在退出的 runtime，但缓存刷新会检测失效并返回错误，IPC 不会报告成功或继续发代理事件/连接中断处理。Chimera 尚未具备 ref actor 的实例级撤销。手动 profile mutation 和无当前配置时的自动激活完成路径都调用该函数。详见 [DIFF-053](docs/ref-alignment-progress.md#diff-053-profile-变更后使代理快照缓存失效)。
- 原实现失败、新实现通过的回归测试，及测试注册位置：原实现失败为上述 Windows 桌面用例；新增 `ProxiesGuard::invalidate` 单元用例验证缓存过期且保留最后快照。该桌面用例由现有 `tauri-e2e` 套件注册；新 SHA 的 Windows 复验待完成。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：初始 generation 修复的定向 Rust 测试为 3 passed；独立复审要求补上
  选择请求期间发生 profile 切换时的错误返回后，第一次重跑因工作树构建缓存占满主机磁盘，在链接前失败。清理该工作树的 Cargo
  生成产物后，以 `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --manifest-path
backend/Cargo.toml -p chimera --lib core::clash::proxies::tests:: -- --nocapture` 重跑，最终代码 4 passed、0 failed。
  `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo clippy --locked --manifest-path backend/Cargo.toml -p chimera --all-targets
--all-features`、`cargo fmt --manifest-path backend/Cargo.toml -p chimera -- --check`、Prettier、`git diff --check`、
  `pnpm test:manifest`（8 passed）和 Deno check 通过。最新 e2e 构建上的本机
  macOS WebKit 定向 WDIO 用例首轮在主页面路由动画稳定检查失败（未进入 profile/代理断言），第二次独立运行 1/1 通过；
  旧实现的本机用例也为 1/1 通过。记录该首轮失败，重试通过不等于干净首轮通过。Windows Desktop E2E 仍需新 SHA 远端复验；
  未声称 macOS 结果能代替 Windows。全工作区 typecheck 因隔离工作树缺少生成的 Paraglide 文件而失败。
- 风险/回滚和清理证据（如涉及宿主状态）：L2，共享 profile/proxy 刷新时序。回滚为恢复 profile call sites 直接触发事件并移除缓存失效函数和对应测试；不触及持久化数据、宿主网络、TUN 或 Service 状态。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：现有 E2E 即为跨平台防复发用例；无治理门禁调整。

### LESSON-20261014-003：异步 Profile 刷新与流量菜单测试必须等待状态收敛

- 日期与时区：2026-10-14 UTC
- 状态：Open（测试修复待 PR #481 新 SHA 的 CI/E2E 复验）
- 严重度：Low
- 模块：Profile / E2E / CI
- PR head commit / ref gitlink SHA / 平台与测试环境：PR #481 初始 head `b9329eee6e6a20d64b960800c8a6cefa81439836`；ref `e81eeaea46a9c229478cd29c9555b5c072f7e6cc`；GitHub Actions Ubuntu Rust tests 与 Windows Edge hermetic suite
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #481](https://github.com/MFSGA/Chimera/pull/481)，[CI run 38592275892](https://github.com/MFSGA/Chimera/actions/runs/38592275892)，[Tauri E2E run 38592275993](https://github.com/MFSGA/Chimera/actions/runs/38592275993)。Ubuntu 在 551 passed 后，`client::profiles::tests::import_suggestion_is_committed_and_reschedules_the_timer` 因 `fetch_count >= 2` 超时失败；Windows 52/53 specs 通过，`traffic-analysis-main.e2e.ts` 未观察到 Connections 菜单项，失败截图中的 metric trigger 仍为 `aria-expanded=false`。Profile transform-chain 用例在该 E2E run 中通过。
- 预期行为：计划刷新到期后，测试等待 fetch 与提交后的 Profile snapshot；选择流量 scope 后等待控制状态更新，再打开 metric 菜单并选择指标。
- 真实异常、复现步骤与证据：Linux 测试以 200 次 `yield_now` 轮询 actor snapshot，CI 失败时仍未观察到第二次 fetch。Windows 测试只等待 URL 中的 `scope=closed`，随即点击 metric trigger 并等待 Connections 项；归档 HTML/截图显示测试结束时 scope 已选中、菜单已关闭。失败是测试证据，不代表 Profile scheduler 或流量菜单产品行为已被证明损坏。
- 确认的根因与排除项：Rust 用例将调度 actor 与异步提交误当成可在固定次数的协作让出内完成；计数是调度任务的异步副作用，有限 `yield_now` 不提供完成保证。Windows 用例没有等待 scope 控件反映 URL 状态，也没有验证点击后菜单确实打开，故失败位置不能区分 UI 事件未触发与断言时序。新测试改为等待 fetch `Notify`、提交后的 authoritative snapshot、scope `aria-checked` 和菜单 `aria-expanded`；仍须以新 CI 结果确认这组边界足以稳定通过。
- 修复提交、差异映射及保留的兼容性边界：Rust 测试用 `Notify` 等待第二次真实 fetch，并以有界等待观察已提交的 subscription；ref `backend/tauri/src/client/profiles.rs::wait_for_source` 与 `jobs::settled` 提供类似完成同步，Chimera scheduler 没有 jobs registry，因此本测试用 fetch 信号和 snapshot 适配，不改产品调度器。流量 E2E 在打开菜单前等待 scope 和 Radix `aria-expanded` 状态；不改变流量 UI 或查询行为。
- 原实现失败、新实现通过的回归测试，及测试注册位置：原实现失败证据为上述 Ubuntu 与 Windows runs。新测试修复已在 `backend/tauri/src/client/profiles.rs` 和 `tauri-e2e/specs/traffic-analysis-main.e2e.ts`；待新 SHA 运行 `pnpm test:backend` 与 hermetic E2E 后才能标记修复通过。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：`cargo fmt --manifest-path backend/Cargo.toml -p chimera -- --check`、`pnpm --filter @chimera/tauri-e2e typecheck`、`cargo test --locked --manifest-path backend/Cargo.toml -p chimera --lib --all-features client::profiles::tests::import_suggestion_is_committed_and_reschedules_the_timer -- --exact`、Prettier 和 `git diff --check` 通过；针对性 Rust 单测 1/1 通过。Mac 桌面 E2E 构建成功，但 `traffic-analysis-main.e2e.ts` 在 `beforeEach` 的既有 `waitForMainRouteSettled` 等待中超时（0/1 specs 到达目标交互断言），因此本机未验证本次修改的菜单步骤；Windows Edge hermetic CI 是该步骤的权威验证。外接盘独立 target 避免了主卷空间限制。
- 风险/回滚和清理证据（如涉及宿主状态）：测试可靠性修正，不改变运行时或持久化行为；回滚为还原上述两个测试文件。本次只下载并检查了 PR E2E 诊断工件，未运行宿主网络或 Service/TUN 操作。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：新断言在 CI 通过后作为防复发检查；无治理门禁调整。

### LESSON-20261014-004：提交钩子必须继承隔离的 Cargo target 路径

- 日期与时区：2026-10-14 UTC
- 状态：Mitigated（本地提交 hook 已在外接盘 target 上通过；后续大仓库提交沿用该环境）
- 严重度：Low
- 模块：Development / CI / Rust
- PR head commit / 平台与测试环境：PR #481 `51aa4b2d733733ecdd8a89e00f451dfa1e7d9209`；Apple Silicon macOS，隔离 worktree
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #481](https://github.com/MFSGA/Chimera/pull/481)；首次 `git commit` 的 `lint-staged` 在 `pnpm lint:clippy` 子步骤因 `No space left on device` 失败。失败前主卷剩余 116 MiB；清理该 worktree `backend/target` 后释放 701.5 MiB。
- 预期行为：在本机磁盘紧张时，commit hook 的 Clippy 构建应复用调用者指定的外接盘 Cargo target，不在默认 worktree target 重建完整依赖。
- 真实异常、复现步骤与证据：先前 Rust/E2E 构建以 `CARGO_TARGET_DIR=/Volumes/ChimeraBuild/codex-pr481-ci-fix.CC4isH` 执行；首次 `git commit` 未在该进程环境中传入此变量。lint-staged 因而创建 `backend/target`，空间耗尽后 Clang 和 rustc 报错。Git 钩子留下自动备份 stash，但已暂存的四个目标文件仍完整；专用 target 清理后主卷空间恢复。
- 确认的根因与排除项：`CARGO_TARGET_DIR=... cargo test` 只为那次 Cargo 子进程设置环境，变量没有自动成为交互 shell 的导出变量，所以后续独立的 `git commit` 钩子使用 Cargo 默认路径。证据是失败产物位于该 worktree 的 `backend/target`，清理后释放 701.5 MiB；未发现产品代码或 CI 构建失败。
- 修复提交、差异映射及保留的兼容性边界：失败后使用 `cargo clean --manifest-path backend/Cargo.toml` 清理本次专用 worktree target，再以 `CARGO_TARGET_DIR=/Volumes/ChimeraBuild/codex-pr481-ci-fix.CC4isH CARGO_INCREMENTAL=0 AWS_LC_SYS_PREBUILT_NASM=1 git commit ...` 重跑 hooks。代码未修改 hook 或其门禁，也未改动主工作区 target。
- 原实现失败、新实现通过的回归测试，及测试注册位置：没有新增产品回归测试；hook 的 `pnpm lint:clippy` 在修正环境变量后实际执行并通过。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：首次提交 hook 失败；第二次提交 hook 的 oxlint、Prettier、`pnpm typecheck:e2e`、rustfmt、`pnpm lint:clippy` 全部通过。验证前后分别观察到主卷仅剩 116 MiB，以及清理后 792 MiB；未清理主工作区或其大型 Cargo target。
- 风险/回滚和清理证据（如涉及宿主状态）：清理只针对本任务 worktree 中由失败 hook 新建的 Cargo 构建目录，`cargo clean` 报告移除 3614 文件 / 701.5 MiB；无宿主网络、Service 或 TUN 操作。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：执行 Rust 构建后若 hook 也需编译，`git commit` 命令必须显式继承 `CARGO_TARGET_DIR`；无治理门禁调整。

### LESSON-20261015-001：跨窗口 E2E 就绪检查必须使用窗口对应的 UI 标记

- 日期与时区：2026-10-15 UTC
- 状态：Verified
- 严重度：Low
- 模块：E2E / main UI / legacy UI
- master commit / ref gitlink SHA / 平台与测试环境：master 基线 `c7d21d47a374009161f271c4512722c5c5cd8eae`、PR #482 测试前 head `24ea62a3f42458c31d0860b172396e34340050d3`、ref `c08aa9d9a17953aa2464cdae61390d5c3f9afbc7`；macOS Apple Silicon、WebKit 605.1.15，使用隔离 E2E runtime 和本地专用 app ID。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #482](https://github.com/MFSGA/Chimera/pull/482)；本地失败信息为 `The legacy Profile window did not render after navigation.`，运行产物位于本次任务的外接盘临时目录。
- 预期行为：main-first 套件在 main UI 验证完成后创建 legacy 窗口；测试须确认 legacy 前端已挂载，再打开 Profile 列表并验证共享 Profile。
- 真实异常、复现步骤与证据：首次添加就绪等待时检查 `[data-slot="app-root"]`。该标记只属于 main UI；legacy 页面有自己的根节点与 `data-testid="sidebar-route-profiles"` 导航项。main-first 本地运行在进入 legacy Profile 断言前超时，确认等待条件引用了错误窗口的 DOM 合同。
- 确认的根因与排除项：根因为 E2E 等待器误用 main-only 标记，不是 Profile 后端状态问题。首次尝试也遇到内部磁盘空间不足；将本次生成的构建缓存及临时目录放到外接盘后，排除了该环境限制。
- 修复提交、差异映射及保留的兼容性边界：PR #482 在 `tauri-e2e/specs/profile-auto-update.e2e.ts` 改为等待 legacy 专属侧栏项挂载后再导航；`tauri-e2e/README.md` 说明隔离 main-first 套件与默认 legacy 窗口生命周期的区别。
- 原实现失败、新实现通过的回归测试，及测试注册位置：原实现为上述 main-first 本地 E2E 超时；修复后 `profile-auto-update-main` 在同一主机、独立 app ID 和外接盘 runtime 下通过 1/1。套件由 `isolatedE2eSuites` 注册，并由 `spec-suites.test.ts` 检查只运行一次。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：`pnpm --filter @chimera/tauri-e2e exec wdio run ./wdio.conf.ts --suite profile-auto-update-main --logLevel error`，1/1 通过；`pnpm --filter @chimera/tauri-e2e typecheck` 和 25 项 harness unit tests 通过。更新后的 Windows CI 仍须确认平台行为。
- 风险/回滚和清理证据（如涉及宿主状态）：用例只使用隔离 runtime 与 loopback 服务，并注册 Profile/窗口清理；没有启用系统代理或 TUN。回滚时可恢复上一版测试与 suite 配置。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：main 与 legacy 使用不同 DOM 标记；新增跨窗口用例前须从目标页面源码确认挂载信号。没有调整门禁。

### LESSON-20261015-002：路由就绪等待应限定到当前用例需要的出口

- 日期与时区：2026-10-15 UTC
- 状态：Open（PR #481 的 Windows 新 SHA 复验待完成）
- 严重度：Low
- 模块：E2E / main UI
- master commit / ref gitlink SHA / 平台与测试环境：master `c7d21d47a374009161f271c4512722c5c5cd8eae`；PR #481 旧 head `4431e7e641626c73c44ded27a8f56220d05a3d62`；ref `e81eeaea46a9c229478cd29c9555b5c072f7e6cc`；GitHub Actions Windows Edge hermetic E2E，另有本机 macOS WebKit 定向运行。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #481](https://github.com/MFSGA/Chimera/pull/481)，[Windows Desktop E2E run 38668811814](https://github.com/MFSGA/Chimera/actions/runs/38668811814)。该 run 的 53 个 specs 中 52 通过；`rules-main-proxy-icon.e2e.ts` 的 `before` 在 `openMainRoute('/main/rules')` 等待 15 秒后报 `The Chimera main route animation did not settle.`
- 预期行为：路由进入后按当前用例需要确认页面准备完成；目标业务结果另行等待并断言。
- 真实异常、复现步骤与证据：规则图标用例在 profile 创建、激活和图标断言前失败。它调用的共享 helper 会等待主路由透明度，并要求 settings、providers、profiles、proxies 等所有当前存在的嵌套 outlet 都恰有一个子节点。CI 日志只证明整体等待超时，没有指出哪个条件未满足；因此尚不能确认嵌套路由是失败原因，也不据此认定 Rules UI 或 profile 图标行为异常。
- 确认的根因与排除项：根因尚未确认；主路由透明度条件、嵌套 outlet 条件及 Windows 时序都不能从现有日志排除。由于该规则图标用例的契约不依赖其他嵌套路由，修复仅让它跳过这些额外 outlet 等待，同时保留其后对 runtime proxy group 与已加载 SVG 图标的明确等待。本机定向 WebKit 运行达到 1/1。该诊断运行使用当前 profile-sync E2E 二进制；Rules 页面源文件与 PR #481 相同，但导航/button/route tree 有分支差异，Windows 新 SHA 仍是决定性复验。
- 修复提交、差异映射及保留的兼容性边界：PR #481 的 `tauri-e2e/specs/main-window.ts::openMainRoute` 增加仅供特定测试选择的 `waitForNestedOutlets` 选项，默认行为不变；`rules-main-proxy-icon.e2e.ts` 关闭无关嵌套出口等待，随后继续执行原有 runtime 与 SVG 加载断言。
- 原实现失败、新实现通过的回归测试，及测试注册位置：原实现失败为上述 Windows run；修改后的 `rules-main-proxy-icon.e2e.ts` 已注册在 `main` / `hermetic`。本机定向命令 `pnpm --filter @chimera/tauri-e2e exec wdio run ./wdio.conf.ts --spec ./specs/rules-main-proxy-icon.e2e.ts --logLevel error` 结果 1/1 通过。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：E2E harness TypeScript 检查通过，注册的 harness 单测 25/25 通过，Prettier 和 `git diff --check` 通过；本机 WebKit 定向规则图标用例 1/1 通过。新 SHA 的 Windows Edge hermetic run 尚未执行；不将 Mac WebKit 结果当成 Windows 复验。
- 风险/回滚和清理证据（如涉及宿主状态）：仅测试 helper 与单个用例，未改变应用 runtime 或宿主网络；回滚为恢复原先无参数的 `openMainRoute` 调用。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：LESSON-20261014-003 也记录过主路由动画等待失败；后续将结合 Windows 新 SHA 结果判断应否进一步调整共享等待条件。当前约束是每个测试只等待其契约所需的 outlet，业务结果使用独立权威断言。无门禁变化。

### LESSON-20261015-003：Cargo 构建产物必须按 worktree 隔离

- 日期与时区：2026-10-15 UTC
- 状态：Mitigated（交付记录后在 PR #482 自己的 worktree 重建其 target）
- 严重度：Low
- 模块：Development / Rust / E2E
- master commit / ref gitlink SHA / 平台与测试环境：PR #481 head `4431e7e641626c73c44ded27a8f56220d05a3d62` 与 PR #482 worktree `/Volumes/ChimeraBuild/chimera-profile-sync`；Apple Silicon macOS。
- 关联 Issue / PR / CI / 运行日志（脱敏）：PR #481、PR #482；本地尝试精确构建 PR #481 的 E2E binary 时失败，类型错误涉及 `RemoteSyncInterval` 与 `u64`。
- 预期行为：每个分支/worktree 使用仅由该 worktree 构建的 Cargo target，避免依赖产物与另一 checkout 的源码/API 不一致。
- 真实异常、复现步骤与证据：在 PR #481 worktree 运行 `pnpm --filter=chimera-ui build` 后，以 `CARGO_TARGET_DIR=/Volumes/ChimeraBuild/chimera-profile-sync/backend/target/e2e` 编译 PR #481。其 `chimera-config` 源码使用 `u64`；但该 target 中 `chimera_config` 的 dep-info 指向 PR #482 worktree，归档 rlib 还包含 `RemoteSyncInterval` 符号，随后 Tauri 编译产生 4 个与该 API 不匹配的错误。
- 确认的根因与排除项：把 PR #482 的 target 目录复用于另一 worktree，造成 Cargo 复用了来自不同源码树的 workspace crate 产物。该失败不是 PR #481 Windows CI 日志中的规则图标超时，也不是 source tree 修改；此前 PR #481 的远端 Build Tauri 在旧 SHA 通过。
- 修复提交、差异映射及保留的兼容性边界：没有产品代码修复。后续为 PR #481 使用独立 target；已经受污染的 PR #482 target 仅在其原 worktree 内重建恢复。cargo target 不再跨 worktree 共享。
- 原实现失败、新实现通过的回归测试，及测试注册位置：这是验证环境的过程错误，没有新增产品测试；在各自 worktree 用独立 target 成功构建后才可宣告该构建通过。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：首次跨 worktree 构建失败（E0308/E0369/E0277）；PR #481 目标用例在单独已有 E2E binary 上通过 1/1，但这不能作为 PR #481 本地 build 成功证据。PR #482 自己的 target 后续在原 worktree 恢复构建成功，二进制 SHA-256 `dd0c94f945119e9ce5e72839585deaf96349f36fa155f4a0200bdb082383d8ad`；随后该分支的 profile suite 在此二进制上通过 1/1。隔离构建目录并分别验证两项已完成；该过程错误没有产品测试覆盖。
- 风险/回滚和清理证据（如涉及宿主状态）：没有清理或删除任何 Cargo target；只产生/复用了 Cargo 编译产物，主源码未改。以后需要的 target 放在各自的 worktree 子目录或独立外接盘目录。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：LESSON-20261014-004 涉及 hook 未继承 CARGO_TARGET_DIR；本次另外确认 target 本身也不能跨 worktree 共用。无 CI 门禁变化。

### LESSON-20261016-001：未准备的 worktree 中 pnpm 命令会触发依赖安装

- 日期与时区：2026-10-16 UTC
- 状态：Mitigated（依赖校验/安装已完成；无跟踪文件改动，后续直接使用预装工具完成检查）
- 严重度：Low
- 模块：Development / E2E / CI
- master commit / ref gitlink SHA / 平台与测试环境：PR #486 head `8d6a6dfb9e2d0ec19bde94f8dd77a2eeb6e9c78d`；ref gitlink `685042aaedaea26a591900be0b494dfe8efd79b0`；Apple Silicon macOS。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #486](https://github.com/MFSGA/Chimera/pull/486)，本机检查期间 `pnpm exec prettier` 输出自动依赖验证与安装进度；此前同日一次 `pnpm --filter @chimera/tauri-e2e exec wdio` 也触发依赖安装，并在 `Chimera_Client/target/debug` 启动 Rust 编译。
- 预期行为：运行检查时只调用选定的检查工具，不启动隐式安装或与检查无关的 Rust 构建。
- 真实异常、复现步骤与证据：在新 E2E worktree 中并行启动 `pnpm --filter @chimera/tauri-e2e typecheck` 与 `pnpm exec prettier --check ...`。后者输出 lockfile verification、依赖解析与 package cloning 进度；两条命令立即以 Ctrl-C 中断。此前的 WDIO exec 安装/编译也在约 84 秒后中断。当前 worktree 内 `.pnpm` 虚拟 store 显示约 1.8 GiB 逻辑内容；系统可用空间从约 1.2 GiB 降到 1.1 GiB。中止后未发现 pnpm、cargo 或 rustc 进程，也没有新增跟踪文件。
- 确认的根因与排除项：调用 pnpm 的 exec/run 入口时，当前环境因该 worktree 依赖链接未准备完成而开始自动依赖验证和安装；并行 pnpm 命令共用这一准备过程。该现象是本地验证流程失误，不是产品失败或 CI 失败。
- 修复提交、差异映射及保留的兼容性边界：没有产品代码改动。本次改用预装的 Prettier 和 TypeScript 二进制，并在 `node_modules` 中临时链接主 checkout 的准备依赖完成检查，随后移除这些临时链接；没有清理无法区分归属的 `.pnpm` 虚拟 store。
- 原实现失败、新实现通过的回归测试，及测试注册位置：这是本地执行流程错误，不适用产品回归测试；不能通过重试 pnpm 命令来证明该流程安全。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：中断后确认没有本次依赖安装或构建进程；直接 TypeScript harness 检查通过、unit tests 25/25、Prettier 与 `git diff --check` 通过。没有本机构建最新 E2E binary；该分支的 Windows CI 才能验证当前 app/test 组合。
- 风险/回滚和清理证据（如涉及宿主状态）：未修改跟踪源码以外的配置；测试 runtime/artifacts 使用仓库 `cleanupRuntimeDirectory` 安全删除。依赖虚拟 store 保留在隔离 worktree 中，系统空间仍约 1.1 GiB 可用；未触及其他 worktree 或用户 app。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：此前另一 worktree 的 WDIO exec 已出现相同安装副作用，故记录为重复流程错误。开始运行 pnpm 检查前须确认工作树依赖已准备；否则从同一 checkout 的现成二进制运行单项检查，避免 `pnpm exec` 和并行安装。没有修改 CI 或治理门禁。
- 复发记录（2026-10-23）：在未完成依赖准备的 PR worktree 中运行 `pnpm exec prettier --check LESSONS.md`，pnpm 执行 lockfile 校验并安装/替换依赖（显示 `+30 -50`）；跟踪文件没有变化。随后改用主 checkout 预装的 Prettier 二进制，格式检查通过。

### LESSON-20261016-002：行边界状态必须在渲染组件中完整解构

- 日期与时区：2026-10-16 UTC
- 状态：Mitigated（提交钩子已拦截并修复；PR #484 的新 SHA 桌面 E2E 仍待验证）
- 严重度：Low
- 模块：Frontend / CI
- master commit / ref gitlink SHA / 平台与测试环境：PR #484 基线 master `6b5fba41c867ab6c1e39f501f78aa037db96e320`、ref gitlink `e81eeaea46a9c229478cd29c9555b5c072f7e6cc`；macOS arm64 本地开发环境；上游 UI 源码读取自 ref `1a0372280a405a824353ac2fa6a5f48a3bca4e18`。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #484](https://github.com/MFSGA/Chimera/pull/484)；本地首次提交尝试的 git hook `pnpm typecheck:chimera` 输出报告 `transform-chain-column.tsx` 中找不到名称 `isLast`。该失败发生在提交创建前，因此没有错误版本的 commit SHA；修复后的实现提交为 `88ea658a3954ffd3df73b94168d4c798e1d46154`。
- 预期行为：transform-chain 最后一行的 Move down 操作禁用，其他行按行索引计算边界；每个行组件都必须接收并解构用于该边界的 `isLast` 属性，且提交前类型检查应阻止未定义标识符进入提交。
- 真实异常、复现步骤与证据：首次提交尝试的工作区中，`ItemContent` 渲染逻辑引用了 `isLast`；提交钩子的 `pnpm typecheck:chimera` 报告该标识符未定义并拒绝提交。失败现场没有保存，因此不记录当时参数解构的其他字段。修复代码将 `isLast` 纳入组件参数解构，类型检查通过。
- 确认的根因与排除项：`ItemContent` 使用的行尾状态未在该组件作用域中声明。不是 ref 的行为差异，也不是生成文件或运行时状态造成的错误。
- 修复提交、差异映射及保留的兼容性边界：PR #484 的 `frontend/chimera/src/pages/(main)/main/profiles/$type/detail/_modules/transform-chain-column.tsx` 将 `isLast` 加入 `ItemContent` 解构，保持 ref 按行计算首尾状态的分解，并禁用最后一行的无效下移操作。修复包含在提交 `88ea658a3954ffd3df73b94168d4c798e1d46154` 中。
- 原实现失败、新实现通过的回归测试，及测试注册位置：原实现被提交钩子 `pnpm typecheck:chimera` 拒绝；修复后的 `pnpm typecheck` 与生产构建均通过。边界行为也由 `tauri-e2e/specs/profile-transform-chain-ui.e2e.ts` 的重排断言覆盖，该 spec 属于 `profiles`、`critical` 和 `hermetic`。新 SHA 的 Windows Edge 桌面结果待 PR #484 CI。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：修复后 `pnpm typecheck`、`pnpm --filter=chimera-ui build`、E2E harness typecheck、harness 单测（25/25）、`pnpm lint:frontend-boundaries`、格式检查、`pnpm prepare:check` 和 `git diff --check` 通过。初始 SHA 的远端 Windows Edge profiles E2E 尚在排队；加入本经验记录会产生新提交 SHA，必须重新验证新 SHA，不复用旧 SHA 的结果。
- 风险/回滚和清理证据（如涉及宿主状态）：L3 工程经验记录；不改产品运行行为、用户数据或宿主状态。回滚只需还原本条索引和记录。维护者已明确批准添加并推送该记录。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：已有提交 hook 将 `pnpm typecheck:chimera` 作为 staged frontend 文件检查；继续保留该门禁，UI 边界状态变更需复核 prop 声明、传参和渲染解构三处。无 CI 门禁变化。

### LESSON-20261017-001：data URL E2E 应验证请求结果而非固定响应类型

- 日期与时区：2026-10-17 UTC
- 状态：Verified（PR #478 已合入；对应 CI 与 Tauri E2E 均通过）
- 严重度：Low
- 模块：E2E / CI / WebView CSP
- master commit / ref gitlink SHA / 平台与测试环境：master `79c7cb8aa53686cd67effc3d021bd06aaad3e914`；ref gitlink `31019da14006b384b3272c72b4088179a9e72c47`；Windows runner，Microsoft Edge 154。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #478](https://github.com/MFSGA/Chimera/pull/478)，[Tauri E2E run 39003668695](https://github.com/MFSGA/Chimera/actions/runs/39003668695)。Hermetic 53 个 spec 中 52 个通过；唯一失败来自新加 smoke 断言，实际 `Response.type` 为 `basic`，而测试预期 `opaque`。单独的 Profile auto-update E2E 通过。
- 预期行为：两个桌面窗口均能成功读取 same-origin 页面，并通过 `connect-src data:` 完成 data URL 请求；no-cors 响应可以是标准 opaque 响应，也可以是 WebView 暴露的 readable basic 响应。
- 真实异常、复现步骤与证据：Windows Edge 154 在 `fetch('data:text/plain,chimera-csp-probe', { mode: 'no-cors' })` 上返回 `type: 'basic'`，导致测试在类型断言处失败；此前同一窗口的请求已返回 HTTP 成功响应。失败不表示 CSP 拒绝请求。
- 确认的根因与排除项：测试将 `no-cors` data URL 的响应类别误设为固定的 `opaque`。响应类型不是所测 CSP 功能的产品合同；工作流日志没有显示请求被阻止，也没有其他 smoke 或 hermetic spec 失败。
- 修复提交、差异映射及保留的兼容性边界：`tauri-e2e/specs/smoke.e2e.ts::assertConnectSourcesAreAvailable` 接受 `opaque`（状态码 0、空 body）或 `basic`（状态码 200、完整 probe payload），其他响应类型失败。CSP 产品策略保持不变。
- 原实现失败、新实现通过的回归测试，及测试注册位置：原断言在上述 Windows Edge run 失败；修正用例仍注册于默认 smoke 和 `hermetic`。PR #478 合并 SHA `b0c6beb65c3fc6099735c0b61cd913287b77964d` 的 CI 与 Tauri E2E 均通过。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：原 Windows Edge run 的 hermetic 套件为 52/53 通过；修正后 CI run [39005445410](https://github.com/MFSGA/Chimera/actions/runs/39005445410) 与 Tauri E2E run [39005445412](https://github.com/MFSGA/Chimera/actions/runs/39005445412) 均在 SHA `b0c6beb65c3fc6099735c0b61cd913287b77964d` 通过。此测试修复不声称证明 macOS WebKit 或其他 WebView 的响应类型。
- 风险/回滚和清理证据（如涉及宿主状态）：只改测试断言和经验记录，不改变宿主代理/TUN、持久化或 CSP 策略；可回滚为恢复原 `type/status` 断言并移除此条记录。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：后续 `data:` no-cors 测试先断言 fetch 已 resolve；只有 WebView 返回 readable basic 响应时才断言 payload，标准 opaque 响应应检查其受限元数据。无 CI 门禁变更。

### LESSON-20261017-002：Profile producer 启动必须等待 actor 注册处理完成

- 日期与时区：2026-10-17 UTC
- 状态：Verified（PR #485 精确 head `c29185ad9b5d62cf6802db5ee0448cf85c309168` 的 CI/E2E 通过，且已合并）
- 严重度：Low
- 模块：Profile / Rust / Core startup / CI
- master commit / ref gitlink SHA / 平台与测试环境：PR #485 修复提交 `d1c78138`、文档修正提交 `e0629eb9`；ref gitlink `31019da14006b384b3272c72b4088179a9e72c47`；Apple Silicon macOS。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #485](https://github.com/MFSGA/Chimera/pull/485)，精确 head `c29185ad9b5d62cf6802db5ee0448cf85c309168` 的 [CI run 39037029299](https://github.com/MFSGA/Chimera/actions/runs/39037029299) 与 [Desktop E2E run 39037029364](https://github.com/MFSGA/Chimera/actions/runs/39037029364) 均通过；合并提交 `5fc556b4dc1b4724c3486d537b3d239d89c97c5e` 与该已测 head 的 tree 相同。
- 预期行为：核心启动协调确认终态后，Profiles actor 完成后台 jobs、外部文件 watcher 和 journal reconciliation 的启动尝试，再让调用方继续；测试推进虚拟时间或修改被监视文件时，actor 必须已处理 producer 启动消息。
- 真实异常、复现步骤与证据：原 `ProfilesClient::start_producers()` 只向 actor cast `StartProducers` 后立即返回。新增 profile suite 中，`external_background_commit_does_not_bypass_the_mutation_participant` 在并行运行中出现竞态，定时刷新用例会等待超时；单独重跑外部文件用例可通过，而单独运行 `import_suggestion_is_committed_and_reschedules_the_timer` 会卡在虚拟时钟等待。测试在 actor 尚未处理 cast 前就推进 Tokio paused time 或写入文件，故本地结果取决于 actor 调度时序。
- 确认的根因与排除项：cast 只保证消息排入 actor mailbox，不保证 handler 已运行；调用方把消息投递误当作 scheduler/watcher 已就绪。不是 ref 的预期功能差异或持久化问题。ref `31019da` 的 `ProfilesClient::start_producers` 也使用 cast；本 PR 增加 Chimera 内部 request/reply await 作为启动同步边界，差异已记录在 `docs/ref-alignment-profiles.md` DIFF-PROFILE-06。
- 修复提交、差异映射及保留的兼容性边界：`d1c78138` 将 `StartProducers` 改为带 reply 的 actor call，`ProfilesClient::start_producers()` 等待回复，`ChimeraClient::init_core()` 在 lifecycle terminal reply 后等待该调用；重复 release 仍保持幂等。文档更正提交 `e0629eb9` 说明这是 best-effort 注册尝试完成，不保证各个 watcher/job 均成功注册。无公共 IPC、持久化格式或 agent contract 变化。
- 原实现失败、新实现通过的回归测试，及测试注册位置：cast-only 版本在本地 profile suite 中发生上述 scheduler/watcher 时序失败；await 回复后 `backend/tauri/src/client/profiles.rs` 的 Profile 测试全套通过。该修复没有新增独立测试入口，而是让现有生产者启动、定时刷新与外部 watcher 测试等待真实 actor 完成边界。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：`cargo +nightly test --manifest-path backend/Cargo.toml --locked -p chimera startup_reconcile -- --nocapture` 通过 2/2；`cargo +nightly test --manifest-path backend/Cargo.toml --locked -p chimera client::profiles::tests:: -- --test-threads=4` 通过 72/72；`cargo clippy --manifest-path ./backend/Cargo.toml --all-targets --all-features`、包级 rustfmt、Prettier 与 `git diff --check` 通过。提交钩子的 rustfmt/Clippy 也通过。Reviewer 静态审查无 P0–P2；其独立测试复跑因主机卷空间不足无法完成。本机桌面 startup/UI E2E 未运行；远端 CI/E2E 已对合并所用的相同 tree 完成验证。
- 风险/回滚和清理证据（如涉及宿主状态）：回滚为恢复原 cast-only 启动调用及无 reply 的 actor message；这会重新允许调用方早于 producer handler 完成而继续。未修改主机网络、持久化数据或用户 Profile。审查器新建的失败 Cargo target 已经 cargo clean 清理，未触碰其他构建缓存。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：仓库维护者已批准将已确认的竞态写入 `LESSONS.md`。保留 producer startup 测试中的 await 边界；PR #485 的精确 head CI/E2E 已通过后更新本条状态；不修改治理门禁。

### LESSON-20261017-003：桌面 E2E 应以目标窗口和用户可见状态准备路由

- 日期与时区：2026-10-17 UTC
- 状态：Verified（历史通过 SHA `13699341fc9389b4c18369609618e2fc944dddc3` 的 Windows Desktop E2E 及隔离套件通过）
- 严重度：Low
- 模块：E2E / main UI / WebKit
- master commit / ref gitlink SHA / 平台与测试环境：历史通过 PR #489 head `13699341fc9389b4c18369609618e2fc944dddc3`，当时 base `aed52c17959ff1a332e7a8c165cf8fda987b3faa`；ref gitlink `d43819fbb24ecf05f0ef7cad8fbaf87d6d0072a3`；Apple Silicon macOS/WebKit 605.1.15 与 GitHub Actions Windows Edge 154，使用隔离 Cargo target、runtime 和 artifact 目录。
- 关联 Issue / PR / CI / 运行日志（脱敏）：本地 `traffic-analysis-main.e2e.ts` 定向 WebKit 调试；早期 Windows 失败见 [CI run 39015988294](https://github.com/MFSGA/Chimera/actions/runs/39015988294) 和 [run 39034891250](https://github.com/MFSGA/Chimera/actions/runs/39034891250)；精确最终 SHA 的 [Windows Desktop E2E run 39037138976](https://github.com/MFSGA/Chimera/actions/runs/39037138976) 通过。
- 预期行为：用例先选中 main 窗口，再设置视口并通过可见导航进入稳定 Dashboard；菜单操作使用 WebKit 支持且可观察的真实键盘激活，随后断言 URL 与控件状态。
- 真实异常、复现步骤与证据：最初的路由 helper 在页面内容已渲染时仍因要求恰有一个 `app-content` host 超时，诊断读数为两个 host 且各有一个子节点、透明度均为 1。另在选择 main 窗口前设置视口会在切换后仍显示移动导航，Radix 动画期间直接查找选项也不稳定。Windows Edge 154 在展开侧栏后 `aria-expanded` 为 `true`，但通过此前获取的 WDIO 元素句柄读到的 `aria-label` 为空，失败于 `assert.ok(expandedLabel)`（run `39015988294`）。复核本机运行时发现 `captureFailedTest` 把 WebdriverIO 9.32/Mocha 9.32 `afterTest` 的第二个参数（Mocha context）误当作结果对象；`passed` 因而是 undefined，成功用例也生成截图/HTML。此前据这些产物判断本机失败没有依据。旧运行日志中的滚动 `execute/async` 超时随后走了 WebdriverIO 的 `scrollIntoView` fallback，不能单独作为用例失败证据。随后 Windows Edge run `39034891250` 在展开侧栏后仍观察到 `aria-expanded=false`、标签为折叠状态；截图只捕获到一个 traffic page，因此该产物不能证明失败由退出中的旧路由导致。
- 确认的根因与排除项：路由准备条件、窗口选择顺序和动画中选项定位问题已有证据。Windows 旧 SHA 的失败是否由跨重渲染复用元素句柄造成尚未独立证明；第二次展开失败的具体触发原因也未从产物中确认。应用的 `AnimatedOutletPreset` 使用 `AnimatePresence` 保留退出路由，旧页面短暂留在 DOM 是已确认的生命周期行为；历史通过 SHA `13699341fc9389b4c18369609618e2fc944dddc3` 的 Windows hermetic E2E 已通过新路由稳定等待和侧栏状态读取。没有证据显示早期失败触发了宿主网络或持久状态变化。
- 修复映射及保留边界：`tauri-e2e/specs/traffic-analysis-main.e2e.ts` 先调用 `ensureMainWindow()`，再设置视口；需要回到 Dashboard 时通过可见 navbar 导航并等待稳定页面标记，且等待退出中的 traffic page 离开 DOM；进入 Topology 后要求恰有一个 traffic page，再从该页定位侧栏控件。指标菜单用触发器 focus 与 Enter/ArrowDown/Enter；侧栏切换后的 ARIA 状态现在由当前 DOM 快照读取。所有点击仍由 WDIO 对可见控件执行，共享路由 helper 与业务断言未放宽。
- 回归验证及注册位置：用例保留在 `main` suite，覆盖 Traffic 导航、范围/指标 URL、Flow/Geography 筛选保留及侧栏标签切换。侧栏属性改为每次从当前 DOM 读取并重定位控件。历史通过 SHA `13699341fc9389b4c18369609618e2fc944dddc3` 的 Windows hermetic E2E run `39037138976` 为 53/53 通过；Profile auto-update 与 controller fallback 各 1/1 通过。
- 验证命令与覆盖：在修正 `afterTest` 参数顺序后，执行 `CHIMERA_E2E_BINARY=/Volumes/Ventoy/Chimera/traffic-analysis-target/debug/chimera CHIMERA_E2E_RUNTIME_DIR=/Volumes/Ventoy/Chimera/traffic-analysis-runtime-20261017-final-evidence CHIMERA_E2E_ARTIFACT_DIR=/Volumes/Ventoy/Chimera/traffic-analysis-artifacts-20261017-final-evidence pnpm --filter @chimera/tauri-e2e exec wdio run ./wdio.conf.ts --spec ./specs/traffic-analysis-main.e2e.ts`，macOS WebKit 605.1.15 报告 1/1 通过；隔离产物目录仅含运行日志，没有失败截图/HTML。二进制 SHA-256 `920c0cec03ff6cd854dc13e1ffb02c167bc866fb136d8aa8cc56a4caebb5e84e`。GitHub Windows Desktop E2E run `39037138976` 精确测试 PR SHA，53/53 specs 通过；精确 SHA 的 CI run `39037138645` 中三平台 lint 和 Tauri 构建全部通过。这些链接只证明历史 SHA `13699341fc9389b4c18369609618e2fc944dddc3`；当前验收状态以 PR #489 最新检查为准。
- 风险/回滚和清理证据：用例只改变其隔离窗口尺寸和 route；runtime、artifact、cargo target 均位于本次独立目录，没有改用户 Profile、系统代理或 TUN。回滚为恢复该 spec 之前的路由准备和菜单选择步骤。
- 后续防复发措施：跨窗口用例先确保目标窗口被选中再设置视口；路由断言等待业务可见标记及退出路由清理；在交互前确认当前路由只有一个目标页；动画控件用稳定的用户输入流程；状态更新后从当前 DOM 读取属性，并在等待失败时保留最后观察值。E2E 失败钩子需按当前 WDIO 版本读取第三个结果参数，并用 reporter 状态与产物交叉核对；LESSONS 条目 ID 保持唯一，已删除重复的 `LESSON-20261017-003` 副本。没有调整 CI 或权限门禁。

### LESSON-20261017-004：前端-only CI 门禁不得直接编译 Tauri Rust 测试

- 日期与时区：2026-10-17 UTC
- 状态：Verified（PR #489 当前 SHA 的 Ubuntu 后端工作区测试和前端 harness 测试通过；Desktop E2E 的独立失败记录在 LESSON-20261017-003）
- 严重度：Low
- 模块：CI / Linux / Rust
- PR head commit / ref gitlink SHA / 平台与测试环境：PR #489 失败 SHA `b46ae47111ad90ea2c3e869c3a9cf397b88fdd9a`；修复 SHA `4f5d216b4f64890b676a59e27a4821b2d3ce1398`；本地 ref `a4f706fe788e3570247ad2fa49636c6b4c55c98b`；GitHub Actions `ubuntu-latest`。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #489](https://github.com/MFSGA/Chimera/pull/489)，[失败 CI run 39014838489](https://github.com/MFSGA/Chimera/actions/runs/39014838489)，[修复后 CI run 39015789669](https://github.com/MFSGA/Chimera/actions/runs/39015789669)，[当前 SHA 的 CI run 39015988284](https://github.com/MFSGA/Chimera/actions/runs/39015988284)，[当前 SHA 的独立桌面 E2E run 39015988294](https://github.com/MFSGA/Chimera/actions/runs/39015988294)。初始失败 job 在 `Test E2E harness and frontend models` 执行 Rust 测试时，`glib-sys` 的 `pkg-config` 找不到 `glib-2.0`，退出码 101。
- 预期行为：前端-only job 只执行前端与 E2E harness 检查；需要 Tauri 系统库的 Rust 测试只在安装了 Tauri 依赖的后端 job 运行。
- 真实异常、复现步骤与证据：前端测试步骤额外执行 `cargo test --locked --manifest-path backend/Cargo.toml -p chimera --lib features::agent::history::tests`。Linux 的 `Tauri dependencies` 步骤仅在 `BACKEND == true` 时安装 GTK/GLib，因此纯前端改动未准备这些库便开始编译 Tauri crate。
- 确认的根因与排除项：该 agent history 单测被放在 `FRONTEND == true` 门禁中，和 Rust/Tauri 依赖的后端测试环境不匹配；并非测试断言或产品逻辑失败。后端门禁中的 `pnpm test:backend` 已运行 workspace 全部 crate 和 all features，包含该单测。
- 修复提交、差异映射及保留的兼容性边界：提交 `4f5d216b` 从 `Test E2E harness and frontend models` 移除重复 Rust 命令；保留受 `BACKEND == true` 控制的 `pnpm test:backend`，因此后端改动仍执行该覆盖并在 Ubuntu 先安装 Tauri 依赖。
- 原实现失败、新实现通过的回归测试，及测试注册位置：原实现的失败证据为 CI run `39014838489`。PR #489 当前 SHA 的 CI run `39015988284` 中，Ubuntu `Test E2E harness and frontend models` 与 `Test backend workspace` 均通过；后者包含该 agent history Rust 单测。桌面 E2E run `39015988294` 的 Traffic 用例失败属于独立的测试交互问题，不影响此工作流修复结论。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：本地 `pnpm exec prettier --check .github/workflows/ci.yaml`、`actionlint -ignore SC2086 .github/workflows/ci.yaml` 与 `git diff --check` 通过；PR #489 当前 SHA 的 Ubuntu 后端工作区和前端 harness 测试均通过。未在本机执行 Ubuntu 后端工作区测试；其他平台构建仍在执行。未忽略时 actionlint 只报告原有 `STORE_PATH` 导出脚本的 SC2086，与本次差异无关。
- 风险/回滚和清理证据（如涉及宿主状态）：仅调整测试所在的 CI 步骤，不改变测试断言、产品行为或权限；回滚时可恢复该 Rust 命令到前端步骤。没有宿主网络、Service、TUN 或个人配置变更。
- 后续防复发措施：新增 Rust/Tauri 测试时，确认它位于 `BACKEND == true` 且 Tauri 系统依赖已安装的后端门禁；避免在前端-only job 重复执行 workspace 已覆盖的测试。

### LESSON-20261017-005：视口之外的编辑器不依赖平滑滚动完成定位

- 日期与时区：2026-10-17 UTC
- 状态：Verified（修复代码在 PR #484 head 的 Windows Desktop E2E 中通过；lesson-only 新提交仍需 CI）
- 严重度：Low
- 模块：Profile / E2E / Windows WebView2
- master commit / ref gitlink SHA / 平台与测试环境：PR #484 base `ae48f24ae5012a47533784695d7109cafb753d12`；ref gitlink `31019da14006b384b3272c72b4088179a9e72c47`；Windows GitHub Actions，Microsoft Edge 154。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #484](https://github.com/MFSGA/Chimera/pull/484)；[失败 run 38962020671](https://github.com/MFSGA/Chimera/actions/runs/38962020671) 的 head 为 `b66eb2ffc8b08d3c6de8c249ea609fac9e4e0b5d`；[通过 run 39018873894](https://github.com/MFSGA/Chimera/actions/runs/39018873894) 的 head 为 `62e561fb149c675f1f39dc8e1ba4132d026de287`。
- 预期行为：用户打开 Profile transform-chain 编辑区时，即使编辑区在当前滚动视口之外，也应把目标定位到可见区域；测试清理应恢复视口位置，避免影响后续用例。
- 真实异常、复现步骤与证据：Windows Edge 154 的 360px 高窗口中，点击 Profile transform-chain 操作后等待编辑区出现。失败日志报告 `editorTop=335`、`visibleBottom=351`、`maxScrollTop=820`，但 `scrollTop=49`，因此编辑区仍未进入可用视口；目标断言超时，所属 hermetic 运行共 51 个 spec 通过、2 个失败。失败来自 E2E 对平滑滚动完成位置的预期，不代表本次 Profiles 数据或持久化失败。
- 确认的根因与排除项：在 CI 的小视口下依赖 `scroll-behavior: smooth` 动画没有稳定到达目标；有界等待结束时滚动仅推进 49px。没有证据表明 Profile transform-chain 状态或持久化被破坏。
- 修复提交、差异映射及保留的兼容性边界：`frontend/chimera/src/pages/(main)/main/profiles/$type/detail/_modules/action-card.tsx` 计算目标偏移后临时将视口 `scroll-behavior` 设为 `auto !important` 并直接设置 `scrollTop`，随后恢复原样式；`tauri-e2e/specs/profile-transform-chain-ui.e2e.ts` 在失败清理时将 Profile 视口复位到顶部。保留窗口尺寸和可见性断言，不把定位动画当成用户业务结果。
- 原实现失败、新实现通过的回归测试，及测试注册位置：失败 run 38962020671 在 `profile-transform-chain-ui.e2e.ts` 的视口定位等待处失败；修复后该 spec 随 hermetic suite 在 run 39018873894 对 PR head `62e561fb` 通过。测试继续注册在 `profiles`、`critical` 和 `hermetic` suite；没有新增跳过或重试。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：GitHub Windows Desktop E2E run 39018873894 对应精确实现 head `62e561fb149c675f1f39dc8e1ba4132d026de287`，结论 success。新增本条仅修改 LESSONS.md；该 lesson-only 提交的 CI/E2E 仍待新 SHA 运行，不能复用为新 SHA 的检查通过证据。
- 风险/回滚和清理证据（如涉及宿主状态）：仅新增工程经验记录，不改变产品状态、持久数据或宿主设置；回滚时移除本条及索引行即可。失败清理现在显式复位测试窗口滚动位置。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：为视口之外的元素设计桌面 E2E 时，断言目标可见状态与所需滚动距离；避免等待未经验证的平滑动画到达最终位置，并在失败清理中恢复测试拥有的滚动状态。维护者已批准此 L3 lesson；没有修改 CI 门禁。

### LESSON-20261017-006：Dashboard 右键测试必须先发送 pointerdown

- 日期与时区：2026-10-17 UTC
- 状态：Open（驱动修复已在 PR #490 工作树完成；新 SHA 的 Windows Desktop E2E 待复验）
- 严重度：Low
- 模块：E2E / Windows
- master commit / ref gitlink SHA / 平台与测试环境：master `5fc556b4dc1b4724c3486d537b3d239d89c97c5e`；ref `d43819fbb24ecf05f0ef7cad8fbaf87d6d0072a3`；Windows Edge hermetic E2E
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #490](https://github.com/MFSGA/Chimera/pull/490)，[失败运行 39072145858](https://github.com/MFSGA/Chimera/actions/runs/39072145858)，52 个 spec 中 50 个通过；Dashboard 编辑菜单和后续 Agent 页面导航失败。
- 预期行为：右键 Dashboard 后，上下文菜单显示已注册的 Dashboard 操作，后续编辑流程可继续。
- 真实异常、复现步骤与证据：Windows E2E 右键后菜单等待为 false；失败截图显示应用通用剪贴板菜单，没有 Dashboard 项。随后 Agent 页就绪等待也失败。
- 确认的根因与排除项：ref 与 Chimera 的共享菜单 provider 都在 document capture 阶段通过 `pointerdown` 记录右键目标，再沿 DOM 查找已注册菜单。vendored 驱动只合成 `mousedown`、`mouseup` 和 `contextmenu`，没有触发该记录逻辑。对照 ref `frontend/nyanpasu/src/components/providers/context-menu-provider.tsx` 与 Chimera `frontend/chimera/src/components/providers/context-menu-provider.tsx` 后，未发现 Dashboard 菜单实现差异；Agent 页面失败发生在前一用例之后，待菜单修复后复验是否为连带失败。
- 修复提交、差异映射及保留的兼容性边界：`backend/tauri/vendor/tauri-plugin-wdio-webdriver/src/platform/executor.rs::dispatch_pointer_event` 在按下时、对应 MouseEvent 前合成冒泡且可取消的 `pointerdown`，保留匹配右键释放后的 `contextmenu`。该修复验证应用 DOM 事件路径，不代表完整 PointerEvent 序列或真实鼠标输入。
- 原实现失败、新实现通过的回归测试，及测试注册位置：原实现由上述 Windows PR E2E 运行失败；新 SHA 的复验仍待执行。相关回归仍由 `tauri-e2e/specs/dashboard-main-layout.e2e.ts` 的 Windows hermetic suite 运行。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：`cargo check --locked --manifest-path backend/tauri/vendor/tauri-plugin-wdio-webdriver/Cargo.toml --target-dir /tmp/chimera-wdio-plugin-check` 通过；`rustfmt --edition 2021 .../executor.rs` 与 `git diff --check` 通过。Windows E2E 尚未对修复 SHA 运行；真实可信鼠标输入不在覆盖范围。
- 风险/回滚和清理证据（如涉及宿主状态）：仅测试驱动合成事件和测试证据文档；不修改产品菜单、持久化或宿主网络。回滚为还原驱动 PointerEvent 合成并移除此记录。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：更新 [U09](docs/testing/upstream-evidence.md#u09-tauri-driver-合成-pointerevent-与右键上下文菜单边界) 及 Dashboard 测试契约，后续升级驱动时重跑相同菜单最小复现；无 CI 门禁调整。

### LESSON-20261017-007：等待可观察的失败状态并在重渲染后重新查询控件

- 日期与时区：2026-10-17 UTC
- 状态：Open（修复已在 PR #490 工作树完成；新 SHA 的 Windows Desktop E2E 待复验）
- 严重度：Low
- 模块：E2E / Windows
- master commit / ref gitlink SHA / 平台与测试环境：失败 head `ce86b993fcc9f21d863abd0c59e61c00bf192d00`；ref gitlink `d43819fbb24ecf05f0ef7cad8fbaf87d6d0072a3`；Windows Edge hermetic E2E。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #490](https://github.com/MFSGA/Chimera/pull/490)，[失败运行 39074305271](https://github.com/MFSGA/Chimera/actions/runs/39074305271) 与 [39077318693](https://github.com/MFSGA/Chimera/actions/runs/39077318693)，后者 52 个 spec 中 50 个通过；Dashboard retry 和 main input 两个 spec 失败。随后 head `a4e62e56` 的 [run 39084190736](https://github.com/MFSGA/Chimera/actions/runs/39084190736) 中，Dashboard 的 `get_storage_item` 故障计数仍为 0，hermetic 为 51/52；main input 已通过。
- 预期行为：注入存储读取故障后，Dashboard 应显示 `load-error`，释放故障后 Retry 应恢复；外部控制器弹窗出现后，输入框聚焦应显示浮动标签。
- 真实异常、复现步骤与证据：两次运行均未观察到 Dashboard `load-error`；39077318693 的失败截图显示页面进入编辑模式但无错误提示。main input 在同一运行断言 DOM 矩形高度为 56px 时得到 53px；失败诊断同时显示计算样式高度为 56px。
- 确认的根因与排除项：锁定 Tauri 2.12.0 的 `scripts/core.js` 以 `Object.defineProperty` 且只提供 `value` 定义 `__TAURI_INTERNALS__.invoke`；未声明的 `writable` 和 `configurable` 默认均为 false。因此赋值不能替换该函数。run `39116055509` 的失败明确为 “The widget storage failure could not wrap Tauri invoke.”，验证了注入前提错误；这不表示 Dashboard 业务恢复逻辑失败。随后 run `39160740767` 的错误聚合只输出外层栈，隐藏了测试控制 IPC 的内部错误。Tauri 窗口 capability 未声明自定义 `e2e` 插件权限，且该插件没有权限清单，因此插件命令不允许 WebView 调用。Windows WebView 的元素矩形与计算 CSS 尺寸不同，`getBoundingClientRect()` 的 53px 不表示 `h-14` 样式错误，计算样式仍为 56px。
- 修复提交、差异映射及保留的兼容性边界：用仅在 Cargo `e2e` feature 编译的应用级 IPC 命令控制 fixture，在 `get_storage_item` / `set_storage_item` 实际 IPC 入口按唯一 key 注入故障，并通过状态命令确认触发；spec 不再改写 Tauri `invoke`。失败清理会清除后端 fixture；成功 Retry 仍经原 IPC。失败证据现在递归保存 `AggregateError` 内部错误。该修复当前位于 PR #490 工作树，精确新 SHA 的 Windows E2E 待复验。main input 固定窗口、中文、light theme 与字体加载，设置后恢复原主题；继续断言 `h-14` 的 56px 计算样式及浮动标签等行为，不再要求平台缩放后的矩形恰好为 56px。
- 原实现失败、新实现通过的回归测试，及测试注册位置：head `517f8f0` 在安装 JS 拦截器时失败，Windows E2E 没有证明 Dashboard 故障恢复行为。当前 spec 使用 E2E-only Rust fixture，并断言实际 IPC 触发计数与界面错误/重试；仍由 `tauri-e2e/specs/dashboard-main-layout.e2e.ts` 注册在 hermetic suite，新的应用级命令分发待 Windows 复验。main input 在此前运行中通过。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：应用级命令修复后，`cargo +nightly test --manifest-path backend/Cargo.toml --locked -p chimera --features e2e e2e_test::tests -- --test-threads=1` 为 1/1 通过，`cargo +nightly check --manifest-path backend/Cargo.toml --locked -p chimera --lib --no-default-features` 通过，E2E harness TypeScript 检查、Dashboard spec Oxlint、相关 Prettier 检查、Rust 格式检查和 `git diff --check` 均通过。pnpm 封装的 typecheck 因 worktree 共享 `node_modules` 符号链接触发 unsafe task-run-state 错误，直接运行等价的 TypeScript 检查通过。精确新 SHA 的 Windows E2E run `39168311925` 与 CI run `39168311983` 尚在执行；未声称桌面 E2E 已在本机运行，也未声称已验证真实鼠标输入或弹窗在其他平台的行为。
- 风险/回滚和清理证据（如涉及宿主状态）：fixture 只在 `e2e` feature 编译；spec 清除故障状态后由既有逻辑恢复 KV 配置及 UI 状态。没有宿主网络、Service、TUN 或个人配置变更。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：根据测试依赖上游证据，避免替换宿主定义的不可写 WebView IPC 函数；使用范围受限、状态可观察并可清理的 E2E 后端边界。等待状态读取和 UI 错误而非固定时序。新 SHA 的 Windows 复验通过后更新状态。
- 最新复现与修复状态：run [39086974019](https://github.com/MFSGA/Chimera/actions/runs/39086974019) 与 [39089126084](https://github.com/MFSGA/Chimera/actions/runs/39089126084) 曾在拦截器检查前失败；head `517f8f0` 的 E2E run [39116055509](https://github.com/MFSGA/Chimera/actions/runs/39116055509) 再现 invoke 不可覆盖导致注入失败，hermetic 其余 51/52 个 spec 通过。后续 run [39160740767](https://github.com/MFSGA/Chimera/actions/runs/39160740767) 再现 Dashboard 用例失败，定位到独立测试插件没有 WebView capability 权限，且 aggregate 错误未展开内部原因。当前修复改为 E2E feature 下的应用级测试 IPC，保留真实存储命令入口按 key 注入并检查触发状态；Windows E2E 尚待新 SHA 复验。该 run 中 main input 已通过：输入框聚焦后等待计算边框达到 `2px`，仍保留原精确样式断言。Dashboard cleanup 会先清除 fixture，再逐项恢复原 KV 值、读回、刷新及最终核验，并汇总清理错误。

### LESSON-20261018-001：异步出现的元素需要在每次轮询中重新查询

- 日期与时区：2026-10-18 UTC
- 状态：Verified（选择器轮询修复在 PR #477 精确 SHA `6612c0f93b0c77af193919123bc2360150afb6de` 的 Windows Desktop E2E run `39084555437` 通过；后续只增强超时诊断，新的提交仍需门禁复验）
- 严重度：Low
- 模块：E2E / Windows
- master commit / ref gitlink SHA / 平台与测试环境：master `e9d9392b901681db0eb46fc00144e83b00cb4f34`；ref gitlink `d43819fbb24ecf05f0ef7cad8fbaf87d6d0072a3`；Windows Edge 154 hermetic E2E；WebdriverIO 9.32.0。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #477](https://github.com/MFSGA/Chimera/pull/477)，[Tauri E2E run 39076767361](https://github.com/MFSGA/Chimera/actions/runs/39076767361) 首次尝试中 `clash-settings-main.e2e.ts` 的目标可见性等待超时；HTML 与截图产物显示 Clash 设置页已渲染且目标卡片存在。相同 SHA 的重跑以及修复 SHA `6612c0f` 的 [Windows Desktop E2E run 39084555437](https://github.com/MFSGA/Chimera/actions/runs/39084555437) 均通过。
- 预期行为：进入 Clash 设置页后，patch settings group 可见，随后快照断言其卡片层级符合 ref。
- 真实异常、复现步骤与证据：首次 CI 尝试在创建单个 WDIO 元素对象后调用 `waitForDisplayed({ timeout: 15_000 })`，报告元素仍未显示；失败后采集的 HTML 和截图中路由及目标 group 可见。
- 确认的根因与排除项：锁定 `webdriverio@9.32.0` 的 `waitForDisplayed` 在同一个元素对象上调用 `isDisplayed` 进行轮询；该版本源码明确说明它不会等待元素存在，`isDisplayed` 在对象没有 element ID 时返回 `false`。因此目标首次异步渲染时，单个已创建元素对象不会代表后续 selector 查询。失败产物中的正确页面排除了产品卡片缺失；这次记录的是测试等待边界，不是产品 UI 回归。
- 修复提交、差异映射及保留的兼容性边界：测试改为在只读 `browser.waitUntil` 每轮重新执行精确的 direct-child selector，再检查当前元素是否显示。ref 布局断言不变；更新 U02 记录所用 WDIO 版本源码事实。
- 原实现失败、新实现通过的回归测试，及测试注册位置：原实现的 15 秒等待在上述首次 Windows run 失败；重新查询选择器的修复已在精确 SHA `6612c0f` 的 Windows Desktop E2E 中通过，并继续注册于 `tauri-e2e/specs/clash-settings-main.e2e.ts` hermetic suite。超时消息现保留最后一次 `exists`/`displayed` 观测；此诊断增强提交的门禁待复验。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：首个修复 SHA 的 Windows Desktop E2E run `39084555437` 通过；其完整 CI run `39084555350` 中 Changes、三平台 lint 均通过，macOS/Windows/Ubuntu Tauri builds 当时仍在执行。当前诊断增强的 Prettier 检查与 `git diff --check` 本地通过；E2E 类型检查未能在本机执行，因为该 worktree 缺少 WDIO/Node 类型定义，离线 pnpm 安装因锁定依赖 tarball 未缓存而中止。没有声称旧代码在所有运行中稳定失败。
- 风险/回滚和清理证据（如涉及宿主状态）：只改测试轮询和测试工具依据记录，不改产品、持久数据或宿主状态；可恢复单次元素查询与 `waitForDisplayed`。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：对可能晚于路由就绪出现的 DOM 节点，在轮询回调内重新查询 selector；等待失败时输出最后一次存在/可见状态；不添加固定暂停。无 CI 门禁调整。

### LESSON-20261018-002：E2E 控件定位不能假设当前语言

- 日期与时区：2026-10-18 UTC
- 状态：Open（选择器与显示环境修复已在 PR #490 工作树完成；新 SHA Windows Desktop E2E 待复验）
- 严重度：Low
- 模块：E2E / Windows
- master commit / ref gitlink SHA / 平台与测试环境：PR head `ad81c3f67724f8b572520fac10d34b07b52e895f`；ref gitlink `d43819fbb24ecf05f0ef7cad8fbaf87d6d0072a3`；Windows Edge 154 hermetic E2E。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #490](https://github.com/MFSGA/Chimera/pull/490)，[失败运行 39169449230](https://github.com/MFSGA/Chimera/actions/runs/39169449230)，51/52 个 spec 通过；Dashboard 用例在进入存储恢复步骤前失败。
- 预期行为：Dashboard 右键菜单已打开时，测试识别编辑项并继续执行；配置控件可跨受支持语言稳定定位。
- 真实异常、复现步骤与证据：失败等待报告 `Dashboard edit menu; last observed: false`。同一 run 的 before-cleanup HTML 显示菜单的 `data-state="open"`，编辑项文本为 `Edit Widgets`。
- 确认的根因与排除项：spec 以中文 `编辑组件` 判断菜单是否打开；英文菜单被错判为关闭后再次右键，关闭已显示菜单。单位、重置、保存控件亦依赖中文 aria-label。证据显示产品菜单已正常打开；失败来自测试本地化假设，不是 Dashboard 菜单行为回归。
- 修复提交、差异映射及保留的兼容性边界：在菜单编辑项、配置选项、重置和保存按钮添加稳定 `data-slot` / `data-config-field`；测试通过这些属性定位，并用 `patch_verge_config` 固定 `zh-cn` 与 light theme，suite 结束时恢复原配置。选择器扩展不改变用户可见行为。
- 原实现失败、新实现通过的回归测试，及测试注册位置：失败复现见 run `39169449230`；修复继续由 `tauri-e2e/specs/dashboard-main-layout.e2e.ts` 的 `main` / Windows `hermetic` suite 验证。新 SHA 的桌面复验尚未完成。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：E2E TypeScript、25/25 harness 单元测试、widget 单测 6/6、Oxlint、Prettier、frontend boundary 脚本及 `git diff --check` 通过。pnpm 包装命令受共享 `node_modules` 符号链接的安全检查阻止，已直接运行等价工具。没有本机桌面 E2E 结果；新 SHA Windows E2E 待复验。
- 风险/回滚和清理证据（如涉及宿主状态）：测试在独立 E2E 配置中暂时修改应用主题，并在 suite cleanup 恢复、读回；产品仅增加定位属性。不修改用户配置、宿主网络或系统设置。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：测试 locator 使用稳定业务属性，不依赖翻译文案；布局用例仅固定其依赖的主题并恢复原设置。不修改 CI 门禁。

### LESSON-20261019-001：主题 E2E 断言必须查询实际主题根节点

- 日期与时区：2026-10-19 UTC
- 状态：Open（断言已修正；新 SHA Windows Desktop E2E 待复验）
- 严重度：Low
- 模块：E2E / Windows
- master commit / ref gitlink SHA / 平台与测试环境：PR head `8337acd7a8caa72545c77987b775fcb913ec016e`；ref gitlink `d43819fbb24ecf05f0ef7cad8fbaf87d6d0072a3`；Windows Edge 154 hermetic E2E。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #490](https://github.com/MFSGA/Chimera/pull/490)，[失败运行 39180855095](https://github.com/MFSGA/Chimera/actions/runs/39180855095)，51/52 个 spec 通过；Dashboard spec 在 `before all` 超时退出。
- 预期行为：测试设为浅色主题后，应确认主题已应用，再开始依赖该主题的布局断言。
- 真实异常、复现步骤与证据：Windows runner 在 `Dashboard test locale and light theme did not apply` 超时；超时条件读取 `[data-slot="app-root"]` 是否含 `light` 类。
- 确认的根因与排除项：`ExperimentalThemeProvider` 的 `applyRootStyleVar` 将主题类加到 `document.getElementById('root')`，而不是内部的 `[data-slot="app-root"]`。因此检查的是错误 DOM 节点；不是配置写入失败或主题未应用。
- 修复提交、差异映射及保留的兼容性边界：测试现在只通过配置 IPC 临时设置主题，不再改语言；等待并断言真实 `#root` 主题类，suite cleanup 恢复并读回原主题。产品代码不变。
- 原实现失败、新实现通过的回归测试，及测试注册位置：失败见 run `39180855095`；修复后的同一 Dashboard spec 继续由 Windows hermetic suite 执行，新的 SHA 结果待验证。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：CI run `39180855195` 三平台 lint 和构建均通过，E2E harness 类型检查通过；Dashboard 桌面 E2E 在 run `39180855095` 因错误根节点断言失败。新 SHA Windows 桌面复验待执行。
- 风险/回滚和清理证据（如涉及宿主状态）：仅 E2E 临时改写主题设置，suite cleanup 读回验证原值；无产品或宿主网络变更。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：主题断言须对照 provider 实际 DOM 更新目标；语言和主题测试环境只设置用例真正依赖的偏好。无 CI 门禁调整。

### LESSON-20261019-002：成功重试后重新打开配置弹层再检查控件

- 日期与时区：2026-10-19 UTC
- 状态：Open（测试步骤已修正；新 SHA Windows Desktop E2E 待复验）
- 严重度：Low
- 模块：E2E / Windows
- master commit / ref gitlink SHA / 平台与测试环境：PR head `fec8f0ecb450aed73bffb8d622a799881c8b7b94`；ref gitlink `d43819fbb24ecf05f0ef7cad8fbaf87d6d0072a3`；Windows Edge 154 hermetic E2E。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #490](https://github.com/MFSGA/Chimera/pull/490)，[失败运行 39189516640](https://github.com/MFSGA/Chimera/actions/runs/39189516640)，hermetic 51/52 个 spec 通过；Dashboard recovery 用例在成功写入后检查控件时失败。
- 预期行为：重试保存成功后，UI 与后端值一致；点击编辑栏中的 Retry 后，测试重新打开配置弹层再验证设置控件可用。
- 真实异常、复现步骤与证据：run `39189516640` 已确认 Traffic 显示 `bit/s` 且持久值为 `bits`，随后 `waitForUnitControl` 观察到 `undefined`。失败前 HTML/截图显示 Dashboard 仍在编辑模式，但 widget 配置弹层已关闭，速度单位控件不在 DOM 中。
- 确认的根因与排除项：测试点击编辑栏中的重试按钮后直接轮询弹层内的 speed-unit 控件；重试按钮位于弹层之外，点击它会关闭弹层，因此不存在待查询元素。故障注入和写入重试已成功，不是产品保存失败。
- 修复提交、差异映射及保留的兼容性边界：移除只检查现存控件的 `waitForUnitControl`；在重试后和重置后调用已有 `openTrafficConfig`，先按可见 UI 重新打开弹层，再确认速度单位控件可见且启用。产品代码不变。
- 原实现失败、新实现通过的回归测试，及测试注册位置：失败见 run `39189516640`；修复后的恢复步骤仍由 `tauri-e2e/specs/dashboard-main-layout.e2e.ts` 注册在 Windows hermetic suite，新 SHA 结果待验证。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：run `39189516650` 的 CI 三平台检查与 Tauri 构建全部通过；run `39189516640` 证明失败注入、重试写入和持久值断言已通过，但在弹层可见性检查失败。新 SHA Windows 桌面复验待执行。
- 风险/回滚和清理证据（如涉及宿主状态）：只调整 E2E 的可见 UI 交互顺序；已有清理仍恢复原 widget 配置，不改持久化实现或宿主网络。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：每次状态提交、路由或菜单操作后重新检查并按需打开目标控件的宿主弹层，不沿用已关闭弹层中的元素引用。无 CI 门禁调整。

### LESSON-20261019-003：配置回滚后重新协调运行时

- 日期与时区：2026-10-19 UTC
- 状态：独立 L2 复核完成，代码修复已在本地集成分支实现；maintainer 对本记录的批准与合入 master 待完成
- 严重度：Medium
- 模块：Settings / Clash runtime
- master commit / ref gitlink SHA / 平台与测试环境：master `02d7e3fc`；本地只读 ref checkout `685042aaedaea26a591900be0b494dfe8efd79b0`（父仓库 gitlink 为 `d43819fbb24ecf05f0ef7cad8fbaf87d6d0072a3`）；macOS 本地复核与 Rust 测试。
- 关联 Issue / PR / CI / 运行日志（脱敏）：本地独立复核发现；无远端 PR 或 CI 运行。
- 预期行为：Clash typed patch 已应用候选运行配置后，若旧配置镜像写盘失败，恢复源配置并重新协调当前持久配置对应的运行态；若运行态补偿也失败，返回原始错误及补偿错误。
- 真实异常、复现步骤与证据：`ClashConfigClient::patch_typed_config` 原来先替换持久状态、reconcile 候选运行态，再写 legacy Clash/Verge 镜像；后续保存失败时只做 CAS 状态回滚和文件补写，没有恢复内核配置。文件系统写失败可使 API 返回错误但新运行态仍生效。复核通过代码调用顺序确认可达；未注入真实磁盘错误。
- 确认的根因与排除项：候选运行态应用与持久化完成处于分开的步骤；失败分支将源数据回滚误认为已恢复整体事务，遗漏了对回滚后最新状态的 lifecycle reconcile。
- 修复提交、差异映射及保留的兼容性边界：在 Clash typed patch 的补偿路径中，尽力完成 CAS 回滚与镜像保存后，对当前最新 typed 配置重新调用现有 core lifecycle；同时汇总并返回 CAS、保存和运行态补偿错误。未增加新的配置业务层或兼容入口。
- 原实现失败、新实现通过的回归测试，及测试注册位置：`backend/tauri/src/client/clash_config.rs` 的 `typed_clash_patch_restores_source_and_runtime_after_persistence_failure` 通过真实 Clash 状态 actor 与配置文件注入 legacy persistence 回调错误，并观察来源配置与模拟运行态均回滚；`typed_clash_compensation_reports_runtime_reconcile_failure` 验证运行态补偿错误与 CAS 冲突均保留。测试未注入真实磁盘保存错误或真实内核协调失败。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：`cargo test --locked --manifest-path backend/Cargo.toml -p chimera typed_clash_patch_restores_source_and_runtime_after_persistence_failure -- --nocapture` 1/1；完整 `cargo test --quiet --locked --manifest-path backend/Cargo.toml -p chimera` 572 passed、0 failed、1 ignored；`cargo check`、目标 crate `cargo fmt -- --check` 与 `git diff --check` 通过。桌面 E2E 和真实磁盘故障注入未执行。
- 风险/回滚和清理证据（如涉及宿主状态）：仅改变失败补偿时的 core reconcile 与错误聚合；回退实现 commit 会恢复原补偿路径。无宿主网络或系统设置操作。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：所有“运行态已变更、源持久化未完成”的失败路径都须验证源状态恢复后重新 reconcile 最新状态；必要时使用故障注入覆盖保存失败及 CAS 冲突。未修改 CI 门禁。

### LESSON-20261019-004：移植旧日语目录时校验当前主线键集

- 日期与时区：2026-10-19 UTC
- 状态：日语目录已补齐；旧版本回退配置兼容问题已有文档和回归测试，独立复核确认无 P0–P2 阻塞项；L2/L3 审批待完成
- 严重度：Low
- 模块：Localization / frontend
- master commit / ref gitlink SHA / 平台与测试环境：当前 master `ae324101`；ref gitlink `d43819fbb24ecf05f0ef7cad8fbaf87d6d0072a3`；macOS 本地移植工作树。
- 关联 Issue / PR / CI / 运行日志（脱敏）：无远端 PR 或 CI。初次运行 `pnpm --filter chimera-ui test:localization` 时，键集断言失败；日语目录缺少 71 个当前英文目录已有的键。
- 预期行为：日语目录覆盖当前主线英文目录的所有键，且每条消息的插值字段一致。
- 真实异常、复现步骤与证据：从旧 `codex/ref-ja-localization-v2` 移植后运行上述测试，发现缺少 Dashboard widget 配置、Profile transform 与 Profile sync history 等后续新增键。补齐后首版测试命令 3/3 通过；随后新增 canonical backend mapping 覆盖，当前 suite 4/4 通过。
- 确认的根因与排除项：日语目录来自落后于当前 master 的功能分支；移植时仅验证了旧分支英文目录的键集，没有与目标基线当前英文目录重新比对。不是 Paraglide 或 locale 运行时错误。
- 修复提交、差异映射及保留的兼容性边界：参照固定 `ref/` 日语目录补入其已有翻译，并为 ref 尚无的主线键补充日语文案；保留目标基线已有消息。未更改持久化或 locale 运行时接口。
- 原实现失败、新实现通过的回归测试，及测试注册位置：`frontend/chimera/tests/localization.test.ts` 检查完整键集、占位符、历史别名与后端 canonical value；运行入口为 `pnpm --filter chimera-ui test:localization`，候选本地套件 4/4 通过（前端构建已生成 ignored Paraglide runtime）。该命令已加入当前候选的 CI 步骤，工作流变更须单独取得 L3 批准。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：初始键集断言失败 1 次；补齐后的 localization suite 4/4 通过，macOS WebKit 桌面用例最终干净运行 1/1。测试命令里的重复 Paraglide 生成曾因 CDN 插件请求无响应运行近两分钟后中断；现删除重复生成，沿用 CI 前端构建生成的 runtime。候选桌面运行使用未打包 core sidecar 的 E2E binary，仅作为日语 UI/配置路径验证。更早的两次 E2E 分别出现 WebDriver execute/sync 超时自动重试，以及 after hook 清理失败，根因未确认。完整 `chimera-config` 套件 147/147 通过，其中旧版 enum 回退复位测试通过；完整 runtime/core 桌面覆盖和 Windows CI/E2E 尚未执行。
- 风险/回滚和清理证据（如涉及宿主状态）：仅更新日语消息目录和对应验证记录；回滚该目录补丁会重新暴露当前主线缺失的翻译。无用户数据或宿主状态变化。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：从旧分支移植消息目录时，先比较目标基线与目标语言目录的键和插值字段，再运行已注册的 localization suite；CI 新步骤待单独批准。

### LESSON-20261019-005：语言切换须及时应用并按权威配置验证

- 日期与时区：2026-10-19 UTC
- 状态：Mitigated（当前分支 macOS WebKit 定向用例和桌面构建通过；Windows 新 SHA 复验待执行）
- 严重度：Low
- 模块：E2E / Localization
- master commit / ref gitlink SHA / 平台与测试环境：此前失败 SHA `3f609dfa166c68c9009232ed912b615ca4a84e84`，当前失败候选 SHA `4697281c58429a98b17af85ca2ab1ce7a97bc615`；PR #494 将 ref 从 `53b004ccb3508d0673b6cb691be65e0e48bdd593` 更新到 `4eaf13b9c5dc468fdfc38272bf76b20a681d2e54`；Windows Edge 153 hermetic E2E 与 macOS WebKit 605.1.15 embedded E2E。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #494](https://github.com/MFSGA/Chimera/pull/494)，[失败运行 39290359852](https://github.com/MFSGA/Chimera/actions/runs/39290359852)、[失败运行 39296100576](https://github.com/MFSGA/Chimera/actions/runs/39296100576)、[失败运行 39302840484](https://github.com/MFSGA/Chimera/actions/runs/39302840484)、[失败运行 39314795712](https://github.com/MFSGA/Chimera/actions/runs/39314795712) 和[PR #499 失败运行 39353234761](https://github.com/MFSGA/Chimera/actions/runs/39353234761)。
- 预期行为：测试变更语言前保存稳定的各窗口初始状态，并在 afterAll 中恢复后端配置、缓存、DOM 语言、路由和窗口尺寸。
- 真实异常、复现步骤与证据：旧 Windows runs `39290359852`、`39296100576`、`39302840484` 和 `39314795712` 暴露语言快照恢复、跨 spec locale 污染和 mutation 完成延迟。PR #499 的 Windows run `39353234761` 在刷新后等待主窗口重绘 30 秒失败，随后 cleanup 报告无法恢复 legacy locale；其余 52/53 个 spec 通过。失败发生在主界面渲染等待阶段，旧用例没有保存足够状态来区分窗口启动失败与语言状态未收敛。
- 确认的根因与排除项：语言设置通过 `LanguageProvider.setLanguage` 等待 `useSettings().upsert.mutateAsync()` 后才调用 Paraglide `setLocale`。当前 `frontend/interface/src/ipc/use-settings.ts` 的 `onSuccess` 直接返回 `queryClient.invalidateQueries()` Promise，TanStack Query 会等待该 Promise；固定 ref `4eaf13b9c5dc468fdfc38272bf76b20a681d2e54` 的 `frontend/query/src/ipc/use-settings.ts::useTypedConfig` 则在 block body 中触发 invalidation、不返回 Promise。这个已确认的共享源码差异会把 UI 语言应用推迟到配置 refetch 完成，符合失败运行中 UI 同步超时、最终快照才显示日语的现象。E2E 的连续三次远程快照也对慢驱动较敏感；修复后以一次 UI/cache 同步观察确认即时更新，并继续独立验证 typed config、磁盘、刷新后 main UI 和 legacy 页面。此前的 WebView 快照污染是另一项真实测试隔离问题，不能解释或替代这次源码差异。
- 修复提交、差异映射及保留的兼容性边界：将 Chimera `frontend/interface/src/ipc/use-settings.ts::useTypedConfig` 的成功回调改为 pinned ref `d43819fbb24ecf05f0ef7cad8fbaf87d6d0072a3` 对应的 block body，使 cache invalidation 继续运行但不延迟 mutation 完成；`LanguageProvider` 的配置调用和 UI 应用仍复用共享 `useSettings` API。`tauri-e2e/specs/user-interface-language.e2e.ts` 通过真实键盘菜单选日语，分别断言当前 UI/cache、typed app config、`application.yaml`、刷新后的 main UI 与导航后 legacy 代理页。创建 main 窗口后先登记其 URL 与尺寸，再等待首屏，确保 setup 超时也进入 cleanup。保留跨 spec 快照前重载和 cleanup 恢复逻辑。无持久化格式或 IPC 接口变化。
- 原实现失败、新实现通过的回归测试，及测试注册位置：旧 Windows 失败见上述 runs；修复后的 `user-interface-language.e2e.ts` 仍注册于现有 hermetic suite。macOS WebKit 定向 spec 两次通过；同一源码与用例的 PR #494 head `c9228e99e53d46a48782660dd05a8818706b00aa` 的 [Windows Tauri E2E run 39352141194](https://github.com/MFSGA/Chimera/actions/runs/39352141194) 和[三平台 CI run 39352141200](https://github.com/MFSGA/Chimera/actions/runs/39352141200) 均通过。该通过结果来自 PR #494 的完整 diff，不代替本修复分支新 SHA 的复验。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：当前分支运行 `pnpm typecheck`、`pnpm --filter @chimera/tauri-e2e test:unit`（25/25）、`pnpm --filter chimera-ui test:localization`（4/4）、`pnpm lint:frontend-boundaries`、Prettier、`git diff --check`、`pnpm e2e:tauri:build` 均通过；当前本机 `pnpm --filter @chimera/tauri-e2e exec wdio run ./wdio.conf.ts --spec ./specs/user-interface-language.e2e.ts --logLevel warn` 在 macOS WebKit 605.1.15 通过 1/1。此前两次定向运行亦通过 1/1。新 SHA 的 Windows hermetic E2E 尚未执行；不据此声称完整桌面矩阵通过。
- 风险/回滚和清理证据（如涉及宿主状态）：本修复只改变 shared settings mutation 的完成时序，使 UI 应用不等待查询 refetch；数据写入与 cache invalidation 仍执行，持久化格式和 IPC 不变。测试继续恢复持久语言、locale cache、DOM、路由与窗口尺寸。若回滚，恢复 ref 更新前的 hook 和用例即可。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：共享设置 mutation 的 `onSuccess` 若只需触发后台 refetch，应使用不返回 invalidation Promise 的 block callback，并由 ref 对齐复核。跨用例重用 WebView 时重载并等待主 UI 的 typed 配置、DOM 和缓存收敛；先验证 UI 即时同步，再独立核验后端、磁盘、刷新和 legacy 路径。此 LESSON 更新已获维护者明确批准；未修改 CI 门禁。

### LESSON-20261019-006：取消刷新测试必须控制 Notify 的登记时序

- 日期与时区：2026-10-19 UTC
- 状态：Mitigated（旧通知实现由确定性回归用例稳定复现失败，修复版本及默认 Rust 库测试通过；新 SHA CI 待完成）
- 严重度：Low
- 模块：Rust / Profile refresh tests
- master commit / ref gitlink SHA / 平台与测试环境：PR #494 前一版 head `16b03b37c9a8c7021508ddecfb704fbc0dd68fae`；ref gitlink `53b004ccb3508d0673b6cb691be65e0e48bdd593`；GitHub Actions Windows。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #494](https://github.com/MFSGA/Chimera/pull/494)，[Windows backend job 118216586922 in run 39296098353](https://github.com/MFSGA/Chimera/actions/runs/39296098353/job/118216586922)。Run 后来被新 SHA 取消；该 job 已结束并明确失败：`caller_aborted_refresh_eventually_settles_and_does_not_leave_pending_stuck` 在 2 秒期限内未结束，后端工作区 587 项通过、1 项失败、1 项忽略。
- 预期行为：取消 refresh 的等待方后，后台 fetch 仍应结束，actor 清除 `pending_refresh`，后续 refresh 能成功。
- 真实异常、复现步骤与证据：Windows job `118216586922` 的失败日志显示该用例在 2 秒期限内未完成。旧用例在收到 fetcher 的 `started` oneshot 后调用 `release_fetch.notify_waiters()`，但 `started` 只表示已发送信号，不能证明 waiter 已登记。因此历史 CI 超时与丢失通知相符，但没有证明它就是该次失败的实际根因。
- 确认的根因与排除项：Tokio 1.53.3 的 `notify_waiters()` 不为未来的 `notified().await` 保存 permit；`notify_one()` 会保留一个 permit。旧测试没有控制通知与登记的先后顺序，无法稳定覆盖此语义。新测试增加独立的 `allow_wait` 屏障，明确先发出 release，再允许 fetcher 开始等待；这会确定性检查测试同步语义。该问题位于测试屏障，不涉及 production actor 路径。
- 修复提交、差异映射及保留的兼容性边界：只调整 Chimera `backend/tauri/src/client/profiles.rs::caller_aborted_refresh_eventually_settles_and_does_not_leave_pending_stuck`，增加登记前屏障并将 release 改为 `notify_one()`；不改 refresh actor 或 production behavior。ref `backend/tauri/src/client/profiles.rs` commit `53b004ccb3508d0673b6cb691be65e0e48bdd593` 采用旧测试顺序，后续同步时需重新检查该用例。
- 原实现失败、新实现通过的回归测试，及测试注册位置：在 `backend/tauri/src/client/profiles.rs` 的 Rust 单元测试中，用 `notify_waiters()` 临时替代 release 后，同一个 `--exact` 用例稳定在 2 秒期限失败；恢复 `notify_one()` 后同一用例 1/1 通过。通知和 waiter 注册顺序由 `allow_wait` oneshot 屏障控制。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：Cargo.lock 锁定 Tokio `1.53.3`。定向命令 `cargo test --locked --manifest-path backend/Cargo.toml -p chimera --lib client::profiles::tests::caller_aborted_refresh_eventually_settles_and_does_not_leave_pending_stuck -- --exact --nocapture` 在修复版本 1/1 通过；默认 `cargo test --locked --manifest-path backend/Cargo.toml -p chimera --lib --quiet` 为 577 passed、0 failed、1 ignored。尝试 `--all-features` 时因本机磁盘空间不足中断；Windows 新 SHA workflow 待完成，历史 CI 失败本身不能证明根因。
- 风险/回滚和清理证据（如涉及宿主状态）：测试同步调整，不改变应用运行或用户数据；回滚为恢复该用例中的 `notify_waiters()`。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：异步测试若依赖事件先后，使用独立屏障明确控制 waiter 注册前后的顺序；一次性 release 使用 `notify_one()`，广播给已登记的一组 waiters 才使用 `notify_waiters()`。未改 CI 门禁。

### LESSON-20261019-007：推送前核对 Git 写入凭据

- 日期与时区：2026-10-19 UTC
- 状态：Mitigated（错误 SSH 通道被拒后，使用活动 GitHub CLI 凭据通过 HTTPS 推送成功）
- 严重度：Low
- 模块：Git / Delivery
- master commit / ref gitlink SHA / 平台与测试环境：PR #494 head `74b6b31d0214bb111637ef1091b69c18a8621f62`；macOS。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #494](https://github.com/MFSGA/Chimera/pull/494)。
- 预期行为：远程写操作由当前已授权的维护者凭据执行，提交签名可由 GitHub 验证。
- 真实异常、复现步骤与证据：首次通过配置的 SSH push URL 推送时，GitHub 拒绝当前 SSH key；同一时刻 GitHub CLI 的活动账号有该仓库权限。随后通过一次性 GitHub CLI credential helper 的 HTTPS push 成功将提交推送到 PR #494；未将令牌写入命令参数或修改全局 Git 配置。
- 确认的根因与排除项：Git SSH 和 GitHub CLI 使用不同凭据来源；活动 CLI 会话正确，并不代表默认 SSH key 对目标仓库有写权限。
- 修复提交、差异映射及保留的兼容性边界：没有产品代码变更。此环境后续远端写操作使用 GitHub CLI credential helper 的 HTTPS 通道，除非先确认 SSH 身份有正确仓库权限。
- 原实现失败、新实现通过的回归测试，及测试注册位置：不适用；这是 Git 凭据选择问题，没有产品测试。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：本地签名校验通过；GitHub API 对提交 `74b6b31d0214bb111637ef1091b69c18a8621f62` 返回 `verified: true`、`reason: valid`；HTTPS push 成功并确认 PR head 与本地 SHA 一致。预防检查为写操作前确认活动 CLI 身份与目标仓库权限，并检查实际 push URL；没有自动化凭据测试。
- 风险/回滚和清理证据（如涉及宿主状态）：只影响该次 Git push；没有修改凭据、系统网络或全局配置。推送结果可通过后续新提交撤销，不应重写共享历史。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：执行远端写操作前核对 push URL 与 `gh auth status`；若 SSH 身份无法确认，则显式使用活动 GitHub CLI credential helper。诊断记录不得保存或输出令牌与非必要账号信息。

### LESSON-20261020-001：语言 E2E 必须独立准备并一致地恢复每个 WebView 的 locale cache

- 日期与时区：2026-10-20 UTC
- 状态：Open（语言用例及无标题 `/providers` 预检在本机复验通过；Windows hermetic 新 SHA 与 Dashboard recovery 仍待复验）
- 严重度：Low
- 模块：E2E / Localization
- master commit / ref gitlink SHA / 平台与测试环境：master `d9624314486e45c905876242dee5d3aacd161cba`；ref gitlink `ae0db596e96ba09d7662cc7533a13ffe5b581bf7`（本测试修复未修改或依赖 ref 业务实现）；GitHub Actions Windows Edge 155。
- 关联 Issue / PR / CI / 运行日志（脱敏）：PR #501 的 [Windows hermetic run 39421543438](https://github.com/MFSGA/Chimera/actions/runs/39421543438)；PR #515 的 [Windows hermetic run 39574156754](https://github.com/MFSGA/Chimera/actions/runs/39574156754) 与 [run 39582677624](https://github.com/MFSGA/Chimera/actions/runs/39582677624)。
- 预期行为：语言用例在主窗口和 legacy 窗口都以配置语言 `en` 及相同 locale cache 开始；结束时恢复原配置、缓存语义、有效页面语言、路由和尺寸。
- 真实异常、复现步骤与证据：`user-interface-language.e2e.ts` 的 `before` 曾在 legacy 窗口等待语言同步 30 秒后失败，状态为 `configured: en`、`cachedLocale: zh-cn`、`cacheSynchronized: false`、`language: en`；setup 清理只能走 fallback。2026-10-21 WebKit 复验还记录到刷新期间 `get_app_config` 脚本超时，而 DOM 已返回英语。Windows runs `39574156754`、`39582677624` 分别暴露主窗口 locale 清理失败和 ArrowDown 焦点断言失败。曾尝试用页面槽位识别路由，但完整槽位会随 Dashboard/Profiles 异步数据变化而造成清理误报。setup 标记复验发现主窗口查询错误地搜索 `data-slot="app-content"` 的子节点；修正后 legacy 唯一 route ID `/(legacy)/proxies` 仍被透明度为 0 的容器过滤。一次 WebKit 语言断言通过，但清理因路由链不一致失败；随后定位到主窗口先以 `/main` 启动并重定向至 `/main/dashboard`，用例在重定向完成前保存了 URL，清理再次打开 `/main` 后观察到 350ms 转场中的旧、新路由同时存在。两次相同快照只相隔 WDIO 默认 100ms，也不足以排除转场中的路由树。独立复核还发现只看外层 outlet 的全局 leaf ID 会漏掉内层路由过渡及动态 UID。2026-10-21 新增无标题 `/providers` 预检首轮通过修改 localStorage 后再访问根路径，实际仍落回 `/proxies`，没有验证目标路由；这是测试准备与应用内存路由竞争，不是产品路由失败。
- 确认的根因与排除项：原 setup 缺少每个 WebView 的 locale cache 显式准备，是跨用例隔离缺口。菜单用例此前未等已选英文项获得焦点，也未报告日语项自己的状态。测试路由恢复曾用 `history.replaceState` 加 `popstate` 手动改 URL，导致地址栏与 TanStack Router 实际 outlet 树不能作为同一状态验证；清理改用完整导航后仍因保存了重定向前的 `/main` 而重复触发重定向。捕获只要求两次、100ms 间隔的相同结果，短于 350ms 转场，不能证明路由树已稳定。其他 marker 缺口包括错误的父子选择器、透明度门槛和只读外层全局 leaf ID。2026-10-21 复验还发现 WebDriver 会重排返回对象属性，直接序列化造成同一路由被误判为变化；另有同步脚本超时。独立复核发现合法的 `/providers` legacy 页面没有 `<h1>`，且 setup 未捕获路由快照时 cleanup 可能跳过路由核验；修复分别保留空标题标记，并在无快照时重新稳定采样。标记现改为显式字段签名，并在 WebView 内部采样。Windows 上述失败都未证明语言切换逻辑损坏。
- 修复提交、差异映射及保留的兼容性边界：逐窗口按原配置、支持的 cache、document language 的优先级解析有效 locale；设置英语后逐窗口写 cache、刷新并等待 DOM/cache 收敛。清理时恢复配置和 locale，再导航回路由稳定后的有效 URL 并比较所有动画 outlet 标记；若 setup 未能保存路由标记，则重新导航并稳定采样，不能静默跳过验证。每个动画 outlet 标记其 transition key 对应的直接子路由 ID、确定性 32 位 FNV-1a selector hash 和 Motion `isPresent` 状态；动态 route match 可区分，原始参数不写入 DOM（该 hash 不作为加密隐私边界）。捕获要求完整标记（含可空的 legacy 标题）连续稳定至少 750ms，且不含 exiting child。普通非动画 TanStack Outlet 不在这些标记范围内，契约据此限定覆盖范围。菜单在 ArrowDown 前等待已选英文项获得焦点，失败诊断读取日语菜单项本身。无标题预检现在直接导航至 legacy `/providers`，断言路由 ID `/(legacy)/providers`，并在清理中恢复、读回原始 `memorizedRoutePathAtom`。未改产品 IPC、配置格式或宿主设置。
- 原实现失败、新实现通过的回归测试，及测试注册位置：原 Windows 失败见 runs `39421543438`、`39574156754` 和 `39582677624`。当前语言 spec 仍注册于 `settings` / Windows `hermetic`；750ms 稳定等待和重定向后 URL 版本本机 WebKit 通过 1/1（35 秒），加入 Motion `isPresent`、WebView 稳定采样及可空 legacy 标题后也通过 1/1（36.2 秒，一次 WebDriver 同步超时自动重试）；setup 无路由快照时的 cleanup 恢复现待新本机运行与 Windows E2E 验证。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：此前路由槽位版语言用例通过 1/1（32.8 秒）；route-ID 版曾因选择器、透明度、清理重定向及过短稳定窗口分别失败。加入 750ms 稳定窗口与有效 URL 后，本机语言用例曾通过 1/1（35 秒）；后续发现 WebDriver 属性顺序会造成伪变化，并出现同步脚本超时。改为显式字段签名、允许无标题 legacy 路由并在 WebView 内部 100ms 采样后，macOS WebKit 曾通过 1/1（35.3 秒，期间一次可恢复 WebDriver 同步脚本超时重试）。新无标题预检首版未能验证 `/providers`，因为改 localStorage 后根路由仍回到 `/proxies`；改为直接导航并断言 `/(legacy)/providers` 后，最终定向命令 `pnpm --filter @chimera/tauri-e2e exec wdio run ./wdio.conf.ts --spec ./specs/user-interface-language.e2e.ts` 通过 1/1（1 分 7 秒，期间一次可恢复 WebDriver 超时重试）。路由存储恢复已在测试清理中读回验证。setup 未能保存路由快照时的 fallback 仍未单独触发。E2E typecheck、Oxlint、Prettier、`git diff --check` 和 harness 单测 25/25 通过。Dashboard WebKit 定向用例最新运行在测试体前因 `waitForMainRouteSettled` 超时：诊断观察到 `/main/dashboard` 下两个 `app-content` 动画分支（`/(main)/main/` opacity 1、Dashboard opacity 0），以及一条 `currentTime=0`、时长 200ms 的活动动画；Popover recovery 断言未覆盖。Windows run `39582677624` 在这些修改前于焦点断言失败；新 SHA Windows hermetic E2E 待复验。`pnpm prepare:check` 与 `pnpm e2e:tauri:build` 曾通过；未验证冷启动或实际 glyph 覆盖。
- 风险/回滚和清理证据（如涉及宿主状态）：只改 E2E 准备、焦点/路由清理与错误诊断；cleanup 优先按恢复后的持久配置确定有效 locale，若保存 cache 与显式配置冲突，则归一化 E2E 派生 cache，而不是原样保留冲突值；不改持久化格式或宿主设置。回滚为还原该 spec 和契约。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：同一套件中各 spec 可写自己的 locale cache；共享 WebView 的后续测试须显式准备目标语言并验证恢复。无 CI 门禁改动。

### LESSON-20261020-002：Dashboard E2E 应按 Popover 实际打开状态操作

- 日期与时区：2026-10-20 UTC
- 状态：Open（状态感知修复已写入，Windows hermetic 新 SHA 复验待完成）
- 严重度：Low
- 模块：E2E / Dashboard
- master commit / ref gitlink SHA / 平台与测试环境：master `d9624314486e45c905876242dee5d3aacd161cba`；ref gitlink `ae0db596e96ba09d7662cc7533a13ffe5b581bf7`（本测试修复未修改或依赖 ref 业务实现）；GitHub Actions Windows Edge 155。
- 关联 Issue / PR / CI / 运行日志（脱敏）：PR #501 的 [Windows hermetic run 39421543438](https://github.com/MFSGA/Chimera/actions/runs/39421543438)；PR #515 的[后续 Windows hermetic run 39574156754](https://github.com/MFSGA/Chimera/actions/runs/39574156754)。
- 预期行为：在校验失败配置下，Traffic widget 的 Popover 已打开，unit 与 Reset 控件都已显示，并且二者按约定禁用。
- 真实异常、复现步骤与证据：run `39421543438` 中用例直接点击会切换开/关的 widget trigger，随后只等待 unit 元素可见，没有确认 trigger 的 `aria-expanded` 和 Reset 的挂载状态；截图显示 Popover 已关闭。run `39574156754` 中状态感知辅助函数仍在未知版本 storage error 后报告 unit 控件不可见；失败前采集的 HTML/截图显示 Dashboard 在编辑模式、header 保留 `load-error`，trigger 最终为 `aria-expanded="false"`，Popover 内容未挂载。run `39582677624` 的 before-cleanup artifact 同样显示编辑模式和 `load-error`，但 trigger 已为 `aria-expanded="false"`，speed-unit 与 Popover fields 均未挂载；`ensureTrafficConfigOpen` 的打开状态前置条件在失败前已满足，状态/portal 随后关闭或被重置，artifact 不含点击时序，尚不能区分产品状态变化与测试驱动交互。2026-10-21 本机 WebKit 复跑两次均在测试体开始前因 `main-window.ts::waitForMainRouteSettled` 超时，未到达 Popover 断言。新增诊断确认 `/main/dashboard` 下同时有 `/(main)/main/` 父路由与 Dashboard 动画分支，后者 opacity 为 0；一条 Web Animation 仍为 `running`、`currentTime=0`、时长 200ms。该观察记录了动画未推进，但尚未确定本机 WebKit 的原因。
- 确认的根因与排除项：run `39421543438` 证明第一次失败由用例在状态未知时无条件切换 Popover 导致；run `39574156754` 证明初始状态检查并等待内容仍未消除该失败。故障注入的 storage 错误确实到达且 UI 保留 `load-error`，较新失败的触发原因仍待 expanded-state 诊断和 Windows 复验。本机路由等待失败发生在 Popover 用例之前，不能据此判断产品恢复功能通过或失败。
- 修复提交、差异映射及保留的兼容性边界：打开辅助函数检查对应 trigger 的 `aria-expanded`，只在未打开时点击，随后先等待 `aria-expanded="true"`，再等待 unit 与 Reset 同时可见。此次仅提升测试状态证据，产品组件和持久化逻辑未改；若新 E2E 仍显示 trigger 未展开，再检查产品组件和用户交互，不以放宽后续断言处理。
- 原实现失败、新实现通过的回归测试，及测试注册位置：第一次状态感知修复在 `39574156754` 未通过；当前增加 expanded-state 等待的版本仍在 `dashboard-main-layout.e2e.ts` 并注册到 `main` / Windows `hermetic`。PR #507 的 run `39429486331` 对旧版同一 spec 通过，但不能代替当前改动的复验。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：run `39574156754` 的 53 个 spec 中 recovery 用例失败；run `39582677624` 的旧版修复仍因 unit 控件不可见而失败。本机 WebKit 曾通过定向 Dashboard 2/2（33.8 秒）；2026-10-21 最近两次运行均在测试体前由 `main-window.ts::waitForMainRouteSettled` 超时，Popover recovery 断言未覆盖。Windows 新 SHA hermetic E2E 待复验。
- 风险/回滚和清理证据（如涉及宿主状态）：仅改测试交互状态检查；用例仍恢复原 widget storage 并确认读回，不操作宿主网络。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：切换 Popover、菜单或对话框后，先等稳定的展开状态和目标控件可见，再断言内部操作。无 CI 门禁改动。

### LESSON-20261020-003：页面刷新后分别等待文档导航与应用挂载

- 日期与时区：2026-10-20 UTC
- 状态：Open（分阶段等待已写入，Windows hermetic 新 SHA 复验待完成）
- 严重度：Low
- 模块：E2E / WebDriver
- master commit / ref gitlink SHA / 平台与测试环境：master `d9624314486e45c905876242dee5d3aacd161cba`；ref gitlink `ae0db596e96ba09d7662cc7533a13ffe5b581bf7`（测试驱动边界，不涉及产品 ref 映射）；GitHub Actions Windows Edge 155。
- 关联 Issue / PR / CI / 运行日志（脱敏）：PR #507 的 [Windows hermetic run 39429486331](https://github.com/MFSGA/Chimera/actions/runs/39429486331)，artifact `application-typed-state`。
- 预期行为：refresh 完成后先确认新文档导航完成，再在独立期限内等待 Chimera 的 React 根挂载，随后验证 typed 配置及 YAML。
- 真实异常、复现步骤与证据：刷新调用后首个观察为 `readyState: loading`、root children 为 0；30 秒 render 等待以 root 为 0 失败。artifact 截图/HTML 随后显示 Dashboard 已渲染，失败清理成功且无前端错误捕获。
- 确认的根因与排除项：vendored `navigation::refresh` 调用的 executor 只执行 `window.location.reload(); null;`，没有等待新文档 load。测试先把导航与 React 根挂载放进一个 30 秒阶段；Windows WebDriver 在刷新过渡期的后续执行请求可跨越该阶段预算。独立复核还发现仅看 `readyState === "complete"` 可能接受刷新前旧文档的状态。证据没有显示配置 patch 或持久化丢失，也没有证明产品前端崩溃。
- 修复提交、差异映射及保留的兼容性边界：refresh 前记录 `performance.timeOrigin`，refresh 后要求 time origin 改变且 `document.readyState === "complete"`，证明进入新文档后再等待最多 60 秒应用 root 挂载。原始状态在约 0.6 秒后已报告 document complete，但 root 仍为空；失败截图显示挂载最终完成。将 Mocha 上限提高到 240 秒，以覆盖约 195 秒的阶段/诊断/清理预算并留出约 45 秒余量。无产品代码或驱动兼容分支改动。
- 原实现失败、新实现通过的回归测试，及测试注册位置：原失败见 run `39429486331`；spec 仍注册于 `settings` / Windows `hermetic`。新 SHA 结果待远端复验。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：旧 run 的 typed-state spec 失败，53 个 spec 中 52 个通过；原本只检查 readyState 的 macOS WebKit typed-state 用例 1/1 通过，但该结果不能验证刷新文档身份。增加 time origin 检查后的新 SHA 用例及 Windows hermetic E2E 待复验；此前 `pnpm --filter @chimera/tauri-e2e typecheck`、25 项 harness 单测、Prettier、`pnpm prepare:check`、`pnpm e2e:tauri:build` 通过。未验证应用冷启动。
- 风险/回滚和清理证据（如涉及宿主状态）：只改 E2E 等待阶段和其契约；原设置仍通过共享 API 恢复，持久化值仍被核验，无系统设置改动。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：在使用 vendored Tauri driver 的 refresh 用例中，应先证明 document identity 已改变并等待导航完成，再等待产品挂载标记；不以旧文档的 readyState 或固定 sleep 代替身份/阶段条件，并让 Mocha 总限时覆盖所有分阶段上限、诊断和 cleanup。工具行为已补充到 `docs/testing/upstream-evidence.md`。

### LESSON-20261021-001：治理规则修改须同步审查清单和 PR 模板

- 日期与时区：2026-10-21 UTC
- 状态：Mitigated（PR #515 合并前独立复核发现并修正）
- 严重度：Low
- 模块：Governance / Review
- master commit / ref gitlink SHA / 平台与测试环境：PR #515 基线 `2dca108525d855d08479fa23db71d9533352e727`；ref gitlink `ae0db596e96ba09d7662cc7533a13ffe5b581bf7`；文档审查
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #515](https://github.com/MFSGA/Chimera/pull/515)，独立复核发现 `docs/ai-review-checklist.md` 和 `.github/pull_request_template.md` 仍保留保护分支历史改写的绝对禁令。矛盾在合并前发现；未改写 master、标签或其他 PR 分支。
- 预期行为：治理规范、独立审查清单和 PR 模板对历史改写边界采用一致的精确授权规则。
- 真实异常、复现步骤与证据：本任务将 `AGENTS.md` 与治理规范更新为允许维护者明确授权范围内的历史重写，但第一次提交遗漏了审查清单及 PR 模板中的旧禁令；独立复核在 PR 合并前指出该不一致。
- 确认的根因与排除项：治理条款在多个文件重复维护，修改时未搜索所有受影响的规范文本；这是文档一致性流程遗漏，不涉及 Git 历史或代码安全问题。
- 修复提交、差异映射及保留的兼容性边界：审查清单及 PR 模板改为引用 `docs/ai-development-governance.md` 的精确授权范围，并要求记录目标引用、提交范围、标签和开放 PR 分支处理。未授权的引用仍保持原样。
- 原实现失败、新实现通过的回归测试，及测试注册位置：规范文本通过全仓搜索复核，没有额外自动测试；`LESSONS.md` 记录这一流程遗漏及预防措施。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：执行规范文本全仓搜索、Prettier 与 `git diff --check`；PR #515 的 CI 对修正后的新 SHA 待重新运行。
- 风险/回滚和清理证据（如涉及宿主状态）：仅修改治理说明；回滚为恢复相关文档。未变更分支保护、标签、远端历史或 CI 权限。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：修改治理规则前，搜索 `AGENTS.md`、`docs/ai-*`、`.github/**` 中重复规则，并核对 PR 模板与 review checklist；本次规则变更由维护者在会话中明确授权。

### LESSON-20261021-002：跨平台 E2E 不应把单次焦点或布局快照当成稳定结果

- 日期与时区：2026-10-21 UTC
- 状态：Open（PR #515 的新 Windows SHA 复验待完成）
- 严重度：Low
- 模块：E2E / WebDriver
- master commit / ref gitlink SHA / 平台与测试环境：PR #515 基线 `2dca108525d855d08479fa23db71d9533352e727`；ref gitlink `ae0db596e96ba09d7662cc7533a13ffe5b581bf7`；GitHub Actions Windows Edge 155 与本机 macOS WebKit 605.1.15。
- 关联 Issue / PR / CI / 运行日志（脱敏）：PR #515 的 [Windows hermetic run 39602392783](https://github.com/MFSGA/Chimera/actions/runs/39602392783)；失败 artifact 含语言菜单截图/HTML，以及 proxy node 截图/HTML。
- 预期行为：通过鼠标点击语言控件并点击日语选项后，语言切换并持久化；代理节点的 SOCKS5/UDP 标记在首屏可见，节点按钮有至少 48 CSS px 的实际高度。
- 真实异常、复现步骤与证据：Windows run 在语言菜单打开后观察到 `document.activeElement` 仍为 `role="menu"` 容器，未进入已选英文 checkbox，测试因前置焦点断言失败，尚未发送 ArrowDown。Proxy node 一次 element-scoped 读取返回 `buttonHeight: 0`；同一失败 artifact 的截图显示节点可见，HTML 中对应按钮有 `h-14` class。后置截图/HTML 不能单独证明失败时刻的实际尺寸，也不能确定是旧元素句柄、动画还是虚拟列表重排导致。
- 确认的根因与排除项：语言用例把 Radix 打开菜单后的内部焦点位置当成选语言的前置条件，导致 CI 在执行选择行为前失败；它没有证明日语选择或持久化存在问题。Proxy 节点的一次按钮尺寸读取为 `0`，稍后采集的截图/HTML 显示按钮可见且带 `h-14`；这些延后证据不能确定失败瞬间的几何状态，也不能单独证明源码布局错误。
- 修复提交、差异映射及保留的兼容性边界：ref gitlink `ae0db596e96ba09d7662cc7533a13ffe5b581bf7` 的 `frontend/nyanpasu/src/pages/(main)/main/settings/user-interface/_modules/language-selector.tsx` 使用相同的 `DropdownMenuContent` / `DropdownMenuCheckboxItem` 路径并依赖 Radix 默认行为。Chimera 移除额外的键盘焦点处理，使共享选择器回到该路径；E2E 改用 WebDriver 鼠标按下/抬起打开菜单并点击日语，继续验证配置文件、主 UI 刷新和 legacy UI。代理布局断言从当前 DOM 查找完全位于可见区域的 fixture 节点，并检查按钮与目标滚动 viewport、窗口边界及裁剪祖先的实际交集；保留 `>=48px` 尺寸要求。
- 原实现失败、新实现通过的回归测试，及测试注册位置：原失败见 run `39602392783`；两 spec 仍注册在现有 `hermetic` 套件。此前语言 spec 的一次本机通过使用程序化 `.focus()`，未验证产品自动焦点，不能作为本次修复证据；需用新源码重跑。Proxy node spec 在本机三次均于 before hook 创建 fixture 时失败，未进入布局断言。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：`pnpm --filter @chimera/tauri-e2e typecheck`、Oxlint、Prettier、`git diff --check` 和 harness unit 25/25 通过。本机 `pnpm e2e:tauri:build` 因磁盘仅剩 242 MiB，在 Rust 归档阶段以 `No space left on device` 退出；未能在本机运行桌面用例。Proxy 定向用例在本机之前三次均于 before hook 因隔离运行时默认端口 7890 不可用而失败，未覆盖本次几何断言；没有停止或更改正在运行的 Chimera 与 Clash Nyanpasu。新 SHA 鼠标 E2E 待复验；未验证真实原生键盘输入。
- 风险/回滚和清理证据（如涉及宿主状态）：产品侧只移除与 ref 不一致的菜单焦点处理；E2E 使用 W3C 鼠标动作，无持久配置、核心、系统网络或 Service 行为变化。回滚可恢复原焦点处理及旧的键盘断言。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：菜单选择回归直接点击可见语言控件和选项，再检查持久化结果；不要以 Radix 内部焦点快照代替用户所需的选择行为。布局回归需检查实际 scroll viewport 与裁剪后的尺寸，不以 CSS 类或延后的截图代替断言。鼠标 E2E 通过后关闭语言问题记录。

### LESSON-20261022-001：executeAsync 超时后必须停止页面内轮询

- 日期与时区：2026-10-22 UTC
- 状态：Open（修复已写入 PR #515；新 SHA 的 Windows hermetic E2E 待复验）
- 严重度：Low
- 模块：E2E / WebDriver
- PR head / ref gitlink SHA / 平台与测试环境：修复前 head `f159daf7eec8041edc3467c29af61785c95788d9`；master 同步到 `f5b2271b8ea177db285f8c97f9466896b4cc5bbf` 后的 timer 修复 head `3613059177571197e7fba2320129bfc033470bd5`；ref gitlink `ae0db596e96ba09d7662cc7533a13ffe5b581bf7`；macOS WebKit 605.1.15 与 GitHub Actions Windows Edge。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[PR #515](https://github.com/MFSGA/Chimera/pull/515)；独立复核沿 `tauri-e2e/specs/user-interface-language.e2e.ts::waitForRouteMarker` 的 timeout 分支确认问题。旧 head 的 [Windows hermetic run 39616924154](https://github.com/MFSGA/Chimera/actions/runs/39616924154) 通过，但早于该修复。
- 预期行为：稳定路由采样成功或超时时，等待函数结束后都不再执行页面 DOM 采样。
- 真实异常、复现步骤与证据：原实现每次采样都用 `window.setTimeout(sample, 100)` 安排下一次读取；`finish(false)` 只清除截止 timer 并调用 WebDriver completion callback，未保存或清除 sample timer。若在稳定路由出现前超时，已有 sample timer 会在回调完成后继续重复读取 DOM。独立复核检查了仓库锁定版本的 WebKit `execute_async_script` 包装：完成 WebDriver callback 不会取消页面上下文 timer。
- 确认的根因与排除项：页面 timer 的生命周期独立于 WebDriver async callback；轮询回调还缺少 `finished` 终止检查，因此 timeout 后会继续安排新的采样。不是主 UI 路由状态或产品运行时故障。
- 修复提交、差异映射及保留的兼容性边界：`waitForRouteMarker` 保存 deadline 与 sample 两个 timer handle；`finish` 设置完成状态并清除两者，`sample` 入口在完成后立即返回。仅修改 E2E 辅助逻辑，不改产品 API、路由标记或持久化。
- 原实现失败、新实现通过的回归测试，及测试注册位置：该辅助逻辑供 `user-interface-language.e2e.ts` setup/cleanup 使用，并在现有 hermetic suite 注册。新 SHA Windows E2E 待复验；本机单独串行运行此 spec 通过 1/1，报告数条 WebDriver 可恢复脚本超时；此前与独立复核并行运行的本机尝试因共享桌面 session 冲突，在 before hook 失败，不作为验证证据。当前没有专门强制 timeout 分支的 E2E 断言。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：`pnpm --filter @chimera/tauri-e2e typecheck` 通过；`pnpm --filter @chimera/tauri-e2e test:unit` 25/25 通过；目标 spec `pnpm --filter @chimera/tauri-e2e exec wdio run ./wdio.conf.ts --spec ./specs/user-interface-language.e2e.ts --logLevel warn` 单独串行运行通过 1/1；Prettier 与 `git diff --check` 通过。一次 `pnpm prepare:check` 在资源缓存完成后无进度，手动中断，不能算通过。修复后的 Windows E2E 尚未运行。
- 风险/回滚和清理证据（如涉及宿主状态）：仅 E2E 等待器的 timer 清理；无产品配置、宿主网络或系统状态变化。回滚为恢复路由 helper 原有的 deadline-only 清理。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：使用页面轮询的 `executeAsync` helper 必须自行跟踪并清除 deadline 和循环 sample timer，且每个异步回调应检查完成状态；不能假定 WebDriver callback 完成会结束页面内 timer。无 CI 门禁变更。

### LESSON-20261023-001：Linux ARM64 cross-build 必须使用带 GTK/GLib 的目标镜像

- 日期与时区：2026-10-23 UTC
- 状态：Verified（修复后的专用 Linux ARM64 cross-build 已通过；通用 PR CI 在同步后的新 SHA 上复验中）
- 严重度：Low
- 模块：CI / Linux cross-build
- master commit / ref gitlink SHA / 平台与测试环境：失败运行基线 `2dca108525d855d08479fa23db71d9533352e727`；ref gitlink `ae0db596e96ba09d7662cc7533a13ffe5b581bf7`；Ubuntu 26.04 aarch64 cross build。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[夜间构建失败 39545347771](https://github.com/MFSGA/Chimera/actions/runs/39545347771)，失败 Job 为 `Linux aarch64 Build / build`；修复后的[专用 Linux ARM64 构建 run 39623084868](https://github.com/MFSGA/Chimera/actions/runs/39623084868)成功。
- 预期行为：Linux ARM64 Tauri cross-build 应在目标环境中找到 Tauri 所需的 GLib/GTK 开发文件并完成编译。
- 真实异常、复现步骤与证据：`glib-sys v0.18.1` 的 build script 在 `cross` 容器内运行 `pkg-config --libs --cflags glib-2.0 'glib-2.0 >= 2.70'` 失败；容器的 `/usr/lib/aarch64-linux-gnu/pkgconfig/` 中没有 `glib-2.0.pc`。同一 job 的 Ubuntu host 仅安装 GTK/WebKit host 包，无法提供给隔离的目标容器。
- 确认的根因与排除项：仓库没有 `backend/Cross.toml`，因此 aarch64 构建落到 `cross` 默认镜像；该镜像不包含项目需要的 ARM64 GLib 开发包。不是 Rust 源码或依赖版本错误，也不是 runner host 缺少包。
- 修复提交、差异映射及保留的兼容性边界：补回 pinned ref `backend/Cross.toml` 的 aarch64 target 镜像映射，使用 `ghcr.io/libnyanpasu/builder-debian-trixie-aarch64:latest`；其他 target 仍使用 cross 默认配置。没有修改应用代码或产物发布步骤。
- 原实现失败、新实现通过的回归测试，及测试注册位置：失败证据为 run `39545347771`。修复后的专用 run `39623084868` 在 `aarch64` 目标完成 Tauri cross build，并成功生成 deb/rpm；容器中的 GLib 开发依赖因此得到实际构建验证。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：`yq -p toml '.target."aarch64-unknown-linux-gnu".image' backend/Cross.toml` 输出预期镜像；将 pinned ref 的文件与 `backend/Cross.toml` 比对，`cmp` 通过；专用 Linux ARM64 run `39623084868` 成功完成 `Tauri build and upload (cross)` 并生成 deb/rpm。本机没有 Docker，目标容器验证由该 GitHub Actions run 完成；同步后新 SHA 的通用 CI 仍待复验。
- 风险/回滚和清理证据（如涉及宿主状态）：只影响 ARM64 cross-build 的构建容器镜像选择；回滚方式为移除 `backend/Cross.toml`。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：Linux cross-build 所需的 target 系统库必须安装在 cross 容器内，host 的 `apt-get install` 不能替代；优先保持与 pinned ref 的 `backend/Cross.toml` 对齐。此修复未改变 CI 门禁或发布/tag 流程。

### LESSON-20261023-002：非夜间 cross 构建的 Tauri JSON 参数必须保留引号

- 日期与时区：2026-10-23 UTC
- 状态：Verified（专用 Linux ARM64 构建已在 nightly=false 下通过；同步后的通用 PR CI 仍待完成）
- 严重度：Low
- 模块：CI / Linux cross-build
- master commit / ref gitlink SHA / 平台与测试环境：PR #518 基线 `de251518084d5bf2a6af9e1f437538f8ce41a4f7`；ref gitlink `ae0db596e96ba09d7662cc7533a13ffe5b581bf7`；GitHub Ubuntu 26.04 aarch64。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[定向构建失败 run 39621617941](https://github.com/MFSGA/Chimera/actions/runs/39621617941)；修复后的[定向构建 run 39623084868](https://github.com/MFSGA/Chimera/actions/runs/39623084868)成功。
- 预期行为：`nightly=false` 的 Cross 构建应将 `{"bundle":{"createUpdaterArtifacts":false}}` 作为有效 JSON 传给 Tauri `--config`。
- 真实异常、复现步骤与证据：run `39621617941` 在 `Tauri build and upload (cross)` 退出，Tauri 收到 `{ bundle: { createUpdaterArtifacts: false } }` 并报错 `key must be a string`；尚未进入 Rust cross 编译。
- 确认的根因与排除项：GitHub expression 字符串里嵌套双引号和 shell 双引号，渲染后 shell 移除了 JSON key 引号；与 Cross 镜像或 Rust 依赖无关。
- 修复提交、差异映射及保留的兼容性边界：在 `.github/workflows/deps-build-linux.yaml` 将目标三元组映射和 nightly 分支移到 Bash，并以单引号传入 compact JSON；夜间命令保持原构建模式。
- 原实现失败、新实现通过的回归测试，及测试注册位置：原实现失败证据为 run `39621617941`。修复后的 run `39623084868` 以 `nightly=false`、`arch=aarch64` 成功完成 `Tauri build and upload (cross)`，确认有效 JSON 参数并实际进入 Cross 容器。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：提取该步骤并以 `NIGHTLY=false`、aarch64 输入和 `pnpm` stub 执行，确认传入目标三元组及完整 JSON 参数；四架构 × 两种 nightly 模式参数矩阵 8/8 通过；`bash -n` 和 `actionlint -ignore 'label "ubuntu-26.04" is unknown' -ignore 'SC2086' -ignore 'SC2162' .github/workflows/deps-build-linux.yaml` 通过。未忽略诊断的全量 actionlint 仍报告原有 ubuntu-26.04 runner label、两项 SC2086 和一项 SC2162，修改步骤本身无诊断。Prettier 与 `git diff --check` 通过；专用 ARM64 run `39623084868` 通过。同步后新 SHA 的通用 PR CI 仍待完成。
- 风险/回滚和清理证据（如涉及宿主状态）：只改变单次 Linux cross 构建命令参数；回滚时恢复原来的 per-architecture expression 命令并移除此记录。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：避免在 GitHub expression 字符串中嵌套复杂 shell 引号；把条件分支放进 Bash，并让 JSON 参数在 shell 中使用单引号保持原样。

### LESSON-20261023-003：隐藏的 WebKit 窗口不能验证 Legacy 连接页交互

- 日期与时区：2026-10-23 UTC
- 状态：Open（本次桌面用例在交互断言前被可见性前置检查拒绝；单击详情行为仍需在前台桌面验证）
- 严重度：Low
- 模块：E2E / macOS / Legacy Connections
- master commit / ref gitlink SHA / 平台与测试环境：`eb5001a4729e6df47090a261892aac5623982c3f`；项目记录的 ref gitlink `ae0db596e96ba09d7662cc7533a13ffe5b581bf7`，本机只读 ref checkout `4eaf13b9c5dc468fdfc38272bf76b20a681d2e54`；macOS WebKit 605.1.15 嵌入式 WebDriver。
- 关联 Issue / PR / CI / 运行日志（脱敏）：本地执行 `pnpm --filter @chimera/tauri-e2e exec wdio run ./wdio.conf.ts --spec ./specs/connections-legacy-layout.e2e.ts`；原 WDIO session `37530cf2-72fd-4d97-aed6-4b64bec55a27` 与 2026-11-14 US/Pacific 复验 session `41778e04-8c12-48f7-b474-42a7f92e8591` 均在 `beforeEach` 的页面可见性检查失败。最新 failure-time 截图：`tauri-e2e/.tmp/artifacts/startup-ready-handshake/connections-legacy-layout-before-each-failure.png`（本机 ignored artifact）。本次复验对照的固定 `ref` 为 `59724e85c34abb6995c22d101c876cc06dc16576`；原标题里的 ref SHA 只对应 2026-10-23 历史运行。
- 预期行为：页面可见且路由动画完成后，Legacy Connections 的 UI E2E 才开始断言布局和交互；隐藏 WebView 必须明确报告为可见性阻塞，不得当作产品回归或通过结果，并取得原生前台证据以区分应用问题与测试会话问题。
- 真实异常、复现步骤与证据：原 spec 日志观察到 `document.visibilityState=hidden`、`document.hasFocus()=false`、`.page-transition` 的 `opacity=0`，两个 Motion animation 的 `currentTime=0`。2026-11-14 复验在 `WindowReadyReporter` 已按固定 ref 等待应用设置 query settle 后仍得到 `visibility=hidden`、`hasFocus=false`、`.page-transition opacity=0` 与负 `currentTime`；打开的 failure-time 截图显示 Legacy 导航已渲染但内容区为空。`beforeEach` 等待连接搜索框可见超时，最终 `0` 个场景通过，连接详情操作没有执行。另一个 `smoke.e2e.ts` 的 **5/5** 只证明资源渲染、导航与双 WebView fetch，不断言原生前台可见性，因此不能抵消这次失败。
- 根因范围与排除项：已确认测试 WebView 在失败时 hidden，页面动画因此未推进；当前证据不足以区分应用没有把它带到前台，还是本地自动化会话未将 E2E 进程置于前台。不是详情弹窗断言失败，也不能据此判断单击打开详情的产品逻辑错误，或声称原生首窗已可见。
- 修复提交、差异映射及保留的兼容性边界：没有修改测试等待条件、页面透明度或 WebDriver 输入路径来绕过前置检查。现有 `connections-legacy-layout.e2e.ts` 保留可见性和动画诊断；需要前台桌面会话验证视觉及点击交互。
- 原实现失败、新实现通过的回归测试，及测试注册位置：没有新的产品回归测试结论。本次 spec 在 `beforeEach` 中止，详情单击交互未覆盖；现有 ref 浏览器测试验证的是双击，不代替 Legacy 单击验证。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：`pnpm e2e:tauri:build` 成功；旧运行及 2026-11-14 复验中的目标 WDIO spec 均失败在可见性前置条件，`0` 个场景完成。当前复验之前的 `smoke.e2e.ts` 为 **5/5**，但没有原生可见性断言。前端 typecheck、build、连接模型测试及边界检查另见本任务验证记录。
- 风险/回滚和清理证据（如涉及宿主状态）：E2E binary 使用隔离 runtime；本次只读 UI 流程未修改用户配置或宿主网络。无需产品回滚。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：docs/ref-alignment-connections.md 已记录此前相同的隐藏 WebView 症状；运行桌面 E2E 时继续保留 fail-closed 可见性检查，只有当检查通过并实际执行目标交互后才报告交互已验证。下一次复验应同时取得本次 E2E 进程对应的原生前台证据，确认问题来自产品还是测试会话。无 CI 门禁调整。

### LESSON-20261025-001：Release 预检必须有权限查看草稿

- 日期与时区：首次发现 2026-10-25 UTC；根因复核 2026-10-26 UTC
- 状态：Verified（master 全平台 CI、v0.27.1 发布构建及 updater manifest 重生成均通过）
- 严重度：Medium（会阻断全部发行构建，但不会错误发布草稿）
- 模块：CI / Release
- master CI 验证基线 / 发布源 SHA / ref gitlink SHA / 平台：`c057b479136e5fc1c655627758f23ce9efd196d9` / `82892bb62598a342628bb0c492abecb7aaa4b3e6` / `eb81fda5dbbe6382c31875fc2d5709429056c279`；GitHub Actions Ubuntu、Windows、macOS runners
- 关联 Issue / PR / CI / 运行日志（脱敏）：[初始失败 run 40313224403（tag SHA `00036e8`）](https://github.com/MFSGA/Chimera/actions/runs/40313224403)、[master CI run 40386437907](https://github.com/MFSGA/Chimera/actions/runs/40386437907)、[v0.27.1 发布 run 40371994350（tag SHA `82892bb`）](https://github.com/MFSGA/Chimera/actions/runs/40371994350)、[updater manifest 重生成 run 40407974104](https://github.com/MFSGA/Chimera/actions/runs/40407974104)。初始 12 次 404 导致发布未启动；修复后发布已成功。草稿标签在发布前从 `00036e8` 移至 `82892bb`。
- 预期行为：预检 token 能读取并确认指定 tag 对应的 Release 仍为 draft；已发布 Release、权限/API 错误和超时仍阻止构建。
- 真实异常、复现步骤与证据：Publish run 40313124461 创建 v0.27.1 草稿并派发目标构建。目标 run 40313224403 在 110 秒内连续 12 次调用 `gh release view v0.27.1` 均收到 404，随后失败。用维护者 CLI 查询同一草稿可见，说明延长等待本身不足以修复 Actions 预检。
- 确认的根因与排除项：`.github/workflows/target-release-build.yaml` 为 `release_preflight` 设置了 `contents: read`。GitHub 文档说明 draft releases 只会列给有推送权限的身份；只读 `GITHUB_TOKEN` 无法发现该 draft，API 以 404 隐藏资源。此前仅按一致性延迟解释 404 的结论不完整。故障发生在所有平台构建启动前，不是打包、签名、上传或 updater 生成导致。
- 修复提交、差异映射及保留的兼容性边界：`96e89e93` 让 `release_preflight` 能读取草稿；其他构建 job 保持各自权限。保留 helper 的有界 404 重试及“必须仍为 draft”的 fail-closed 检查。随后 `bbb009d9` 增加按精确 tag 查找 Release 的列表回退，`82892bb6` 通过认证的 Release Asset API 取草稿签名。新增 Deno 合约断言，防止预检权限回退为只读。经维护者批准，发布前将草稿 tag 从旧源提交移动到最终修复提交；发布成功后不再重标 tag。
- 原实现失败、新实现通过的回归测试，及测试注册位置：真实旧行为在 v0.27.1 run 40313224403 中失败；`scripts/src/ci/release-preflight_test.ts` 覆盖延迟可见、已发布、其他 API 错误、持续 404、无效 tag，并断言发布工作流给 preflight 授予 `contents: write`。测试通过现有 `pnpm test:release-preflight` 注册在 Ubuntu scripts CI job。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：本地 `pnpm test:release-preflight` 6/6 通过；`pnpm test:updater-manifest` 19/19 通过；`actionlint`、Prettier 和 `git diff --check` 通过。GitHub master CI `40386437907` 的 Changes、三平台 lint 与三平台 Tauri 构建全通过；发布 run `40371994350` 成功发布 v0.27.1；updater run `40407974104` 成功重生成清单。草稿可见性、签名解析和发布构建均在真实 GitHub 运行中验证。
- 风险/回滚和清理证据（如涉及宿主状态）：只扩大预检 job 的 repository contents 权限，以便读取 draft；不改变其他 job 的权限。发布前经授权移动草稿 tag；发布后不再重标 tag。回滚代码会重新引入草稿不可见或 updater 取不到签名的问题，不应回滚已发布 tag。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：workflow permission 与 Deno 合约测试共同锁定“preflight 可见 draft”；该 L3 修复由维护者授权。v0.27.1 发布运行使用已修复的 master 源码，后续 updater manifest 单独重生成并核验。

### LESSON-20261026-001：Alpha 版本必须从 rolling 发布资产解析

- 日期与时区：2026-10-26 UTC
- 状态：Verified（master 全平台 CI 与 v0.27.1 发布构建通过）
- 严重度：Medium（macOS 资源准备失败会阻断整轮 CI 与发布）
- 模块：CI / 依赖资源 / Chimera Client Alpha
- master commit / ref gitlink SHA / 平台与测试环境：基线 `96e89e9325aedea16df3ea7b26f2205367e8f5eb`；GitHub Actions macOS 26 arm64 runner
- 关联 Issue / PR / CI / 运行日志（脱敏）：[CI run 40315139018](https://github.com/MFSGA/Chimera/actions/runs/40315139018) 在 macOS `Prepare sidecar and resources` 失败；上游 [Chimera Client Alpha Release run 40311215709](https://github.com/MFSGA/Chimera_Client/actions/runs/40311215709) 已成功完成。
- 预期行为：Alpha 版本号与 `latest` rolling Release 实际提供的资产版本一致；稳定版可独立前进，不能据此构造 rolling 资产文件名。
- 真实异常、复现步骤与证据：`resolveChimeraClientAlpha()` 将 `latest` tag 的 commit `414335830e8d1ebb3a1b612a8702b83c51b40000` 与 `releases/latest` 的稳定版本 `v0.28.1` 拼成 `0.28.1-alpha+sha.4143358`，随后 macOS 解析器在 rolling `latest` URL 请求 `chimera-client-0.28.1-aarch64-apple-darwin.tar.gz` 并收到 404。上游 `latest` Alpha Release 的实际 macOS 资产仍为 `0.28.0`；稳定版 `v0.28.1` 的独立资产存在，但其 commit 为 `745094dd9baf13ba5c921d534df8cdb0fe97619a`，不能拿来冒充 Alpha commit 的构建。
- 确认的根因与排除项：Alpha manifest 从当前稳定 Release 推导 macOS 资产版本，却从 rolling `latest` tag 推导 Alpha SHA；两个发布流推进不同步，产生不存在的资产 URL。下载重试多次刷新到同一个 Alpha Release，无法修复版本来源不匹配。
- 修复提交、差异映射及保留的兼容性边界：改为查询 `releases/tags/latest` 的实际资产列表，从 versioned macOS archive 文件名解析基础版本，再与 `latest` tag commit SHA 组合 Alpha 版本。仍从 `latest` 下载 Alpha 资产，不回退到不同 commit 的稳定版二进制。
- 原实现失败、新实现通过的回归测试，及测试注册位置：`scripts/src/prepare/versions_test.ts` 覆盖资产版本解析；`chimera-client-alpha_test.ts` 通过注入 GitHub 请求断言调用 `git/ref/tags/latest` 与 `releases/tags/latest`，拒绝意外的 `/releases/latest` 请求，并确认 Alpha 版本取自 rolling 资产。两者通过现有 `pnpm test:manifest` 注册执行。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：本地 `pnpm test:manifest` 30/30、Deno 类型检查、Prettier、`actionlint` 和 `git diff --check` 通过。master CI run `40386437907` 的三平台 Tauri 构建通过，v0.27.1 发布 run `40371994350` 成功，验证修复后的 Alpha 资源解析可用于真实打包。此前 rolling URL 的 0.28.0 arm64 archive 返回 HTTP 200，错误的 0.28.1 URL 返回 HTTP 404。
- 风险/回滚和清理证据（如涉及宿主状态）：只调整 Alpha 版本元数据的来源；若 rolling Release 没有可解析的 versioned macOS archive，解析明确失败，不下载错误版本。回滚为恢复稳定版版本推导，但会重新引入该 404。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：保持版本字符串与实际 rolling 资产联动，并用资产清单回归测试覆盖稳定版和 Alpha 资产异步发布；本次 L2 sidecar 修复由维护者在当前“发布并修复至成功”任务中授权。

### LESSON-20261026-002：Alpha 更新器必须从 Alpha 版本生成资产名

- 日期与时区：2026-10-26 UTC
- 状态：Open（Rust 回归测试已添加；新 SHA 的远程 CI、E2E 与发布构建待验证）
- 严重度：Medium（Alpha 更新请求错误资产名时会返回 404）
- 模块：应用更新器 / Chimera Client Alpha
- master commit / ref gitlink SHA / 平台与测试环境：发现基线 `a8ebde3d2f29abdc8f9bfed5097e4cbda56b9429`；ref `4eaf13b9c5dc468fdfc38272bf76b20a681d2e54`；GitHub Linux、Windows、macOS 及 Windows WebView runner。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[master CI 40322409759](https://github.com/MFSGA/Chimera/actions/runs/40322409759) 与[最终 SHA E2E 40326080750](https://github.com/MFSGA/Chimera/actions/runs/40326080750)在代码修复前通过；Client rolling tag 当前为 `2c354de1e626310de937a32bdfb8297ca548f634`。
- 预期行为：更新 Alpha 内核时，资产文件名版本应从 `latest.chimera_client_alpha` 解析；稳定版与 Alpha 可独立前进，下载渠道继续使用 rolling `latest`。
- 真实异常、复现步骤与证据：版本清单记录稳定版 `v0.27.3`、Alpha `0.28.0-alpha+sha.2c354de`，实际 rolling 资产为 `chimera-client-0.28.0-{aarch64,x86_64}-apple-darwin.tar.gz`。更新器却用稳定版字段生成 `chimera-client-0.27.3-...`，因此无法取得当前 Alpha 资产。
- 确认的根因与排除项：Alpha 分支在 `ManifestVersion::get_matches` 复用了稳定 Client 版本；既有测试给稳定版与 Alpha 设置相同基础版本 `0.26.3`，未覆盖两条版本线分叉。ref 没有 Chimera Client Alpha 扩展；其 `MeowAlpha` 路径会从 Alpha 字段自身验证并构造资产名。
- 修复提交、差异映射及保留的兼容性边界：改为验证 Alpha 版本格式并从中提取 `0.28.0`；不合法的非空 Alpha 版本不生成下载项。旧版 manifest 缺少 Alpha 字段时保留稳定版本回退，下载 URL 和 `CoreTypeMeta::ChimeraClientAlpha` 不变。
- 原实现失败、新实现通过的回归测试，及测试注册位置：`backend/tauri/src/core/updater/mod.rs` 新增分叉版本、旧清单回退及坏版本测试，随 `pnpm test:backend` 运行；manifest resolver fixture 更新到当前 rolling tag SHA，随 `pnpm test:manifest` 运行。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：`pnpm test:manifest` 30/30、`pnpm test:release-preflight` 6/6、`pnpm test:updater-manifest` 10/10、目标包 `cargo fmt --check`、Prettier 和 `git diff --check` 通过。第一次 `pnpm lint:clippy` 暴露测试模块未导入新增辅助函数，已补上导入；本机 Rust updater 测试重编 AWS-LC 时空间降至 118 MiB，未到达断言；随后清理生成的 `backend/target`（3.3 GiB）。真实 `pnpm prepare:check` 识别出 `0.28.0-alpha+sha.2c354de`，但归档下载多次重试，因空间压力中断。新 SHA 远程 CI、E2E 和发布构建待运行。
- 风险/回滚和清理证据（如涉及宿主状态）：只改变 Alpha 资产文件名的版本来源；不改用户配置或更新协议。回滚方式为恢复稳定版字段映射。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：用稳定版 `0.27.3` 与 Alpha `0.28.0` 的明确分叉锁定资产版本来源；维持与 ref 的 Alpha 元信息解析模式一致，同时保留旧 manifest 的窄回退。

### LESSON-20261026-003：Updater manifest 必须使用已发布 tag 的稳定资产 URL

- 日期与时区：2026-10-26 UTC
- 状态：Verified（v0.27.1 manifest 已重生成；版本、签名、稳定 URL 和下载均核验通过）
- 严重度：Medium（更新器会请求不存在的临时草稿资产 URL，导致升级下载失败）
- 模块：Updater / Release
- master commit / ref gitlink SHA / 平台与测试环境：修复提交 `d0029954bc2ced5cb40d039072619143101ecb80`；验证 master `c057b479136e5fc1c655627758f23ce9efd196d9`；ref `eb81fda5dbbe6382c31875fc2d5709429056c279`。
- 关联 Issue / PR / CI / 运行日志（脱敏）：[首次发布 run 40371994350](https://github.com/MFSGA/Chimera/actions/runs/40371994350)、[修复后 master CI run 40386437907](https://github.com/MFSGA/Chimera/actions/runs/40386437907)、[updater manifest 生成 run 40407974104](https://github.com/MFSGA/Chimera/actions/runs/40407974104)。
- 预期行为：发布草稿时更新清单可以读取签名；发布后每个更新 URL 均指向 `/releases/download/<tag>/<asset>`，可从公开发行页下载。
- 真实异常、复现步骤与证据：首次发布后检查 updater Release 中的 `update.json`，发现下载路径为临时 `/releases/download/untagged-.../`，对应请求返回 404；同一资产的正式 `v0.27.1` tag URL 返回 200。
- 确认的根因与排除项：草稿 Release 的 `browser_download_url` 使用临时 `untagged-*` 路径；将该值直接写入 updater manifest，发布后路径不会自动改成正式 tag URL。不是应用打包或签名生成失败。
- 修复提交、差异映射及保留的兼容性边界：`d0029954` 根据 repo、tag 和 asset name 构建正式下载 URL，并用 updater manifest 单测锁定 URL 生成；签名仍通过 Release Asset API 读取。v0.27.1 已发布后，仅重生成 updater Release 的 manifest；未再次移动已发布 tag 或重新构建发布。
- 原实现失败、新实现通过的回归测试，及测试注册位置：`scripts/updater-manifest.test.ts` 覆盖稳定 tag URL 与资产映射，并由 `pnpm test:updater-manifest` 运行。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：本地 updater 测试 19/19、oxlint、Prettier 与 `git diff --check` 通过；master CI run `40386437907` 的三平台 lint/build 全通过；updater run `40407974104` 成功。重新下载的 `update.json` 版本为 `v0.27.1`，所有平台条目均有非空签名，URL 均使用正式 tag 路径；5 个唯一下载 URL 的最终 HTTP 状态均为 200。
- 风险/回滚和清理证据（如涉及宿主状态）：此修复只更新 updater Release 的 manifest 资产，不修改已发布版本 tag、应用数据或已发布二进制；若再次使用草稿 `browser_download_url`，相同错误会复现。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：在 `updater-manifest.test.ts` 中覆盖 canonical URL 生成，并在 manifest 发布后检查版本、签名与资产可达性；本条记录已获维护者批准。

### LESSON-20261026-004：Tauri setup 中的任务必须使用已运行的异步 runtime

- 日期与时区：2026-10-26 UTC
- 状态：Mitigated（历史启动回归通过；当前集成 SHA 的 CI/E2E 待验证）
- 严重度：Medium（启动阶段 panic 会阻止应用窗口就绪）
- 模块：Rust / Storage event bridge / Tauri setup
- master commit / ref gitlink SHA / 平台与测试环境：修复前基线 `c057b479136e5fc1c655627758f23ce9efd196d9`；ref `eb81fda5dbbe6382c31875fc2d5709429056c279`；macOS WebKit 605.1.15。
- 关联 Issue / PR / CI / 运行日志（脱敏）：本地首次 `storage-event-resync.e2e.ts` 启动日志在 `backend/tauri/src/core/storage.rs` 的 storage listener 注册处记录 `there is no reactor running`；修复后重建当前 E2E binary，macOS WebKit 定向桌面用例 session `ad0aa229-19df-4cdb-a6fa-ffacde62350d` 通过。
- 预期行为：启动时将 storage event forwarder 注册到 Tauri 管理的 Tokio runtime，受 app shutdown token 取消并纳入 `TaskTracker` 生命周期；不能因 setup 所在线程没有 runtime 而 panic。
- 真实异常、复现步骤与证据：从 Tauri setup 主线程调用 `TaskTracker::spawn` 会在 Tokio 尝试创建任务时 panic；E2E 应用在页面断言开始前退出，因此这不是存储 UI 断言失败。
- 确认的根因与排除项：`TaskTracker::spawn` 依赖当前线程已进入 Tokio runtime，而 Tauri setup 回调没有该 runtime context。根因由启动 panic 定位；storage IPC、数据库打开和前端页面不是触发点。
- 修复提交、差异映射及保留的兼容性边界：对齐 ref `backend/tauri/src/setup.rs` 中受 shutdown/TaskTracker 管理的事件桥接生命周期，在 Chimera `resolve_setup` 取 `tauri::async_runtime::handle()` 并以 `tasks.spawn_on(..., runtime_handle.inner())` 显式指定运行时；继续使用 Chimera 的 `AppShutdown` child token，保留 typed storage event 与 legacy `storage_value_changed` / `storage_resync_required` 事件。
- 原实现失败、新实现通过的回归测试，及测试注册位置：Rust `core::storage::tests` 覆盖 event lag、恢复转发、提交/通知顺序、revision 和 fallback；`tauri-e2e/specs/storage-event-resync.e2e.ts` 在 `runtime` suite 验证真实桌面启动、legacy UI CSS 更新、缓存与 revisioned IPC snapshot。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：当前分支 Rust storage 定向测试 7/7；macOS WebKit 定向 E2E 1/1。完整跨平台 CI/E2E 尚未运行；Dashboard 单独用例在测试体开始前遇到已记录的路由动画 `currentTime=0` 超时（见 LESSON-20261020-002），不能算本功能失败，也不能算其主界面覆盖通过。
- 风险/回滚和清理证据（如涉及宿主状态）：仅改变 storage event forwarder 的任务调度入口，不触碰系统网络、用户配置或持久化格式；回滚需恢复使用 Tokio 线程本地 `spawn` 的实现，但会重现 setup panic。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：在非 Tokio setup/hook 回调中创建异步任务时，必须显式取得并传入所属 runtime handle；启动阶段回归应至少实际启动当前 E2E binary。

### LESSON-20261026-005：KV 迁移失败必须阻止默认值覆盖持久化数据

- 日期与时区：2026-10-26 UTC
- 状态：Mitigated（当前工作树定向回归、类型检查和静态检查通过；集成 SHA 的 CI/E2E 待验证）
- 严重度：Medium（旧版本无法读取新格式时，用户编辑可能覆盖持久化配置）
- 模块：Frontend / shared KV storage / Dashboard widget configuration
- master commit / ref gitlink SHA / 平台与测试环境：master 基线 `c057b479136e5fc1c655627758f23ce9efd196d9`；PR #532 原提交 `a12988c9c5039bb2343d46fa8e94d6d903a5afb8`；ref `eb81fda5dbbe6382c31875fc2d5709429056c279`；本地 Node 24 / macOS。
- 关联 Issue / PR / CI / 运行日志（脱敏）：PR #532（`https://github.com/MFSGA/Chimera/pull/532`）；独立审查定位原提交的 P2；原提交 CI `40396415742`、E2E `40396415794` 不作为修复 SHA 的验证证据。
- 预期行为：若 JSON 解析或迁移器拒绝已存值，hook 应显示读取错误并拒绝写入；排队期间如存储 revision 已变化，后端必须拒绝旧 revision 的写入，避免覆盖未知数据。
- 真实异常、复现步骤与证据：独立审查沿 `dashboard-widget-configs` 路径确认：存储值为合法 JSON 且版本为 2 时，v1 的 `normalizeWidgetConfigStorage` 抛错；原 hook 把异常静默变成默认值，provider 只验证 JSON 语法并报告读取成功，Dashboard 保存门禁因此放行 v1 写入。审查还确认 pending draft 会遮住新 revision、CAS 冲突后残留失败 draft 会影响后续编辑；最后补充复现“本窗口 W1 已提交、外窗随后提交更新值、外窗事件先于 W1 确认到达、排队的 W2 因此基于旧草稿覆盖新值”的竞态。以上由代码路径和延迟 IPC/外部事件回归用例证实，未用真实桌面持久化数据复现。
- 确认的根因与排除项：新 hook 的 `decode` 同时捕获 JSON 解析和迁移异常并返回默认值；KV provider 不持有调用方迁移器，且排队 API 原先不在实际发 IPC 时复核状态。根因不是 Dashboard 控件或 ref 的持久化实现。
- 修复提交、差异映射及保留的兼容性边界：在 Chimera `useKvStorage` 中保留 decode/migration 错误并拒绝写入；队列启动时重新校验最新已提交值；新增 expected-revision 条件写 IPC，由 `StorageInner` 在同一 revision 锁内执行比较并提交。未改变数据格式或默认迁移策略；旧的 service/Jotai 调用以无条件参数保留既有接口行为。
- 原实现失败、新实现通过的回归测试，及测试注册位置：`frontend/interface/tests/kv-storage-state.test.ts` 覆盖未知版本迁移错误和写入守门；`kv-storage-provider.test.ts` 覆盖延迟写确认期间的新未知版本事件、条件写 revision 推进、事件先到后的 draft 清理、冲突取消已排队旧写、外窗更新先于较早本地写确认时取消旧队列写、本地写回声不误取消后续写，以及监听注册失败后重试、就绪前不启动读取；`backend/tauri/src/core/storage.rs` 覆盖 stale expected revision 不落盘、不发布事件以及当前 revision 成功提交；`backend/tauri/src/ipc.rs` 锁定前端冲突识别所依赖的 IPC marker。前端测试通过 `pnpm --filter chimera-ui test:dashboard-widget-config` 注册。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：`pnpm --filter chimera-ui test:dashboard-widget-config` 23/23；`pnpm typecheck`、`pnpm lint:frontend-boundaries`、`cargo test --locked --manifest-path backend/Cargo.toml -p chimera --lib core::storage::tests` 9/9、`ipc::tests` 16/16、生成 bindings freshness 1/1、目标 Rust 格式检查、改动文件 Prettier/Oxlint 和 `git diff --check` 通过。当前集成 SHA 的 GitHub CI、桌面 E2E 尚未运行；Node 状态/IPC 存储测试不证明真实 Dashboard UI 展示或用户交互。
- 风险/回滚和清理证据（如涉及宿主状态）：conditional write 只拒绝基于过期全局 revision 的 KV 写入；写入冲突后触发读取以恢复权威状态。旧调用以 `null` 继续使用原无条件写语义。回滚时须同时撤回 IPC 参数、后端比较、前端 revision guard 与测试。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：所有 revision-aware KV 写入都须携带读取时观察到的 revision；未知版本必须 fail closed。维护者已授权记录确认的回归；此条不调整 CI 或治理门禁。

### LESSON-20261026-006：KV 命名空间迁移必须保留 legacy 事件与删除语义

- 日期与时区：2026-10-26 UTC
- 状态：Mitigated（两处兼容回归已修并通过本机定向测试；集成 SHA 的 CI/E2E 待验证）
- 严重度：Medium（legacy UI 跨窗口状态不更新；删除或清空后旧配置会再次读出）
- 模块：Backend / shared KV storage / legacy UI adapter
- master commit / ref gitlink SHA / 平台与测试环境：master 基线 `d79e6818f8fb0c8f5a8ed956b6e8c16579404002`；PR #532 原 head `278a5dae307ff69ffb887571ca8a35af8d76d73c`；ref `03ab6e5824cb44e527bde7cca28b699e8bf3a766`；macOS、Node 24。
- 关联 Issue / PR / CI / 运行日志（脱敏）：PR [#532](https://github.com/MFSGA/Chimera/pull/532)；独立审查指出 legacy event 的 `web:` 前缀与 Jotai 订阅键不一致，且未限定的 fallback key 在 remove/clear 后仍会重新读出。
- 触发条件及最小复现：窗口 A 对 `connections_table_columns` 写入 `web:connections_table_columns` 后，窗口 B 的 legacy 订阅按原始 key 查找而收不到更新；旧版写入的原始键在 namespaced key 被删除后被 `get_storage_item` fallback 再次返回。
- 确认根因及分类：本地兼容适配缺陷。后端 tuple event 原样发送存储键，旧 Jotai listener 以不带 `web:` 的 key 建立 subscriber；读路径支持旧 raw key，但 remove/clear 只删除 namespaced 值。
- 修复提交、差异映射及保留的兼容性边界：legacy UI adapter 在派发前把 `web:` 事件键还原为原始逻辑键；后端只对历史 frontend key allowlist 读取 fallback，并原子删除 namespaced 与对应旧键。调试列表可显示旧版 frontend 值；clear 只清 namespaced 与已知旧 frontend 键，其他内部键保持不动。
- 原实现失败、新实现通过的回归测试，及测试注册位置：`frontend/chimera/tests/legacy-storage-events.test.ts` 验证旧订阅收到 namespaced event，加入现有 CI 执行的 `test:dashboard-widget-config`；`backend/tauri/src/ipc.rs` 覆盖旧 key allowlist、列表优先级、remove/clear 与 internal key 保留；`backend/tauri/src/core/storage.rs` 覆盖 fallback 原子删除及 revision event。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：`pnpm --filter chimera-ui test:dashboard-widget-config` 23/23；`pnpm typecheck`（含 Chimera 与 E2E TypeScript）、`pnpm lint:frontend-boundaries`、Rust storage tests 9/9、`ipc::tests` 16/16、目标 Rust 格式检查、改动文件 Prettier/Oxlint 与 `git diff --check` 通过。集成 SHA 的多平台 CI 与 Desktop E2E 尚待结果。
- 风险/回滚和清理证据（如涉及宿主状态）：限于持久化 KV 和 legacy UI 事件边界；fallback 只匹配已知旧前端键，避免触碰未命名空间的内部键。回滚此修复会重新引入旧配置复活和 legacy UI 事件断连。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：改动持久化键前同时检查读取、写入、事件订阅、单项删除、调试枚举与全量清理；任何兼容 fallback 都须配对删除测试并明确允许的旧键集合。

### LESSON-20261026-008：修改导出 IPC 文档后要重新生成绑定

- 日期与时区：2026-10-26 UTC
- 状态：Mitigated（生成器和 freshness 测试通过；集成 SHA 的 CI/E2E 待验证）
- 严重度：Low
- 模块：Rust / IPC / Specta bindings
- master commit / ref gitlink SHA / 平台与测试环境：PR #532 原 head `944b24f21751c664bf50e645bbf754c8ca2909c3`；ref 分支 gitlink `03ab6e5824cb44e527bde7cca28b699e8bf3a766`；macOS，Rust target 在外接构建盘。
- 关联 Issue / PR / CI / 运行日志（脱敏）：PR [#532](https://github.com/MFSGA/Chimera/pull/532)；[失败 CI run 40422919747](https://github.com/MFSGA/Chimera/actions/runs/40422919747)；同一原 SHA 的 Desktop E2E run 40422919746 通过。
- 预期行为：任何 Rust IPC command 的 `specta` 导出文档或类型变化，都应与检入的 `frontend/interface/src/ipc/bindings.ts` 一致。
- 真实异常、复现步骤与证据：原 SHA 的全平台 backend workspace test 均在 `specta_export::tests::typescript_bindings_are_fresh` 失败，提示运行被忽略的 `update_typescript_bindings` 测试；生成结果显示只有 `get_all_storage_items` 与 `clear_storage` 的 Rust 文档注释还保持旧描述。
- 确认的根因与排除项：PR 更新了 IPC 命令文档，但没有更新 Specta 生成的 bindings 文件。此失败不是 KV 逻辑或目标平台特定问题。
- 修复提交、差异映射及保留的兼容性边界：在 PR #532 运行既有 ignored generator 更新 `bindings.ts` 中两条导出命令文档；不改 Rust 命令合同或运行行为。
- 原实现失败、新实现通过的回归测试，及测试注册位置：`specta_export::tests::typescript_bindings_are_fresh` 在 backend workspace `cargo test` 中执行，检查生成后 bindings 与检入文件逐字一致。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：`cargo test --locked --manifest-path backend/Cargo.toml -p chimera --lib specta_export::tests::update_typescript_bindings -- --ignored` 1/1、对应 `typescript_bindings_are_fresh` 1/1、bindings Prettier 与 `git diff --check` 通过。当前集成 SHA 的跨平台 CI 仍待结果。
- 风险/回滚和清理证据（如涉及宿主状态）：只改变生成绑定中的 IPC 文档注释；不会触及用户配置、存储数据或运行时协议。可通过重新运行生成器复原。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：修改带 `#[specta::specta]` 的 IPC 时，应运行生成器并执行 freshness 测试；CI 已有该检查，无需新增工作流。

### LESSON-20261026-007：Dashboard resize E2E 必须在清理前保留原始失败证据

- 日期与时区：2026-10-26 UTC
- 状态：Mitigated（已确认并修复对象字段顺序导致的测试误报；Dashboard resize 产品行为和新 SHA Windows E2E 仍待复验）
- 严重度：Low
- 模块：E2E / Dashboard
- master commit / ref gitlink SHA / 平台与测试环境：失败 SHA `1754d3a066e45c892f9fed59fb01230a23012ef5`；ref `03ab6e5824cb44e527bde7cca28b699e8bf3a766`；GitHub Windows runner / Edge 155
- 关联 Issue / PR / CI / 运行日志（脱敏）：PR [#534](https://github.com/MFSGA/Chimera/pull/534)，[失败 E2E run 40417623645](https://github.com/MFSGA/Chimera/actions/runs/40417623645)
- 预期行为：Dashboard resize 用例失败时，在清理恢复窗口和存储前保存失败阶段、期望与实际 UI/持久化摘要、原始错误、平台/驱动和构建身份；清理单独失败时也在继续清理前留证，并把所有清理错误写进最终元数据。
- 真实异常、复现步骤与证据：`40417623645` 中 Dashboard 的 `settles responsive layout changes without persisting a resize projection` 失败，但只报告通用 `AggregateError`，未记录 primary/cleanup 的具体错误；原失败截图由 `afterTest` 在 `finally` 已恢复窗口、存储和路由后采集。后续 [run 40423163291](https://github.com/MFSGA/Chimera/actions/runs/40423163291) 保留了 primary 错误：Wide Dashboard widgets 等待超时，但最后读取的 ID 与两个 shortcut 状态都等于期望值，仅对象字段次序不同。
- 确认的根因与排除项：`waitForWidgets` 用 `JSON.stringify(actual) === JSON.stringify(expected)` 判断对象相等；Windows WebDriver 返回对象键顺序为 `hasCoreShortcuts`、`hasProxyShortcuts`、`sparklineIds`，而期望对象以 `sparklineIds` 开始，因此相同字段值仍被判失败。这是测试断言错误，不是 Dashboard 产品 resize 回归。初始通用 AggregateError 还揭示第二个已确认的诊断缺陷：没有在清理前采集现场，也未在消息中打印嵌套错误。
- 修复提交、差异映射及保留的兼容性边界：PR #534 的本地待推送改动以 `isDeepStrictEqual` 结构化比较 widget 观察结果；失败时在清理前采集截图、页面源码、路由/视口/目标 widget 几何、脱敏存储摘要，以及布局稳定期间的前端错误事件；响应式测试主体、证据采集和清理请求都临时使用 5 秒 WDIO transport timeout 并禁用重试，显式状态等待仍保留独立期限，且不保证服务端已开始的命令会被取消；前端错误先复制到 Node 侧再清理监听器，最终 JSON 保存每步清理结果、完整清理错误、源提交和实际 E2E 二进制 SHA-256。未改变 Dashboard 产品行为。
- 原实现失败、新实现通过的回归测试，及测试注册位置：原行为由上述 Windows hermetic run 复现。新诊断路径尚无真实失败样本验证；代码仍使用同一个已注册 Dashboard spec，待新 SHA Windows hermetic run 核实原断言结果和诊断文件。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：当前本地 `pnpm --filter @chimera/tauri-e2e typecheck`、针对 spec 的 Oxlint、Prettier 与 `git diff --check` 通过；尚未运行新 SHA 桌面用例，不能声称 resize 功能或失败捕获已通过 E2E 验证。
- 风险/回滚和清理证据（如涉及宿主状态）：只读 UI 证据来自隔离 E2E runtime；存储仅记录布局类型和坐标，不保存原始持久化值。失败时仍会尝试恢复原存储、窗口与 Dashboard 路由。回滚为恢复原序列化字符串比较、`finally` 清理和错误聚合路径；会重新引入跨驱动的错误断言和失败现场丢失。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：新 SHA 的失败产物需要确认唯一 run/spec/test/attempt 路径、预清理截图/页面源码、目标状态、存储摘要和完整清理错误均已上传。无治理或 CI 门禁调整。

### LESSON-20261027-001：Dashboard resize E2E 必须把窗口缩到目标网格尺寸

- 日期与时区：2026-10-27 UTC
- 状态：Open（用例已修正；新 SHA 的 Windows 桌面复验待完成）
- 严重度：Low
- 模块：E2E / Dashboard
- master commit / ref gitlink SHA / 平台与测试环境：失败 head `77f00cd61b1f9f6074eb00da971d47f33efbb653`；ref `9f72efe292975b13b5d9018a9f5641ffbb071c27`；GitHub Windows runner / Edge 155
- 关联 Issue / PR / CI / 运行日志（脱敏）：PR [#534](https://github.com/MFSGA/Chimera/pull/534)，[Windows E2E run 40442050131](https://github.com/MFSGA/Chimera/actions/runs/40442050131)
- 预期行为：响应式用例根据真实窗口尺寸触发 `DndGrid` 网格尺寸变化，并选择与窄布局对应的保存预设。
- 真实异常、复现步骤与证据：测试请求窗口宽度 680px 后，Windows WebView 实际 viewport 是 664px；grid 容器宽度为 632px，当前 `minCellSize=64`、`gap=16`，因而实际为 8 列。用例只断言 viewport `<800`，就开始等待单项 `4x5` fixture；页面正确继续显示 `8x6` 中的宽布局 widgets。失败元数据和截图均来自 run `40442050131`。
- 确认的根因与排除项：测试将通用的 `<800` viewport 判断误当成 4 列网格条件；按与 ref 相同的公式 `floor((width + gap) / (minCellSize + gap))`，632px 容器明确得到 8 列。这次失败不是 Dashboard 产品布局逻辑偏离 ref 的证据。Chimera 与 ref 的首次主窗口尺寸也相同，均为 800×636，最小尺寸 400×600；保存的窗口几何可以覆盖首次启动默认值。
- 修复提交、差异映射及保留的兼容性边界：把 Dashboard 测试目标宽度改为 400px，并要求真实 `window.innerWidth <= 400` 且 DndGrid 容器宽度位于 304–384px 半开区间后再断言窄布局；该区间证明 64px 网格单元与 16px 间距可容纳四列，避免 4x5 fixture 在更窄网格中仍作为“最近布局”被选中。失败证据新增 DndGrid 容器边界。生产窗口默认值与布局算法保持不变。
- 原实现失败、新实现通过的回归测试，及测试注册位置：同一 `dashboard-main-layout.e2e.ts` 用例注册在 Windows `hermetic` suite；新 head 的 Windows 复验待执行。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：失败 head 的 Windows hermetic run 中 52/53 specs 通过，Dashboard resize 用例因尺寸条件失败；本条针对修正后的新 head 验证尚未运行。本地提交钩子将执行 E2E 类型检查、Oxlint 和 Prettier，不能替代真实桌面复验。
- 风险/回滚和清理证据（如涉及宿主状态）：仅调整隔离 E2E 用例的窗口尺寸断言和失败元数据，不改变应用窗口尺寸、用户设置或网格业务逻辑；回滚为恢复 680px 请求和 `<800` 判断，但会重新引入无效窄布局断言。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：后续布局用例以实际 viewport 和目标网格容器尺寸作为条件，不把通用响应式断点等同于 `DndGrid` 列数；本条新增 Windows E2E 复验后再更新状态。

### LESSON-20261029-001：存储读取必须等跨窗口事件监听成功

- 日期与时区：2026-10-29 UTC
- 状态：Mitigated（监听注册失败恢复用例通过；集成提交的 CI 与桌面 E2E 待运行）
- 严重度：Medium（初始化缺少事件监听时，窗口间更新可能长期不反映在当前 UI）
- 模块：Shared KV storage / frontend provider / IPC
- master commit / ref gitlink SHA / 平台与测试环境：master 基线 `adef2f7eaa63bc19071f126c61217bd01d0acd12`；ref `8e1084e4e7c50531a5d16ca9a6c9dd2bb2f0f8e8`；macOS Apple Silicon、Node 24。
- 关联 Issue / PR / CI / 运行日志（脱敏）：PR [#532](https://github.com/MFSGA/Chimera/pull/532) 的 stale-head 供参考；新集成提交尚未推送，远端 CI/E2E 无可用结论。
- 预期行为：窗口首次读取 KV 之前，value-changed 与 resync 监听器都应注册成功；暂时注册失败时应恢复监听，并在恢复后读取存储的最新值。
- 真实异常、复现步骤与证据：ref `frontend/query/src/provider/kv-storage-provider.tsx::connect` 对两个注册 Promise 使用 `Promise.allSettled`，即使其中一个拒绝仍调用 `markReady`，且没有再次注册。新回归用例注入首次 value-changed 注册失败，并在监听中断期间更新后端值；旧逻辑会在监听缺失时启动读取且永远不重试，错误路径由测试断言捕获。Chimera 初版重试在监听恢复时又启动重复读取，导致前端套件 23 项中 3 项因旧 `refresh` Promise 被新读取替代而失败；修正后用例重新执行 23/23 通过。
- 确认的根因与排除项：这是 ref provider 的事件注册错误恢复缺口，不是 redb 数据丢失。初始 reads 已等待 readiness，因此首次注册恢复后不需要再触发一次重复 resync；注册后的正常 resync event 仍会重读已用 keys。
- 修复提交、差异映射及保留的兼容性边界：Chimera 保留 ref 的 `KvStorageProvider`/store/readiness 分层；对缺失监听器单独指数退避重试，最大间隔 30 秒，只有两类监听均注册后才释放首次读取。对监听注册失败采用 fail-closed 行为；ref 增加等价恢复后复核是否可删除 Chimera 专属重试。
- 原实现失败、新实现通过的回归测试，及测试注册位置：`frontend/interface/tests/kv-storage-provider.test.ts::listener registration retries before authoritative reads resume` 验证首次注册失败时后端读取数为零、后端值在恢复期间发生改变、监听恢复后首次读取返回最新值，并断言两类事件监听已存在。该用例随 `pnpm --filter chimera-ui test:dashboard-widget-config` 注册。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：`pnpm --filter chimera-ui test:dashboard-widget-config` 23/23；包括错误注入用例。本地 Node 测试不证明 Windows/macOS WebView 的实际跨窗口事件传输；新提交的 CI 与 runtime Desktop E2E 待运行。
- 风险/回滚和清理证据（如涉及宿主状态）：只影响窗口内监听恢复和首次读取时序，不更改 redb 格式、键、用户配置或系统网络。回滚会恢复 ref 当前无重试的行为，并重新允许监听失败后读取开启。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：改动 ref provider 事件注册时，必须保留“注册拒绝后不读取、恢复后读取最新值”测试；未修改 L3 治理或工作流。

### LESSON-20261029-002：E2E 存储辅助函数须跟进 IPC 返回类型

- 日期与时区：2026-10-29 UTC
- 状态：Mitigated（测试辅助函数已改为读取 revisioned snapshot；PR 新 SHA 的 Windows E2E 待复验）
- 严重度：Low（桌面回归测试失败，未发现产品存储行为错误）
- 模块：E2E / Dashboard / KV storage IPC
- master commit / ref gitlink SHA / 平台与测试环境：PR #548 失败 SHA `84eb3f0d3e5b86169465a61462718844f78cc4ba`；ref `8e1084e4e7c50531a5d16ca9a6c9dd2bb2f0f8e8`；GitHub Windows / Edge 155。
- 关联 Issue / PR / CI / 运行日志（脱敏）：PR [#548](https://github.com/MFSGA/Chimera/pull/548)；[Windows Tauri E2E run 40864250817](https://github.com/MFSGA/Chimera/actions/runs/40864250817)。Hermetic suite 56 个 spec 中 55 通过，Dashboard resize spec 失败。
- 预期行为：Dashboard E2E 对 `get_storage_item` 只读快照的 `.value`，并将原字符串恢复；fixture 写入显式使用无条件 `expectedRevision: null`。诊断与清理路径也必须使用同一 IPC 合同。
- 真实异常、复现步骤与证据：Windows E2E 的 `summarizeDashboardStorage` 将 `{ value, revision }` 对象传给 `Buffer.byteLength`，触发 `ERR_INVALID_ARG_TYPE`；随后清理将对象当字符串传给 `set_storage_item`，Tauri 拒绝 `value` 的 map 类型。失败在 Dashboard 响应式布局断言期间进入证据/恢复代码，未显示持久化业务逻辑失败。
- 确认的根因与排除项：新增 revisioned IPC 后，`tauri-e2e/specs/dashboard-main-layout.e2e.ts` 的主要读路径之外仍保留旧 `string | null` 假设；证据采集、断言与清理都调用同一个已变更的 command。根因是 E2E 调用点未随接口迁移，不是存储事件、布局或 CAS 实现错误。
- 修复提交、差异映射及保留的兼容性边界：所有 Dashboard layout E2E 读取现将 `StorageItem<String>` 解包为 `.value`；fixture 初始化与恢复明确传 `expectedRevision: null`，保留此测试的强制准备/清理语义。生产合同保持 revision-aware。
- 原实现失败、新实现通过的回归测试，及测试注册位置：失败由 run `40864250817` 的 Dashboard resize 用例及清理日志复现。修复后同一 spec 注册于 Windows PR `hermetic` suite；新 SHA 桌面复验尚待运行。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：修复后 E2E TypeScript typecheck、针对 spec 的 Prettier 与 `git diff --check` 通过；本机重建 E2E binary 成功，但 macOS WebKit 在 before hook 的主路由动画停在 `currentTime=0`，未进入该 spec 断言（同类已知环境问题见 LESSON-20261023-003），不作为修复通过证据。Windows 新 SHA 的 CI/E2E 待复验。
- 风险/回滚和清理证据（如涉及宿主状态）：只改变测试读值解包、fixture 参数及诊断/清理代码；不写入真实用户目录或主机网络。失败运行的初始 E2E runtime 为隔离目录，清理错误已记录。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：变更 IPC 返回值结构时，搜索所有 E2E 调用点，包括失败证据、断言和 `finally` 清理；用实际结构化绑定类型，不能只更新主要测试路径。未修改 CI 门禁。

### LESSON-20261029-003：依赖冷却窗口内的版本必须用新鲜安装验证

- 日期与时区：2026-10-29 UTC
- 状态：Verified（候选依赖已调整；PR #550 精确合并 SHA 的 CI 与 Desktop E2E 通过）
- 严重度：Low（依赖更新在安装阶段被拒绝；未发现运行时产品回归）
- 模块：CI / dependency updates / pnpm
- master commit / ref gitlink SHA / 平台与测试环境：失败候选 `c6c8afde1d358c65217333bd96ffa8c4dd8a618d`；合并 SHA `5da98853bb06f6c730ae765c6ca03fa31afb747e`；ref `2fadf212f161417dcdf2f37d81a305a37ff918a4`；macOS、Ubuntu、Windows CI 与本机 macOS。
- 关联 Issue / PR / CI / 运行日志（脱敏）：PR [#550](https://github.com/MFSGA/Chimera/pull/550)；[失败 CI run 40890916088](https://github.com/MFSGA/Chimera/actions/runs/40890916088)；[失败 Desktop run 40890916064](https://github.com/MFSGA/Chimera/actions/runs/40890916064)；[修复后 CI run 40895270778](https://github.com/MFSGA/Chimera/actions/runs/40895270778)；[修复后 Desktop run 40895271111](https://github.com/MFSGA/Chimera/actions/runs/40895271111)。
- 预期行为：依赖更新必须服从 pnpm 的 24 小时 minimum-release-age 检查。未达到冷却时间的版本应保持在上一个符合策略的版本，不能为了对齐上游而添加临时例外。
- 真实异常、复现步骤与证据：首次候选使用 `@tanstack/react-virtual@3.14.24` 和 `@tanstack/virtual-core@3.19.9`；CI 安装步骤报告 `ERR_PNPM_MINIMUM_RELEASE_AGE_VIOLATION`，记录的发布时间分别为 2026-10-29 10:54:29 UTC 和 10:54:27 UTC，均落在运行时的 minimum-release-age cutoff 内。macOS 首次 run 的 Install dependencies 失败；Linux 和 Windows 对同一候选也未通过依赖安装。早期本地验证复用了既有 pnpm store，因此没有可靠复现干净 CI 的年龄检查。
- 确认的根因与排除项：版本发布后尚未满足 24 小时冷却期，是 CI 失败的直接原因；复用旧本地 store 是验证流程不足，可能隐藏候选版本仍不可安装的事实。失败不表示 TanStack 功能或 Chimera 运行时不兼容，也不应以关闭年龄检查或加入 exclude 规避。
- 修复提交、差异映射及保留的兼容性边界：PR #550 将 `@tanstack/react-virtual` 调整为 3.14.23、`@tanstack/virtual-core` 调整为 3.19.8，暂时比 ref 的 3.14.24 / 3.19.9 落后一组 patch；其余集合 UI 依赖按 PR 说明更新。pnpm workspace 策略和例外清单未修改，冷却期结束后可再正常对齐。
- 原实现失败、新实现通过的回归测试，及测试注册位置：依赖安装阶段本身检测了年龄策略，不需新增产品单测或 CI 门禁。合并 SHA 的 Dashboard placement 3/3、Dashboard configuration 23/23，以及全平台 lint/build 和 Desktop E2E 均通过。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：PR #550 记录了对 1,641 个锁定条目的 fresh frozen-lockfile release-age 检查、`pnpm typecheck`、Chimera frontend build、Prettier、Oxlint 与 `git diff --check` 通过。精确合并 SHA 的[三平台 CI](https://github.com/MFSGA/Chimera/actions/runs/40895270778)和[Desktop E2E](https://github.com/MFSGA/Chimera/actions/runs/40895271111)通过。依赖更新不直接断言虚拟滚动行为。
- 风险/回滚和清理证据（如涉及宿主状态）：仅更改依赖清单与 lockfile；若后续运行时回归，回退这两处依赖固定即可。没有触碰用户数据、主机设置或服务状态。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：每次依赖更新都先核对发布年龄，再使用新鲜 pnpm store 执行 frozen-lockfile 安装/年龄检查；锁定结果与 manifest 一致后再运行相关测试。此次未更改治理规则、工作流或 minimum-release-age 配置。

### LESSON-20261030-001：macOS 原生菜单不能在普通 Rust 单测线程创建

- 日期与时区：2026-10-30 US/Pacific
- 状态：Mitigated（测试已改为验证生产构建与刷新共用的纯模式菜单模型；原生托盘 E2E 未运行）
- 严重度：Low（测试策略限制，不是已确认的产品回归）
- 模块：Rust / Tray / macOS testing
- master commit / ref gitlink SHA / 平台与测试环境：本地 `master` 基线 `03a37e2966ded7f1a15aaf24525c529b5d8bd986`；ref `2c017d63bfec720017a9b57db629eeddd2c9cd3d`；macOS Rust unit-test harness。
- 关联 Issue / PR / CI / 运行日志（脱敏）：本地命令 `cargo test --locked --manifest-path backend/Cargo.toml -p chimera --lib core::tray::tests -- --test-threads=1`；首次菜单构建测试在 `muda-0.20.0/src/platform_impl/macos/mod.rs:121` panic：`muda::Menu` can only be created on the main thread。
- 预期行为：原生托盘菜单只能在真实应用主线程构建/操作；纯单测应覆盖可与平台 API 分离的菜单定义与状态决策，不把 mock runtime 当成系统主线程。
- 真实异常、复现步骤与证据：在 Rust `#[test]` 中通过 `tauri::test::mock_app()` 构造 `MenuBuilder`，菜单创建在 muda 的 macOS 主线程断言处 panic；单线程参数不会让测试 harness 回到进程主线程。
- 确认的根因与排除项：muda 0.20.0 的 macOS 菜单实现检查进程主线程，Tauri `MockRuntime` 不绕过该平台断言。错误发生在测试设置阶段，不是托盘业务菜单行为或模式切换失败。
- 修复提交、差异映射及保留的兼容性边界：移除仅为菜单构造而添加的 Tauri test feature；菜单构建和 repaint 共用 `mode_menu_items` / `mode_menu_checks`，Rust 单测检查 Premium 才定义 Script 项及 Script/Direct 勾选结果。保留“native menu E2E 未验证”的限制说明。
- 原实现失败、新实现通过的回归测试，及测试注册位置：首次原生菜单 mock 测试复现上述 panic；修正后的同一 `core::tray::tests` 套件覆盖队列行为、Premium 菜单项策略与模式勾选模型，注册于 `backend/tauri/src/core/tray/mod.rs` 单元测试。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：最终 `cargo test --locked --manifest-path backend/Cargo.toml -p chimera --lib core::tray::tests -- --test-threads=1` 4/4；Cargo fmt、对齐文档 Prettier、`git diff --check` 通过。未构建/点击原生托盘菜单；推送后的跨平台 CI 尚未运行。
- 风险/回滚和清理证据（如涉及宿主状态）：未创建窗口、托盘图标或修改系统网络/用户设置。回滚这次测试边界调整不改变产品数据。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：需要验证 macOS/Windows/Linux 原生菜单行为时使用运行在桌面主事件循环内的 E2E；普通 Rust worker-thread 测试只验证共享纯模型。未更改治理规则或 CI 工作流。

### LESSON-20261030-002：兼容旧版 PID 标记时不能把秒级相等当作进程身份

- 日期与时区：2026-10-30 US/Pacific
- 状态：Mitigated（旧记录歧义 fail-closed 与精确标记格式已加入定向测试；远端 CI 与 Linux/Windows runner 尚未验证）
- 严重度：Medium（身份判断过宽可能对同秒复用 PID 的其他进程发送终止信号）
- 模块：Chimera Service runtime / process identity / crash recovery
- master commit / runtime submodule SHA / ref SHA / 平台与测试环境：本地 master 基线 `d03b085a51ce3050356026b0e1e0ed9d04c16b4e`；开始实现时 runtime 基线 `ceee7f7df1d01b421fc75409ec667852b7cc7cda`，提交前已快进同步至 `70285e9ea7f3d6f3a66cfd6d33ed1d2c98811175`；ref runtime `e73b9f5cc2aa91ac74b4c71d0acc5b48e0fd2b34`；macOS arm64。
- 关联 Issue / PR / CI / 运行日志（脱敏）：本地定向 Rust 测试；当前改动尚未提交或推送，尚无新 SHA CI。
- 预期行为：回收残留核心前必须能证明 PID 仍属于记录的进程；标记精度不足或可执行文件不可读时不得发送信号。
- 真实异常、复现步骤与证据：上游 PID 重用修复比较进程启动时间，但 Darwin 源时间只有秒字段。集成子秒 token 后，首次兼容方案把旧 v2 秒值与当前身份的秒部分相等视为 `Same`；独立审查指出，若同一秒内 PID 被同名可执行文件复用，旧记录无法区分两次启动。新增回归用例以当前测试进程构造匹配秒值的 v2 记录，确认回收路径返回不确定且 kill closure 未执行。
- 确认的根因与排除项：旧 v2 记录不包含微秒，信息论上不能恢复该进程在秒内的启动次序；可执行文件名也不能区分同名进程。不能以兼容性为由把部分时间戳匹配提升为所有权证明。
- 修复提交、差异映射及保留的兼容性边界：新 macOS 记录用秒+微秒形成 v3 token；旧 v2 仍可解析，但若其秒 token 与当前进程的旧格式时间部分匹配，则标记为 `Uncertain` 并 fail-closed，不调用 kill。v3 解析同时拒绝大于等于 1,000,000 的微秒余数。代价是极少数仍存活且启动秒与旧记录相同的进程会令旧版残留清理失败关闭；这比误杀无关进程安全。PID 文件为短期 runtime 元数据，不涉及用户配置迁移。
- 原实现失败、新实现通过的回归测试，及测试注册位置：`chimera-utils` 中 `subsecond_reuse_is_distinct_while_legacy_seconds_remain_compatible` 断言秒级记录为 `Uncertain`；macOS `ambiguous_v2_pid_record_is_not_signaled` 确认 kill closure 未执行；`precise_darwin_pid_records_reject_out_of_range_microseconds` 覆盖非法 v3 token。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：`cargo +nightly test --manifest-path backend/chimera-runtime/Cargo.toml -p chimera-utils -p chimera-core-manager --all-features` 在 macOS arm64 通过：core manager 117 passed、1 ignored；utils 31 passed；doc test 1 passed。新增的旧 v2 歧义不发信号与非法 v3 微秒测试均执行通过。`cargo +nightly clippy --manifest-path backend/chimera-runtime/Cargo.toml -p chimera-utils -p chimera-core-manager --all-targets --all-features`、workspace fmt、Prettier 和两层 `git diff --check` 通过；Clippy 报告子模块现有 warnings。Linux/Windows `cargo check --tests` 已尝试，但缺少 `x86_64-linux-gnu-gcc` 和 `x86_64-w64-mingw32-gcc`，依赖 C 构建未能启动，所以两目标仍未验证；Service runtime CI 当前只跑 Clippy、不执行这些测试。
- 风险/回滚和清理证据（如涉及宿主状态）：仅改变临时 PID 元数据识别，不操作本机进程；若回滚到旧版 runtime，需确保没有 v3 PID 文件残留，否则旧解析器按 fail-closed 处理。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：PID identity 的兼容路径必须测试“时间标记相等但精度不足”的不确定分支，并断言不会调用 kill；Service CI 执行 Rust 单测的门禁属于独立工作流改动，本次未修改。

### LESSON-20261030-003：Runtime 子模块依赖更新必须同步父工作区锁文件

- 日期与时区：2026-10-30 US/Pacific
- 状态：Mitigated（父工作区锁文件已更新；本机 `--locked` 全工作区测试通过，新提交 CI 待验证）
- 严重度：Low（主仓后端门禁在依赖解析时失败，未运行 Rust 测试）
- 模块：Rust workspace / Chimera Service runtime submodule / Cargo.lock
- master commit / runtime submodule SHA / 平台与测试环境：失败主仓提交 `bf94ec58a6b5f4ab8d0b1dc955c4f20426460c6d`，runtime 指针 `3f57af32040402b37baf9826736a19a4086c2d27`；GitHub Actions Ubuntu、Windows、macOS。
- 关联 Issue / PR / CI / 运行日志（脱敏）：主仓 [CI run 41044914260](https://github.com/MFSGA/Chimera/actions/runs/41044914260)，三个平台的 `Test backend workspace` 均在 `cargo test --locked --manifest-path ./backend/Cargo.toml --workspace --all-features` 失败；Tauri E2E [run 41044914211](https://github.com/MFSGA/Chimera/actions/runs/41044914211) 通过。
- 预期行为：更新 `backend/chimera-runtime` gitlink 时，主仓 `backend/Cargo.lock` 必须与实际路径依赖的 runtime manifest 一致，`cargo test --locked` 应无需改锁文件即可启动。
- 真实异常、复现步骤与证据：三个平台日志均报告 `cannot update the lock file .../backend/Cargo.lock because --locked was passed`。本次子模块快进包含 `simd-json` 从 0.18.1 到 0.19.0 的依赖声明变更；主仓 backend workspace 通过路径依赖包含该 runtime crate，但根锁文件仍锁在 0.18.1。移除 `--locked` 本地解析后 Cargo 仅将这一个锁定包更新到 0.19.0。
- 确认的根因与排除项：子模块 manifest 与父工作区锁文件失配是直接原因；失败发生在 Cargo 解析阶段，PID 修复测试本身尚未开始运行。`Chimera_Service` 三平台 Lint 通过，主仓 Tauri E2E 通过。
- 修复提交、差异映射及保留的兼容性边界：将 `backend/Cargo.lock` 中 `simd-json` 更新到与 runtime 声明一致的 0.19.0；不改变其他包版本或 minimum-release-age 策略。该锁文件用于主仓 backend workspace，runtime 子模块另有自己的锁文件。
- 原实现失败、新实现通过的回归测试，及测试注册位置：以主仓已有的 locked backend workspace 命令作为锁文件一致性门禁；不新增或放宽测试。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：无锁模式的 `cargo test --manifest-path ./backend/Cargo.toml --workspace --all-features` 仅将 `simd-json` 锁定版本更新到 0.19.0，完整 backend workspace 测试通过；随后 CI 同一入口 `pnpm test:backend`（执行 `cargo test --locked --manifest-path ./backend/Cargo.toml --workspace --all-features`）在本机通过。修复后新 SHA 的 GitHub 全平台 CI 仍待验证。
- 风险/回滚和清理证据（如涉及宿主状态）：只更新 Cargo 锁文件，不修改运行时用户配置或宿主状态；若需回滚同步，需同时恢复旧 submodule gitlink 与旧锁文件。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：每次更新 runtime submodule 时检查其被主仓引用的 Cargo manifests，并在提交前运行 `pnpm test:backend`（其中 `--locked` 用于发现未同步的父锁文件）。本次未修改工作流。

### LESSON-20261104-001：完整工作区测试需同时检查 Cargo 输出盘和 pnpm store

- 日期与时区：2026-11-04 Asia/Shanghai
- 状态：Mitigated（恢复原盘空间后默认构建目录的 workspace 测试通过；pnpm 元数据策略检查仍有网络告警）
- 严重度：Low（本地验证受环境资源影响；没有确认产品断言失败）
- 模块：Rust workspace / Cargo target / pnpm dependency store
- 关联运行日志（脱敏）：`cargo test --locked --quiet --manifest-path backend/Cargo.toml --workspace --all-features`。
- 真实异常、复现步骤与证据：首次使用默认 `backend/target` 时，D 盘剩余空间约 1 MiB，Tauri 测试二进制链接报 `rustc-LLVM ERROR: IO failure on output stream: no space on device`，没有到达完整测试执行。使用临时 C 盘 target 后，工作区测试推进至 Tauri 777 项测试中的 696 进度；`specta_export::tests::typescript_bindings_are_fresh` 调用 pnpm 时，其提示 C 盘全局 store 无法硬链接到 D 盘工程并改用 `D:\.pnpm-store`，随后 `knip@6.44.1` tarball 请求多次超时。该次运行在反复重试前被中止，没有报告断言失败。
- 确认的根因与排除项：链接 `ENOSPC` 是 D 盘空间不足；pnpm 的 store 实际落在 D 盘，跨盘构建 target 并未隔离依赖缓存的空间需求。tarball 超时出现在同一空间紧张的环境中，不能单凭它认定代码或依赖本身有缺陷。
- 修复与验证：维护者已清出原构建盘空间；仅删除本次创建的临时 C 盘 Cargo target，按 `cargo metadata` 确认默认输出为 `backend/target` 后，`cargo test --locked --quiet --manifest-path backend/Cargo.toml --workspace --all-features` 在默认目录退出码 0。Tauri 测试二进制 **777 passed / 1 ignored**，其他 workspace 测试与 doctests 均通过；其中包含 local host 配置优先级/错误测试和启动诊断测试。`specta_export::tests::typescript_bindings_are_fresh` 的内部 pnpm 打印 supply-chain metadata fetch 超时及“可能需要安装”的警告，但随后 Prettier 成功处理生成文件，绑定相等断言通过（1/1）。发布版本快进后，pnpm 1,642 条锁文件策略检查通过；`pnpm test:manifest` 的 Deno 测试阶段因持续无输出被中止，相关 assertions 未验证。不要把 pnpm 内部元数据告警或未完成的 Deno 测试记成成功。
- 防复发：运行全量 Cargo 测试前同时检查 `backend/target` 和 pnpm store 所在盘的剩余空间；若切换 `CARGO_TARGET_DIR`，仍需为项目盘上的 pnpm store 留出空间。代理/缓存失败时记录实际下载目标和有效 store，不把未完成运行称为测试通过。
- 再发证据（2026-11-14）：在启动诊断回归中，`backend/target/e2e` 占用 12.3 GiB，使默认 target 盘只剩 258 MiB；首次 `cargo test --offline --locked --manifest-path backend/Cargo.toml -p chimera --lib startup_failure::tests -- --test-threads=1` 在链接时因 `errno=28` 失败，未开始执行断言。仅清理该 ignored Cargo 构建目录后，剩余空间升至 9.5 GiB，原命令重跑 **9/9 通过**。今后启动 Cargo link/test 前先核对所有项目 target 目录的合计占用；保存 E2E 证据不需要保留可重建的 Cargo target。
- 风险/回滚和清理证据：未触碰用户配置、宿主代理/TUN 或服务进程；清理目标仅为本次创建的临时 Cargo 构建目录。

### LESSON-20261106-001：嵌套 ScrollArea 的 WebDriver wheel 不等于原生浏览器滚轮

- 日期与时区：2026-11-06 Asia/Shanghai
- 状态：Investigating（驱动补丁和取消场景已在隔离工作树准备；新 SHA Windows desktop E2E 尚未验证）
- 严重度：Medium（主分支 56 个 hermetic spec 文件中有 1 个回归失败；没有证据表明实际用户物理滚轮故障）
- 模块：vendored `tauri-plugin-wdio-webdriver` wheel executor / Settings ScrollArea E2E
- 关联运行：主分支 `08c4146d` 的 [42205988924](https://github.com/MFSGA/Chimera/actions/runs/42205988924)，#630 的 [42210921125](https://github.com/MFSGA/Chimera/actions/runs/42210921125)，#633 的 [42221575246](https://github.com/MFSGA/Chimera/actions/runs/42221575246)。已读取失败 job 日志，并下载打开 #633 的失败截图、HTML 快照和错误文本。截图显示主窗口仍在 Chimera 设置页顶部、展开标题未切换，HTML 中实际 Settings 根容器保持 `data-top="true"`、`data-scroll-direction="none"`；此截图与失败钩子保存的错误文本对应，尚不代表新候选已经通过桌面验证。
- 已观测的事实：#633 的 Windows WebView2 执行真实 WebDriver wheel command，页面接收到合成的 `WheelEvent`（`isTrusted=false`，未取消），但 `scrollTop=0`、`scrollEventCount=0`，内容 1954px / 视口 541px，且命中点属于目标 viewport。定位目标点和扩大滚轮幅度仍失败，排除“仅靠修改 wheel origin 就能修复”的假设。
- 已核对的实现问题：vendored `executor.rs::dispatch_scroll_event` 仅 `dispatchEvent(new WheelEvent)`，随后 `window.scrollBy`，未滚动内部 Radix viewport。合成事件不会获得浏览器的受信任默认动作；这解释了测试始终停在 0 的机制。没有由此得出物理鼠标/触控板在正式应用中也无法滚动的结论。
- 修复候选：在仅 E2E 可用的嵌入式驱动层，取消事件不处理，未取消事件沿目标祖先滚动可滚动容器，保留必要的窗口回退；测试明确使用视口坐标、负向取消验证、向下/向上滚动及标题可见性断言。严格称为“WebDriver wheel command”而非可信系统输入。
- 已执行：`pnpm --filter @chimera/tauri-e2e typecheck`、`pnpm --filter @chimera/tauri-e2e test:unit`（37/37，新增 4 项 wheel script 回归）、Prettier、`rustfmt --check`（仅修改的 Rust 文件）、`git diff --check` 全部通过。`cargo check --locked --offline -p tauri-plugin-wdio-webdriver` 因隔离工作树未初始化 `backend/chimera-runtime`、找不到 `chimera-utils` 而阻塞，并非 Rust 编译错误。未运行候选新 SHA 的 Windows 桌面 E2E；既有全工作区 `cargo fmt --all --check` 在未修改的 vendored macOS/Windows 文件有格式差异，不能把它算作本补丁的格式错误或全局通过。
- 防复发：新增 [embedded wheel 契约](docs/testing/contracts/scroll-area-embedded-wheel.md)；看 WDIO 供应商实际 executor 源码，分清指令发送与浏览器默认动作；回归必须失败于嵌套 viewport 不滚动，并保留取消、滚动状态及可见标题断言。新提交/重写 SHA 必须重新完成 CI、桌面 E2E 和独立审查。
- 风险/回滚：仅独立 worktree 的 E2E 驱动、测试及证据文档，未改生产 ScrollArea、主分支、用户脏工作树、ref、Service、代理/TUN、tag。回滚为撤销这组候选改动。

#### 2026-11-09 follow-up

- Current base is master@03d6e641 and current ref is 911644c8. The original PR #633 Windows harness failure was caused by a CRLF-sensitive source extractor, not by the wheel algorithm; the unit test now normalizes CRLF before extracting the Rust raw string.
- On the current candidate, 39/39 E2E harness unit tests pass, including four executable-script tests for nested scrolling, preventDefault, overscroll containment and residual window scrolling. E2E TypeScript, Prettier, Oxlint, single-file rustfmt, and offline cargo check -p tauri-plugin-wdio-webdriver pass.
- Still pending: a new Windows WebView2 settings-suite run on this exact commit. The WebDriver event remains synthetic (isTrusted=false); do not claim native physical mouse-wheel or trackpad validation.

### LESSON-20261109-001：更新渠道启动归一化必须保留 application.yaml 符号链接

- 日期与时区：2026-11-09 US/Pacific
- 状态：Mitigated（Nightly 渠道归一化、actor patch/replace 拒绝与外部 symlink 回归均通过；桌面 E2E 未运行）
- 严重度：Medium（首次启动写入可能替换用户有意创建的配置 symlink 节点）
- 模块：Application config / updater channel / filesystem compatibility
- master commit / ref SHA / 平台与测试环境：未提交工作分支 `codex/app-update-ref-alignment`，当前基线提交 `8ee098904d5a3d1f1f87756faeba013762ff604f`；ref `231e3866cb9ae0390519a22835f6a1e98e484cbf`；macOS ARM64。
- 关联 Issue / PR / CI / 运行日志（脱敏）：本地差异及命令证据留在上述分支工作树和 `docs/ref-alignment-progress.md` 的 DIFF-071；本批未建立 Issue/PR 或新 commit。
- 预期行为：按 ref 归一化安装渠道时，Nightly 构建应把旧 Stable/Beta 偏好改为 Nightly，非 Nightly 构建遇到旧 Nightly 偏好应回到本机安装渠道；持久化不能破坏用户原有配置文件节点和路径语义。
- 真实异常、复现步骤与证据：在 `ApplicationClient::new` 加入启动归一化后，`cargo test --quiet --manifest-path backend/Cargo.toml -p chimera --lib client::application::tests` 中既有 `existing_application_link_still_loads_original_config` 失败：`std::fs::read_link(application.yaml)` 报 `Invalid argument`，证明原 symlink alias 已被 `PersistentStateManager::upsert` 的原子替换写移除。初次新增渠道测试另有一个错误的 `enable_auto_check_update=false` 夹具期望；根因是默认值实际为 true，现从测试配置导出期望值，不属于产品行为差异。
- 确认的根因与排除项：持久化 manager 以文件 rename 替换配置路径；把 symlink 节点路径直接交给该写入器会替换链接本身，而不是保留链接并写其外部目标。问题在首次回归测试中确定复现，不涉及权限、Service/TUN 或宿主网络。
- 修复、差异映射及保留的兼容性边界：在 `backend/tauri/src/client/application.rs::ApplicationClient::new` 检测已存在的叶节点 symlink；目标可解析时将 manager 写路径规范到真实目标，保留 alias symlink；悬空链接不做解析，仍按既有错误路径失败关闭。按 ref `ApplicationClient::new` 和 `ApplicationActor::validate_channel` 同时接入启动归一化及 Nightly patch/replace 校验。不会更改 parent-directory symlink 策略。
- 原实现失败、新实现通过的回归测试，及测试注册位置：`client::application::tests::installed_channel_normalizes_and_persists_saved_preferences` 覆盖 Nightly 安装覆盖旧 Stable、Stable/Beta 安装覆盖旧 Nightly 并确认落盘；既有 `existing_application_link_still_loads_original_config` 改为确认 symlink alias 保留、真实目标含归一化渠道；`state::application::tests::nightly_build_rejects_channel_changes_in_patch_and_replace` 覆盖 patch/完整替换拒绝离开 Nightly及清除请求仍维持 Nightly。均注册于 `backend/tauri/src/{client/application.rs,state/application.rs}` 单测。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：修正后 `cargo test --quiet --manifest-path backend/Cargo.toml -p chimera --lib client::application::tests` 12/12，`... state::application::tests` 4/4，`cargo check --locked --quiet --manifest-path backend/Cargo.toml -p chimera --lib`、涉及 Rust 文件 scoped `rustfmt --check` 与 `git diff --check` 通过。首次 E2E binary 构建因磁盘空间不足，未运行桌面更新偏好 E2E；Windows/Linux filesystem behavior 未在本机覆盖。
- 风险/回滚和清理证据：仅临时测试目录读写 typed `application.yaml` 和临时 symlink；回滚 DIFF-071 同时撤销渠道归一化与此路径解析适配即可，不改真实用户配置或系统状态。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：若启动时新增需写回的 typed config 字段，回归需同时覆盖普通文件、指向外部文件的 symlink、悬空 symlink；保留“更新配置语义”与“保留文件节点类型”两类断言，不只检查 loaded state。

### LESSON-20261110-001：Clash 配置新增嵌套 patch 必须保持稀疏反序列化

- 日期与时区：2026-11-10 US/Pacific
- 状态：Mitigated（补齐 `serde(default)` 与可选 Specta patch 字段；相关配置测试通过）
- 严重度：Medium（旧版和局部配置更新会因缺少新字段而无法反序列化）
- 模块：Clash typed config / struct-patch / Specta
- master commit / ref SHA / 平台与测试环境：`codex/app-update-ref-alignment`，基线 `8ee098904d5a3d1f1f87756faeba013762ff604f`；pinned ref `231e3866cb9ae0390519a22835f6a1e98e484cbf`；macOS ARM64。
- 关联 Issue / PR / CI / 运行日志（脱敏）：本地 DIFF-072 工作树与 `docs/ref-alignment-progress.md`；尚未建立 Issue/PR。
- 预期行为：旧 Clash 配置与省略不相关字段的稀疏 patch 必须反序列化，新透明代理字段缺失时采用 disabled 默认值；Specta patch binding 将新嵌套字段描述为可选。
- 真实异常、复现步骤与证据：初次执行 `cargo test --locked --manifest-path backend/Cargo.toml -p chimera-config --lib patch_tests` 时，`nested_patches_preserve_unmodified_strategy_fields` 与 `optional_ports_clear_keep_and_sparse_serialize` 失败，serde 返回 `missing field transparent_proxy`。失败发生在测试代码加载旧格式 patch 及不含新字段的请求时。
- 确认的根因与排除项：`#[patch(nesting)]` 仅定义嵌套 patch 形状；新 `transparent_proxy` patch 缺少生成 patch struct 的 `serde(default)` 和 `specta(optional)` 标记，导致它成为必需输入。并非旧配置内容损坏或运行时字段默认值错误。
- 修复与差异映射及保留的兼容性边界：在 `backend/chimera-config/src/clash/config/mod.rs::ClashConfig::transparent_proxy` 的 nested patch attributes 增加 `serde(default)` 与 `specta(optional)`，保留运行时透明代理默认关闭；没有手改生成 TS。
- 原实现失败、新实现通过的回归测试，及测试注册位置：现有 `nested_patches_preserve_unmodified_strategy_fields`、`optional_ports_clear_keep_and_sparse_serialize` 加上两项透明代理校验用例，均在 `backend/chimera-config/src/clash/config/mod.rs::patch_tests`。
- 验证命令、实际用例数量、结果、未覆盖/跳过项：修正后 `cargo test --locked --manifest-path backend/Cargo.toml -p chimera-config --lib clash::config::patch_tests` 5/5 通过；同模块旧格式/稀疏 patch 回归已执行。完整 frontend 与 Service 验证在 DIFF-072 记录；此条不代表真实 Linux 网络效果已验证。
- 风险/回滚和清理证据：新增字段有 serde 默认值，不需迁移或改写已有用户配置；回滚本字段与其 patch attribute 不会改变已存储数据。
- 关联重复事件、后续防复发措施、L3 门禁调整审批链接（如有）：每次给 `#[patch(nesting)]` 引入新配置字段时，同时验证 `serde(default)`、Specta optional binding 和旧配置/稀疏 patch 测试；避免只验证新默认结构的 YAML 序列化。

### LESSON-20261110-002：Linux runtime builder 测试必须在支持的平台运行

- 日期：2026-11-10；状态：Mitigated；模块：Runtime builder / platform tests。迁移目标为 `ref` Linux Mihomo REDIR/TPROXY 运行配置与捕获策略。
- 复现与证据：macOS ARM64 上新增的 runtime builder 用例显式把平台配置设为 Linux；测试在验证开始处返回 `UnsupportedTarget`。根因是 Linux 专用行为测试被无条件编译进 macOS Rust 测试，不是运行时配置构建缺陷。
- 修正与验证：该测试加 `#[cfg(target_os = "linux")]`，保留 Linux 上真实执行配置断言的路径。当前 macOS `cargo check --locked --manifest-path backend/Cargo.toml -p chimera --lib` 通过；该 Linux 用例在此主机上未执行，必须由 Linux target/CI 实际运行后才能确认行为。
- 防复发与限制：平台专用 runtime 断言按目标平台门控；编译通过不能替代目标系统测试。没有改动 Service 或宿主网络，也没有把此用例记为通过。

### LESSON-20261110-003：新增 effect 后同步完整计划与执行顺序断言

- 日期：2026-11-10；状态：Mitigated；模块：Application effects。为 transparent proxy 增加独立 effect kind 后，完整 plan 和 executor 的有序效果列表应一并更新。
- 复现与证据：`client::effects::plan::tests::full_plan_contains_every_kind_with_full_tray` 首次失败，因为预期 kind 列表遗漏 `TransparentProxy`；`client::effects::executor::tests::full_plan_dispatches_each_effect_in_reference_order` 首次失败，因为旧断言仍把 Hotkeys 期望在索引 5。
- 修正与回归：plan 完整 kind 列表纳入新 effect；executor 断言按效果顺序验证 `TransparentProxy` 在索引 5、Hotkeys 在索引 6。随后执行 `cargo test --locked --manifest-path backend/Cargo.toml -p chimera --lib client::effects:: -- --test-threads=1`，45/45 通过。
- 防复发与限制：新增 effect 时更新 kind 穷举、完整计划、执行器排序和 status 映射测试；此结果只证明效果计划/分发单测，不证明真实 Service 或 Linux 网络操作。

### LESSON-20261110-004：配置允许 Mihomo Alpha 时 Service 必须保持一致

- 日期：2026-11-10；状态：Mitigated；模块：Linux transparent proxy / Service core support。ref 主 SHA `231e3866cb9ae0390519a22835f6a1e98e484cbf`；透明代理实现来源为上游根变更 `839e7ed01646eba2e02ac4c8957db923663f17a7` 与 Service `4665b47ac6a524a273e6ba07438321b58e12dc22`。
- 独立审查发现的已复现问题：Chimera 配置校验允许 `Mihomo` 与 `MihomoAlpha`，但 Service apply、core handoff 后复核和 stale-state 判定只接受 `ClashCoreType::Mihomo`。对应配置路径 `ref/backend/nyanpasu-config/src/clash/config/mod.rs::validate_transparent_proxy` 与 Service `ref/backend/nyanpasu-runtime/crates/nyanpasu-service-runtime/src/server/transparent_proxy.rs` 的相应 gate。ref 的这两处也存在同样不一致，属于已确认的上游缺陷，不能照搬。
- 失败复现：新增 Service 单测 `mihomo_alpha_is_supported_for_transparent_proxy` 在修复前失败，断言 `supports_transparent_proxy_core(Some(CoreType::Clash(ClashCoreType::MihomoAlpha)))` 为 false（退出码 101）。
- 最小修正与回归：新增统一 `supports_transparent_proxy_core` predicate，让配置接受的 stable/alpha Mihomo 在启用、apply 后再次确认和 stale 清理三处共用同一个判定。修复后透明代理与受限 Axum route 测试 **12/12** 通过；测试覆盖 stable、alpha 与无 core 状态。没有扩张到其他核心类型。
- 复查条件与限制：后续 ref 更新 `validate_transparent_proxy` 或 Service runtime core gate 时再次对照这条对应关系，并保留 alpha 回归。当前 macOS 只能验证纯 predicate/模拟规则；没有 Linux Mihomo Alpha 进程、真实 Service 或内核网络验证。

### LESSON-20261111-001：跨版本 updater 迁移必须检验真正的 Client 初始化链

- 日期与时区：2026-11-11 US/Pacific。状态：Mitigated（仅本地编译和单测已确认；尚无桌面安装验收）。
- 证据：将 updater 的 4 个签名功能/测试提交 Rebase 到 `master@0a6ac8ec` 后，首次 `cargo check --locked --offline -p chimera --lib` 出现 11 项 E0609/E0560/E0061；`ChimeraClientInner`、`ClientSetupArgs` 和 `new_typed_config_clients` 未接入 updater actor、bundle/channel、changelog adapter。修正库检查后，首次 `cargo test -p chimera --lib adapters::app_update::tests` 另发现 3 个 CoreLifecycle 测试夹具缺少安装渠道参数。两个失败均在隔离集成分支真实复现。
- 修复：在 `backend/tauri/src/client/mod.rs` 延续 ref 的 updater 初始化所有权，传入构建渠道、新增受启动/关闭任务管理的 `AppUpdateClient`、事件/HTTP 适配与 Bundle 元数据，保持测试客户端无真实 updater 副作用；三个 CoreLifecycle 夹具显式传 `ReleaseChannel::Stable`。保留原 `ref`/Service pin，不触碰原始 dirty updater 工作区。
- 回归：修复后 backend lib cargo check 成功；Core app-update 27/27、应用配置 4/4、Tauri updater adapter 3/3、bundle 18/18、application client 12/12、application state 4/4、Specta bindings 1/1；TypeScript、前端生产构建与 E2E harness unit 44/44 通过。没有执行真实桌面 E2E、下载/签名安装与重启/回滚，不得把纯测试当作发布验收。
- 防复发：跨分支迁移时必须从 `setup` 追踪到 `ClientSetupArgs`、typed state、actor spawn、业务命令和测试 fixture；编译 `--lib` 后还须编译/执行 `--lib` 测试，避免生产入口遗漏与测试夹具漏参。

### LESSON-20261114-001：共享宿主锁必须在提交 actor mailbox 命令之前取得

- 日期与时区：2026-11-14 US/Pacific。状态：Mitigated（独立复核在提交前发现 lock inversion；新增并运行并发回归测试）。
- 证据与基线：分支 `codex/ref-startup-window-20261114`，父提交 `1a9c0b3f95c470b9dba0db76d1f00c0eee93dfcc`；ref `59724e85c34abb6995c22d101c876cc06dc16576`。`CoreLifecycleClient::execute_service_command` 在将 Service 请求放入 actor mailbox 之前取得共享 `HOST_TRANSITION_LOCK`；若 actor 正在执行的启动任务再于 actor 内等待同一锁，后提交的 Service 命令可能持锁等 actor，而启动持 actor 等锁。
- 确认原因与影响：启动 owner 计划在 `RetireServiceThenLocal` 分支调用 `begin_transition()`，最初这段等待发生在 CoreLifecycle actor 命令内部。独立代码复核确认存在确定的交错等待顺序；未在共享分支推送该实现，也未把该推演表述为真实 Service 运行时故障。
- 修复：由 `CoreLifecycleClient::startup_reconcile_with_timeout` 在 actor 入队前取得租约，并将租约随 `StartupReconcile` 命令传入 workflow；租约覆盖 owner 观测和必要 handoff，workflow 不再于 actor 内等待同一共享锁。
- 防复发测试：`client::core_lifecycle::tests::startup_holds_service_transition_before_entering_lifecycle_actor` 阻塞启动 Service 探测并让另一条 Service 命令竞争租约，断言启动与排队命令都在时限内完成且命令次序正确。该测试 **1/1** 通过；`client::core_lifecycle::tests` **44/44** 通过。覆盖为模拟 Service lease/adapter，不是安装 Service、OS wrapper 或宿主网络实测。
- 后续规则：任何会等待 actor mailbox 的调用，其共享宿主锁必须先在 mailbox 外取得并随请求持有；不要让 actor handler 等待一个可能由排队请求持有的锁。

### LESSON-20261114-002：共享 Service Core 停止必须在 manager 内核对 owner

- 日期与时区：2026-11-14 US/Pacific。状态：Mitigated（独立复核在推送前发现 probe→Stop 跨进程窗口；新增 IPC owner fence 和 manager 锁内回归测试）。
- 证据与基线：分支 `codex/ref-startup-window-20261114`，父提交 `1a9c0b3f95c470b9dba0db76d1f00c0eee93dfcc`；ref `59724e85c34abb6995c22d101c876cc06dc16576`。启动先 probe Service status，再由另一个应用进程共享的 Service 执行 Stop；Tauri transition mutex 只在本进程生效，原 Stop IPC 不带 owner token。
- 确认原因与影响：第二轮独立代码复核证明另一 Chimera 进程可以在 owner probe 后替换 Service Core，使启动任务的无条件 Stop 命中新 Core。未观察到生产环境实际发生的误停，不将静态交错推演写成运行事故。
- 修复：新增 tagged `StopIfOwner` IPC，携带 Core 进程 UUID 与配置 revision；Service 转成 `CoreCommand::StopIfOwner` 后在 `CoreManager::ctrl` 同一锁内比对 active owner 并执行 Stop，所有 manager start / stop / reconcile 仍通过该锁串行。独立复核发现 manager 锁本身没有覆盖 `Instance` supervisor 的自主 respawn；因此还在 supervisor current-child 锁内按 UUID/PID 比对当前子进程，将 DNS pre-stop 放在同一条件取消临界区。旧 Service 拒绝未知命令时，客户端不会回退到无条件 Stop。对 foreign / unreadable Service evidence 分流，Local handback 不再经过通用 Service Stop。
- 回归证据：`manager::tests::stop_if_owner_leaves_a_replacement_running` 覆盖错误 UUID 不触发 runtime stop、准确 UUID/revision 才停止；Manager 替换竞态测试使用 `FenceRuntimeInstance` 模拟。新增 `process::supervisor::tests::cancel_if_current_serializes_respawn_during_pre_stop` 运行真实测试子进程，在 pre-stop 持锁时等待它退出，并验证没有发布 respawn child；管理器全套 **137 通过、2 忽略**，真实 supervisor 用例 **1/1**。IPC 与 Tauri wire roundtrip 各 **1/1**；`startup_` 测试 **33/33**，包含 foreign handback 及 unreadable owner 不做本地启动。未覆盖 `Instance` owner closure 的端到端组合，也不是已安装 Service 的跨进程桌面 E2E。
- 后续规则与范围：任何基于共享 daemon status 做的有副作用 host handoff，必须把观测到的 owner token 传入 server-side 原子 compare-and-mutate；本地 mutex 和事后探测不能封住跨进程 TOCTOU。普通主动 Stop 与其它非 startup 入口仍按各自 authorization/ownership 契约审核，不能据本条声称所有 Service stop 已 fenced。

### LESSON-20261114-003：manager 锁之外还要围住 supervisor 自动 respawn

- 日期与时区：2026-11-14 US/Pacific。状态：Mitigated（独立复核发现并修复；没有观察到生产误停）。
- 基线：分支 `codex/ref-startup-window-20261114`；固定 ref `59724e85c34abb6995c22d101c876cc06dc16576`。Service 条件停止已在 `CoreManager::ctrl` 中比较 active UUID/revision 并调用 Stop。
- 复核发现：CoreManager 的 ctrl 锁不能保护 `Instance` 内部 supervisor 自主处理的 child 退出和自动 respawn。交错顺序可能是 Stop 已校验旧 owner，Stop 开始 DNS pre-stop，旧 child 退出触发 supervisor 自动替换，之后 Stop 才取消当前 child；仅 manager 锁会留下该竞态。
- 修复：`Supervisor::cancel_if_current` 持有当前 child 状态锁，确认 PID / owner 仍与预期一致，并在同一临界区执行 DNS pre-stop 和 child cancel。Supervisor spawn/respawn 发布 current process 与 Started 事件也在同一锁内；Core Manager 的 conditional stop 通过该 fence，冲突时恢复 Active 状态并保留替换 child。
- 验证：Manager 合同测试 `stop_if_owner_does_not_stop_a_respawn_during_pre_stop_work` 通过 `FenceRuntimeInstance` 替身验证 owner 冲突处理；真实 Supervisor 测试 `process::supervisor::tests::cancel_if_current_serializes_respawn_during_pre_stop` 运行子进程并验证退出发生于取消临界区时没有 respawn，**1/1**；`cargo test --offline --locked --manifest-path backend/chimera-runtime/Cargo.toml -p chimera-core-manager --lib -- --test-threads=1` **137 通过、0 失败、2 忽略**；runtime `cargo check` 通过。未覆盖 `Instance::cancel_supervisor_if_owner` 的端到端 owner closure 组合，也不代表系统 Service wrapper 或跨进程桌面 E2E。
- 防复发：共享进程的条件停止审查必须同时追踪 manager command serialization 和 manager 外部自主替换当前 child 的监督器；锁住业务 manager 不等于锁住全部执行 owner。该发现为代码审查推演，不是已确认运行事故。

### LESSON-20261115-001：退避测试使用调度时钟而不是调用前时钟

- 证据：新增启动重试策略测试首次运行 `cargo test --offline --locked --manifest-path backend/Cargo.toml -p chimera --lib client::application_workflow::startup::retry_tests:: -- --test-threads=1` 时，3 项中 1 项失败；断言把调度前采样的 `now` 当作计时起点，实际期限差为 `1.000033459s`，而预期固定写成 `1s`。
- 修正：策略计算拆出接收显式 `Instant` 的内部方法，生产路径仍传入当前单调时钟，测试则用同一个基准精确断言 1/5/30 秒应用重试和 5/5/10/30/60 秒依赖退避；修复后 **3/3** 通过。
- 防复发：对绝对 deadline 的测试必须断言与调度函数实际使用的同一时钟基准；不要把调用前采样、执行耗时和绝对 deadline 混成固定间隔断言。

### LESSON-20261115-002：共享 Service 的恢复命令也必须携带安装身份

- 日期与时区：2026-11-15 US/Pacific。状态：Mitigated（独立复核在变更推送前发现旧 wire 分支可绕过新的 owner fence）。
- 基线：分支 `codex/ref-startup-window-20261114`，ref `59724e85c34abb6995c22d101c876cc06dc16576`；对应 `backend/chimera-runtime/chimera_service/src/server/manager_bridge.rs::CoreManagerService::submit_v2` 与 `chimera_ipc::api::core::v2::CoreCommandInfo::{Recover,RecoverIfServiceOwner}`。
- 证据与影响：Service admission 原先仍将 `CoreCommandInfo::Recover` 无条件转换为 `CoreCommand::Recover`；该分支不经过新增的 config/data directory 身份比较，因此旧 IPC 客户端可触发共享 manager 的 quarantine recovery。审查确认的是可到达的静态旁路，没有证据表明实际安装 Service 曾因此回收其他实例的进程。
- 修复与反例测试：保留旧 enum wire decoding 以明确报告不兼容，但在 `submit_v2` admission 前以 `OperationConflict` 拒绝所有无身份 Recover。Service 回归分别只修改 config dir、只修改 data dir、完全不携带身份，均断言 manager operation registry 未收到请求，定向测试 **3/3** 通过。
- 防复发：增加 side-effect fence 时审阅 tagged enum 的每个 variant、legacy command 和兼容 fallback；拒绝路径必须在 `control.submit` 之前执行。任何旧客户端不能静默退回无 owner 的操作。

### LESSON-20261115-003：测试模块需要显式导入自己的依赖

- 日期与时区：2026-11-15 US/Pacific。状态：Mitigated（本轮测试编译阶段发现，未进入产品二进制）。
- 证据：新增 `client::application_workflow::startup_state_tests::application_workflow_uses_the_lifecycle_startup_state` 后第一次运行定向测试时，编译器报告本地测试模块未导入 `Arc`、`Mutex` 和 `HashMap`。显式导入后相同定向测试 **1/1** 通过。
- 防复发：独立 `#[cfg(test)]` 模块应声明自己使用的标准库与同步原语，不依赖父模块偶然的 `use`；修改后重新执行目标测试，而不能只依赖 `cargo check --lib`。

### LESSON-20261115-004：Service admission 测试不能假设内部错误实现 Debug

- 证据：新增匹配 Service 安装身份的正向 Recover 测试时，首次编译因 `OpError` 未实现 `Debug`，`Result::expect` 无法使用，定向 Service 测试退出 101。
- 修正与验证：测试改为显式匹配 `submit_v2` 的结果，并在失败分支输出内部错误消息；修复后重新运行 `cargo test`。正向 admission 用例同时断言 operation ID 与 manager registry 记录。
- 防复发：在领域错误类型不实现 `Debug` 时，测试按其稳定可读字段显式格式化，不为测试方便给产品错误类型添加无必要 trait；提交前执行实际目标测试。

### LESSON-20261115-005：同步 Tauri setup 创建的 TaskTracker 任务必须指定 runtime

- 证据：主仓库 push E2E run [43720593308](https://github.com/MFSGA/Chimera/actions/runs/43720593308) 的失败时附件 `tauri-e2e-diagnostics-43720593308/wdio-2026-11-15T13-51-04-234Z.log` 显示应用在 WebDriver 启动前退出，并在 `local_runtime.rs:192` panic `there is no reactor running`。附件只有后端日志，没有窗口截图或视频，因为 WebDriver 未就绪。新增的同步线程回归在修复前同样 panic。
- 修正与验证：`LocalRuntimeHost::new_with_shutdown` 将状态监视任务改为 `TaskTracker::spawn_on(..., tauri::async_runtime::handle().inner())`；普通测试线程回归用 oneshot 保持任务在途，确认 tracker 的 `wait()` 在释放前保持 pending、释放后排空。修复后 LocalRuntime 测试 **7/7** 通过；远端 E2E 尚未在修复 SHA 上复验。
- 防复发：从同步 Tauri setup 调用的构造函数不得裸用 `tokio::spawn` 或 `TaskTracker::spawn`；显式绑定 Tauri async runtime handle，并对普通线程入口运行回归。审核所有同步 setup 构造器的后台任务，而非只检查首次触发该类错误的调用点。

### LESSON-20261115-006：启动状态假件必须实现被生产流程读取的权威证据

- 日期与时区：2026-11-15 US/Pacific。状态：Mitigated（真实 actor 测试发现并修正测试替身，新增两项覆盖）。
- 证据：在外置工作区对本轮迁移的生产 Actor 接线执行 `client::core_lifecycle::tests::application_workflow_connection_keeps_owner_and_runs_startup` 时，测试期望 `StartupOutcome::Ready`，实际为 `ReadyDegraded`。`ConfirmedStoppedCore` 提供 stopped 状态和非零 `state_changed_at`，却继承 `CoreLifecyclePort::observe_runtime_baseline` 的“不支持”默认错误；真实启动路径要求权威 baseline，故测试替身不符合所描述的 stopped owner。此前静态复核曾推断该调用不会发生，但实测否定了该推断。
- 修正与验证：为该 mock 明确返回 `KnownRuntimeState::Stopped`；定向 actor 测试 **1/1**，Core Lifecycle 测试集合在后续 startup-report/cache 与 pending-connect 修改后 **79/79** 通过。另新增测试覆盖操作进行时延迟挂接/拒绝重复挂接，以及生产 `ApplicationWorkflowClient::begin_mutation` 路径上的 Profiles 持久化 TCC 事务。
- 防复发：涉及 actor 装配、启动、权限或状态证据的静态结论，必须沿被测生产路径核对调用并实际运行可达性测试；测试替身要实现生产策略所需的权威证据端口，不以仅匹配表面状态快照代替。独立审查意见未运行测试时，记录为静态发现，不把它写成已验证的行为结论。

### LESSON-20261115-007：延迟 Actor 连接必须检查请求接收端是否仍存活

- 日期与时区：2026-11-15 US/Pacific。状态：Mitigated（独立审查发现潜在孤儿连接；增加 reply-channel 检查及取消回归，没有观察到生产故障）。
- 证据与影响：`ConnectApplicationWorkflow` 在 Core lifecycle 操作执行期间会把 workflow 和 `RpcReplyPort` 暂存。`connect_application_workflow` 有有限等待；调用方超时或取消会丢弃接收端。若 Actor 完成时仍无条件 attach，就可能将已没有接收方的 workflow 标记为 `mutation_connected`，导致之后合法重试遭拒。review 确认的是可到达的生命周期缺口，不是已观察到的生产事故。
- 修正与验证：Actor 完成时对 pending reply 调用依赖提供的 `RpcReplyPort::is_closed()`，在 reply 关闭或 shutdown 时拒绝并丢弃候选 workflow；仅在接收方仍有效时发送成功响应并于同一 handler 同步 attach。测试用登记回执确定首个连接已排队，再取消调用方；`cancelled_pending_application_workflow_does_not_poison_connection` **1/1**，完整 Core Lifecycle 集合 **79/79**。
- 防复发：Actor mailbox 代为等待外部回执、事务确认或 connection 时，副作用前检查接收方/取消 token；shutdown 也必须消解挂起请求。并发测试需用明确的登记/ack 屏障确认请求已进入 Actor，再测试重复、取消和恢复，不能只依赖 `yield_now` 或不相关 mailbox barrier。

### LESSON-20261115-008：Actor 暂借工作流时必须保留异步失败回执

- 日期与时区：2026-11-15 US/Pacific。状态：Mitigated（在合并前由独立审查发现并修复；没有观察到生产故障）。
- 证据：启动重试先将 target 置为 Pending，再在 Actor 外异步申请 Service transition lease。期间 Actor 可以处理其他请求并暂时取走 ApplicationWorkflow；lease 失败回执若在此时到达，直接检查 `workflow: Option<_>` 会静默丢弃失败。target 此时没有 `next_attempt`，所以后续也不会触发 retry。该缺口由独立审查沿可达 Actor 时序确认。
- 修正与验证：Actor 暂存 workflow 缺席期间的 lease failure；Completed 归还 workflow 后应用 dependency wait 并从当前 target 安排下一次尝试。新增 Actor 级 `startup_retry_lease_failure_is_drained_after_actor_operation_returns`，实际阻塞 lease 与 Core Stop 以强制该交错；Core Lifecycle 测试集合 **82/82** 通过，`cargo check --tests`、Rustfmt 与 `git diff --check` 通过。真实系统 Service lease 并发时序仍没有桌面/系统服务 E2E 证据。
- 防复发：Actor 把独占状态借给长时间异步任务时，外部 admission / lease / probe 的失败结果不能依赖该状态当时仍在 Option 内；要将结果排队至 owner 归还后处理，并测试“任务 in-flight、Actor 处理其他消息、外部失败后恢复”的时序。

### LESSON-20261116-001：Service 启动失败回退要检查交接后的 Core owner

- 日期与时区：2026-11-16 US/Pacific。状态：Mitigated（独立复审发现；新增真实 ApplicationWorkflow Actor 路径回归，修复前失败、修复后通过）。
- 基线与根因：父提交 `b282c47c576ec9d231766e6d2dae0ce42112fed0`；ref `59724e85c34abb6995c22d101c876cc06dc16576`。启动逻辑在 owner plan 之前保存 `initial_owner`，但 `AdoptService` 会把选中 host 从 Local 改为 Service。首次 Service reconcile 失败后的 fallback 错误地仍要求 `initial_owner == Service`，因此 Local→Service 接管会漏掉 Service 失败后回退；ref `application_workflow/startup.rs::reestablish` 按失败后的当前 host 判断。
- 可复现证据：新增 `client::core_lifecycle::tests::startup_adoption_falls_back_when_service_reconcile_fails`，起始状态为 Local stopped、Service ready，执行 AdoptService 后注入 Service reconcile 失败。修复前返回 `ReadyDegraded`（`startup Core reconciliation failed`），本地 host 没有完成 fallback。
- 修复与验证：失败后重新读取 Core status，仅当当前 owner 可确认仍为 Service 且结果不确定标志未置位时，才走 `release_service_owner` 的 conditional owner fence、fresh Service probe 和 Local reconcile。修复后该回归 **1/1**、Core Lifecycle 集合 **83/83**、startup 规则集合 **8/8** 通过；`cargo check --tests --offline --locked`、Rustfmt、Markdown Prettier 和 `git diff --check` 通过。使用 fake Core/Service port；未运行真实 Service、TUN、桌面 E2E 或跨平台验证。
- 防复发：每个 handoff 后若决定是否进行有副作用的 fallback，依据必须是交接完成后的新鲜 owner 证据，不能复用计划开始前的 owner 快照；给每个可改变 owner 的 plan 分支覆盖“交接后失败”路径。

### LESSON-20261116-002：LiveAttempt 隔离必须保留纯设置写入和原尝试

- 日期与时区：2026-11-16 US/Pacific。状态：Mitigated（完整 Client 首轮发现回归；修复后目标 actor 用例及完整 Client 集合通过）。
- 证据与根因：初次运行 `cargo test --manifest-path backend/Cargo.toml -p chimera --tests --offline --locked client:: -- --test-threads=1` 时，389 项通过、`client::core_lifecycle::tests::preexisting_uncertain_runtime_blocks_startup_mutations` 失败。新增 LiveAttempt actor gate 虽阻止了运行时修改，也意外挡住 `reject_pending_for_uncertain` 既有放行的 source-only Service Mode patch；仅增加 gate 放行仍会让通用执行器创建新的 Lifecycle attempt 并覆盖原 unresolved attempt。
- 修正与验证：actor gate 明确保留 `CacheStartupUnsettled` 和无需 runtime reconcile 的应用配置 patch；执行这种 patch 时保留原 unresolved attempt，不创建或结算 Lifecycle attempt。原生产 actor 回归 **1/1**，LiveAttempt 新增用例 **4/4**，最终完整 `client::` 集合 **392/392** 通过。
- 防复发：加入新的 recovery admission gate 时，逐项沿用既有 actor gate 的例外，并验证被允许的 side effect 是否会替换当前 recovery owner。必须通过生产 actor 测试检查“运行时仍隔离、纯配置写入仍可用、原 unresolved attempt 仍保留”；只直接测试 gate predicate 不足以覆盖所有权回归。

### LESSON-20261116-003：Actor 拒绝重试后要保留恢复入口和下一次 deadline

- 日期与时区：2026-11-16 US/Pacific。状态：Mitigated（独立复核找到可达队列时序缺口；真实 ApplicationWorkflow actor 回归通过）。
- 证据与根因：复核发现 deferred Profile timer 会先把 target 设为 Pending、清空 deadline，再进入 mailbox；若 source attempt 变为 unresolved，recovery gate 拒绝该命令会留下永不再调度的 Pending target。复核还确认 SourceDecision / Mutation 的显式 RecoverCore 只有内部通知入口，通用 CoreLifecycleClient reconcile 会被新 gate 拒绝。新增的 actor 回归又发现 shutdown 虽在 gate 中放行，却进入普通生命周期分支并触发“覆盖 unresolved attempt”的断言。第一次 retry 回归测试只注入 target、没有把 retry request 放进 actor queue，修正测试准备后才覆盖到真实拒绝路径。
- 修正与验证：actor 在已有操作、排队操作或未解决 attempt 期间不启动 deferred retry；pending retry 被 recovery/startup-owner gate 拒绝时重新安排未来 deadline，不调用完成路径或扣减预算。匹配的 `Reconcile` 通过现有 `RecoverCore` + `recover_after_reconcile` 继续恢复；shutdown 允许排空但保留原 attempt。`explicit_reconcile_keeps_committed_profiles_active_after_deferred_retry_recovery` 验证真实 source 决策、pending retry 拒绝后 deadline 仍在未来；`unresolved_live_attempt_isolated_until_explicit_reconcile_recovery` 验证运行时命令隔离、纯设置 patch 保留原 attempt、常规 reconcile 清理 Lifecycle attempt。两项定向回归各 **1/1** 通过。
- 防复发：异步 timer 触发的工作必须等 Actor admission 后再消耗重试状态；被隔离 gate 拒绝时要恢复调度，测试应把请求送进真实 mailbox。对每种 unresolved origin，沿用户可调用的 reconcile/recovery API 验证可达恢复；shutdown 既要被 gate 放行，也要在 workflow 执行层保留正在恢复的所有权状态。

### LESSON-20261116-004：当前配置成功协调后不能再恢复旧运行时基线

- 日期与时区：2026-11-16 US/Pacific。状态：Mitigated（独立复核发现；新增 actor 回归确认持久化 Profiles 仍是最终运行配置）。
- 证据与根因：独立复核发现 CommittedTarget deferred Profile attempt 的普通 `Reconcile` 先将当前已提交 Profiles 应用到运行时，随后 `recover_previous` 却按旧 mutation baseline 回滚；actor 完成回调再清掉 retry target，运行时会与持久化 Profile 不一致且没有重试记录。
- 修正与验证：区分“已成功协调当前配置”的恢复入口与 TCC 变更边界恢复。成功的 `RecoverCore` / unresolved `Reconcile` 只有在 source 决策达到 `Committed` 或 `Aborted { Restored }` 后才清除旧 live attempt 与 deferred target；`Undecided` 和 `Aborted { NeedsRecovery }` 保留恢复 owner。若新 mutation 边界遇到未解决的已提交目标，则要求先显式协调当前配置。实际 CoreLifecycle actor 测试注入持久化 Profiles snapshot，记录 Core 最终 active Profiles，并确认旧 `Stopped` baseline 没有触发 Stop；同时暂停持久化 owner，证明 source 决策仍未定时 reconcile 会失败并保留 attempt，source 提交后再次 reconcile 才应用新 Profiles；另通过注入 source 写入与资源恢复失败，确认 `Aborted { NeedsRecovery }` 在运行时 reconcile 后仍保留 attempt。`explicit_reconcile_keeps_committed_profiles_active_after_deferred_retry_recovery`、`reconcile_preserves_an_undecided_profile_source_attempt_until_commit` 与 `reconcile_preserves_a_profile_source_attempt_after_resource_recovery_failure` 定向回归各 **1/1** 通过。最终完整 `client::` 集合 **395/395** 通过，`cargo check --tests` 与 `cargo clippy --all-targets` 退出 0（包含仓库既有 warnings）。
- 防复发：恢复前先明确当前运行时是 baseline、transaction candidate，还是刚成功应用的持久化目标；不能让后续 actor cleanup 掩盖错误回滚。测试应通过用户可达的 reconcile 入口同时检查 source snapshot 与实际运行目标，单看 live/deferred 状态清空不足以证明恢复正确。

### LESSON-20261116-005：新增测试前先读项目测试规范

- 日期与时区：2026-11-16 US/Pacific。状态：Mitigated（测试写入后发现流程顺序遗漏；已读规范并完成复核）。
- 证据：Stage 4u 已先添加/改写 Core Lifecycle actor 回归并运行，之后才读取 `docs/testing/README.md`；这违反仓库要求在新增、修改或审查测试前先读规范。
- 处理：随后按 T01/T02 检查测试契约与断言来源，测试通过实际 CoreLifecycle actor、持久化 Profiles snapshot 与 fake Core 观察最终 active Profiles；将测试名改为说明行为的 `explicit_reconcile_keeps_committed_profiles_active_after_deferred_retry_recovery`。测试**只证明 Rust actor/adapter fixture 边界**，不声称桌面 UI、冷启动或真实 Service 已覆盖。
- 防复发：任务开始时先读取测试标准，再设计测试契约并编写用例；既有测试或之前的相似测试不能替代规范阅读。

### LESSON-20261116-006：首次编译后再记录目标测试结果

- 日期与时区：2026-11-16 US/Pacific。状态：Mitigated（首次定向编译失败，补齐导入后完整相关验证通过）。
- 证据与根因：新增 AppliedVerdict 确认/恢复 helper 后，首次运行 `cargo test --manifest-path backend/Cargo.toml -p chimera --lib --offline --locked client::application_workflow::tcc::tests::failed_profile_confirmation_replays_the_committed_candidate_before_next_mutation -- --test-threads=1` 在编译阶段报告三个 `.context(...)` 调用不可用，原因是 `tcc.rs` 遗漏 `anyhow::Context` trait 导入；测试断言尚未执行。
- 修正与验证：补充 `anyhow::Context` 导入，重新运行 TCC 集合 **13/13**、LocalRuntime replay **1/1**、完整 `client::` 集合 **396/396**、`cargo check --tests` 和 `cargo clippy --all-targets`，均退出 0。
- 防复发：新增扩展结果类型的异步 helper 时，先执行对应目标测试的实际编译与断言；编译阶段错误必须单独标记，不能记作测试断言失败或通过。依赖扩展方法时检查 trait 导入。

### LESSON-20261116-007：CoreLifecycle actor 内不能等待已排队的 host lease

- 日期与时区：2026-11-16 US/Pacific。状态：Mitigated（独立复核确认存在并发缺口；改为非等待式 admission 并增加回归，没有观察到生产事故）。
- 证据与根因：Stage 4v 首版在 Profile TCC 的 CoreLifecycle actor 命令内直接停止旧 Service owner；`CoreFacade::retire_service_core` 的调用约定要求持有 `HOST_TRANSITION_LOCK`，但 ProfileMutation 没有预先取得 lease。Service/health transition 可能先持有该锁并排队等待同一 actor，若 TCC 在 actor 内等待锁，会形成环形等待；单纯的 fresh probe 与 owner token 不能代替 host-transition 序列化。该缺口由独立静态复核确认，未有真实并发事故证据。
- 修正与验证：TCC 改走 `ProfileRuntime::try_release_service_owner`，经 `ServiceLifecyclePort::try_begin_transition` 到 `CoreFacade::try_begin_service_transition` 用 `HOST_TRANSITION_LOCK.try_lock()` 非等待式获取 lease；若 Service helper 已结束，则 `ServiceCommandActor::try_reap_finished` 用 `Mutex::try_lock` 检查并只 join 已完成的 helper，不等待 Service actor 或额外运行 probe；若 helper 仍运行则保留 verdict 并报告可恢复失败。这样后续 TCC retry 无需依赖另一条 Service command 才能清除 stale `outstanding` 标志；启动路径继续使用进入 actor 前已取得的普通 lease。`timed_out_helper_refuses_overlapping_mutation_and_false_stop_proof` **1/1** 证明完成 helper 回收不额外 probe，完整 facade 集合 **12/12** 证明释放 helper 后 try-path 能自行重试成功；完整 `client::` 集合 **396/396**，TCC **13/13**，LocalRuntime replay **1/1**，`cargo check --tests` 和 `cargo clippy --all-targets` 均通过。
- 防复发：CoreLifecycle actor 执行期间若需跨 Service/Local host transition，必须沿统一 lock/mailbox 顺序传入已有 lease；若无法预先取得，只能使用明确非等待式 try-acquire 并保留可恢复状态，不能在 actor 内等待一个可能由排队 actor 请求持有的 lease。测试应同时证明 lock busy 时快速失败和释放后可取得，不以单独 owner fence 代替 host-transition lease。

### LESSON-20261116-008：Service owner follow-up 必须响应 readiness 的两个方向

- 证据与根因：完整 `client::` 测试首次运行 **397 项通过、1 项失败**。`startup_recovery_evidence_detects_same_generation_probe_recovery` 仍断言同一 `ready_generation` 的 probe failure 恢复不触发 follow-up；但 phase 从 Unknown 变为 Ready 本身已经改变 readiness，即使 generation 没变也必须重新评估 owner。旧断言只覆盖 generation 推进的单向信号。
- 修正与验证：将 probe recovery 断言改为 readiness 改变会触发 follow-up；增加的 actor 集成用例覆盖 Service 就绪后 Local→Service、Service 失效后 Service→Local 的顺序，以及没有显式 stop intent 的 stopped Local 会跟随 Service readiness。复核后 `cargo test -p chimera --lib client:: -- --test-threads=4` **416/416** 通过，完整 Tauri 单元测试 **983/983** 通过（另 1 项忽略；已配置仓库指定 pnpm）。
- 防复发：readiness 事件应比较前后 phase/readiness，而不是只观察 `ready_generation` 增长；手动恢复到相同 generation 也要触发 owner 重算。测试至少覆盖 Ready→Unavailable 和 Unavailable→Ready，并验证对应的 Core owner handoff。

### LESSON-20261119-001：Daily Manifest 提交要保护并发 HEAD 更新

- 证据与根因：[Daily Run 44450684852](https://github.com/MFSGA/Chimera/actions/runs/44450684852)，触发 SHA `2eff6880eae341ecf726516be7c5e2d3e6627d30`，`Generate Manifest` Job `135313569932`。清单生成、变更检测及 pre-commit Prettier 均成功；`git commit` 创建的 `95f911e0905f6de912a8632ac549266b96b223a3` 未经签名，`git push` 被 `GH013: Commits must have verified signatures` 拒绝。`Generate Manifest V1` 成功，是因为未发生清单变化，提交步骤被跳过；此次没有失败时 UI 截图或测试 artifact，故障本身是纯 Git 分支保护问题。
- 与上游比较：本地 `ref/` 为 `c4b35e04870a9caa53f21d10af6fcfde4a6f4c01`。当时 master 启用了 Verified 签名规则，故 Daily 使用 GitHub GraphQL `createCommitOnBranch`，并用 `expectedHeadOid` 阻止过期定时任务覆盖较新提交。
- 修正与验证：当时的实现只发布 `manifest/version.json`，不自定义 author/committer，并由 GitHub 自动签名；mock GitHub API 测试 **4/4**、Manifest Node 全套 **8/8** 及 Manifest 类型检查、Prettier 均通过。
- 后续决策（2026-11-23）：正式发布 Run 45124851919 的普通 Bot commit 被同一签名规则拒绝。按维护者指示，仓库原 `signed-linear-master` ruleset（现名 `linear-master`）已移除 `required_signatures`、保留 `required_linear_history`；Daily 的 GraphQL 写入仍保留 `expectedHeadOid` 并限定只写清单，但不再检查签名字段。此次未重新触发发布。
- 验证边界与防复发：应检查 GitHub 实际 ruleset 和精确失败步骤；本地测试只能证明 GraphQL 参数、内容编码、正确分支、失败反馈和跳过策略，不能证明远端规则或发布成功。master 当前不要求提交签名；发布仍需单独运行 Publish 并观察 tag、draft Release 与后续构建结果。

### LESSON-20261119-002：桌面 E2E 设置外窗尺寸不等于 WebKit 内容视口宽度

- **证据**：2026-11-19 NixOS 独立 user/net/pid namespace + Xvfb 的 `proxies-main-layout.e2e.ts` 首次运行，截图在失败时直接捕获并实际打开：页面已经展示 Proxies 空态、图标与 Profile 跳转按钮；`browser.setWindowSize(1240, 638)` 后 `window.innerWidth === 1189`、`innerHeight === 611`，使 line 86 `>= 1200` 断言失败。真实 WebKitGTK 截图和失败前的 DOM 几何一致，其他页面功能尚未在该断言后检验。
- **修正和证据**：测试只把外窗请求调到 1270×700，**不调整任何被测 viewport、容器、字体、空态、溢出或导航断言**。同一隔离 WebKitGTK driver 重跑真实 `proxies-main-layout.e2e.ts` **2/2 通过**，包括点击 Profile 跳转。Rules 实机 `rules-main-layout.e2e.ts` **4/4 通过**；独立 `proxies-node-main.e2e.ts` 被 Profile activation 的 Runtime applied receipt 检查拦截，真实应用日志明确 Service probe `Unknown` / 未确认 owner，不能声称节点点击失败或通过。
- **防复发与边界**：必须以 `window.innerWidth/innerHeight` 校验目标内容尺寸，外窗请求尺寸需预留 GTK/OS chrome 的空间；不要降低布局阈值或跳过失败的 UI 用例来变绿。对于依赖 Runtime 的测试，`committed` 不等于 `runtime:applied`，当 Service 状态 Unknown 时保持 fail-closed 而非伪造 applied receipt。测试运行时仍有辅助桌面服务 glibc 不兼容警告，未观察到它影响已通过的布局测试。

### LESSON-20261119-003：隔离桌面 E2E 的 Service 身份与自动激活回执必须真实验证

- **证据与根因**：2026-11-19 在 NixOS 的专用 user/net/pid namespace + Xvfb 运行 `proxies-node-main.e2e.ts`。最初 `unshare --map-root-user` 把测试用户映射为 namespace 内 UID 0，`chimera-service status --json` 通过 `service_manager::ServiceManager::native()` 查询系统 Service 返回 exit 1；应用日志明确 `ServiceActor` 状态 `Unknown`，启动安全门禁拒绝并行启动 Core。改为 `unshare --user --map-current-user --keep-caps --net --pid --fork --kill-child --mount-proc` 后保留原 UID1000，既能只在隔离 namespace 启用 loopback，又让**真实** CLI 返回 `not_installed`，并通过 CoreLifecycle 正常启动，不是伪造服务状态。
- **参考实现与测试缺陷**：固定 `ref@c4b35e04870a9caa53f21d10af6fcfde4a6f4c01` 的 `client/mod.rs::create_profile` 在 `current=None` 时自动调用 `set_current_if_none`，而 `client/profiles.rs::set_current_commits_without_runtime_work_when_reselected` 明确同 UID 再选择只变更文档、不触发 Runtime；当 Core 尚未启动，实际 `create_profile` 返回两个 `runtime:unchanged` receipt，原 E2E 却对重选操作强制要求 `applied`，误判为激活故障。现按真实 `profiles.current` 判断自动激活路径，检查初始真实 receipts，使用生产 `restart_sidecar` 协调已选配置，并验证 `get_core_status === Running` 及 `get_proxies` 可读到本次合成节点后才执行 UI 交互。**没有放宽已运行 Core 的实际验收条件，也没有跳过失败断言。**
- **失败时截图与修正**：首次达到真实节点页面的 E2E 为 4/7 通过。失败当时的 screenshot 和 WebDriver HTML 显示组状态确实可见，但 `GroupMeta` 同时包含 `aria-hidden` 的隐藏布局测量行，测试误选全局第一个 `proxies-group-status`；将测试定位到可见行。新 `proxy-node-card` 标记未进入旧的原生 E2E 程序（Rust binary 内嵌的是较旧 Vite build），改为严格先 `web:build` 再编译 e2e-feature Rust 产物。拖拽测试按上游 `Distance(8)` 先在源节点内移动超过激活阈值，再以 WebDriver W3C pointer 移动到目标文件夹标题，只有布局确实持久化并在刷新后保持才通过；另外增加拖拽失败时**清理前**截图/HTML，避免 after hook 恢复布局导致证据失真。
- **真实复验及边界**：在快进到 `master@bc97e3e3` 且固定 `ref@c4b35e04` 后完整执行 `pnpm e2e:tauri:build` 成功（前端构建随后 Rust E2E），隔离 WebKitGTK 605.1.15 中节点详情 7/7、Rules 4/4、Proxies 空态 2/2，**共 13/13 通过**，包含点击切换代理、共享历史 Tooltip、查询、窄屏搜索、菜单移动及指针拖拽持久化与恢复。embedded WebDriver 的 pointer event 不是可信的实体鼠标输入；结果不覆盖物理输入、生产 TUN、联网传输、其他 OS 或未来 `proxy:write` 远程授权。独立 Xvfb 的 DBus 桌面辅助服务仍出现 glibc 2.42/2.43 警告，但没有阻断目标 E2E。
- **预防**：对桌面隔离环境先真实探测 Service 和用户身份；把 `committed`、`runtime:unchanged`、`runtime:applied` 和 `Core Running` 区分清楚；E2E 必须确保最新前端资源已打包进当前 native binary；包含隐藏测量 DOM 的组件应断言可见控件；DnD 应证明真实目标及持久化，而非只看合成事件已发送。

- **追加的最新 SHA 复验**：远端先后快进 `bc97e3e3` 到 `ac0d4e04`，新提交仅调整 Runtime/设计文档；完整重新构建包含最新前端的 native E2E 后，三套 Linux WebKitGTK 实际运行再次分别 **7/7、4/4、2/2**，合计 **13/13**。保留原始失败及旧 SHA 的测试证据，不能跨 SHA 直接继承结果。UI 源码仍在本地未提交。

### LESSON-20261119-004：测试点击导航必须等待嵌套过渡动画稳定；重定向不能用旧路径恒等断言

- **真实问题**：2026-11-19 Proxies 详情路由迁到上游的 `/main/proxies/group/$name` 后，E2E 从侧栏 WebDriver 点击进入新页面，但仅等待 `location.pathname` 和页面文字。首次失败截图中 `AnimatedOutletPreset` 正在混合前后两层内容，导致 `buttonInViewport=false`，后续延迟历史 Tooltip 也未显示。此前用 `openMainRoute` 辅助跳转时会等待动画，但单纯改成真实用户点击漏掉了这一步。
- **修复及反例**：保持真实侧栏点击，在 URL 进入目标路径后调用现有 `openMainRoute(sameCanonicalPath)` 检查嵌套 outlet 的稳定性；**输入路径已是目标路径，因此它只等待不再次导航**。测试仍严格断言卡片尺寸/点击可达/历史悬浮，不删测试不加无理由固定 sleep。兼容旧路径验证初次使用 `openMainRoute(oldPath)`，该辅助函数本就拒绝路径变化；改用浏览器直接打开旧书签 URL，再断言 redirect 最终 pathname、新页面及保留下来的 `?q=SOCKS` 真实过滤效果。
- **复验**：`master@ac0d4e04`，固定 `ref@c4b35e04`，先完整重构前端 + E2E Rust，再在独立命名空间的真实 WebKitGTK/Mihomo 中执行 8 个 Proxies 节点用例，**8/8 通过**。链接兼容无需后端变更，也不涉及用户配置。保留前几轮失败截图与日志；Windows/macOS 真机深链接和 OS 级协议处理尚未在本轮验证。

- **最新 Runtime 重建复验**：远端又增加 `4f28cbc7`、`deaca068`（仅 Backend Runtime/设计文档），完成无交叉的主线快进并恢复 UI 工作区；在 `master@deaca068` 上重新执行完整前端 + E2E 原生构建后，隔离 WebKitGTK 真实测试再次取得 **8/8 + 4/4 + 2/2 = 14/14**，无系统代理/TUN/Service 的宿主改动。未将上一 SHA 的通过结果直接移植到当前 SHA。

### LESSON-20261120-001：延迟测试要区分请求失败和测试完成但延迟为零

- **事实与参考**：`ref` 的 Proxies 延迟测试逻辑将错误交给全局 IPC 翻译层 `error_clash_read_delay_test_failed`；Chimera 新 Main UI 的 Native Core API 本身已经处理实时 group URL、expectedStatus、provider、成员权限和固定组并发，若前端再复写这些参数会造成与后端失配。用户真正遇到的缺口是两条延迟测试 `useBlockTask.execute()` 失败时没有 UI 捕获、会留下未处理异步异常和不可见失败。
- **修正**：保持 Core 的实时判定，按上游五语同名键添加本地化错误提示；分组测试成功完成才发出短暂成功状态，异常会保留 error task 状态而非显示绿灯；单节点按钮捕获并显示同一错误，阻止事件传播到父级节点卡片以免误选。**区分测试接口成功（哪怕延迟为 0）与网络请求/IPC 真正失败（throw）**，不能凭 `delay===0` 推断调用失败。
- **真实 E2E 证据**：在网络命名空间隔离的 WebKitGTK 与真实 Mihomo 上，合成不可达的 SOCKS5 节点导致整组及单节点真实 native 测试均返回 error；两项 E2E 检查通知可见、不显示成功、节点选中没有被内部按钮点击改动并恢复原选择。首次增强套件节点 10/10、相邻 Rules 4/4、Proxies 空态 2/2 全部通过；收紧为离线节点必须返回 error 后，重新执行节点 E2E 10/10 成功，连同同版相邻 6 项合计 16/16。Linux 测试不覆盖外网成功分支或 Windows/macOS 平台，Core 安全约束与 IPC 接口均未修改。

- **2026-11-20 最新基线独立重测**：快进 `fc50370d` 至 `5bbeec75`（只变动 Runtime 启动流程与文档）后，完整重建 E2E native binary、再次独立运行 Linux WebKitGTK 套件，结果 Proxies 10/10、Rules 4/4、Proxies 空态 2/2，**最新 SHA 总计 16/16**。本轮 Proxies 套件用时 1m03.8s，上一基线约 20.2s，另有 mixed port 未确认一次警告；因 Core 后续 Running、UI 测试全过，记录为待排查的启动时序/性能线索，而非凭时长推断 Runtime 必然有错误。严格区分跨 SHA 测试证据。

### LESSON-20261120-002：Provider E2E 不应绕过 Core SAFE_PATHS，更新失败不能被 Task 记录为成功

- **反例一（Native 安全约束）**：真实 `providers-detail-main.e2e.ts` 初次使用临时 `app/config/providers-detail-fixture` 作为 `file` Provider 绝对路径，`create_profile` 虽落盘，但自动激活候选检查拒绝，返回 `committed_degraded: profile_auto_activation_failed`，具体为 `path is not subpath of home directory or SAFE_PATHS`；工具链报告的 allowed paths 明确包含独立 `app/data`。因此测试应把文件放入运行时允许的隔离数据目录、验证实际资源被 Core 读取，而不是修改 `SAFE_PATHS`、丢弃状态检查或假造 Provider API 返回。修正后真实 Linux WebKitGTK + Mihomo 详情测试 **2/2 通过**，可见 Proxy 与 Rule Provider InfoCard，测试清理保留原始配置不变量。
- **反例二（UI Task 误成功）**：三个 Provider mutation Hook 原先 `catch` 中显示失败对话框后直接返回；`BlockTaskProvider.run()` 认为 Promise fulfilled，给真实拒绝的 Native 操作写入 `success`。现在三条 Hook 通过统一 `runProviderAction` 报错并保留原始 rejected Promise，即使错误对话框自身失败也保持原始拒绝；卡片 click handler 捕获已通知的错误，避免未处理异步异常。纯单元测试覆盖操作成功/失败/通知失败，且详情 UI 按 ref 恢复专用健康检查文案和当前语言相对时间。未把请求成功视为资源肯定更新；其网络/文件持久化结果需另行验收。

- **2026-11-20 后续最新 SHA 桌面复验**：CoreLifecycle 新增启动协调提交后同步本地到 `7b61f150`，完整重构原生测试应用，真正隔离 WebKitGTK/Mihomo `providers-detail-main.e2e.ts` **2/2**、`providers-main-layout.e2e.ts` **2/2**，合计 **4/4**。新 Runtime 的启动等待较长、存在一次 mixed port 未确认的警告，但随后 Core Running、Profile/Provider UI 正确、清理成功；保留为另案性能与启动时序排查，不从 UI 测试反推出 Runtime 无性能问题。

### LESSON-20261120-003：Providers 列表批量更新必须保留失败，真实网络资源才是 UI 刷新的证据

- **问题**：详情卡片的 Native 更新失败已经通过 `runProviderAction` 保留拒绝，列表单项/分组 `Update All` 却仍存在未处理 Promise 或 `catch` 吞错，让失败的 `useBlockTask` 最后显示成功。现复用同一纯操作边界，并在点击入口处理已向用户报告的错误。API 本身由 Chimera Native Interface 发起并继续维护既有查询缓存失效。
- **正向 E2E**：启动受控环回 HTTP Server（不依赖互联网），让真正的 Mihomo 加载 HTTP Proxy 和 Rule Provider。通过前端可见按钮请求不同版本 YAML，服务端记录请求，Core 查询权威数量从 1→2→3，页面无需刷新自行显示更新值。这样可抓到“按钮触发了但下载未发生”、“Core 已更新但 React Query 缓存没刷新”和“内层刷新误跳转”三类回归。
- **负向 E2E 与工具限制**：HTTP 503 被真实 Native mutation 拒绝，用户看到 OS 原生错误对话框；必须正确使其关闭才能观察 `useBlockTask` 最终 error。隔离 Xvfb 没有窗口管理器，直接 `xdotool key --window ID Return` 虽然命令退出 0，但实际未关闭对话框，属于测试驱动假操作。改为先查询正确标题的已显示窗口、`windowfocus` 后发 Return，真实业务 Task 随后进入 error，Core 保留上一成功版本。Linux/X11 E2E **5/5**；Native Dialog 关闭测试在非 Linux/X11/无 xdotool 环境显式跳过，未提供跨平台 Dialog 覆盖。切忌把缺少测试驱动能力当作产品拒绝失败或强行模拟成功。

- **2026-11-20 最新 `885fb90b` 复验**：CoreLifecycle 新提交到来后，仅安全 FF Remote Runtime 而不修改业务；完整重新构建 Tauri E2E native binary，真实 HTTP Provider 详情/单项/批量及 HTTP 503 两条失败路径 **5/5** 均通过。旧 SHA 下相邻详情 2/2、空态 2/2 不能冒充新 Runtime 的测试。更新错误 task 状态和缓存回读必须以真实回包/权威 Core 查询/本地 HTTP 请求联合证明。

### LESSON-20261120-004：Main Connections 对齐 ref DataPage 时保留 Legacy 行为

- **组件复用边界**：ref Connections Main 用 DataPage、DataPageSurface、底部浮动 dock 和 SearchField(glass)；Chimera 的 ConnectionsContent 还供 Legacy 使用。为 Main 显式启用 referenceLayout，Legacy 默认保留原有 ConnectionsToolbar 和布局；虚拟表格追加 ref useDataPageBottomInset，Legacy 无 DataPage Provider 时仍为零，避免一次 UI 迁移改变旧版行为。
- **定位和真实画面**：DataPageSurface 和 GlassControlGroup 的显式 data-slot 会覆盖组件默认 data-slot；应保留必要的默认 ref slot、为 Main 容器另设定位。Linux WebKitGTK 在请求外层 1240px 窗口时实际内容区只有 1189px；原测试固定要求 >=1200 属于无效环境假设，而 dock 实际 y=560、page bottom=612，正确位于底部。用页面相对几何而非屏幕硬编码判断浮动位置。Legacy 相邻 header.bottom/viewport.top 的小数像素误差约为 0.00001px，使用 1px 容差而不放宽高度和工具栏遮挡等其它条件。
- **发布验证**：Main 4/4、Legacy 3/3、Native detail 1/1 的真实隔离 WebKitGTK E2E 全部通过，Connections model 9/9、全仓 TS、Lint、生产构建通过。Chimera 尚无 ref 的 proxy:write 前端 capability hook，本轮不伪造授权或扩大现有关闭连接操作，另案适配。

- **2026-11-20 最新 fd507823 基线验证**：Runtime 队列提交安全快进后，完整重建 Native E2E 可执行程序，真实 Linux WebKitGTK Main Connections 4/4、Legacy Connections 3/3、Native Detail 1/1，合计 8/8，通过且退出码 0。不能将旧 SHA 的证据冒充最新启动协调版本；不将 Main 浮动 dock 的 UI 合规扩展成 proxy:write 权限契约已经完成的结论。

### LESSON-20261120-005：Connections 真实虚拟表格、有效 Core 监听端口和 WebKit 输入边界

- 仅迁移 DataPageBottomInset 不代表 ref 的 Connections 虚拟表格已全面对齐：上游为 44px 真实物理 tr、上下 spacer 和 40px 表头，本地原为 36px 加每行 CSS translateY。已按 ref 迁移，并在真实 Linux WebKitGTK 下用 48 条实际代理长流滚动、检查 DOM 可见子集和 top spacer；最后通过 Close All UI 真实关闭全部流，保留 Legacy 共用表格兼容。
- 受管理 Clash Guard mixed_port.fixed 会覆盖 Profile 字面 mixed-port；Core Running 时测试直连 Profile 申请的 27897 报 ECONNREFUSED，实际生效端口是 7890。正确做法是经 Native clash_api_get_configs 查询真实监听端口，等待有效监听，然后连接，禁止为测试放宽 Guard。
- WebKitGTK WebDriver doubleClick 返回后没有实际派发 DOM dblclick，不可认定产品行双击已坏，也不可通过 dispatchEvent 合成事件假装真人点击。改用 ref 的真实右键菜单入口，确认详情 UI、关闭单条 Native 连接与关闭全部连接都实际终止了 HTTP 流；双击需要有合适驱动时另测。
- 本轮原生非空 4/4、Main 4/4、Legacy 3/3、Native Detail 1/1 合计 12/12 通过，单元 9/9、Harness 44/44，全仓 TS、Lint、构建通过。不得扩大为跨平台权限、性能或长期网络验收结论。

### LESSON-20261120-006：ref RPC capability 不能伪造成 Chimera Tauri 授权；历史记录测试须用真正的 Core

- ref 的 proxy:write 来自 RPC describe Principal/Permissions/Commands、AuthBootstrapGate，而 Chimera 当前只有本地 Tauri IPC；不应创建硬编码 true 的授权 Hook。前端按钮显隐也不是服务端权限拒绝。需在引入远程/多主体 RPC 的后端契约后再迁完整 capability。
- 详情字节与速度需要通过共享 formatBytes 和 informationUnitSymbols 适配语言，仅对直接 filesize 的单位做等价显示不代表已对齐上游。
- 真实 48 条 Core TCP/HTTP 流关闭后从原生 Traffic Store 查询 Close history，实际点击 Closed/All 标签、右键 View Details，并验证历史行无 Close Connection 能力。Linux E2E 本轮 5+4+3+1=13/13；未执行跨平台 Native 授权或双击验证。

- **最新 Reconciler 基线回归**：安全快进至 0f838d75 后重新构建 Tauri Native E2E，真实 live 5/5、Main 4/4、Legacy 3/3、detail subscription 1/1 总共 13/13 通过。跨模块重构后需验证 Profile 激活与真实 Core 流程，而非沿用旧版 SHA 的截图或测试结果。

### LESSON-20261122-001：CI 中的绝对路径测试必须使用平台本机路径

- 证据：CI Windows Lint 的 Test backend workspace 在提交 `322bee21`（run `45067708384`）实际出现 `migration_child::tests::rejects_unexpected_args_and_child_paths_outside_absolute_roots` 失败：测试原先把 `/tmp/config`、`/tmp/data` 和 `/tmp/result` 当作合法绝对路径。Windows 的 `Path::is_absolute` 正确拒绝这些 Unix 式路径；其余 1211 项 Tauri 单测通过，不是生产安全检查应该降级。
- 修复原则：只修改测试输入，使用 `tempfile::tempdir()` 在当前运行平台构造绝对路径，同时检查任一相对路径被拒绝、三个绝对参数可解析且解析结果不失真。保留生产 `PathBuf::is_absolute()`，不为 CI 关闭路径校验。
- 验证边界：macOS 上目标 Rust 测试通过；Windows runner 的回归必须等修复提交触发新的 CI 后核对。上一轮 E2E smoke 的 legacy Profile 创建卡在 UI loading，虽然日志中可看到后续 CoreLifecycle 版本冲突，但目前无法证实根因，须继续使用失败时刻截图、原生日志和测试阶段标记定位，不绕开真实创建流程或把测试超时调高当成修复。

### LESSON-20261122-002：Profile E2E 必须等待可见创建操作完成后再修改同一资源

- 证据：Windows Tauri E2E run 45067708381 的 proxy-localization.e2e.ts 第309行是 save_profile_file，而不是点击 OK。创建后的 get_profiles 可读取新增 UID，但失败截图仍显示对话框和 OK loading；原生日志报告 execute/sync 超时。此前两轮 45062874258、45064250656 均同样失败。这说明测试可能在创建 UI 未结算前执行文件写入，不能仅凭截图确认具体 Rust await 的根因。
- 测试修复：真实点击创建后先等待对话框名称输入框消失（ProfileDialog 只有 create.mutateAsync 完成后才 onClose），再读取 UID、保存文件、清空选择并通过用户点击激活。保留 UI/后端断言和测试资源恢复，并分别记录脱敏阶段日志。未增加脚本超时、跳过创建或修改生产代码。
- 验证边界：E2E TypeScript 检查已通过；在本轮修复之前的最新 Windows smoke run 45070826318（SHA 607b6fdf）复现了同样的超时：阶段日志确认已点击创建、列表可见、权威 get_profiles 返回，堆栈指向第317行 save_profile_file。该 SHA 尚未包含“等待对话框关闭”修复，因此不能作为本轮修复的 E2E 结果。若停留在对话框，下一轮从阶段日志定位 create_profile/自动激活，而不是让保存操作与它竞争。

### LESSON-20261122-003：已发布 Profile 只是中间态，不等于 create_profile mutation 完成

- 失败用例：Windows E2E commit baa10cab / run 45072061799 真正点击 UI OK 后，创建对话框在 30 秒内不关闭。其测试故意先等待 UI 结束再读 UID 和保存文件；因此原先“保存抢跑就是根因”的推断不充分。先前源文档已经可读只证明 Actor 发布了某个版本，并不能证明创建后 auto-activation、Core 验证、Checked admission 等后续步骤已结算。
- 行为约束：保留 ref 的 create_profile 后条件自动激活协议和 source commit。不得把 auto-activation 改为纯 fire-and-forget、在 UI 中跳过错误、将长时间等待认定为提交成功或简单放宽 WebDriver 超时。
- 诊断策略：只在 feature=e2e 的 Profile Add、Source Publish、Reconcile、SetCurrentIfNone、CandidateCheck 和 CoreCheck 阶段打无参数的 WARN stage 标记。以最新原生失败 artifact 的最后已到达阶段缩小因果链，再建复现与真正的事务/队列/锁序修复。本机相关 Rust 回归编译通过不代表 Windows UI 问题已解决。

### LESSON-20261122-004：已校验候选 ACK 被 CoreLifecycle 消息处理循环延迟

- Windows E2E run 45074585452（commit e7ef4ea7）原生 wdio 证据：Add 及本地物化在不到 50ms 内完成，候选 Build 和 Core -t 在约 0.4s 内完成；随后 CandidateCheck::check 等待 CoreLifecycleCheckedInbox::checked 的 ACK 约 68.5 秒才返回成功。此前基于 UI 等待与文件状态的猜测均不构成该处的根因证明。
- 检查顺序：先用 cfg(feature = e2e) 的 CoreLifecycle Actor handler 消息计时确定是 Completed 内的观察 await、ServiceReadiness/ObserveService 的异步 I/O，还是其他 mailbox 排队；再构建慢端口与并发 Checked 的真实 Actor 测试，并在单一 Core owner 内修复。不得把候选写入另一份独立 Checked inbox，或在原 Actor 未保留确切文档时虚报 ACK。
- E2E 控件等待/脚本超时不应扩大到 68 秒，因为那会隐藏用户可见创建延迟。Profiler 和日志应只记录固定阶段与时长，不泄露配置源、UID 或服务凭证；正式构建不包含 E2E 探针。

### LESSON-20261122-005：读状态不等于有新证据；禁止 Service watch 高频推送 CoreLifecycle 工作

- Windows E2E run 45076380623 的 Actor 耗时探针定位出同一种 NotInstalled Service 状态的重复 watch 更新导致 CoreLifecycle 每次都排队 ServiceReadiness。首次 Profile Checked admission 等待约 61.4s，但 CheckedInbox 处理本身为 0ms，根因是邮箱中数百条重复服务状态后续工作，而非配置校验或 Profile 发布慢。
- 修复策略：独立计算 Service 语义证据是否改变，只在 phase、ready generation、ownership、compat、Core state/identity/revision、retry policy 等真实变更时 cast follow-up，不能直接丢掉所有 ServiceReadiness，也不能将 Checked ACK 移交第二 owner。启动恢复的证据函数仍保留原有单独判定。
- 防回归：测试重复上千次相同 Service 状态不触发 follow-up；检查真实状态变化仍触发。保持 Windows 原生 UI 30 秒行为断言不变，并用失败 artifact 内 E2E mailbox stage 的数量和 Checked admission 时延验收，而不是把超时改为 90 秒。

### LESSON-20261123-001：多窗口 E2E 先选定目标窗口再修改视口

- **证据与根因**：首次运行 `settings-page-navigation.e2e.ts` 时，测试 harness 初始连接的是 `legacy` 窗口；该 spec 在 `before` 中先读取并调整尺寸、语言，再由 `openMainRoute` 切换到 `main`。失败截图因此仍显示主窗口默认约 800×600 视口，桌面返回按钮断言失败；返回 Hub 后立刻点击也没有等待路由转场稳定。
- **修正与验证**：在 `before`/`after` 先调用 `ensureMainWindow()`，确保尺寸和语言快照均属于同一个主窗口；返回 Hub 后用 `openMainRoute(settingsHub)` 等待当前路由稳定，再执行真实侧栏点击。修正后的独立 WDIO spec **3/3** 通过；失败时截图和 HTML 保存在忽略目录 `tauri-e2e/.tmp/artifacts/ref-sync-2026-11-23/`。
- **防复发**：主窗口 E2E 在读写 viewport 或 localStorage 前必须先选中目标窗口；真实点击后的页面还需等待 route/outlet settle。测试应同时断言当前窗口的实际 viewport、可见路径和真实控件操作，不能把外层窗口 resize 成功当成主窗口 viewport 已变化。

### LESSON-20261123-002：真实路由到达后仍需验证侧栏选中态

- **证据**：Windows/Edge 157 的 settings layout spec 通过 WebDriver 点击侧栏链接后，目标路径和页面内容已到达，但活动链接仍没有 `data-active="true"` / `aria-current="page"`。这是用例运行时的可见断言结果；清理后采集的截图没有用于归因。
- **修正**：`SettingsNavigationItem` 保留 ref 的 `useLinkProps` 处理目标和点击，用 `useMatchRoute` 按 `activeOptions.exact` 计算 `data-active` 与 `aria-current`。这是一条 Chimera 当前运行时适配，不宣称为 ref 缺陷。ref checkout 的 `node_modules` 为 Router 1.170.18，而 ref 与 Chimera 锁文件均固定 1.170.46，因此需要同版本 ref 环境复核后再决定是否移除。
- **验证与防复发**：在最新 `04c668a` worktree 的构建二进制上，现有 settings layout spec **6/6** 通过。后续改动应保留真实可见链接点击、目标路由及活动属性断言；移除适配前先用相同锁定依赖和点击路径验证 ref 行为。

### LESSON-20261124-001：Ref S4 迁移后测试必须提供真实候选与权威来源

- 证据：master `05fcd9bf` 的 CI run `45420928092` 在 macOS、Linux、Windows 均报告相同 32 个后端单测失败；E2E run `45420927796` 通过。取消期间 SystemProxy 应返回 ShutDown 而非 Stopped；GeoIP fixture 应使用强类型 source_geo_ip，不再写旧 extra 字段。
- Ref 的 BackendUnavailable 属于等待依赖而非消耗 application retry 次数。测试有界 Apply 重试时注入可重试的 ApplyFailed；保留 ref 的依赖错误分类。权威来源校验的测试应检查新增的紧邻 Core 提交的 fence，同时保留提交次数、候选字节及过期来源拒绝断言。
- 剩余 14 个 Reconciler 用例涉及旧 fixture 缺少 canonical CandidateCheck 与 ProfileContentReader/source authority；S4 拒绝 legacy Core submit。迁移 fixture 时必须以已校验的冻结输入构建候选，并让模拟 Core 从提交的 prepared bytes 读取内容；禁止为通过测试恢复 inline fallback、跳过校验或删除行为断言。该观察不证明生产路径没有其他问题。
- 在保留前述修复后快进整合 `a55fc9c0`（4 个共享 Runtime 提交），仍复现 14 个 Reconciler 失败。将这组用例接入真实 CandidateCheck 与 LiveSourceAuthority，并让 fake builder 序列化冻结 Profiles，fake Core 从 exact prepared bytes 解码而不回读当前源文档。Ref `plan.rs` 对 Running + verified 的新 target 直接 S4 Apply，只有 unverified Running 才需 S3 Stop；拒绝同 target 应保留 NotInEffect 及原始 cause，显式 Retry 方可重试。测试保留提交次数、来源版本、拒绝原因及所有权保护断言。
- macOS 回归：SystemProxy 2/2、Traffic 3/3、整合后的 Reconciler 161/161；CI 对应 rustfmt 和 git diff --check 通过。候选 fixture 是合成产品，不证明真实 Core 启动或跨平台 E2E；完整 workspace 与远端 CI 结果另行记录。

### LESSON-20261124-002：扩展 credential 脱敏规则不能先吞掉 controller userinfo 边界

- 在修复首轮 Tauri 单测后，全 workspace 测试继续运行 `chimera-config`，发现 `redact_text_rules_are_idempotent_and_preserve_unicode` 失败：`external-controller: user:pass@host:9090` 被通用 user 规则先改为 `external-controller: user:<redacted>`，丢失 host:port。
- Ref `redact.rs` 的 controller 专用规则本来不会与较窄的敏感键集合冲突；Chimera 扩展了 user/username 等敏感键。保留扩展脱敏能力，将 controller userinfo 规则放在通用键规则前。新增 JSON TLS controller 与普通 user 字段同时出现的幂等回归；macOS `cargo test --locked --manifest-path backend/Cargo.toml -p chimera-config --all-features redact::` 6/6 通过。

### LESSON-20261223-001：区分 Linux 开发窗口白屏、依赖加载失败和内核订阅异常

- 12 月 23 日 02:20:37（北京时间），Chimera 的 WebKit 页面子进程收到 SIGILL。内核日志指向 WebKitGTK 2.54.1 的 `libwebkit2gtk-4.1.so.0.24.4` 偏移 `0x434eba6`，对应 Skia 的 `GrResourceCache::removeResource` 中的 `ud2`。主窗口和检查器仍存活。转储不完整，具体触发操作未知。10 秒就绪超时早于崩溃，不能单凭超时推断原因。
- `backend/tauri/src/main.rs` 仅在 Linux、Tauri dev、debug assertions 同时成立且未启用 E2E 时，默认设置 `WEBKIT_SKIA_ENABLE_CPU_RENDERING=1`。已有环境值优先。CPU 绘制可能增加负载，设为 `0` 后重启可对照原渲染路径。正式版不设置此默认值。
- 此前 Web Inspector 显示五个 MUI 模块返回 504，文件哈希与磁盘缓存不同。未捕获响应状态文本，缓存失配仍属推测。`frontend/chimera/vite.config.ts` 在开发服务中要求缓存重新验证并预构建 MUI 入口。后续缓存已出现新版文件，仍发生上述原生崩溃。Linux 开发模式默认不加载外部 React Scan，按需设置 `CHIMERA_REACT_SCAN=1`。
- Alpha 的 IPC 订阅曾出现 `/memory` 返回 200、`/traffic` 返回 500。旧清单为 `dadb991`，本地 sidecar 为 `f304da1`。`manifest/version.json` 已更新到 `0.29.1-alpha+sha.f861986`，该版本包含 IPC WebSocket 路由修复 `154d888c`。Linux x86_64 资产已核对官方 SHA-256。滚动发布标签会移动，排查时同时核对清单、资产和实际 sidecar。

```mermaid
flowchart TD
  A[Linux Tauri 开发入口] --> B[设置 Skia 绘制默认值]
  B --> C[启动 WebKit 页面进程]
  D[Vite 开发服务] --> E[MUI 预构建与缓存重新验证]
  E --> C
  F[Alpha 清单] --> G[准备内核 sidecar]
  G --> H[IPC 流量与内存订阅]
```

- 待回归：在 Linux 开发环境冷启动并切换旧版设置页，确认窗口上报就绪，观察超过此前崩溃时间，检查 WebKit 子进程、系统日志和模块请求。另行检查两条 WebSocket 订阅能否持续收到数据。未做本轮本地运行回归，Windows 冒烟测试不能覆盖 Linux GPU 路径。

### 2026-12-23 — Manifest source and desktop E2E

- Daily run 51226116848 failed on the dev V1 Clash RS latest tag lookup. Update the tag, release and asset sources together. Attempt 2 passed both manifest jobs.
- Windows run 51211588680 reported 19 failures. For asynchronous profile writes, distinguish source acceptance from the applied runtime root. For rejected transforms, check the diagnostic and preserve the active build. Validate with the hermetic suite before merging.

### 2026-12-23 — Windows hermetic follow-up

Run 51229757945 completed 62 spec files with 11 failures. An open editor showed stale diagnostics after backend recovery. Refresh dependent queries after reconciliation and check the rejected revision at the save boundary. The connection table contained unrelated loopback traffic, so select the fixture destination port. Keep icon redaction checks separate from artwork retrieval. Validate these changes in the complete hosted hermetic suite.

### 2026-12-23 — Embedded input coverage

Windows run 51238999777 passed 59 of 62 spec files. Monaco never acquired focus on its rendered lines, the BBR option was not clickable and the tooltip remained visible after pointer exit. Exercise the actual editing host, verify menu expansion independently and cover non-bubbling pointerleave on exited ancestors. The embedded driver synthesizes events. Hosted hermetic validation remains necessary.

### 2026-12-23 — Monaco diff view selectors

Hermetic run 51256314721 passed 61 of 62 files. The diff test counted all descendants with the monaco-editor class, which Monaco 0.57.0 also assigns to the gutter. The post-cleanup capture cannot establish the original count. Require two model-backed views and check the original and runtime YAML panes separately on all 20 opens. On timeout report only counts before cleanup.

### 2026-12-24 — Frontend test discovery and cold browser startup

At `50364f93` the frontend CI commands selected 46 of 108 test files. The 37 WebUI and RPC cases in seven files passed when explicitly selected. Use the shared Vitest projects to discover tests and compare the collected paths with the repository inventory. In the first Chromium runs, Vite optimized imports during collection and reloaded the page before assertions ran. Prebundling React Router, filesize, Monaco and nanoid eliminated the reload in a clean workspace. Both projects also reported deliberately failing nested probes. See the [migration evidence](docs/testing/contracts/frontend-vitest.md).

### 2026-12-26 — Linux ARM64 packaging and PR closure

- The Linux ARM64 [development build](https://github.com/MFSGA/Chimera/actions/runs/51904859780/job/160476510254) and [second attempt](https://github.com/MFSGA/Chimera/actions/runs/51904859780/job/160668520903) failed at the same missing `../../skills/chimera-cli` resource. The directory added to the bundle in `ba492d96` exists outside the Cargo workspace. The pinned ref's `53a750b77` mounts the skills directory into cross. The bundle tests exercise missing mounts, files, and target suffixes. Only an actual cross build verifies container visibility.
- GitHub blocked [PR #646's close event](https://github.com/MFSGA/Chimera/actions/runs/51783469369) before any job ran. The public repository policy applies to `pull_request_target` even for a job with no permissions. The `pull_request` close workflow uses a PR-number concurrency group. Its tests evaluate group selection for merge, closure, missing numbers, and reruns. A conflicted PR may receive no such event.

### 2026-12-27 — The package manager changed the production license report

[Linux on #559](https://github.com/MFSGA/Chimera/actions/runs/52140052764/job/161229173299) reported an unknown Lix native license and unaccepted caniuse-lite data terms at `8dc431633`. The same two problems reproduced with the Darwin arm64 binary. Both packages were already locked. Comparing `pnpm --filter 'chimera-ui...' licenses list --prod --json` at pnpm 12.9.1 and 12.31.0 exposed the changed scan. Keep the production filter, verify the [specific package metadata](credits/README.md#reviewed-npm-packages-in-the-pnpm-1231-graph) and check the resulting attribution with `pnpm test:credits` and `pnpm generate:credits --check`. The fixture covers the four native manifests. It does not execute their binaries.

### 2026-12-27 — Outgoing routes and settings links

- In `fdb7b8a66`, the leaving AnimatedOutlet froze `matchesId` and `getRouteMatchStore`. TanStack Router 1.170.46 reads `ids` and `getMatchStore(routeId)`. The outgoing tree could mount the incoming child, and a settings link could keep reading the previous location. Chromium reproduced five failures in the six upstream cases and a missing active link after a Dashboard → Settings click.
- The frozen stores from `ref@beddab478` passed all seven cases in `frontend/chimera/tests/animated-outlet.browser.test.tsx`. Exercise both the leaving page and the live link after router upgrades. This reproduction does not identify the cause of every historical Windows timeout.

### 2026-12-27 — Unix E2E runtime path length

- The default directory in `fdb7b8a66` placed a UUID below the checkout. In a nested macOS worktree, even `config/runtime/control/core-1.sock` reached 153 bytes. The desktop log reported `path must be shorter than SUN_LEN` and the Dashboard showed a stopped core.
- A private short directory brings the largest epoch path to 85 bytes on this Mac. The socket bound successfully and the same binary showed Mihomo 1.19.36 running with Unix IPC. Check length in bytes, worker inheritance and cleanup ownership in `tauri-e2e/runtime-path.test.ts`. A running core alone does not prove the UI passed.

### 2026-12-27 — First checks on regenerated dependency branches exposed four desktop failures

- [#551](https://github.com/MFSGA/Chimera/actions/runs/52138961196/job/161223125701) measured the floating label at 14.0229 px with the expected border already present. The after-test image showed the dialog. Wait for the exact 14 px endpoint before sampling it.
- [#583](https://github.com/MFSGA/Chimera/actions/runs/52138901408/job/161222929158) stayed on the folder page after a pointer action. The failure screenshot shows the folder and details tooltip. The later image shows the restored list. The hit was measured after the timeout, so it cannot prove where the pointer landed. After scrolling, require a current visible link and two consecutive unobstructed hits at the same driver coordinates. Click once and retain the URL and visible detail checks.
- [#584](https://github.com/MFSGA/Chimera/actions/runs/52137860708/job/161219626240) last observed an interactive document. The pre-cleanup screenshot shows the Dashboard. Gate reads on the replacement document and keep the load, render, IPC and persistence assertions in the [application contract](docs/testing/contracts/application-typed-state.md).
- [#587](https://github.com/MFSGA/Chimera/actions/runs/52137908151/job/161219769416) reported an applied revision mismatch after a rejected save. Check the exact active chain before rejection and compare the applied revision on both sides of the refresh as specified in the [rejection contract](docs/testing/contracts/profile-transform-candidate-rejection.md).

The fixtures in `pnpm --filter @chimera/tauri-e2e test:unit` cover the guards. A retry alone cannot show that the original failures were caused by the dependency updates or that the guards correct them.

### 2026-12-27 — Layout specs leaking a language preference

- In `f210e4c95`, running proxy nodes → logs → settings → dashboard in an English macOS session exposed two setup errors. Logs resized the legacy window and wrote `zh-cn` to a shared cache. Settings then captured and restored that value. Dashboard rendered a Chinese menu during refresh and an English one by the time of the pre-cleanup screenshot. The pathname request timed out before resizing. The cache leak is confirmed. The captures do not establish precisely when a second navigation interrupted a driver request.
- About, Connections and Logs use layout selectors independent of language. Select main before resizing, leave its cache untouched and check both values at teardown. In the same sequence with these setup changes, Settings read `en` and the dashboard completed its 400px → 1240px checks. See the [isolation contract](docs/testing/contracts/e2e-dynamic-targets.md).

### 2026-12-27 — The Deno test lock duplicated pnpm dependencies

[PR #552](https://github.com/MFSGA/Chimera/actions/runs/52138981559/job/161225253354) updated Undici and the pnpm lock. The frozen Deno test failed before its assertions because the adjacent `scripts/package.json` had been included in the Deno lock. Keep the test config and generated lock in `scripts/src/ci/`. Replay both Undici versions with `--frozen` and run `pnpm test:ci-workflows` to catch reintroduced npm entries.

### 2026-12-27 — A Cargo version was used as a Git reference

[Renovate 44.264.1](https://github.com/MFSGA/Chimera/actions/runs/52139134879) reported a lookup failure for the YAML fork. A local lookup reproduced the request for Git ref `0.10`. Removing the Cargo constraint selected the default branch instead of `feat/specta-update`. Keep the rule scoped to this fork and version. The workflow test checks the manifests and manual review policy. An isolated lookup and Cargo replay from `583fbd18` restored all three manifests at `363da138` and the exact workspace lockfile.

### 2026-12-27 — A green dependency scan left all ten Renovate branches blocked

At `febb0b1f8`, [Renovate finished successfully](https://github.com/MFSGA/Chimera/actions/runs/52109724956) while all ten open dependency branches were conflicting and marked `PR Edited (Blocked)`. They shared 47 commits outside the current master history. PR #583 also carried ten test and driver changes after its dependency commit. After backup, a [targeted rebuild](https://github.com/MFSGA/Chimera/actions/runs/52137220558) reduced #584 and #587 to one dependency commit each. Inspect the branch inventory and preserve extra commits before requesting regeneration. The workflow summary test in `pnpm test:ci-workflows` covers blocked branches, missing reports and redaction.

### 2026-12-27 — A shared main window retained a dialog between layout specs

- [Windows #649](https://github.com/MFSGA/Chimera/actions/runs/52114719366/job/161145559241) at `fef058d45` failed before Tooltip hover. At (1148, 599) the driver hit the full-screen ModalContent positioner. The later afterTest screenshot and HTML no longer showed the dialog. They cannot identify the original dialog on their own.
- On macOS, running main-dropdown-menu → main-global-css → main-input on this commit left the external controller dialog and overlay open before the next navigation. The subsequent Tooltip passed locally. Each opener must close its own popup and wait for unmount. Checking only for an open menu misses an exiting dialog. Verify with `pnpm --filter @chimera/tauri-e2e test:main` and the [popup contract](docs/testing/contracts/e2e-dynamic-targets.md).

### 2026-12-27 — A moving Traffic sidebar lost a WebDriver click

- On macOS WebKit at `febb0b1f8`, the Traffic toggle passed the center hit check during a route slide. A read-only event trace showed pointerMove at x=347 over the toggle, followed 114 ms later by a click on the toolbar at x=347 while the toggle center was x=74. The label remained collapsed for 10 seconds. The afterTest screenshot alone did not show the missed click.
- With the slide complete and the button stable across two observations, all four pointer events hit x=44 on the toggle. Both the standalone spec and the final Traffic case of `pnpm --filter @chimera/tauri-e2e test:main` passed. See the [Traffic contract](docs/testing/contracts/traffic-analysis-main.md) for the bounded waits and failure checks.

### 2026-12-27 — A Dashboard cleanup read raced a refresh

- At `febb0b1f8` on macOS the resize assertions completed. The cleanup refresh returned at 14:29:38.297 UTC and the first script read at .298 timed out five seconds later. Screenshots taken after the timeout showed the Dashboard. The separate diagnostic read returned the original null storage value, but the required post-refresh readback did not run.
- The embedded driver can return before the new document is ready. Use a native element lookup during reload, verify a new time origin and the correct route, then perform the existing storage check. A subsequent stand-alone pass on the old test did not establish recovery. See the [Dashboard contract](docs/testing/contracts/dashboard-layout-resize.md) for the failure cases and rerun scope.

### 2026-12-28 — Reading an icon immediately after a cache miss

- On macOS arm64 at `2453f6530`, an independent reader could see a truncated postcard after `get_cached_icon` returned. The asynchronous file handle could still have a pending write. In the [#656](https://github.com/MFSGA/Chimera/pull/656) comparison both implementations passed 110 serial runs. With four concurrent processes using separate temporary directories, 342 of 400 runs of the old implementation reported `DeserializeUnexpectedEnd`. None of the 400 runs that awaited `tokio::fs::write` did. This measures the test workload only.
- Run `cargo test --locked --manifest-path backend/Cargo.toml -p chimera-core --lib service::icon::tests::`. [The readback test](docs/testing/contracts/icon-cache-readback.md) checks 16 independent 64 KiB payloads without a delay or retry. Check cache hits and recovery from an incomplete entry separately. The test does not establish durability after power loss.

### 2026-12-28 — Service mode could report fallback during handoff

- On macOS arm64 with Chromium at `2453f6530`, enabling service mode in either settings view could display a restart prompt while the host was still switching. The preference was already saved and the last observed owner was local. The view treated that combination as a finished fallback without checking the active mutation or the core's `handing_off` state.
- In [#656](https://github.com/MFSGA/Chimera/pull/656), one projection test and four click tests failed before the fix and passed after it. Run `pnpm test:frontend`. [The service tests](docs/testing/contracts/service-status-recovery.md) hold the host reply, deliver the handoff event, then check both outcomes without refreshing. Only a stable local fallback offers restart. These fixtures simulate IPC and events without changing the real service.

### 2026-12-29 — Nightly installer versions reached the updater signature

- [Developer build 52468823060](https://github.com/MFSGA/Chimera/actions/runs/52468823060) at `0e1f88a7` published `v0.15.3-alpha+0e1f88a`. The two NSIS signatures carried `0.15.3` and the x64 AppImage carried `0.15.3+alpha.0e1f88a`. Offline checks of the published bytes with the public key and Tauri updater 2.14.1 rejected those three packages with `SignedVersionMismatch`. Both macOS packages verified. The previous manifest generator accepted every pair.
- Bind the Windows and AppImage signatures to the prepared root version before artifact upload. Check all five versions against the build commit before upload and again before replacing either nightly manifest. `pnpm test:nightly-build` exercises the actual CLI with disposable keys and `pnpm test:updater:nightly:node` rejects installer versions and stale build hashes. A separate disposable-key fixture run reproduced the 2/5 baseline and verified 5/5 after the fix for both feeds. Modified fixture bytes still failed verification. A production build is a separate check.

### 2026-12-29 — Optional mirror uploads ran without configuration

- The [Linux](https://github.com/MFSGA/Chimera/actions/runs/52468823060/job/162315293459) and [macOS](https://github.com/MFSGA/Chimera/actions/runs/52468823060/job/162315293632) jobs at `0e1f88a7` invoked the uploader on both architectures with no token. It exited 1 with `FILE_SERVER_TOKEN is required`. The optional step allowed the jobs to finish successfully. `pnpm test:ci-workflows` checks that empty and whitespace-only credentials skip upload and results, while configured upload failures issue a warning.
- Separately, a local mock acknowledged the final chunk in the same millisecond. Formatting an infinite transfer rate threw after success and retried the upload. `pnpm test:nightly-build` fixes the test clock and verifies that the acknowledgement is returned exactly once. Progress reporting now requires a positive interval.

### 2026-12-29 — Resizing hovered legacy log and rule lists

- On Windows at `0e1f88a7`, hovering the Radix scrollbar area and resizing 150 wrapping rows in Chromium reproduced two undelivered ResizeObserver notifications on logs and three on rules. The legacy lists inherited synchronous row measurement from `6cd1e9ea`. Changing the content height during delivery could leave the parent observer pending. Keep frontend error reporting enabled.
- This L1 presentation fix maps `beddab478:frontend/nyanpasu/src/pages/(main)/main/{logs,rules}/list/index.tsx` to Chimera’s legacy `LogList` and `RulePage`. Both use the log viewer’s frame scheduling. Rules account for the sticky header with `useScrollMargin`. Legacy `VirtualList` handles Home and End as row heights change. Plain text replaces asynchronous ANSI styling. The legacy `ClashLog.id` projects the existing cursor so a rolling log retains its anchor. IPC, storage, main UI, agent and host settings are unchanged.
- Run `pnpm exec vitest run --project browser frontend/chimera/tests/legacy-list-resize.browser.test.tsx`. Both routes kept the expected row in view on width and height changes without observer errors. Separate Chromium checks covered filtering, log arrival and keyboard navigation. Windows desktop navigation and Home/End were checked manually. Recheck the local adapter when upstream changes viewport tracking. Revert the UI and log projection together if scrolling regresses.

### 2026-12-29 — Manual service starts in Local mode

- On Windows at `4907f21e`, clicking Start in Legacy Settings succeeded, then the daemon received Stop about five seconds later. The reconciler treated an idle owned daemon as a request to stop it. Follow desktop ref `067498761` and record the transition out of Service Mode before scheduling cleanup. Retain ownership checks and explicit retry. The shared Settings action also issued an unnecessary core restart after a successful service command.
- The reconciler tests cover Local startup, returning to Local, failure, cancellation and a subsequent manual start. `pnpm test:frontend frontend/chimera/tests/system-service.browser.test.tsx` checks the commands and status refresh in both windows. See the [Windows checks and rollback](docs/design/2026-11-19-runtime-reconciler-service-release-owed.md).
- On the authorized physical host, the first launcher selected the installed client and briefly moved the system proxy. Launch the exact development executable directly and verify its process path. The independent proxy stayed running. The original proxy settings, service state and both development configuration hashes were verified after testing.

### 2026-12-29 — Desktop restart and instance ownership

- At `8bc0c514` on macOS arm64, the desktop emitted `launch --` without a matching relay. A real local endpoint returned only the PID. The new legacy-frame assertion observed a missing `shutting_down` value. This did not reproduce a failed tray click.
- Follow `ref@beddab478` and `02cbbfbf` for the relay and acknowledgement protocol. During review, aborting the accept task released the claim too early, and delaying the watch task let an exiting owner reply `HandedOff`. Keep the claim with the application and change the wire state synchronously at shutdown. Preserve the listener when external cleanup fails.
- Run `cargo test --locked -p chimera-single-instance -p chimera --lib` in `backend/`. The wire, task-loss and two-process regressions passed after the fix. See the [activation and restart contract](docs/testing/contracts/secondary-activation-readiness.md) for scope, release timing and remaining desktop checks.

### 2026-12-29 — Desktop startup directories and migration safety

- On macOS arm64 at `8dce5e4b`, creating startup directories in disposable roots replaced an obstructing file and a symlink. Preserve both and report the path. In the implementation from `ref@beddab478` and `02cbbfbf`, a dangling `storage-location.yaml` also looked absent. Check the directory entry before falling back. A missing selected directory must offer retry or exit.
- Calling `create_base_dirs` before a fresh migration produced an empty backup because the runner counted the pre-created `profiles/`. Ignore only that ordinary empty directory. Require a backup for links, files or contents. The Windows copy fixture also found the selected directory lacked `profiles.yaml` because the old copy options nested the source folder. Verify the exact destination paths before registering AppDir and preserve the source on error.
- The all-features run exposed 31 reconciler tests that depended on desktop directories. Give the fixtures temporary profile roots and keep the E2E pair mandatory. A separate zero-budget owner check failed once. Duplicating the Unix lock descriptor reproduced a delayed release, although the failing run did not identify its open descriptors. Explicitly release after socket cleanup and verify both live-owner exclusion and immediate reuse.
- Run the [startup storage contract](docs/testing/contracts/desktop-startup-storage.md), including `cargo test --offline --locked -p chimera-single-instance --lib` from `backend/`. Keep the real migration child, byte comparisons, backup checks and zero-budget assertion. These fixtures do not exercise a real Windows registry or a desktop restart.

### 2026-12-29 — Concurrent Paraglide generation during frontend verification

- On macOS at `90463ea4` with the desktop stream changes in progress, I started `pnpm test:frontend` while `pnpm typecheck:chimera` generated messages. Both write `frontend/chimera/src/paraglide`. The typecheck script selects `custom-extension` alone. Vitest and `ref@beddab478:vitest.config.ts` also select `baseLocale`. The runtime captured during the failed run contained only the first strategy. The log included missing message functions and `No locale found`. That run reported 115 failed tests and one unhandled error.
- Finish typechecks and other Paraglide writers before starting Vitest in the same checkout. In a serial run the generated runtime contained both strategies and the locale errors cleared. A separate Chromium frame detachment occurred at the first menu click. The isolated menu suite then passed 4/4 and the next full run passed 875/875. The cause of the detached frame is unconfirmed. No timeout, assertion, CI job or application setting was changed.

### 2026-12-29 — Reload while a connection subscription is pending

- The `ref@beddab478` desktop command waited for `StreamsActor` before registering the page. With this order in Chimera, the single-threaded Rust test polled the command once, ran the same cancellation as page reload and resumed the real actor. The stale call completed with `reloaded main received Ok(SubscriptionId(0))`. It had registered after cleanup, when the previous page could no longer unsubscribe.
- Reserve the page slot before waiting for a receiver. Race the actor reply against cancellation, releasing the reservation on error or drop. Run `cargo test --offline --locked -p chimera --lib ipc::traffic::connections::tests` from `backend/`. Both tests passed for the new order, covering Main and Legacy reloads, a new subscription after each reload, a dropped call and client shutdown. This is a command and actor test. It does not drive a native window.

### 2026-12-29 — External profile updates during and before startup

- On macOS arm64, three mirror tests in the all-features run before `94acc13b` hit the five-second `wait_for_updated_at` deadline. They covered copying changes, mutation participation and a real file event. The same binary passed all four live file tests eight times in isolation. The full retry also passed. Those observations do not establish a cause for the three timeouts.
- A separate reproducible gap at `94acc13b` was the missing startup comparison. With the target unchanged, a stale managed copy still contained `# stale` after the actor handled startup. A missing copy and a missing target produced no source receipt. A pre-start edit alone could pass even on the old code. The older mailbox check also used `refresh` with an unknown ID, which the client rejects directly from its snapshot.
- Follow `ref@beddab478` in `state/profiles/actor.rs`. Compare external mirrors once when producers start and send differences through the normal validated transaction. Test the startup path with the watcher target untouched, verify the mailbox with a real actor reply, and register separate live bindings only after startup. Assert the committed source receipt, timestamp and disk contents without extending the five-second budget. Run `cargo test --offline --locked -p chimera --lib client::profiles::tests::` in `backend`. See [the mirror contract](docs/testing/contracts/desktop-mirror-startup.md) for evidence and remaining limits.
- Before registration was acknowledged separately, holding a startup read left the reply channel empty. A single `Access(Open(Any))` also passed the change predicate. Keep a controlled read and typed event regression alongside the live tests, so a startup read cannot delay the registration reply or schedule another read solely because it opened a file. These observations do not explain the earlier macOS timeouts.

### 2026-12-29 — Startup path overrides and traffic directory ownership

- With temporary roots and explicit overrides, the old composition at `f6e856a5` derived the runtime product, candidate directory, Jobs database and PAC path from config and data instead. This fixture does not demonstrate that normal desktop users had overrides set.
- With an existing traffic link in a temporary data root, opening the recording store changed a different directory's mode from `0750` to `0700` (488 to 448 decimal). The pinned `ref@beddab478` also sets permissions by path. Follow its typed resolver throughout startup, but refuse the link and set permissions on an opened directory on macOS and Linux. An unusable recording directory disables this optional store.
- In `backend` run `cargo test --offline --locked -p chimera --lib -- setup::tests::startup_preserves_runtime setup::tests::traffic_directory`. Check the selected paths, private permissions, original link and target, and a blocking file's bytes. See [the startup contract](docs/testing/contracts/desktop-startup-owners.md) for the scope and platform limits.

### 2026-12-29 — A closed actor mailbox hid a panic in the shutdown test

- The first desktop owner test run reported eight passes. Running the same eight with `--nocapture --test-threads=1` showed two panics in the stopped local test endpoint. It rejected the normal `CoreCommand::Stop` sent by `stop_and_confirm`. An actor that panics can also close its mailbox, so the previous assertion did not prove an orderly shutdown. This was a test double failure.
- Use the endpoint from `ref@beddab478` in the shared setup fixture. Complete the requested operation, record commands and check them on the test thread. Verify that no command preceded shutdown and exactly one Stop followed, in addition to the mailbox, service, task and database checks. From `backend` run `cargo test --offline --locked -p chimera --lib -- setup::actor_tests:: setup::tests::jobs_failure_after --nocapture --test-threads=1`. The eight tests passed again with no panic in the log. See [the startup contract](docs/testing/contracts/desktop-startup-owners.md).

### 2026-12-29 — Cleanup queued after the desktop event loop is lost

- With the two main-thread modules from `ref@beddab478` and a Tauri mock runtime, the shutdown receiver accepted a cleanup callback. Polling the reply before executing the callback produced `Ready(Err(EventLoopLost))`. Losing the original event loop had already cancelled its token. That token said nothing about tasks the replacement queue accepted.
- From `backend`, run `cargo test --offline --locked -p chimera --lib -- adapters::main_thread:: desktop::main_thread::`. Require the reply to remain pending until the taker runs the task and returns the result. Drop the receiver in a separate check and require queued and later work to fail. Select the loss signal for the queue that took the task. Recheck the exception when the upstream handoff changes. The [test contract](docs/testing/contracts/hotkey-bindings.md) covers the queue and mock runtime. These checks did not crash the desktop.

### 2026-12-29 — Localized shortcut rejections must identify the shortcut

- Deriving an expected error with the same translation helper as the application hid missing interpolation. Independent checks produced `Invalid hotkey: {hotkey}` and `Hotkey is already assigned: {hotkey}`. The desktop translations needed the rust-i18n placeholder syntax `%{hotkey}`.
- From `backend`, run `cargo test --offline --locked -p chimera --lib -- adapters::hotkey::`. Assert the submitted shortcut in the actual rejection and check that the persisted configuration and committed bindings stay unchanged. Check the entry, function, invalid shortcut and duplicate shortcut against independent values in all six locales. All 24 interpolation checks and both rejection cases passed. This [test fixture](docs/testing/contracts/hotkey-bindings.md) did not register global shortcuts.

### 2026-12-29 — Subscription fetch panics reached fatal cleanup

- Before `5ae61b2e`, an isolated subscription fetcher yielded then panicked. Import returned an error but the process hook had already requested fatal cleanup once. Refresh invoked it too and the caller was still waiting at the five-second limit. Catching the unwind alone did not prevent the hook from running.
- Guard only the fetch and validation polls shared by both operations in `state/profiles/actor.rs::spawn_download`. Retain the actor's normal completion, cancellation and retry paths. From `backend`, run `cargo test --offline --locked -p chimera --lib fetch_panic_`. Both [isolated cases](docs/testing/contracts/profile-download-shutdown.md) returned the expected failure, preserved the prior state, allowed a successful next operation and recorded zero fatal callbacks. The fetcher was injected.

### 2026-12-29 — A failed blocking Job could also request shutdown

- In the separate Jobs test process before `bf022e8a`, the blocking handler panicked. Jobs recorded the failure and the retry succeeded, yet the process hook counted one fatal callback. Handling the join error was too late. The handler used another thread with its own panic policy.
- Run the recoverable guard on that worker for the handler's duration. From `backend`, run `cargo test --offline --locked -p chimera-jobs --test panic_policy -- --nocapture`. The [blocking case](docs/testing/contracts/jobs-blocking-panic.md) checked the exact failure, retry, shutdown and original journal entry after reopening the temporary store. Fatal callbacks fell to zero. The test substituted the fatal callback and did not shut down the desktop.

### 2026-12-29 — Temporary storage did not isolate legacy desktop tests

- At `bf022e8a`, the Main and Legacy switch test passed but a temporary RPC database remained after exit. Redirecting temporary files alone left the legacy path facade free to discover the installed configuration. Two installed mirror timestamps matched the test runs. There was no earlier byte comparison. With disposable destinations the switch wrote the application mirror, and the client suite also wrote the clash guard overrides. The migration runner fixture kept a separate directory with its skipped step.
- With `8098e5b5`, use an explicitly installed resolver or private unit-test roots, avoid global environment edits, keep the migration directory guard and let the parent remove the window fixture after child exit. Run the [desktop isolation checks](docs/testing/contracts/desktop-test-isolation.md) in default and all-feature builds. Both former isolation failures passed, and six repetitions of the five focused cases left empty roots. Reproducing the old lookup requires a disposable account or VM. Do not infer the content of previous settings from timestamps.

### 2026-12-29 — Fatal exit after reporter or cleanup failure

- During the work on `ee6fc43a`, a wrong-type field containing a synthetic marker appeared in stderr for both panic reporter entry points. A worker holding a test lock entered the dialog fallback when the reporter could not start. In a separate child, loss of the cleanup task left a later exit request blocked. These were isolated reproductions with an injected dialog and shutdown path.
- Keep CLI diagnostics free of supplied field values. Allow the worker to unwind, reserve the dialog fallback for the main thread and observe the cleanup task through its terminal state. If the cleanup task panics or is cancelled, allow exit code 1 without relaunch. From `backend`, run `cargo test --offline --locked -p chimera --test reporter_process` and `cargo test --offline --locked -p chimera --lib -- panic_reporter:: utils::exit::`. Both panic entry points rejected the input without echoing the marker. The [worker and exit checks](docs/testing/contracts/desktop-panic-exit.md) passed, including loss of the task and a healthy pending restart. No live crash or native dialog was exercised.

### 2026-12-29 — DNS and Hosts edits in two windows

- During the port from `ref@beddab478` on `54344090`, a React fixture ran the upstream draft and editor state blocks and YAML helpers with synthetic data. After a saved mapping changed from `192.0.2.1` to `192.0.2.2`, the page reset its unsaved `192.0.2.3` draft and Apply in the untouched editor submitted `192.0.2.1` to a recording mutation. Neither a live window nor user settings were involved.
- Follow observed saves in clean views and keep each edited document's baseline until save or discard. Confirm overwriting a later observed save in the editor, page and control toggles. Run `pnpm exec vitest run --project browser frontend/chimera/tests/dns-edits.browser.test.tsx`. Both [hook cases](docs/testing/contracts/dns-hosts-editor.md) passed. They cover the response to a refreshed query and the confirmation decision. They cannot establish native event delivery or atomic protection against simultaneous writes.

### 2026-12-30 — Storage relocation environment variable fixture

- Porting ref `beddab478`, the environment relocation fixture selected `clash-chimera` but still expected `CLASH_NYANPASU_DATA_DIR`. The resolver correctly reported `CLASH_CHIMERA_DATA_DIR` and refused the move.
- Review uppercase environment keys alongside the application name. Keep the exact variable assertion in `a_directory_from_the_environment_or_portable_layout_cannot_change`. After correcting the fixture, all 45 selected migration tests passed.

### 2026-12-30 — Runtime candidate blocked the pre-migration backup

- On base `3aa9b61b`, a synthetic unreadable `config/runtime/.candidates/candidate-stale.yaml` reproduced macOS error 13 in the shared backup copier. The desktop migration also copies this tree before runtime cleanup. Both the pinned ref `beddab478` and local backup implementations included these disposable candidates. The writer of the original file was not established.
- Exclude only regular candidate YAML files at this exact location. Keep `runtime_candidates_never_block_or_enter_a_backup` and the real child fixture `real_child_process_succeeds_without_gui_and_returns_verified_legacy_snapshot` covering the exclusion, original files, adjacent configuration and snapshot verification. Recheck when upstream changes the runtime layout or backup exclusions. Never ignore general permission errors.

### 2026-12-30 — Desktop script execution and option bindings

- A plain script returned JSON `null` from the child manifest probe. Review found that the parent treated that valid absence as a missing result. Accept it only for manifest probes. Keep the plain and declarative cases in `desktop_child_isolates_legacy_and_scoped_scripts`.
- Four Lua fixture failures exposed missing globals in the restricted environment, including `storage` and `rawequal`. Bind the required names inside that environment and run `storage_tests` and `define_transform_tests` through the actual runner.
- Specta rejected recursively inlined JSON in script options during `update_typescript_bindings`. Use named `ScriptOptionValue` for export, retain JSON values in persistence and check both the wire round trip and `typescript_bindings_are_fresh` after regeneration.

### Sync client lifetime

- The in-memory actor returned `Stopped` to the original handle after dropping a clone. Share shutdown ownership until the last handle drops. Run `replacing_a_schedule_handle_keeps_the_facade_available` when changing scheduler registration.

### Sync scan and apply

- With a pre-image present, advancing the source version at snapshot capture reproduced a missing replan when application apply used a newly read version. Pass the scanned version to the owner. Keep the pre-image in `sync_boundary_preserves_edits_after_scan` so the edit hook runs and assert both replan and unchanged local content.

### Disabled sync schedule

- The settings receiver still reported enabled after a successful disable in the isolated actor. Publish the committed settings to the scheduler. Check the receiver in `sync_boundary_schedule_observes_disable`.

### Clash snapshot destination

- A temporary resolver showed the snapshot destination clash.yaml differed from the configured clash-config.yaml path. Use the configured resolver and apply through the live owner. Keep `sync_boundary_restores_the_document_the_owner_reads` and `sync_boundary_restores_live_configuration`.

### Desktop effect ordering and download recovery

- [Ubuntu unit tests at 9c815a3f](https://github.com/MFSGA/Chimera/actions/runs/52944486976/job/163919493911) reported ProxyGuard at index 7. The initial plan put TransparentProxy before AutoLaunch, but retry sorting and the desktop assertion still used the old order. Check the complete desktop sequence and include TransparentProxy in the retry case. Both upstream revisions beddab478 and 14b32ed5 put it before AutoLaunch in runtime-values and the core plan.
- The same job exceeded the five-second refresh deadline after a simulated fetch panic. The log does not identify the slow operation. Keep the original settlement, retry and fatal-callback checks. Chimera catches panics across download polls beyond upstream's synchronous guard, so avoid synchronous symbol lookup in the recoverable hook while retaining fatal crash diagnostics.
- L2 shared runtime change. Keep effect names and IPC fields stable. Verify the generated bindings and both import and refresh recovery. Revert the corresponding fix with its generated output to roll back.
- Keep the existing Widget then WidgetLogo sequence from beddab478 for this fix. Revisit the 14b32ed5 logo-first change together with its widget initialization and first-frame behavior. Recoverable reports retain raw frames without symbol names for both synchronous and asynchronous guards.

### First country index publication

- During the CoreModeSource port, the first mode report cleared an index that had never been published. Three geo observer tests received None before the initial load completed. Only invalidate the preceding instance when one was already bound. The seven geo observer tests passed after this change, including initial publication, missed writes and failed reloads.

### Window schemas and native dispatch

- Exporting the window handlers introduced duplicate Tauri and Specta macros. Removing the forwarding wrappers made binding freshness pass, but static review of d89f29a0 found that the same command list also fed the native invoke handler. Direct dispatch there would skip the RPC permission and audit path. No live unauthorized call was observed. In 3ce72011 the schema uses the real commands and renamed runtime wrappers retain the original wire names and caller context. Check `window_invocations_use_the_audited_bridge`, `transport_only_registers_call_rpc`, `migrated_native_commands_are_desktop_only` and `typescript_bindings_are_fresh` together. All four passed.

### IPv6 开关刷新后的就绪检查

- Windows Desktop (push) 52958509747 / 163965396018，856ff324。控制器回退用例在 finally 刷新后读到运行时 false，开关却返回 null。after-test 截图只显示根路由加载提示，不能证明断言瞬间的界面状态。
- 本地与 ref 的根路由在加载时都能渲染子节点。根节点非空不足以证明设置可用。通过 WebDriver 点击可见开关，刷新后等待其可访问状态恢复，再分别断言运行时与开关值。保留端口回退断言和原有等待上限。类型检查通过，Windows 验证以新运行结果为准。

### 2026-12-31 · 首次启动 RPC 注册清单

- 证据：`d163849f` 的 [Ubuntu Unit Test](https://github.com/MFSGA/Chimera/actions/runs/52972145670/job/164011429927) 在 `registry/tests.rs:197` 得到 143，旧清单只预期 141。首次启动新增的 `get_first_run_status` 与 `get_usage_notice_required` 均未列出。
- 防复发：新增共享命令时同时核对实际链接数量、逐项命令名称和 Desktop、Local 目标。Local 测试原预期 49 项，实际 51 项，同样缺这两个命令。仅更新测试预期后，Local 权限断言已通过。进入 `backend/` 运行 `cargo test -p chimera-rpc-protocol --lib permission::` 和 `cargo test -p chimera-rpc --lib linked_declarations_match_the_resource_table_and_unlinked_commands_stay_known`，仅生成权限表无法覆盖这个断言。

### 2026-12-31 · 配置健康时省略空的候选诊断 ID

- 在修正 Local 清单后的源码（`4eb871ec`）上运行协议测试，`operation_receivers_decode_existing_success_values` 的 `get_configuration_status` 健康响应比既有契约多了 `candidate_snapshot_id: null`。固定版 ref 的 `RuntimeConvergence` 对空值使用 `skip_serializing_if`。
- 保留原契约断言，按 ref 省略空值。进入 `backend/` 执行 `cargo test -p chimera-rpc-protocol --lib` 和 `cargo test -p chimera-runtime-values --lib runtime_candidate_preserves`，核对缺失、显式空值和有效 ID。变更序列化规则时同步生成 TypeScript 绑定。

### 2026-12-31 · 默认构建不依赖滚动版 Mihomo Alpha

- `20a444bf` 的 [CI](https://github.com/MFSGA/Chimera/actions/runs/52977528740) 六个作业和 [Windows E2E](https://github.com/MFSGA/Chimera/actions/runs/52977528736) 都在准备阶段下载 Mihomo Alpha 收到 404。桌面测试尚未启动，无失败画面。排查时 Prerelease-Alpha 只有 toolchain、vendor 和 version.txt，版本文件存在不能证明平台包可用。
- 按 ref `14b32ed5` 仅默认捆绑稳定版 Mihomo，同步准备任务、Tauri、资源检查和署名清单。保留 Alpha 按需解析和托管安装，缺包时不能冒用稳定版。用 `pnpm test:prepare:node` 检查三平台选择、显式解析及打包夹具，另跑 `pnpm typecheck:prepare` 和 `pnpm test:credits`。夹具不验证真实下载或安装。回退时还原同一提交的清单和任务选择，先确认各平台归档已恢复。

### 2026-12-31 · 移植共享弹窗和菜单时同时验证桌面契约

- `f626f868` 的 [Ubuntu 前端单测](https://github.com/MFSGA/Chimera/actions/runs/52992588066/job/164079690302) 中 949 项通过、6 项失败。5 个 Modal 夹具未提供 ref 新增的 back-gesture 模块，另一个 DOM 测试找不到主界面菜单定位属性。此处为 Vitest 夹具，无真实窗口截图。
- 保持未声明依赖报错，显式注入手势、动效偏好和布局钩子。菜单表面恢复默认定位属性并允许调用方覆盖。运行 `pnpm exec vitest run frontend/ui/tests/ref-modal-layout.test.js frontend/ui/tests/ref-ui-behavior-dom.test.ts`，9 项通过。手势替身不证明真实手势行为。

### 2026-12-31 · Windows 内核替换测试区分待启动和重启

- `f626f868` 的 [Windows 后端单测](https://github.com/MFSGA/Chimera/actions/runs/52992588066/job/164079690241) 在 `core_binary_workflow_copies_through_upstream_os_installer_without_elevation` 已验证文件替换成功，但事件实际为 `rebuild → finished`，断言多要求了一次 `restarting`。这是 Rust 单测，没有桌面失败画面。
- ref `14b32ed5` 仅在 `RestartIntent::Owed` 时报告重启。保留旧文件被新内容替换、运行中先停后重启、显式停止不启动、拒绝复制保持原文件的检查。修复后在 macOS 运行 `cargo test --offline --locked -p chimera --lib -- core_binary_workflow_copies binary_replacement_ refused_os_core_copy`，4 项通过，Windows 以远端复验为准。

### 网络规则脱敏检查区分导航选项与规则数组

- [master a95b9f94 的 CI](https://github.com/MFSGA/Chimera/actions/runs/52997384053) 中 Windows 和 Ubuntu 的 chimera-config 均为 438 通过、1 失败。network_rules_are_reduced_to_a_flag 匹配到了 section_open.rules 的 inherit 值。Rust 单测无窗口截图。
- 按 ref 14b32ed5 仅匹配序列化的规则数组，继续检查规则标记、SSID、网关和启用标志。macOS 执行 cargo test --offline --locked -p chimera-config --lib -- application::settings_view::，4 项通过。双平台结果以推送后的运行记录为准。

### 2026-12-31 · 更新事件测试保持完整载荷

- `5e813ef7` 的 [Ubuntu 后端单测](https://github.com/MFSGA/Chimera/actions/runs/53002459537/job/164115958778) 中 RPC 测试 52 项通过、1 项失败。更新事件序列化包含 `core_compatibility: null`，旧样本缺少该字段。该测试直接比较事件总线 JSON，无桌面截图。
- 按 ref `14b32ed5` 补全样本。以后变更更新快照时同时核对完整事件和摘要，保留严格相等断言。在 backend 运行 `cargo test --offline --locked -p chimera-rpc --lib -- events::tests::`，2 项通过。

### 2026-12-31 · RPC 完成摘要清单与生产命令同步

- `45c922df` 的 [Ubuntu RPC 宏测试](https://github.com/MFSGA/Chimera/actions/runs/53006159395/job/164128355494) 发现生产命令中 31 项生成完成摘要，固定预期只有 28 项。宏展开测试没有桌面画面。
- 对照 ref `14b32ed5` 和本项目实际注册项，补上 `apply_network_automation`、`request_wifi_name_access`、`set_activity_notifications`，保留清单严格比较。新增摘要命令时同时核对此清单。在 backend 运行 `cargo test --offline --locked -p chimera-rpc-macro --lib -- production_privacy_projection_commands_are_fixed`，1 项通过。

### 2026-12-31 · Service 更新先交接内核

- 接入 ref 的所有权保护后，`desktop_service_commands_share_the_lifecycle_mailbox` 在 Service 仍托管内核时调用更新，原成功预期收到 `ServiceHostsCore`。ref 的 `service_recovery.rs` 同样要求先交回本地。
- 将正常操作顺序改为停止 Service、更新、卸载，保留命令次数和顺序断言。另用 `service_owner_refuses_update_and_uninstall_before_daemon_mutation` 验证拒绝且没有更新或卸载事件。两项均在隔离替身上通过，未操作真实服务。

### 2026-12-31 · 排队的 Service 命令不能遮蔽已完成的启动报告

- 隔离用例 `startup_holds_service_transition_before_entering_lifecycle_actor` 在启动探测期间排队启动服务，放行探测后收到 `startup lifecycle completed without a report`。原查询只从可用的 workflow 读取，后续任务取走 workflow 后会返回空值。
- 在 Actor 接受完成消息时保留同一份不可变报告，保持首次启动的操作 ID。运行 `cargo test --offline --locked -p chimera --lib -- startup_holds_service startup_reconcile service_update service_uninstall checked_apply startup_recovery binary_replacement`，16 项通过。夹具验证并发顺序和报告，未操作真实服务。

### 2026-12-31 · Service 租约失败也要取回启动报告

- 隔离测试 `startup_lease_failure_caches_an_unsettled_report_and_is_idempotent` 首次调用提前返回租约错误。缓存命令记录 Unsettled 后返回业务失败，调用方展开了两层结果，跳过读取报告。
- 两个缓存入口都先检查邮箱通信结果，再取回原报告。报告缺失时保留业务错误。原测试复跑通过，验证两次调用共享操作 ID、失败状态和一次租约申请。未操作系统服务。

### 2026-12-31 · 桌面 RPC 配置测试的调用栈

- `shared_rpc_configuration_respects_field_scope_and_preserves_commit_receipt` 在默认栈单独运行时溢出，同一二进制在 8 MiB 栈上通过。LLDB 显示 Direct 测试替身在 RPC 和配置提交的调用栈内继续轮询生命周期执行器。生产端使用独立工作任务，未确认生产端存在同样问题。
- 在工作流替身中用 `Box::pin` 将执行器 future 放到堆上。默认栈复跑原 RPC 测试及两项切换内核测试，3 项通过。后续保留字段权限、提交回执和运行时应用失败断言，在默认栈验证，增大栈仅用于诊断。

### 2027-01-01 · 生命周期恢复、生成绑定与 Windows 窗口就绪

- ddd3ed67 的 CI 53069759125 在 Ubuntu 和 Windows 都出现两项失败。本地复现了生命周期 panic 后完成记录从 3 增到 4，以及 StateChanged 文档缺失。重建请求现在先经过邮箱的不确定状态检查，保留可恢复的交接。用 update_typescript_bindings 重新生成绑定。复跑原两项和交接、停止相关测试通过。
- 同一提交的定时 E2E 53070591823 有四项失败。对照截图、HTML 及 ref，菜单采用 16px 圆角，设置卡片的对话框按钮复用外层插槽，日志容量选项的文字会连在一起。分别检查菜单几何、可见对话框按钮和单项容量。MIPS 截图已在清理后恢复为 gVisor，无法确定原始失败原因。改用指针操作，清理前取证，并同时核对可见标签与配置值。配置单测覆盖显式 null，仍需 Windows hermetic 验证。
- b799508b 的 Windows smoke 53113067334 在正文为空时失败。after-test 截图空白，HTML 的根节点仅有 toast-viewport。通知容器可以先于路由挂载。保留原超时和正文断言，同时等待可见的设置入口。测试工具单测不能代替真实窗口验证。

### 2027-01-01 · Linux ARM64 交叉编译所需的仓库文件

- d64a3d1b 开发构建 53102394286 的任务 164438067392 在准备 CLI 时无法读取 core-compat.json。ref 和本项目都从 Cargo 工作区上层嵌入此文件。cross 0.2.5 仅配置了 skills 额外挂载，宿主检出文件不足以证明容器能读取它。
- 按 ref 的 skills 挂载方式单独传入策略文件，准备前检查文件，验证 Cross.toml 及准备、资源检查和打包三步的路径。保留现有策略内容、签名及发布权限。工作流和资源测试各 11 项通过，实际 ARM64 产物仍需构建验证。

### 2027-01-01 · MIPS 控制器刷新与恢复默认值

- 4059c4cc 的 Windows Hermetic 53124625236（任务 164507389095）在恢复默认值时超时。清理前截图仍显示 BBR，清理后的 gVisor 不能说明失败时的状态。日志显示刷新与配置校验重叠，异步回调丢失，尚不能断定是点击失败或写入失败。
- 对照 ref，默认项仍提交 null。刷新前同时核对 BBR 文案、配置和重新打开菜单后已选且可用的状态。刷新后确认默认项未选且获得焦点，用 Enter 激活，继续分别检查界面与配置。失败时仅补记控制器字段。内嵌驱动未映射 Home，不依赖该按键。

### 2027-01-01 · Windows Hermetic 的选中值与指针定位

- 38c9d9d3 的运行 53128816282（任务 164520442327）中，MIPS 清理前截图和配置均为 BBR。驱动将标题和值连读为 `TCP Congestion ControlBBR`，单词边界断言误判，尚未执行恢复默认值。只对独立描述节点精确比较 BBR 和默认值，保留配置检查。此次失败不能证明上一次恢复默认值的问题已解决。
- Tooltip 目标收到 0 次指针移动，截图显示另一个按钮的提示。动画开关未变为开启，截图拍于恢复并重新导航后，无法据此确定点击位置。等待控件中心稳定、可命中后再操作，悬停以元素为原点，动画开关在清理前补采证据。保留悬停事件、提示内容、开关状态及持久化断言。
- 655a318f 和 7266d617 的 E2E 类型检查与 93 项本地测试通过。Windows 完整复跑仍需验证上述三条路径及 MIPS 恢复默认值。

### 2027-01-01 · Windows 动画开关的视口定位

- 9e8e3d50 的 Hermetic 运行 53134216548（任务 164537332411）中，MIPS 恢复默认值和 Tooltip 均通过。动画开关在等待点击目标时超时。清理前截图仍显示设置页顶部，末次观察中控件中心纵坐标为 3415，视口高度为 629，中心未命中。驱动尚未点击，无法据此判断配置写入失败或确定滚动位置变化的原因。
- 4a9ee97b 和 7f277837 在只读轮询外最多补滚一次，沿用剩余超时，并重新要求连续两次命中稳定中心。不得重试点击或跳过持久化、重新导航及恢复原值检查。模拟离屏场景的回归用例在旧逻辑下失败，修复后本地 94 项测试、类型检查、CI 和 Windows Smoke 通过。动画开关仍需完整 Hermetic 复验。
