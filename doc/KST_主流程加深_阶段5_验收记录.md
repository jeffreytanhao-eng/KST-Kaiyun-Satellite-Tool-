# KST 主流程加深 阶段 5 验收记录

**版本**: v1.0  
**日期**: 2026-12-02  
**验收时间**: 2026-12-02 15:18:43–15:28:29（Asia/Shanghai）  
**产品名**: OSKT  
**验收依据**: `doc/KST_主流程加深_阶段5_开发计划书_v1.0.md`（26755 字节，2026-12-02 14:17:59，Asia/Shanghai）。本阶段是可选收尾，只验计划书必须项；排除项与未做的可选项不记为失败。  
**验收人立场**: Supervisor 独立验收，不以 TRAE 自称完成为通过证明。

**总结论：通过。** 必须项已在 Rust 计算、默认测试门和工作台目视上关闭；未改登录，未推倒四区布局，未把排除项当成失败。

---

## 1. 仓库基线

- 路径：`D:\project\KST`，分支 `main`，跟踪 `origin/main`。
- HEAD 仍为 `1016236019270f64f2e4823b9cdf0326bf7268f1`（短哈希 `1016236`），`feat: 阶段1时间参考系深化与阶段2内核测试门`，提交时间 2026-12-01 17:47:42 +08:00（Asia/Shanghai）。
- 阶段 3–5 产品改动与文档仍在工作区，**本次未 commit / push**。
- 已修改（未暂存）：`backend/src/{link,orbit,routes/ai,routes/jobs,scenario,time}.rs`，`doc/KST_时间与参考系说明.md`，`frontend/src/api/{jobs,scenarios}.ts`，`frontend/src/components/ObjectTree.vue`，`frontend/src/composables/useCesiumViewer.ts`，`frontend/src/i18n/index.ts`，`frontend/src/stores/scenario.ts`，`frontend/src/views/SituationView.vue`。
- 未跟踪文档：阶段 3、4 已发布计划书 / 验收 / 目视记录，以及阶段 5 计划书。本验收只新增阶段 5 验收与目视记录，未改上述已发布文件。上一周期 `doc/Openspace_Satellite_Tool_Phase5_开发计划书_v1.0.md`、`doc/KST_Phase5_开源评估.md` 未被覆盖。
- 阶段 5 计划书核对待验收时仍为 26755 字节、2026-12-02 14:17:59，验收过程未改。

---

## 2. 独立测试重跑

在 `D:\project\KST\backend` 执行 `cargo test --offline`（本验收独立重跑，不以 TRAE 结果代替）。

| 项 | 实测 |
|----|------|
| 开始 | 2026-12-02 15:19:37（Asia/Shanghai） |
| 结束 | 2026-12-02 15:19:58（Asia/Shanghai） |
| 结果 | `61 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` |
| 退出码 | 0 |

PowerShell 若出现 `NativeCommandError` 提示，不作为测试失败。编译仅产生既有的 `policy.rs` 未使用字段 / 函数警告，与本阶段无关。

阶段 4 验收门禁为 59 项。本阶段新增并留在同一默认门中的用例为：

- `orbit::tests::coverage_curve_dedupes_simultaneous_assets`
- `routes::ai::tests::coverage_summary_carries_fom_and_grid_caliber`

阶段 1–4 旧门禁仍在默认门并通过，包括时间 / 参考系、椭球遮挡、Access 边沿与传感器视场、Walker、FSL、Access 定义往返、三种 FOM、覆盖与 Access 对照、网格上限等。仓库仍无项目 CI，未撰造 CI。计算仍在 Rust。

测试编译走 test profile，未替换或重启正在运行的 `kst-server.exe`（PID 25904 仍为 14:35:04 启动）。

---

## 3. 必须项关闭情况

### P0-1 覆盖瞬时曲线按点去重 — 通过

`compute_coverage_general` 为每个网格点维护 `instant_seen`，仅在该时刻该点首次被任一资产覆盖时将 `instant_counts[index] += 1`。曲线的 `covered_points` / `coverage_ratio` 由此生成。回归测试复制同一颗卫星构造必然同时可见的双资产夹具，断言双资产瞬时点数等于单资产去重点数、不超过总点数、覆盖率不超过 1，且官方简单覆盖率（至少覆盖一次的点数 / 总点数）不变。前端绘图仍有 `[0, 1]` 夹紧，但不再被当作修复。目视中三资产结果的后端曲线最大瞬时覆盖率为 0.29697，未超过 1。

### P0-2 覆盖摘要与空态写清口径 — 通过

中区 `track-coverage` 与右栏在有结果时显示 `coverageCaliberNote`：「口径：等经纬网格；简单覆盖率为已覆盖网格点数 / 总点数，未做面积加权」。空态 `coverageEmptyHint`（中英文）点名三种基础 FOM：简单覆盖率（网格点计数）、平均 / 最大重访、N 重覆盖。目视已截图确认，空态摘要条 64 px，未把地面轨迹压成细缝。未改网格算法。

### P0-3 / P0-4 AI 面板约束与口径摘要 — 通过

`AiPanel.vue` 仍是右栏页签，离开即关闭，未被改成常驻强制面板，也未绑到登录策略。默认主操作仍是「解读结果」「生成报告」，`jobOptions` 只纳入 `status === 'succeeded'` 的任务；「推荐」保留为单独入口，未扩建。`load_job_summary` 仍拒绝非成功任务。解读 / 报告系统提示（中英文）禁止在缺少误差估计、适用边界或覆盖网格口径时给出看似确定的定轨或覆盖结论。`coverage_summary` 已补三种 FOM、`grid_caliber`（等经纬、点数比、`area_weighted: false`）、`reference_frame` 与 `time_context`，并由 `coverage_summary_carries_fom_and_grid_caliber` 锁住。测试不依赖真实 API Key。目视确认面板可关闭、默认分析对象为已成功的「覆盖任务」。因外部模型 TPM 限流，未能审到生成正文，见 §5 观察项。

