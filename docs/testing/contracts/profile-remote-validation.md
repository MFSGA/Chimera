# profile-remote-validation

L1，仅修改 tauri-e2e 的已有 profiles / hermetic 桌面用例。目标是让远程配置的空地址验证能稳定到达表单。无产品、持久化、legacy、Agent、权限、网络或 CI 改动。可单独回退本笔提交。涉及上述边界的改动需另行评估。

- 基线为 master 76d96b28，干净 ref beddab47874580f81b70664d37dd92d0a626d428。frontend/nyanpasu 对应 frontend/chimera 的 profiles/_modules/import-button.tsx 中 FabMenuTrigger 与 FabMenuItem，以及 subscription-url-schema.ts。Chimera 使用已有 data-slot 定位。
- [Windows 51719698488 作业 159883133841](https://github.com/MFSGA/Chimera/actions/runs/51719698488/job/159883133841) 在 6bb748a9 上的 pointerMove 失败。afterTest 图片和 HTML 显示一个已启用的导入按钮，菜单关闭。锁定 WebdriverIO 9.32.0 的 build/index.js 中 perform 在调用 performActions 前检查 origin 的 W3C 元素键。诊断发生在异常之后，不能确定是初次查询过早还是重新渲染。
- 原逻辑在路由就绪后再次导航，根节点有内容就取得单次查询对象。现在先清除旧动作参数完成页面准备，等待已有路由就绪条件。每步重新查找唯一显示的元素，再执行一次 W3C 鼠标动作。重复或缺失控件须在定位阶段失败。禁止 DOM 点击替代、测试重试和延长超时。
- T01–T14 按桌面表单场景应用。独立窗口尺寸、隔离配置，IPC 仅读取 UID 集合作交叉检查。提交空 URL 后当前界面应显示字段错误，输入仍可见且 aria-invalid 为真。取消后确认对话框关闭并复核 UID。刷新时核对文档时间原点变化和加载完成，再验证列表入口可见、路径正确、UID 集合不变。没有外部请求或冷启动结论。
- 定位、校验、刷新沿用 15 秒等待及现有路由准备。afterTest 在恢复窗口前记录错误与截图。只保留本地隔离诊断。失败清理由套件结束钩子恢复尺寸，测试数据由隔离运行器回收。执行结果见 PR。
