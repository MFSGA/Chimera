# 图标缓存返回后的即时读取

Chimera `2453f6530` 与固定 ref `beddab478` 的 `service/icon.rs` 采用相同的写入步骤。上游 [#7148](https://github.com/libnyanpasu/clash-nyanpasu/pull/7148) 修改了 `write_cache_file`，使缓存写入完成后再返回。将 `nyanpasu-core` 和 `nyanpasu-contracts` 映射到对应 Chimera 包。测试沿用本地 `PathResolver::with_base_dirs`。

- L2。沿用现有 `get_cached_icon`、缓存键、序列化和写入失败时返回已取到内容的策略。无接口和数据迁移，撤销该提交可单独回退。
- 在 backend 运行 `cargo test --locked -p chimera-core --lib service::icon::tests::`。每例独占并自动回收临时目录，真实文件系统，模拟取图，禁止依赖网络或用户目录。
- 先检查已有的调用端口与缓存命中。新增用例对 16 个不同 URL 分别取 64 KiB 模拟图标，函数返回后立即独立读取并用 postcard 解码，逐字节检查 MIME 和内容。再次获取同一 URL 必须命中，总取数次数为 16。另预置截断文件，核对首次读取能重新获取并修复，第二次不重复取数。
- 当前台写入提前返回时，独立读取可能在反序列化处报告 `DeserializeUnexpectedEnd`。测试不延时、不轮询、不重试。单次通过不能排除时序问题。压力对照应分别保留每轮结果和首个错误。
- T01–T14 按文件单元测试边界适用。没有界面交互、外部下载、进程重启或宿主设置变更。没有验证断电持久性、同一路径的并发替换或已发生写入错误时仍能成功缓存。
