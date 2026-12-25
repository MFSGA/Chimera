# auto-update-preference

## 范围与证据

L1。修复 tauri-e2e 的自动检查更新开关测试，保持应用实现、权限、更新通道、真实检查和下载策略不变。不改主界面、旧版、Agent、IPC 或持久化接口。回退本次测试提交即可。更改更新策略、CI、宿主或权限需另行授权。

基线 master f8d6e5a4，干净 ref beddab47874580f81b70664d37dd92d0a626d428。[Windows 作业 159938320989](https://github.com/MFSGA/Chimera/actions/runs/51736830168/job/159938320989) 在读取初始状态时超时，未执行点击或恢复。afterTest 图像及 HTML 显示一个可见、未禁用且未选中的开关。缺少等待过程中的元素身份和遮挡记录，无法确定当时的触发原因。

ref 的 frontend/nyanpasu 设置页 about/updates/_modules/update-preferences-section.tsx 与本地 frontend/chimera 设置页 chimera/updates/_modules/update-preferences-card.tsx 共用同名 UpdatePreferencesControls 和 enable_auto_check_update 字段。Chimera 还会在更新器忙、不可用或加载时禁止操作。测试通过现有 SwitchItem → useSetting → patch_app_config 路径操作，通过 get_app_config 观察后端值。旧版设置与其共用应用配置。

## 契约与失败边界

- 已注册 settings 与 hermetic。Windows 隔离应用的主窗口中打开更新设置，不依赖语言和初始布尔值。每次观察重新查找唯一开关，要求 WebdriverIO 判断可点击、aria-checked 有效且与应用配置一致。等待只读，点击一次，不重试写入。
- 改为相反值，先检查当前界面和后端，再刷新并核对新文档、路由和开关。清理用相同控件恢复原值，刷新后复核。只验证页面重载及运行中配置，不证明磁盘、进程重启、可信原生输入或外部更新请求。
- WebdriverIO 9.32.0 在同一引用上轮询 waitForClickable。离线替换节点可复现旧引用不可见而新引用可点击。遮挡、重复目标、非布尔值、后端不同步或刷新没有换文档均须失败。驱动边界见 [U02/U04](../upstream-evidence.md)。
- 控件观察每次 15 秒，原页面加载预算内等待新文档。报告最后可用的观察值。主体失败时在清理前保留现场截图，再确认路由。界面与应用配置失配时通过重载重新同步，仍不一致则报告恢复失败。采证或清理失败与主体异常聚合。仅在隔离诊断目录采证，避免记录完整应用配置。T01–T14 按桌面设置边界适用，网络和升级不在契约内。
