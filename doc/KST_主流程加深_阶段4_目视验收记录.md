# KST 主流程加深 阶段 4 目视验收记录

**版本**: v1.0  
**日期**: 2026-12-02  
**目视时间**: 2026-12-02 13:51:16–13:56:32（Asia/Shanghai）  
**产品名**: OSKT  
**方法**: 一次性 Chrome 用户目录 + Playwright（headless，`channel: 'chrome'`），地址 `http://localhost:5173/`（Vite 仅监听 IPv6 `[::1]:5173`）。未附着已有用户配置，未动 Jeffrey 已打开的 Chrome。脚本：`C:\Users\tanha\agent-tools\kst-visual-pw\phase4-visual.mjs` 与补拍 `phase4-visual-followup.mjs`。  
**结论**: 计划书 §8 工作台目视必须项 **通过**。

---

## 1. 环境

- 前端：已有 Vite（PID 20840，2026-12-02 09:47:28 Asia/Shanghai 启动）监听 `[::1]:5173`，本验收直接使用，未重启。
- 后端：已有 `kst-server`（PID 28768，2026-12-02 11:43:23 Asia/Shanghai 启动）监听 `127.0.0.1:18080`，本验收直接使用，未重启。可执行文件时间 11:43:22，晚于阶段 4 后端源码。
- 未读、未改 `.env`。未导入 Space-Track。未破坏 Jeffrey 原场景：先点「示例场景」再改名为临时场景。
- 一次性 profile：`C:\Users\tanha\agent-tools\kst-phase4-visual-chrome-profile`（主流程）与 `...\kst-phase4-visual-chrome-profile-followup`（补拍地面轨迹与最大重访着色）。
- 视口：1920×1200。

四区布局实测（多次 dump 一致）：顶栏高 56 px，左栏 300×1090，右栏 380×1090，时间线高 54 px（y=1146），中区 Cesium / 地面轨迹 1240×1048。

---

## 2. 临时对象（可删）

- 场景：`阶段4目视验收-临时场景`（由「示例场景」创建后改名）。
- 覆盖定义：`阶段4目视-覆盖-卫星`（区域 5°–55°N、70°–140°E，网格 5°，165 点，N=2，三颗卫星资产，分析窗 6 小时、步长 60 s）。
- 对照定义：`阶段4目视-覆盖-空定义对照`（保存但未计算，用于切换清除）。

本次计算 job：`cc29460c-f0b2-41d0-92fb-86dbf7bbd007`，约 3 s 完成。结果：覆盖率 0.80606（133/165）、平均重访 15818.2 s（界面 4h 23m）、最大重访 21600 s（6h 0m）、N=2 覆盖率 0.01818（1.8%）、N 重时间占比 0.007107（0.7%）。开始 `2026-12-02T05:52:40.388Z` = 北京时间 `2026-12-02 13:52:40`。

---

## 3. 逐项结果

### 3.1 自动进入工作台，OSKT，四区布局仍在 — 通过

打开 `http://localhost:5173/` 后直接进入 `/situation`，标题 `OSKT · 空间任务分析与仿真平台`，顶栏产品名为 OSKT，可见 EN / admin，未见登录页。四区（顶栏、对象树、中区三维、右栏页签、底栏时间线）完整。

证据：`01-launch-workbench.png`（打开时下拉框仍停在既有「阶段3目视验收-临时场景」，随后新建临时场景，未改该旧场景内容）、`02-temp-scene.png`、`17-final-workbench.png`。

### 3.2 能创建并保存 CoverageDefinition，出现在对象树；保存/刷新后再打开还在 — 通过

在右栏「覆盖」页签新建、填写区域与网格、保存为 `阶段4目视-覆盖-卫星` 后，对象树「覆盖定义 / FOM」从空态变为 1 条，再保存对照定义后为 2 条。整页刷新后重新选择该临时场景，树中两条定义仍在；选中 `阶段4目视-覆盖-卫星` 后表单参数与保存时一致（5–55 / 70–140、网格 5°、165/5000、N=2、开始/结束北京时间 13:52:40–19:52:40）。

证据：`05-coverage-tab-empty.png`、`05b-coverage-form-empty.png`、`06-coverage-computed-3d.png`、`15-reload-scene-tree.png`、`15b-reload-tree.png`、`16-restored-after-reload.png`。

### 3.3 能完成一次覆盖计算，地面轨迹或网格/摘要能看到结果；空态不把地图压成细缝 — 通过

计算成功后，三维网格在亚洲至西太平洋区域着色，顶栏提示「覆盖结果: 80.6%」，右栏与中区摘要均为 80.6%（133/165）。地面轨迹视图下，轨迹底图仍占满中区，摘要条贴在地图下方。

空态（选中未计算的对照定义）：摘要条文案为「尚未计算覆盖」，高度 64 px，`.track-view` 总高仍为 1048 px（地图区域约 981–984 px），不是细缝。

证据：`06-coverage-computed-3d.png`、`08-coverage-grid-legend.png`、`12-track-summary-foms.png`、`12b-track-summary-bar.png`、`04-empty-track-summary.png`、`04b-empty-summary-bar.png`。

### 3.4 三种 FOM 在界面上可区分，并均有计算结果 — 通过

右栏与中区摘要同时给出：

