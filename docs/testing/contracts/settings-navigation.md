# settings-navigation-desktop

## 目标和依据

L1，修复 Windows [51716390045 的作业 159872366026](https://github.com/MFSGA/Chimera/actions/runs/51716390045/job/159872366026) 在 ea9c467f 上的布局断言。afterTest 截图在整套清理前显示代理页和可见侧栏部分。错误记录和同期 HTML 补全了屏幕外的 20 项。0539ee3f 和 50364f93 新增远程访问和集成，原断言仍为 18。6bb9d3ab 与两个 PR 的导航一致。

对照干净 ref beddab47874580f81b70664d37dd92d0a626d428 的 frontend/nyanpasu 中 settings-navigate.tsx、settings-navigate.browser.test.tsx，映射至 frontend/chimera 的同名导航及品牌路由。只改 Chimera 的桌面测试，保留其他本地入口。无产品、接口、配置格式、权限、CI 或 legacy/Agent 变更。回退单笔测试提交即可，旧断言将重新失败。改动权限或 CI 需另行批准。

## 验收和边界

- 已注册 settings、hermetic 中的 settings-main-layout.e2e.ts。Windows PR 桌面环境使用 WebDriver，主窗口 1240×638、中文、浅色、字体已加载。沿用套件窗口和主题准备及结束恢复，IPC、语言缓存仅用于准备及清理。
- 代理页保持四组、完整有序路径、活动项和原布局检查。同数量错链、重复、分错组和额外孤立项均须失败。清单独立于生产导航。
- 在设置侧栏分别点击远程访问和集成。每项均从不同页面进入，当前页不刷新，核对活动路由、显示的中文页标题及桌面专属内容。禁止启动服务器、生成令牌或安装工具。
- 各阶段沿用 15 秒只读观察，点击一次。失败由 afterTest 采集对应测试名的错误、页面和截图，保持在隔离诊断目录，不对外发布原始内容。清理聚合报告窗口、语言、主题恢复错误。
- T01–T05、T07、T10–T14 适用。只测导航，无业务写入、网络故障、刷新或冷启动验收。离线 HTML 回放只能核对清单。实际执行结果见 PR。
