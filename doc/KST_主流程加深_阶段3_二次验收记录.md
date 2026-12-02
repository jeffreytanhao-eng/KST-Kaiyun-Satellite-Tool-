# KST 主流程加深 阶段 3 二次验收记录

**验收依据**：
1. `D:\project\KST\doc\KST_主流程加深_阶段3_验收跟进_v1.0.md`（v1.0，4755 字节，2026-12-02 09:40:49，Asia/Shanghai；本次未改）
2. `D:\project\KST\doc\KST_主流程加深_阶段3_开发计划书_v1.0.md`（v1.0，未改；SHA256 `B647E3677AB3BFD99222D854A713CF92554488A666AB0B8422C65541E3A3A46D`，42608 字节，2026-12-01 18:24:15，Asia/Shanghai）
3. 上一份验收记录 `doc/KST_主流程加深_阶段3_验收记录.md`（未改）

本次只核对跟进文档中的三项必须整改，以及默认测试门是否仍通过。重新阅读了当前源码，并独立重跑 `cargo test --offline`。**没有做工作台目视**。不以 TRAE 自称完成作为通过证明。验收过程中未修改产品代码，未提交、未部署，未改登录临时策略，未读取或摘录 `backend/.env`，也未编辑任何已发布计划书或上一份验收 / 跟进文档。

**代码状态**：HEAD 仍为基线 `1016236019270f64f2e4823b9cdf0326bf7268f1`（`1016236`，2026-12-01 17:47:42 +0800）。分支 `main`，跟踪 `origin/main`。相对基线没有新提交；阶段 3 开发与本次跟进改动仍全部在工作区，尚未 commit。本验收只读。

**验收时间**：2026-12-02，时区 Asia/Shanghai（UTC+8）。

---

## 总体结论：三项必须整改已关闭，待目视

跟进文档列出的三项代码缺口均已在前端落地：

1. 选中带 `last_job_id` 的 Access 定义时，会经 `getJob` 恢复成功的 `access` 任务结果；无效、失败或非 Access 任务保持空态，不沿用旧报告。
2. 切换定义、新建、删除当前定义，或无可恢复结果时，会先清空 `accessReport`，表 / 曲线 / 时间线 / 三维随之回到空态或换成当前定义的结果。
3. 右栏曲线横轴改为分析区间（`report.end - report.start`），不再使用窗口总时长 `total_duration_seconds`。

Supervisor 独立重跑 `cargo test --offline` 仍为 **49 项通过、0 失败、0 忽略**，退出码 0；阶段 1+2 旧门禁与阶段 3 原有 9 项新测试全部仍在默认门里。跟进文档未要求新增前端自动测试，仓库内也没有项目级前端单测。

**这不是把整个阶段 3 改成干净通过。** 工作台目视（创建并保存定义、重新打开后选中恢复、切换到未计算定义应为空态、曲线横轴覆盖分析窗）尚未进行，须等 Supervisor 目视关闭后，才宜宣布阶段 3 通过并进入阶段 4。按既定规则：没有必须再做的开发，故不另写新的跟进文档。

---

## 测试（Supervisor 独立重跑）

| 项 | 结果 |
|----|------|
| 命令 | 在 `backend` 目录执行 `cargo test --offline` |
| 开始 | 2026-12-02 10:11:59（Asia/Shanghai，UTC+8） |
| 结束 | 2026-12-02 10:12:06（Asia/Shanghai，UTC+8） |
| 耗时 | 约 7.14 秒（编译 2.38 秒；测试执行 0.20 秒） |
| 退出码 | 0 |
| 结果行 | `test result: ok. 49 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` |
| 标准错误 | `policy.rs` 中既有的 2 条 `dead_code` 警告，不是测试失败 |

相对上次验收，测试项名称与数量没有变化：阶段 1 的 18 项、阶段 2 的 22 项、阶段 3 的 9 项全部仍在并已通过。

---

## 三项对照

