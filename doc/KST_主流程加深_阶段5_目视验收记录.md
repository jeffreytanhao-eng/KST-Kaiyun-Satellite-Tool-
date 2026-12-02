# KST 主流程加深 阶段 5 目视验收记录

**版本**: v1.0  
**日期**: 2026-12-02  
**目视时间**: 2026-12-02 15:23:15–15:28:29（Asia/Shanghai）  
**产品名**: OSKT  
**方法**: 一次性 Chrome 用户目录 + Playwright（headless，`channel: 'chrome'`），地址 `http://localhost:5173/`（Vite 仅监听 IPv6 `[::1]:5173`）。未附着已有用户配置，未动 Jeffrey 已打开的 Chrome。脚本：`C:\Users\tanha\agent-tools\kst-visual-pw\phase5-visual.mjs`，补拍 `phase5-visual-followup.mjs`、`phase5-visual-toast.mjs`。  
**结论**: 计划书 §5.2 / §8 工作台目视必须项 **通过**。对已成功覆盖任务点击「解读结果」时，外部模型返回 TPM 限流（429），未能审到模型正文；该失败属于服务配额，不是本阶段产品缺陷，不另写开发跟进。

---

## 1. 环境

- 前端：已有 Vite（PID 20840，2026-12-02 09:47:28 Asia/Shanghai 启动）监听 `[::1]:5173`，本验收直接使用，未重启。
- 后端：已有 `kst-server`（PID 25904，2026-12-02 14:35:04 Asia/Shanghai 启动）监听 `127.0.0.1:18080`，本验收直接使用，未重启。可执行文件时间 14:35:03，晚于阶段 5 后端源码（`orbit.rs` 14:29:26、`ai.rs` 14:29:59）。`SituationView.vue` 此后于 14:56:01 仍有前端改动，由已在跑的 Vite 直接提供，未重启 node。
- 未读、未改 `.env`。未导入 Space-Track。未破坏 Jeffrey 原场景：先点「示例场景」（新建 `示例场景 · 多对象分析 · ba0bb2`）再改名为临时场景。打开时下拉框停在既有「阶段4目视验收-临时场景」，未改其内容。
- 一次性 profile：`C:\Users\tanha\agent-tools\kst-phase5-visual-chrome-profile`（主流程）、`...\kst-phase5-visual-chrome-profile-followup`（解读补拍）、`...\kst-phase5-visual-chrome-profile-toast`（限流提示补拍）。
- 视口：1920×1200。

四区布局实测（与阶段 1 / 4 一致）：顶栏高 56 px，左栏 300×1090，右栏 380×1090，时间线高 54 px（y=1146），中区 Cesium / 地面轨迹 1240×1048。

---

## 2. 临时对象（可删）

- 场景：`阶段5目视验收-临时场景`（由刚创建的「示例场景 · 多对象分析 · ba0bb2」改名）。
- 覆盖定义：`阶段5目视-覆盖-多资产`（区域 5°–55°N、70°–140°E，网格 5°，165 点，N=2，三颗卫星资产，分析窗 6 小时、步长 60 s）。
- Access 定义：`阶段5目视-星地Access`（默认 KST-SAT-01 · LEO → 北京站）。

覆盖 job：`2c23738f-680a-493a-9736-934bc9703145`，约 1–2 s 完成。结果：简单覆盖率 0.52121（86/165，界面 52.1%），平均重访约 2h 41m，最大重访 6h 0m，N=2 覆盖率 2.4%。瞬时曲线 361 点，`maxRatio=0.29697`（49/165），`minRatio=0.01818`，未超过 1，瞬时点数未超过总点数。分析窗界面为北京时间 `2026-12-02 15:23:48`–`21:23:48`。

Access job：`cb23722f-ceb5-4beb-8d57-e4817b894ce7`，成功，2 个窗口（KST-SAT-01 · LEO → 北京站）。  
链路 job：`dd449ccc-3e82-43d5-958c-547a00e50d9c`，成功，1 个窗口（同一对星地；来源为内部旧 Access 引擎、仅仰角）。

---

## 3. 逐项结果

### 3.1 自动进入工作台，OSKT，四区仍在 — 通过

打开 `http://localhost:5173/` 后直接进入 `/situation`，标题 `OSKT · 空间任务分析与仿真平台`，顶栏产品名为 OSKT，可见 EN / admin，未见登录页。四区（顶栏、对象树、中区三维、右栏页签、底栏时间线）完整，页签结构与阶段 1 骨架一致。

证据：`01-launch-workbench.png`（打开时仍停在「阶段4目视验收-临时场景」）、`02-temp-scene.png`、`13-final-workbench.png`。

### 3.2 覆盖计算结果：瞬时曲线不超过 100%；摘要可见网格 / 点数 / 未做面积加权口径 — 通过

三资产（LEO / MEO / GEO）同时参与。官方简单覆盖率 52.1%（86/165）。后端曲线最大瞬时覆盖率为 0.29697（49/165），未超过 1；这是 job JSON 中的原始 `curve[].coverage_ratio`，不是只靠前端把曲线夹紧到 100%。SVG 最高点 y=70.3，与 `(1-0.29697)×100` 一致。中区摘要写明：「口径：等经纬网格；简单覆盖率为已覆盖网格点数 / 总点数，未做面积加权；重访按覆盖时间间隔统计。」并同时给出三种 FOM。右栏同步有同一口径说明。地面轨迹视图总高仍为 1048 px，摘要条 86 px，不是细缝。