### P0-5 链路 / 雷达与 Access 窗口对齐 — 通过

`SituationView.vue` 在既有底栏时间线增加可区分的链路（蓝）/ 雷达（橙）色块，时间展示与 Access 相同（`formatBeijingDateTime` + UTC+08:00）。链路 / 雷达色块只在各自页签出现，切到覆盖等页签后清除，避免误认。目视在同一时间线对照到 2 条 Access 窗口与 1 条链路窗口，图例标明「内部旧 Access 引擎计算，仅仰角可见性」。未改射频物理，未扩建天线库。`link.rs` 相对 HEAD 仅因场景结构补了空的 `access_definitions` / `coverage_definitions` 测试夹具字段。

### 既有测试门、布局与禁令 — 通过

`cargo test --offline` 退出码 0；四区与 OSKT 品牌保持；登录临时策略文件（`router/index.ts`、`stores/auth.ts`、`LoginView.vue`）时间戳仍为 2026-12-02 09:30:37，git 未修改这些文件。`sgp4` 仍为 0.2.x，未引入 Redis / nyx-space，未把 CSPICE 链入产品，说明文档中的 HPOP 表述仍是「初步数值传播器，不等同 HPOP」。

---

## 4. 可选项（未做，不影响通过）

| 项 | 结论 |
|----|------|
| 链路 / 雷达复用已保存星地 Access 定义窗口 | **未做**。必须项的时间线对照已完成。界面如实写明「内部旧 Access 引擎计算，仅仰角可见性」，未声称与已保存 Access 定义对齐。 |
| CSV 表头或单独列标明 UTC+08:00；覆盖 CSV 补定义名等注释 | **未做 / 本次未作为必须抽查**。界面表头已标注北京时间。 |
| `lighting` 增加 `in_sunlight` / `in_umbra` 别名 | **未做**。现用 `sunlight` / `umbra` 仍然有效。 |
| 混用 SGP4 与初步数值传播器时，Access 报告参考系改回 `FRAME_MIXED_EARTH` | **未作为本阶段实施项核验**。不算失败。 |
| 补地影 `none` 对照或传感器–卫星夹具 | **未做**。 |
| 删除已不再引用的 `CoveragePanel.vue` | **未做**。文件仍在，生产编辑已在右栏「覆盖」页签。 |

允许的极小文档补充已写入工作区中的 `doc/KST_时间与参考系说明.md`（覆盖曲线按点去重、摘要口径、AI 摘要口径）。

---

## 5. 工作台目视

详见 `doc/KST_主流程加深_阶段5_目视验收记录.md`。摘要：

1. 自动进入工作台，产品名 OSKT，四区仍在 — 通过。
2. 多资产覆盖后，中区摘要可见等经纬网格 / 点计数 / 未做面积加权；后端瞬时曲线最大 29.7%，不超过 100% — 通过。
3. 空态点名三种 FOM，未把地图压成细缝 — 通过。
4. AI 面板可关闭；默认只列出已成功的覆盖任务 — 通过。直播解读因模型 429 限流没有正文，见观察项。
5. 链路与 Access 窗口在既有时间线对照，时间为北京时间 — 通过。
6. 未推倒工作台 — 通过。

前端 Vite 与后端 `kst-server` 验收全程沿用已在跑的进程，未停止或重启，未动 Jeffrey 已打开的 Chrome。

---

## 6. 观察项（不另写跟进文档）

- 本地库新增并保存了场景「**阶段5目视验收-临时场景**」，以及覆盖定义「**阶段5目视-覆盖-多资产**」、Access 定义「**阶段5目视-星地Access**」。若不需要，可在场景列表中删除该临时场景。未改「阶段3目视验收-临时场景」「阶段4目视验收-临时场景」或其他既有工作场景。
- 对已成功覆盖任务做「解读结果」时，外部模型返回 429 TPM 限额。后端已能装载成功任务摘要；界面用顶部提示显示失败，输出区仍为「暂无 AI 输出」。这不是本阶段必须再开发的产品缺陷，也不应通过填写或泄露密钥来重试。
- 前端覆盖曲线绘图仍保留 `[0, 1]` 夹紧，仅作展示防护；真值以后端曲线与回归测试为准。
- 定位相机偏远、切到地面站时 Access 时间线 / 三维残留、内部 `format_utc`、登录策略、地形遮挡等均按计划书排除，不作为失败。

---

## 7. 记录路径与过程约束

- 本验收记录（盒子）：`/workspace/kst-docs/KST_主流程加深_阶段5_验收记录.md`，副本 `phase5-acceptance-notes.md`
- 目视记录（盒子）：`/workspace/kst-docs/KST_主流程加深_阶段5_目视验收记录.md`，副本 `phase5-visual-acceptance.md`
- 目视截图（盒子）：`/workspace/kst-docs/phase5-visual/`
- 项目目录副本：`D:\project\KST\doc\KST_主流程加深_阶段5_验收记录.md`、`D:\project\KST\doc\KST_主流程加深_阶段5_目视验收记录.md`

本次未改产品代码，未 commit / push，未改登录临时策略，未改已发布计划书或旧验收 / 目视记录，未覆盖上一周期 Phase 5 文件，未读取或摘录 `.env` 秘密。不另写开发跟进文档。是否提交仍由产品负责人决定。

**文档结束**