| 项 | 结论 | 证据 |
|----|------|------|
| 1. 再次打开或选中定义时，按 `last_job_id` 恢复成功结果；无效或失败的 job 不得假装恢复 | **已关闭** | `frontend/src/stores/scenario.ts` 新增 `restoreAccessReport(jobId)`：先 `clearAccessReport()`，再 `getJob(jobId)`；仅当 `job.kind === 'access'`、`job.status === 'succeeded'` 且存在 `job.result` 时写入 `accessJob` / `accessReport`。任务缺失、失败、种类不对或请求抛错时返回 `null`，报告保持空态。用 `accessRestoreSeq` 丢弃切换定义后才返回的旧请求，避免旧结果覆盖新状态。`SituationView.vue` 的 `loadAccessDefinition` 在回填表单后，若有 `last_job_id` 则 `void store.restoreAccessReport(...)`，否则清空。`onSelectObject` / `onPickAccessDefinition` 都走该函数。再次打开场景时 `select()` 仍会 `resetResults()`（现已改调 `clearAccessReport`）；从对象树重新选中定义即可恢复。不阻断表单编辑与再次计算。三维由 `watch(() => store.accessReport)` 调用 `cesium.highlightAccess`；表、曲线、时间线、CSV 仍绑定同一份 `accessReport` / `accessJob`。 |
| 2. 切换定义或空态时，不得残留上一次窗口 | **已关闭** | `clearAccessReport()` 同时把 `accessReport`、`accessJob` 置空并递增序号。调用点：`loadAccessDefinition` 在定义不存在或没有 `last_job_id` 时；`onPickAccessDefinition` 清空选择时；`newAccessDefinition`；删除当前定义后的 `onDeleteAccessDefinition`；`resetResults()` / 切换场景；`runAccess` 开始计算前。`accessWindowBands` 在没有报告时返回 `[]`；`v-if="accessReport"` 控制结果表与曲线；`highlightAccess(null)` 清除三维弧段。只有当前定义对应的那一次成功报告会留在这些视图里。 |
| 3. 曲线横轴必须使用分析区间，不得误用窗口总时长 | **已关闭** | `SituationView.vue` 的 `accessCurve` 现用 `(new Date(report.end) - new Date(report.start)) / 1000` 作为 `span`，采样点 `x = clamp(t_seconds / span, 0, 1) * 100`。注释写明不能用窗口时长之和。`total_duration_seconds` 只出现在汇总统计「总时长」，不再参与横轴。 |

---

## 观察项（不作为新的整改清单，也不另写跟进文档）

1. 跟进改动主要在 `frontend/src/stores/scenario.ts` 与 `frontend/src/views/SituationView.vue`。没有新增后端测试或前端项目级单测；跟进文档的关闭条件是 `cargo test --offline` 仍全部通过，再加上后续目视。交互是否符合预期，仍须目视确认。
2. `runPropagation` 仍直接把 `accessReport` 置为 `null`，而不走 `clearAccessReport()`。这不是跟进三项的缺口；目视时若遇到「刚恢复结果后又自动传播」的竞态，可再观察，不必现在作为必须开发项。
3. 工作区仍未提交。是否纳入提交由产品负责人决定。本次验收没有 commit。

---

## 关于目视与阶段 4

三项必须整改已在代码上关闭，**可以开始工作台目视**，但不能提前把阶段 3 标为干净通过，也还不能开始阶段 4。目视建议按跟进文档第 48–54 行的三条核对。

---

## Git 与文件

- HEAD：`1016236019270f64f2e4823b9cdf0326bf7268f1`（`1016236`）
- 分支：`main`，跟踪 `origin/main`
- 工作区：13 个已跟踪文件已修改，均未暂存；阶段 3 计划书、上一份验收记录与跟进文档仍为未跟踪文件，内容与字节数、时间戳与上次验收时一致
- 本记录：`KST_主流程加深_阶段3_二次验收记录.md`（与 `phase3-acceptance-notes-v2.md` 内容一致）
- 未撰写新的跟进开发文档