- 覆盖率 80.6%
- 覆盖点 133 / 165
- 平均重访 4h 23m
- 最大重访 6h 0m
- N=2 重覆盖率 1.8%（右栏另有 N 重时间占比 0.7%）

N=2 远低于简单覆盖率，符合「同时可见」而非「先后累计」。着色指标可切换：可见时长（绿–青–红图例，最大 6h 0m）、最大重访（红/橙热力，图例最大 5h 59m）、N 重时长（图例最大 2h 34m）。不是只有开关没有计算。

证据：`07-coverage-right-fom.png`、`12b-track-summary-bar.png`、`10-metric-revisit.png`、`11-metric-nfold.png`。

### 3.5 同一次结果在树选中态、摘要/表、地图或网格着色中一致；时间为北京时间；CSV 表头抽查 — 通过

job 结果、右栏、中区摘要、结果表（133 行）与三维着色均指向同一组数字。时钟与表单时间为 `YYYY-MM-DD HH:mm:ss` + `UTC+08:00` / 「时间按北京时间（UTC+08:00）编辑」。时间线示例：`2026-12-02 13:51:32（UTC+08:00）`。

导出 `coverage-cc29460c.csv`（38947 字节）。文件头含：

```
# n_fold,2
# coverage_ratio,0.806061
# mean_revisit_seconds,15818.2
# max_revisit_seconds,21600.0
# n_fold_coverage_ratio,0.018182
# n_fold_time_ratio,0.007107
# start_utc,2026-12-02T05:52:40.388Z,start_beijing,2026-12-02 13:52:40
# end_utc,2026-12-02T11:52:40.388Z,end_beijing,2026-12-02 19:52:40
```

逐点列表头含 `start_utc,start_beijing,end_utc,end_beijing,reference_frame,ut1_source`。副本：`phase4-visual/csv/coverage-cc29460c.csv`。

证据：`07-coverage-right-fom.png`、`09-coverage-timeline.png`、`12-track-summary-foms.png`、上述 CSV。

### 3.6 未推倒工作台，覆盖走既有壳和槽位 — 通过

覆盖编辑在既有右栏「覆盖」页签，摘要在既有地面轨迹下方 `track-coverage` 槽，图例叠在三维中区，曲线占用原 Access 曲线槽位风格，对象树仅把「覆盖定义 / FOM」从占位换成真实列表。页签仍是属性 / Access / 覆盖 / 传播 / 链路 / … 原结构。

证据：`01-launch-workbench.png`、`12-track-summary-foms.png`、`17-final-workbench.png`。

### 3.7 恢复与切换（计划书目视清单补充）— 通过

从已出结果的定义改选「阶段4目视-覆盖-空定义对照」后，三维图例与结果表消失，右栏回到「尚未计算覆盖」，未把上一张网格留在空定义上。再从对象树点回 `阶段4目视-覆盖-卫星`，同一 job 结果与网格恢复。整页刷新并重新打开场景后，再点该定义，80.6% / 133/165 与网格再次恢复。

证据：`13-switched-empty-definition.png`、`13b-empty-def-right.png`、`14-restored-from-tree.png`、`14b-restored-right.png`、`16-restored-after-reload.png`、`16b-reload-right.png`、`16c-reload-3d.png`、`18-followup-3d-restored.png`。

---

## 4. 截图与原始记录路径

盒子：`/workspace/kst-docs/phase4-visual/`  
办公电脑：`C:\Users\tanha\agent-tools\kst-phase4-visual-shots\`

| 文件 | 说明 |
|------|------|
| 01-launch-workbench.png | 自动进入工作台，OSKT，四区 |
| 02-temp-scene.png | 临时场景已改名 |
| 03-3d-propagated.png | 传播后的三维地球 |
| 04-empty-track-summary.png / 04b-empty-summary-bar.png | 空态地面轨迹与 64 px 摘要条 |
| 05 / 05b | 覆盖页签空表单 |
| 06 / 08 | 计算后三维网格与图例 |
| 07 | 右栏定义 + 三种 FOM |
| 09 | 时间线，北京时间 |
| 10 / 11 | 最大重访 / N 重时长着色 |
| 12 / 12b | 地面轨迹 + 中区 FOM 摘要 |
| 13 / 13b | 切换到空定义，结果已清除 |
| 14 / 14b / 14c | 从对象树恢复 |
| 15 / 15b | 刷新后再打开，两条定义仍在树上 |
| 16 / 16b / 16c / 17 / 18 | 再打开后恢复结果与最终四区布局 |
| csv/coverage-cc29460c.csv | 导出抽查 |
| metrics.json、notes.txt、followup-notes.txt | 布局与 job 原始记录 |

---

## 5. 确认

- 未停止或重启已在跑的前端 / 后端，未动 Jeffrey 已打开的 Chrome。
- 未改产品代码，未 commit / push，未改登录，未改已发布计划书或旧验收记录。
- 主流程耗时 227.4 s（13:51:16–13:55:03），补拍 13:55:57–13:56:32，退出码均为 0。第一次点击「地面轨迹」和「最大重访」因单选按钮内层拦截未切到轨迹视图，已在补拍中用 `.el-radio-button__inner` 强制点击完成，并以补拍截图为准。

**文档结束**