证据：`05-coverage-computed.png`、`05b-coverage-right.png`、`06-track-summary-caliber.png`、`06b-track-summary-bar.png`、`07-coverage-curve.png`，以及 `metrics.json` 中 `curveStats`。

### 3.3 空态点名三种 FOM — 通过

计算前的地面轨迹摘要为「尚未计算覆盖」，提示：「运行覆盖计算后，此处显示三种基础 FOM：简单覆盖率（网格点计数）、平均 / 最大重访、N 重覆盖（N 重覆盖率与时长）。」摘要条高 64 px，`.track-view` 总高 1048 px，未把地图压成细缝。

证据：`04-empty-track-summary.png`、`04b-empty-summary-bar.png`。

### 3.4 AI 面板可关闭；默认不把失败任务当主摘要 — 通过（模型正文因限流未审到，记观察项）

右栏「AI」页签可进入，也可切到「属性」或「覆盖」离开，工作台不被挡住。配置为已启用。默认分析对象是已成功的「覆盖任务」；主按钮为「解读结果」「生成报告」；「参数推荐」在单独一块，不是默认主路径。未见失败任务出现在分析对象中。

对应该成功覆盖任务点击「解读结果」后，后端已能装载任务摘要并发起模型调用，但外部服务返回 429（TPM 限额已用尽）。界面顶部出现「AI 请求失败: AI 服务返回 429 Too Many Requests…」提示，输出区仍为「暂无 AI 输出」。未填写或改动密钥，未读取 `.env`。因此未能审读模型是否在正文里写出口径 / 适用边界。实现侧的提示词与 `coverage_summary` 口径已在代码与单元测试中关闭，本次目视把限流记为观察项，不作为必须再开发。

证据：`08-ai-panel.png`、`08b-ai-panel-right.png`、`09-ai-closed-props.png`、`14-ai-before-interpret.png`、`15-ai-interpret-coverage.png`、`15c-ai-interpret-toast.png`、`16-ai-closed-after-interpret.png`。

### 3.5 链路窗口能在时间线与 Access 对照；时间为北京时间 — 通过

在同一临时场景先计算星地 Access（2 窗），再在「链路」页签计算链路预算（1 窗）。底栏时间线同时出现绿色 Access 色块与蓝色链路色块，图例为「Access 窗口 · 链路窗口（内部旧 Access 引擎计算，仅仰角可见性）」。时钟为 `2026-12-02 15:23:35（UTC+08:00）`，表单时间为 `YYYY-MM-DD HH:mm:ss` 并标注「时间按北京时间（UTC+08:00）编辑」。切到「覆盖」页签后链路色块消失，避免被误认为覆盖 / Access 专用结果；Access 色块仍可保留。未做「复用已保存 Access 定义窗口」的可选项，界面已如实标明窗口来源，未声称与已保存定义对齐。未扩建天线库或射频模型。雷达页签未再单独跑一次，链路已满足「链路或雷达」抽查。

证据：`10-access-result.png`、`10b-access-timeline.png`、`11-link-with-access-timeline.png`、`11b-timeline-bands.png`、`11c-link-right.png`、`12-left-link-tab-timeline.png`。

### 3.6 时间仍是北京时间格式；未推倒工作台 — 通过

全程时间为 `YYYY-MM-DD HH:mm:ss` + `UTC+08:00` / 「北京时间」。未见美式 `12/2/2026, 3:23 PM`。覆盖、Access、链路均走既有右栏页签、对象树槽位和底栏时间线，未另起界面，四区尺寸与阶段 1 一致。

证据：`01-launch-workbench.png`、`07-coverage-curve.png`、`11b-timeline-bands.png`、`13-final-workbench.png`。

---

## 4. 截图与原始记录路径

盒子：`/workspace/kst-docs/phase5-visual/`  
办公电脑：`C:\Users\tanha\agent-tools\kst-phase5-visual-shots\`

| 文件 | 说明 |
|------|------|
| 01-launch-workbench.png | 自动进入工作台，OSKT，四区 |
| 02-temp-scene.png | 临时场景已改名并保存 |
| 03-3d-propagated.png | 传播后的三维地球 |
| 04 / 04b | 空态地面轨迹摘要，点名三种 FOM |
| 05 / 05b / 05c | 多资产覆盖计算后的工作台、右栏、三维网格 |
| 06 / 06b | 地面轨迹 + 中区口径与三种 FOM |
| 07 | 右栏覆盖定义、结果与曲线 |
| 08 / 08b / 09 | AI 已启用、默认覆盖任务、离开页签即关闭 |
| 10 / 10b / 10c | Access 结果与时间线 |
| 11 / 11b / 11c | 链路与 Access 在同一时间线对照 |
| 12 | 离开链路页签后链路色块已清除 |
| 13 | 最终四区布局 |
| 14 / 14b / 15 / 15b / 15c / 16 | 解读补拍；15c 为 429 限流提示 |
| metrics.json、notes.txt、followup-notes.txt、interpret-error.json | 布局、job 与限流原文（已避免写入密钥） |

---

## 5. 确认

- 未停止或重启已在跑的前端 / 后端，未动 Jeffrey 已打开的 Chrome。
- 未改产品代码，未 commit / push，未改登录，未改已发布计划书或旧验收记录。
- 主流程 15:23:15–15:24:38，退出码 0；解读补拍 15:25:48–15:26:58；限流提示补拍 15:28:06–15:28:29。首次加载有一条 404 资源警告，以及 Cesium「Entity geometry outlines are unsupported on terrain」提示，与阶段 1 / 3 / 4 目视相同，未挡住工作台。

**文档结束**
