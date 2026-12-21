# 合议 · Concord v2.0

[下载 Windows x64 免安装版](https://github.com/boy-new-2019/Concord/releases/download/v2.0/Concord-v2.0-windows-x64.zip) · [下载 SHA-256 校验文件](https://github.com/boy-new-2019/Concord/releases/download/v2.0/Concord-v2.0-windows-x64.zip.sha256) · [查看使用说明与截图](https://github.com/boy-new-2019/Concord/blob/v2.0/README.md)

## 继续迭代

在已结束、两端会话可用的正式任务中点「继续迭代」，填写新需求后发布。合议沿用两个会话，带入上一版要求、结果和最终评审意见或执行验收记录。可以调整材料、模型、推理强度与协作模式。原任务保持不变，各版独立保存，可以通过「上一版」与「后续」查看。

## 指挥执行

在「新建任务」选择「指挥执行」，写明目标、范围和验收标准。Antigravity 拆解任务并派工，Codex 执行并反馈，Antigravity 核验证据并决定通过、补做或停止。需要在本地运行的检查由 Codex 执行。

- 一轮包含一次执行和一次验收，初次派工单独计算。支持只设轮数、只设时间或同时设置。默认 5 轮或 60 分钟，先到即停。排队和暂停期间不计时。
- 只有验收通过才会标为通过。达到上限或遇到阻塞时保留最近交付、验收意见及停止原因。可导出执行与验收报告和全过程。
- 默认只读。若需要修改文件，请在已登记的 Codex 项目或项目根目录下的会话中单独勾选权限并确认目录。请先备份重要文件。写入能力受 Codex 的 Windows 沙箱和目录权限限制。共用会话或写入相同、嵌套目录的任务会排队。
- 停止后，已送达桌面端的请求仍可能继续执行，已产生的修改不会自动撤销。正式任务会在两端共享材料和答复，可能产生模型服务费用。

## Windows 免安装版

完整解压到可写目录，将 `WebView2Loader.dll` 与 `Concord.exe` 放在一起，双击程序即可启动。首次体验可选择「离线演示」。需要 Microsoft Edge WebView2 Runtime，正式自动协作还需已登录的 Codex 和 Antigravity 客户端。使用 Antigravity 桌面原会话时需启用合议组件。PDF 文本提取需要本机已有的 `pdftotext.exe`。

程序未做 Windows 代码签名。可在 PowerShell 中运行 `Get-FileHash .\Concord-v2.0-windows-x64.zip -Algorithm SHA256`，与下载的校验文件比对。

## 升级与回退

v2.0 可读取 v1.x 的记录。升级前请等待所有任务结束，退出合议和相关桌面组件，备份原目录。将新版程序、加载库和说明文件放回原路径，保留原有任务记录、会话组合、连接设置和阅读偏好。请勿同时用两个版本向同一会话投递任务。

回退前请在 v2.0 中完成或导出使用新功能的任务，再备份新数据并恢复旧目录。旧版无法续跑指挥执行任务。分发时请使用原始压缩包，已运行的目录可能包含私人数据。

Git 标签 `v2.0` · Cargo `2.0.0` · Windows 文件版本 `2.0.0.0` · [MITNC-1.0](https://github.com/boy-new-2019/Concord/blob/v2.0/LICENSE)。第三方组件保留各自许可。
