# 前端测试

Vitest 使用两个项目。Node 运行单元测试和已有的模拟环境测试，Playwright Chromium 运行 React 组件与 Hook 测试。它们直接使用工作区源码。运行这两组测试无需构建桌面应用、启动 Tauri 或下载内核。

## 安装和执行

从仓库根目录使用 Node 24 和仓库指定的 pnpm 版本。

```sh
pnpm install --frozen-lockfile
pnpm exec playwright install chromium
# Linux 上需要安装浏览器系统依赖时使用
pnpm exec playwright install --with-deps chromium
```

| 目的                            | 命令                                                          |
| ------------------------------- | ------------------------------------------------------------- |
| 运行全部前端用例                | `pnpm test:frontend`                                          |
| 仅运行 Node 项目，无需 Chromium | `pnpm test:frontend --project unit`                           |
| 仅运行 Chromium 项目            | `pnpm test:frontend --project browser`                        |
| 运行一个包                      | `pnpm test:frontend frontend/interface/tests`                 |
| 按文件路径片段筛选              | `pnpm test:frontend remote-access`                            |
| 在有窗口的浏览器中调试          | `pnpm exec vitest --project browser --browser.headless=false` |
| 检查测试的 TypeScript 类型      | `pnpm lint:ts:tests`                                          |
| 检查整个工作区的类型            | `pnpm typecheck`                                              |

测试与独立类型检查都会准备 Paraglide。两者会写入同一个生成目录，请依次执行。已有的聚焦命令如 `pnpm --filter chimera-ui test:integrations` 仍可使用。CI 通过统一入口执行全部前端用例。

## 新增测试

把文件放入所属包的 `frontend/<package>/tests/`，可以使用子目录。以 `*.test.ts` 或 `*.test.tsx` 命名 Node 测试，以 `*.browser.test.ts` 或 `*.browser.test.tsx` 命名 Chromium 测试。两个项目的匹配范围互斥，无需逐个登记文件。已有的两个 JavaScript 契约测试也会执行。

从 `vitest` 显式导入测试函数。使用工作区包的公开导出。测试配置保留应用的 `@`、`@root` 和 `@interface` 解析方式，用空组件替代 `~icons` 图标。图标的真实外观需另行验证。

在 Chromium 中用 `vitest-browser-react` 挂载组件，优先按角色和可访问名称查找控件。操作执行一次，异步断言等到可见结果或明确的完成信号。每个用例创建独立的 QueryClient 和合成数据，按实际边界模拟 IPC，结束时卸载组件、清空缓存、恢复全局对象并释放等待中的请求。若组件能捕获 IPC 错误，请单独检查是否有意外调用。测试区分桌面与网页时，按场景设置并恢复 `isTauri`，单独调用 `mockIPC` 无法切换这个标志。

## 失败诊断与覆盖边界

先查看失败用例、断言和错误栈。Chromium 断言失败时查看 `.vitest/attachments/failure-screenshots/`，测试文件未能导入等情况可能没有截图。CI 前端步骤失败时只上传这个目录的 PNG，保留一天。分享前检查截图内容和采集时机。

浏览器测试验证组件交互和模拟边界内的状态。涉及原生授权、真实网络、磁盘持久化和冷启动的验收请使用[桌面 E2E](../tauri-e2e/README.md)及相应的隔离环境。测试编写遵循[测试规范](testing/README.md)，参考版本、范围和例外见[迁移契约](testing/contracts/frontend-vitest.md)。
