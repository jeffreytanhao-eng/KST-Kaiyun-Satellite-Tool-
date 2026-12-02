# KST 主流程加深 阶段 4 开发计划书（严格实施版）

**版本**: v1.0  
**日期**: 2026-12-02  
**文档类型**: 供 TRAE 直接实施的阶段详细计划书  
**产品名**: OSKT（仓库与项目目录名仍为 KST，本阶段不重开全量重命名）  
**称呼**: 对产品负责人称 Jeffrey，不称郝老师  
**依据**: `doc/KST_主流程加深与专业工作台_整体开发计划_v1.2.md` §4.4（CoverageDefinition 与基础 FOM）  
**前置条件**: 阶段 1（含 2026-12-01 目视验收）、阶段 2（内核测试门）与阶段 3（含 2026-12-02 目视验收，已 PASS）均已通过  
**基线仓库**: `D:\project\KST`（GitHub：`https://github.com/jeffreytanhao-eng/KST-Kaiyun-Satellite-Tool-`）  
**强制原则**：
- 必须项未完成，不得宣称阶段 4 完成，也不得自行缩减范围后声称通过。
- 所有覆盖网格、约束判定与品质指标（FOM）必须在 Rust 后端完成，前端只负责展示与交互。
- 不得推倒阶段 1 四区工作台，不得另起一套覆盖专用布局；不得重开阶段 2 / 阶段 3 已关闭的测试主题。阶段 1+2+3 既有测试必须继续留在同一条默认 `cargo test --offline` 门并保持通过。
- 必须复用阶段 3 已落地的 Access 标量引擎（约束余量 `g`），不得再写一套互不相干的覆盖内核。覆盖栅格的填格算法与 Access 窗口搜索不是同一件事，见 §5.3，禁止把 `search_scalar*` 误套成覆盖栅格的唯一算法。
- 本文件不得与整体计划 v1.2 的必须项、禁止事项冲突。如需调整必须项，须先提交变更说明并经 Supervisor 确认。

---

## 1. 阶段 4 在整体计划中的位置与总体目标

本周期开发顺序已由整体计划 v1.2 锁定：阶段 1 交付统一时间 / 参考系与四区工作台骨架，阶段 2 守住内核测试门，阶段 3 把 Access 做成可保存对象并接入对象浏览器，**阶段 4 复用阶段 3 的 Access 引擎，把覆盖做成可保存的 CoverageDefinition，并输出可解释的基础品质指标，全部接入已有工作台**。阶段 5 只处理 3、4 新对象接入后仍遗留的展示问题，不再重做布局；本阶段不要把阶段 5 的事提前做完，也不要把阶段 3 目视观察项写成必须修复。

阶段 4 结束后，用户应当能够：

- 在场景中创建、保存、再次打开 CoverageDefinition（区域、资产列表、时间窗、网格分辨率，以及本文件指定的约束与 FOM 参数）。
- 资产可为卫星，或卫星上的传感器（继续基于现有 `SensorObject`）。
- 对网格点复用阶段 3 的 Access 标量引擎，使仰角、椭球遮挡、视场、距离、太阳约束与 Access 口径一致。
- 至少输出三种指标：简单覆盖率、平均 / 最大重访、N 重覆盖；定义、单位与通过准则见 §5.4。
- 在阶段 1 四区工作台中，从对象树选中该定义，在数值摘要、三维网格着色（含图例）、结果表和可导出 CSV 中看到与同一次后端结果一致的数据。

整体计划的门禁是：「阶段 3 中期……不得开始覆盖对象化」。该条件已随阶段 3 通过而关闭。本计划书是阶段 4 的实施依据，不是对任何已发布计划书或验收记录的修改。

---

## 2. 目标与非目标

### 2.1 必须（P0）

| 优先级 | 项 | 说明 |
|--------|----|------|
| **P0** | 可保存 CoverageDefinition | 扩展 `ScenarioData`，建议同样落在场景 JSONB（与阶段 3 的 `access_definitions` 并列）；支持创建、编辑、删除、保存后再打开 |
| **P0** | 区域 / 资产 / 时间窗 / 网格分辨率 | 定义必须包含这四项；网格点数超过上限时后端拒绝并给出明确说明 |
| **P0** | 资产可为卫星或传感器 | 至少支持「若干卫星」和「卫星上的传感器」两类资产；传感器资产自动带上视场约束 |
| **P0** | 复用 Access 标量引擎 | 网格点可见性必须走与 Access 相同的约束余量 `g`（仰角、椭球遮挡、可选方位 / 距离 / 太阳约束、传感器视场），禁止只在前端过滤 |
| **P0** | 三种基础 FOM | 简单覆盖率、平均 / 最大重访、N 重覆盖。只做这三种，不要擅自做一长串 STK FOM |
| **P0** | 网格着色 + 图例 + 数值摘要 + 导出 | 三维以网格着色表达所选指标，必须有图例；中区地面轨迹下方的覆盖摘要、结果表、CSV 展示同一次后端结果 |
| **P0** | 网格上限与性能说明 | 以现有 `MAX_COVERAGE_POINTS = 5_000` 为出发点，评估后写清；超限必须被拒绝 |
| **P0** | 既有测试门 | 阶段 1+2+3 的 `cargo test --offline` 继续全部通过；仓库无项目 CI，不得撰造 CI |

既有一次性覆盖任务（`kind: "coverage"`、`CoveragePanel`、地面轨迹覆盖摘要、三维 `showCoverage`）不是本阶段要推倒的能力，但生产路径必须改到与 Access 一致的标量引擎，并让可保存定义成为一等对象。旧的「只选卫星 + 最小仰角」面板可以保留为快捷入口，计算内核不得再走互不相干的 `point_visibility` 专用路径。

### 2.2 明确非目标（本阶段不做）

- **体积覆盖、姿态覆盖，或完整 STK FOM 库**（整体计划 §4.4 已禁止）。不要做 Coverage Time、Access Duration、 revisits by time of day、DOP、品质渐变以外的一长串指标。
- **地形遮挡 / 地形掩蔽**。
- **前端单独过滤、插值或重算覆盖 / FOM**（不得在 JavaScript 中再算一遍网格当作真值；Cesium 只根据后端点值着色）。
- **把五个已授权 STKCraft 仓库当成现成 Coverage / FOM 模块接入**。整体计划写明这些仓库都没有 Coverage/FOM 实现。网格算法可参考 Orekit 的剖分与事件窗口概念，实现必须放在 KST。
- **把 `search_scalar*` 当成覆盖栅格的唯一算法**：不得对每个网格点 × 每个资产都发起一次完整窗口搜索来「填格子」。见 §5.3。
- **把现有 `compute_constellation_analysis` 改造成 CoverageDefinition 的实现**。星座分析仍是一次性任务，上限是 1 500 点 / 48 星，本阶段不要改它的职责。可复用其 `merge_intervals` / `gap_statistics` 的间隙统计思路。
- **重做四区工作台布局**；不得另起一套覆盖专用界面或完整 2D 地图工作台、Data Provider 报表体系。
- **修改登录临时策略**（含自动进入工作台 / `ensureSession` / `/login` 重定向到 `/situation`）。
- **升级 `sgp4` 到 2.x；引入 nyx-space；将 CSPICE 链入产品或测试；把 Space-Track 作为生产或测试数据源（若无 ToS 评审）**。
- **在产品中使用 HPOP 命名**；不得把初步数值传播器或覆盖太阳模型宣传为 HPOP / STK Lighting / STK Coverage。
- **抄袭 STK 皮肤、窗口术语堆砌，或逐字复制 STK Help**。
- **全量产品重命名**；品牌继续为 OSKT。
- **把定位相机偏远（阶段 1 / 3 目视已知观察）列为必须修复项**。
- **把阶段 3 目视观察项「切到地面站时时间线 / 三维 Access 高亮可能残留」列为必须修复项**。那不是阶段 4 范围。
- **引入 Redis**。异步任务继续使用现有 `tokio::spawn` + `spawn_blocking` + PostgreSQL `computation_jobs` 缓存。
- **等面积剖分或按纬度带精细自适应网格**。本阶段继续用现有等经纬步长矩形网格，并在摘要中写明简单覆盖率是「网格点计数」而非等面积加权。不要借机改成全球 icosahedron / HEALPix。
- **覆盖、宣布替代或修改** 历史文件 `doc/KST_Phase4_开发计划书_v1.0.md`、`doc/KST_Phase4_开源评估.md`（那是 2026-11-26 的星座 / 链路 / 雷达 / 报告阶段文档，与本周期阶段 4 不是同一份文件）。也不得修改任何已发布的整体计划、阶段 1 / 2 / 3 计划书，或任何验收 / 跟进 / 目视记录。

---

## 3. 基线（2026-12-02 实测，勿假设工作区仍干净，也勿假设 HEAD 已不是 `1016236`）

本节数字与状态均在办公电脑仓库与 GitHub API 实测。不要沿用阶段 3 计划书撰写时「工作区干净」的表述。

### 3.1 仓库与远程

| 项 | 实测结果 |
|----|----------|
| 本地路径 | `D:\project\KST`，分支 `main`，跟踪 `origin/main` |
| **已提交 HEAD** | `1016236019270f64f2e4823b9cdf0326bf7268f1`（短哈希 `1016236`） |
| 说明 | `feat: 阶段1时间参考系深化与阶段2内核测试门` |
| 作者 / 提交者 | `jeffreytanhao-eng <jeffreytanhao@hotmail.com>` |
| 提交时间 | **2026-12-01 17:47:42（Asia/Shanghai，UTC+8）**（git `AuthorDate`/`CommitDate` 为 `2026-12-01 17:47:42 +0800`，GitHub API 为 `2026-12-01T09:47:42Z`） |
| 与 origin | `git rev-parse HEAD` 与 `origin/main` 同为上述 SHA；GitHub `list_commits` 最新一条亦为该提交。相对远程**没有新的已推送提交** |
| 工作区 | **不干净**。阶段 3 代码与文档仍全部未提交，见下表 |
| 远程 | `https://github.com/jeffreytanhao-eng/KST-Kaiyun-Satellite-Tool-` |
| 项目 CI | 本地无 `.github` 目录；GitHub `get_file_contents` 对 `.github` 报不存在；`actions_list` 返回 `total_count: 0`。**验收仍以本地 `cargo test --offline` 为准，不得撰造 CI。** |

`git diff --stat` 相对 `1016236` 的未暂存改动（2026-12-02 实测，13 个已跟踪文件，**+2839 / −175** 行）：

| 文件 | 说明（阶段 3 已落地，尚未提交） |
|------|--------------------------------|
| `backend/src/orbit.rs` | Access 标量引擎、`compute_access_general`、`search_scalar*`、新约束与测试 |
| `backend/src/scenario.rs` | `ScenarioData.access_definitions` 与校验 |
| `backend/src/routes/jobs.rs` | `access` 任务解析定义、通用计算、CSV 增加北京时间列 |
| `backend/src/time.rs`、`backend/src/link.rs` | 阶段 3 配套（时间换算 / 引用） |
| `doc/KST_时间与参考系说明.md` | 阶段 3 说明修订（已跟踪文件的工作区改动） |
| `frontend/src/api/jobs.ts`、`frontend/src/api/scenarios.ts` | Access 定义与报告类型 |
| `frontend/src/components/ObjectTree.vue` | Access 定义分组已接通；覆盖定义分组仍是空态占位 |
| `frontend/src/composables/useCesiumViewer.ts` | Access 高亮一般化 |
| `frontend/src/i18n/index.ts`、`frontend/src/stores/scenario.ts`、`frontend/src/views/SituationView.vue` | 工作台接入 Access 定义、时间线、表、曲线、恢复 `last_job_id` |

未跟踪文档（不要改这些文件，也不要把它们从工作区删掉）：

- `doc/KST_主流程加深_阶段3_开发计划书_v1.0.md`
- `doc/KST_主流程加深_阶段3_验收记录.md`
- `doc/KST_主流程加深_阶段3_验收跟进_v1.0.md`
- `doc/KST_主流程加深_阶段3_二次验收记录.md`
- `doc/KST_主流程加深_阶段3_目视验收记录.md`

`frontend/src/components/CoveragePanel.vue` **不在**上述改动清单里，仍是基线提交中的一次性覆盖面板。

### 3.2 与阶段 3 未提交改动的关系（实施基线）

阶段 3 已在 2026-12-02 目视验收中改为 **通过**，但 **尚未 commit / push**。代码无法、也不需要等一个「先提交」才能继续：Access 引擎已经在当前工作区里。

**实施以「已提交 HEAD `1016236` + 当前工作区中的阶段 3 改动」为准。** 建议 Jeffrey 在阶段 4 开工前先提交阶段 3（便于回滚与对照），但这**不是**阶段 4 的开发阻塞，不得把「先提交阶段 3」写成必须完成才能动手的前置任务，也不得在本阶段由 TRAE 擅自 commit / push。

若实施过程中发现工作区被还原到干净的 `1016236`，必须先把阶段 3 的 Access 引擎恢复到工作区（或基于已提交的阶段 3），再开始覆盖对象化；不要在缺少 `compute_access_general` / `AccessEngine` 的树上另写一套覆盖内核。

本阶段计划书撰写过程**没有**对仓库做 commit 或 push，也没有改登录策略或已发布文档。

### 3.3 历史「Phase 4」文件（只读，不得改名或覆盖）

仓库 `doc/` 中已有上一周期的历史文件，与本文件不是同一份：

| 文件 | 实测 | 含义 |
|------|------|------|
| `doc/KST_Phase4_开发计划书_v1.0.md` | 8 495 字节，办公机时间戳 2026-11-26 09:38:49（Asia/Shanghai） | 2026-11-26「星座、高级链路、雷达、专业报告」计划，对应提交 `03fc362` |
| `doc/KST_Phase4_开源评估.md` | 10 229 字节（办公机时间戳 2026-12-02 09:30:36，Asia/Shanghai；文件本身属于上一周期） | 上一周期开源评估 |

本周期新文件必须使用：

`doc/KST_主流程加深_阶段4_开发计划书_v1.0.md`

不得覆盖、宣布替代、重命名或编辑上述历史文件。撰写本文件时，`doc/` 下尚不存在本周期的阶段 4 计划书。

### 3.4 阶段前提与测试门

- 阶段 1：时间 / 参考系对照、四区工作台、地面轨迹底图与北京时间显示已通过（记录在 `doc/KST_主流程加深_阶段1_目视验收记录.md` 等，本阶段只读）。
- 阶段 2：内核测试门已通过（`doc/KST_主流程加深_阶段2_验收记录.md`）。
- 阶段 3：可保存 Access、星地 / 星星 / 传感器、距离与地影（本影）/ 日照约束、`search_scalar*` 窗口搜索、工作台多视图一致，已于 2026-12-02 目视通过（`doc/KST_主流程加深_阶段3_目视验收记录.md`）。
- Supervisor 最近一次在含阶段 3 工作区上独立重跑 `cargo test --offline`：**49 项通过、0 失败、0 忽略**，退出码 0（2026-12-02 10:11:59–10:12:06，Asia/Shanghai，记录在二次验收记录中）。本阶段开始前与结束后，同一命令必须仍为退出码 0；新测试加入同一默认门，不得另开「可忽略」的门。

线上站点若仍部署在已推送的 `1016236`，则**不含**尚未提交的阶段 3 Access 定义。本阶段不把线上探活或登录验证列为开发任务，也不得为了「对一下线上」去改登录策略。

---

## 4. 现状盘点（以当前工作区为准，即 `1016236` + 未提交的阶段 3）

### 4.1 现有覆盖能算什么，但不能作为场景对象保存

覆盖今天是一次性异步任务，不是场景里的一等对象。

- `backend/src/scenario.rs` 中 `ScenarioData` 现有：`satellites`、`ground_stations`、`sensors`、`constellations`，以及阶段 3 新增的 `access_definitions`。**没有** `coverage_definitions`。场景整体仍以 PostgreSQL `scenarios.data` JSONB 存储（`backend/migrations/0002_phase1.sql`）。不需要为了本阶段新建 Coverage 专用表——现有 JSONB 已经够用，理由与阶段 3 相同：定义随场景一起复制、共享和回写，计算任务仍走 `computation_jobs`。
- 计算入口：`POST /api/v1/jobs`，`kind: "coverage"`（`backend/src/routes/jobs.rs` 的 `CoverageParams` → `orbit::compute_coverage`）。参数为可选 `satellite_ids`、`start` / `end`、`step_seconds`、`region`、`grid_step_deg`、`min_elevation_deg`。**不能**带传感器资产、距离 / 太阳约束或定义 id。
- 前端 `frontend/src/components/CoveragePanel.vue`（基线即存在，阶段 3 未改）：右栏「覆盖」页签里填区域与步长，调用 `store.runCoverage`。默认区域约纬度 −60°…60°、经度 −100°…140°、网格 5°、最小仰角 5°、步长 60 s、时长 6 小时。结果有覆盖率、覆盖点数、平均 / 最长可见时长、`multi_covered_points`、分卫星统计和「可见时长最长的 8 个点」表，可 `GET /api/v1/jobs/{id}/csv` 导出。
- 中区地面轨迹下方已有覆盖摘要（阶段 1 要求）：有结果时显示覆盖率、覆盖点数、最长可见时长与参考系；空态为「暂无覆盖结果」，不得把地图挤成细缝。
- 三维 `useCesiumViewer.ts` 的 `showCoverage`：按每个已覆盖点的 `visible_seconds / max_visible_seconds` 做 HSL 着色，用 `RectangleGeometry` 铺在地球上。**没有图例**。未覆盖点不画。
- 对象树（`ObjectTree.vue`）已预留「覆盖定义」分组，但写死 `· 0` 和空态 `noCoverageDefinitions`，注释写明这是后续阶段占位。阶段 3 正确地没有去填它。

关闭或刷新页面后，覆盖参数和结果都不会作为场景对象出现在树上，只能在历史任务里翻到一次计算。这与阶段 3 之前的 Access 状况相同。

### 4.2 现有算法：等经纬网格 + 固定步长采样，未走 Access 引擎

`orbit::compute_coverage`（`backend/src/orbit.rs`，约 1910 行起）的现行逻辑：

1. 校验区域为合法经纬度范围（最小值必须小于最大值）；`grid_step_deg` 必须在 **[0.1, 30] 度**；最小仰角在 [0, 90] 度。
2. 按等经纬步长生成网格，点数为 `(latitude_steps + 1) * (longitude_steps + 1)`。超过 **`MAX_COVERAGE_POINTS = 5_000`** 则拒绝，提示增大步长或缩小区域。
3. 每颗卫星只传播一次，得到地固系位置序列；每个网格点当作海拔 0 的地面点，用私有 `point_visibility` 统计可见时长、过境次数和最大仰角。
4. `point_visibility` 的判定只有两项：**仰角 ≥ 最小仰角**，以及 **`earth_occluded` 椭球遮挡**。在步长内对仰角做线性插值以累计可见秒数。它**不**调用 `AccessEngine::evaluate`，**不**处理传感器视场、距离、太阳约束或方位，也**不**使用 `search_scalar*`。
5. `CoverageReport.coverage_ratio = covered_points / total_points`，其中 `covered` 定义为 `visible_seconds > 0`。`multi_covered_points` 统计的是「整个分析窗内，至少有两颗卫星各自贡献过可见时长」的点数——这是**分时累计的多星贡献，不是同一时刻的 N 重覆盖**。现有报告**没有**平均 / 最大重访字段。

前端网格步长控件目前是 0.5°–20°，比后端允许的 0.1°–30° 更窄。默认 5° 网格在默认区域大约是 1 200 量级点数，低于 5 000 上限。

采样点上限与传播共用 `MAX_SAMPLES = 20_000`（`sample_count`）。时间字段在 JSON 里仍由内部 `format_utc` 写成 RFC3339 / Z。

### 4.3 与阶段 3 Access 定义的差别

| 维度 | 阶段 3 Access 定义（已在工作区落地） | 现有覆盖任务 |
|------|--------------------------------------|--------------|
| 持久化 | `ScenarioData.access_definitions`，随场景 JSONB 保存；上限 100 条 | 无定义对象，参数只活在一次 job 里 |
| 参与方 | 卫星 / 地面站 / 传感器两两组合（禁站–站、传感器–传感器） | 只选卫星列表，网格点是临时地面点，不是场景对象 |
| 约束 | 仰角、方位、椭球遮挡、视场、最小 / 最大斜距、日照或本影 | 只有仰角 + 椭球遮挡 |
| 窗口算法 | 粗步长上求标量 `g`，边沿用 `search_scalar`（`Condition::GreaterThan`，容差 1e-3 s） | 固定步长采样 + 仰角线性插值，无通用搜索 |
| 结果对象 | 窗口列表、曲线采样、时间线、三维弧段 / 连线、CSV（含 `start_utc` / `end_utc` / `start_beijing` / `end_beijing`） | 网格点统计 + 热力着色，无图例，CSV 无北京时间列，无重访 / 真 N 重 |
| 工作台 | 对象树可选中、`last_job_id` 可恢复 | 右栏一次性面板 + 地图下摘要 |

阶段 3 已把可复用的部分留在 `backend/src/orbit.rs`：私有 `AccessEngine`（`evaluate` 给出余量 `g`，以及 `sunlight_margin` / `occlusion_margin` / `sensor_margin` / `separation_margin`），对外生产函数是 `compute_access_general`。本阶段的任务是让覆盖网格点成为「虚拟地面站 + 资产」的 Access 求值，而不是再复制一套几何。

星座分析 `compute_constellation_analysis` 已经有 `mean_revisit_seconds`、`max_gap_seconds` 和按点的 `RevisitPointStat`，间隙函数是：

- 至少两个合并窗口：平均 / 最大取**相邻窗口之间的内部间隙**（后一窗开始 − 前一窗结束）；
- 只有一个窗口：间隙 = `分析总时长 − 该窗时长`；
- 没有窗口：间隙 = 分析总时长。

它的可见性内核仍不是 Access 标量引擎，上限也更严（`MAX_ANALYSIS_POINTS = 1_500`，`MAX_ANALYSIS_SATELLITES = 48`）。本阶段不要把它升级成 CoverageDefinition。

### 4.4 工作台槽位与时间显示（沿用，不重开争论）

四区壳已交付：左对象树、中主视图（三维 / 结果表 / 简单曲线 / 地面轨迹）、右属性检查器、底时间线。覆盖入口已在右栏「覆盖」页签，摘要在地图下方。本阶段把 CoverageDefinition 插入这些槽位，不要再做侧栏。

时间约定与阶段 3 相同（`doc/KST_时间与参考系说明.md` §6.7，只读引用）：

- 界面继续 `formatBeijingDateTime`（`frontend/src/utils/time.ts`）：`YYYY-MM-DD HH:mm:ss`，并标注 `UTC+08:00` / 北京时间。
- JSON / 内部 `format_utc` 可以继续用 RFC3339 / Z，不要无故把该函数扩成必改项。
- CSV 作为给人看的导出，须在保留 UTC 列的同时增加北京时间列。现有 `coverage_csv` 只有 `latitude_deg,longitude_deg,visible_seconds,access_count,max_elevation_deg,covered,reference_frame,ut1_source`，**没有**分析窗的 UTC / 北京时间列，也没有重访与 N 重字段。阶段 3 的 `access_csv` 已提供 `beijing_clock` 可复用。

### 4.5 数据库与异步任务（保持）

- 场景：`scenarios.data` JSONB，没有单独的分析定义表。本阶段继续扩展 JSONB。
- 任务：`computation_jobs`（`0002_phase1.sql` 起，后经 phase5 迁移补充进度 / 缓存字段）。`kind` 已包括 `propagation`、`access`、`coverage`、`environment`、`propagation_compare`、`link_budget`、`constellation_analysis`、`radar`、`report`、`interference`。
- 执行：`tokio::spawn` → `tokio::task::spawn_blocking` → 同步计算。缓存键为 kind + params + 场景 data 哈希。不要引入 Redis。
- 权限与配额仍在后端强制。覆盖计算与 Access 一样需要可写场景权限（现有 `create_job` 逻辑），不要放宽。

---

## 5. 详细功能要求（必须严格执行）

### 5.1 可保存的 CoverageDefinition 与场景持久化

**决断**：定义落在场景 JSONB 里，不新建 Coverage 专用表，也不引入 Redis。计算仍走现有 `kind: "coverage"` 的 `computation_jobs`。

理由：与阶段 3 Access 定义同一套共享 / 导入导出 / 回写路径；现有迁移已经把场景当作一份 JSON 文档；单独建表会把「场景复制」拆成多表事务，本阶段没有必须这样做的查询需求。若实施中发现必须分表，须先写变更说明并经 Supervisor 确认，不得悄悄改。

在 `backend/src/scenario.rs` 的 `ScenarioData` 增加：

```rust
#[serde(default)]
pub coverage_definitions: Vec<CoverageDefinition>,
```

旧场景缺少该字段时必须反序列化为空数组，不得校验失败。前端 `frontend/src/api/scenarios.ts`、`stores/scenario.ts` 每次保存必须带上该字段（以及既有的 `access_definitions`），避免回写时丢掉定义。

建议字段（名称可微调，语义必须覆盖）：

| 字段 | 要求 |
|------|------|
| `id`、`name` | 非空；`id` 在场景内唯一 |
| `enabled` | 默认 true；未启用的定义仍保存，但计算前应提示或拒绝 |
| `color` | 可选，供对象树与图例使用 |
| `region` | 复用现有 `CoverageRegion`（min/max 纬度、经度） |
| `grid_step_deg` | 与后端校验一致，建议允许 0.1–30，界面可继续用更窄的默认控件范围 |
| `assets` | 资产列表，见 §5.2，至少一项 |
| `start`、`end` | 分析时间窗；结束必须晚于开始 |
| `step_seconds` | 粗采样步长，默认 60 |
| `min_elevation_deg` | 默认可用 5；网格点当作地面点时生效 |
| `occlude_earth` | 默认 true |
| `min_range_km` / `max_range_km` | 可选，口径与 Access 相同 |
| `lighting` | `none` / `sunlight` / `umbra`，默认 `none`，口径与阶段 3 相同（参与卫星的地影本影 / 日照） |
| `n_fold` | N 重覆盖的 N，整数，默认 **2**，且 2 ≤ N ≤ 资产数（计算时再校验） |
| `last_job_id` | 可选；最近一次成功计算，供对象树恢复结果 |

校验建议与 Access 对齐：定义数量上限 **100**；引用的卫星 / 传感器必须存在；传感器必须绑定到场景中已有卫星；区域、步长、仰角、距离、光照枚举与 `compute_coverage` / Access 现行规则一致；估计网格点数超过 `MAX_COVERAGE_POINTS` 时，保存或计算均应失败并返回明确中文错误（含当前点数与上限）。

### 5.2 资产、网格与时间窗

**资产**：

- `kind = "satellite"`：整星作为覆盖资产，网格点相对该卫星按地面站几何求 Access 余量（仰角、遮挡、可选距离 / 太阳约束）。
- `kind = "sensor"`：以该传感器为资产，视场余量必须生效（与阶段 3「传感器作为参与者」相同，目标是网格点）。不得把传感器只做成「选了卫星再附带可选约束」的旧模型。
- 至少一颗有效资产。未启用的卫星 / 传感器不得参与计算。
- 同一卫星既作为卫星资产、其传感器又作为传感器资产时，允许但应去重说明：它们是两条不同的约束路径，不要默默合并。

**网格**：

- 继续用等经纬矩形网格，点落在区域边界上（与现实现一致：`latitude_steps = ceil(Δlat / step)`，再 `+1`）。
- 官方简单覆盖率按**点数比例**计算，并在摘要与报告中写明「未做等面积加权；高纬度点在等经纬网格中偏密」。不要在本阶段改剖分。
- 网格点海拔按 0（地球椭球面上的大地高 0）处理，与现实现一致。不要偷偷加上地形高程。

**时间窗**：与 Access 相同，走阶段 1 统一时间上下文。JSON 起止可以是 RFC3339；界面用北京时间编辑与显示。

### 5.3 与 Access 引擎的复用边界（必须写进实现，不得含糊）

这是本阶段最容易做错的地方。

**要复用的**：阶段 3 的约束标量，而不是「再抄一遍仰角公式」。建议把 `AccessEngine` 的求值（或等价的 `pub(crate)` 函数）整理到覆盖也能调用的位置，使网格点 = 虚拟 `GroundStationObject`（给定纬经高与最小仰角），资产 = 卫星或传感器，一次 `evaluate(t)` 得到与 Access 相同的 `g`。约束集合与 Access 保持一致：仰角、椭球遮挡、可选方位（若定义里提供）、距离、太阳约束、传感器视场。太阳约束继续使用已有 `sunlight_margin`（本影 / 日照），不要另写一套。

**不要误套的**：Access 的生产路径是「一对参与者 + `search_scalar*` 找 `g>0` 的区间」。覆盖是「成千上万个网格点 × 若干资产」的栅格统计。若对每个点、每个资产都调用一次完整 `search_scalar`，在 5 000 点、多资产、数小时分析窗下会不可用。因此：

1. **填格 / 统计的主算法**是：每颗资产本体只传播一次（复用 `PreparedBody` 或等价缓存）；在粗时间网格（`step_seconds`）上对每个点求 `g(t)`；由 `g` 的符号变化得到覆盖区间；再在点上合并多资产区间、统计 FOM。这是栅格插值 / 采样，不是窗口搜索。
2. **边沿加细是可选项，不是填格本身**。若为了重访间隙或与 Access 对照需要更准的区间端点，允许在符号变化附近复用 `search_scalar*` 或与 Access 相同的容差（阶段 3 为 1e-3 s）做**局部**加细，并且必须有点数 / 边沿数上限，避免退化成「对全栅格做窗口搜索」。
3. **禁止**再保留一条互不相干的生产路径：`point_visibility`（只看仰角 + 遮挡）不得再作为 `kind: "coverage"` 的实现。一次性 `CoveragePanel` 也要走新内核；旧参数（只有卫星列表和最小仰角）视为「资产全是卫星、其余约束为默认」的特例。
4. **对照要求**：在某个网格点的纬经度上放一座临时地面站（或测试里构造重合坐标），用相同约束跑 `compute_access_general`，该点的覆盖区间应与 Access 窗口在文档约定容差内一致。这是「复用引擎」的可验收含义。

实现时不要把 `AccessEngine` 的约束公式复制出第二份后各自修改。若需要把该结构从私有改为 `pub(crate)`、或抽到 `orbit` 模块内的共享函数，这是允许且推荐的重构，但不得借机改写阶段 3 已通过的窗口搜索语义。

### 5.4 三种基础 FOM：定义、单位、通过准则、测试思路

只实施整体计划点名的三种。现有 `multi_covered_points` **不得**再被当作「N 重覆盖」对外展示，除非同时改名并在界面写清那是「分析窗内曾被至少两颗资产覆盖过（不必同时）」；官方 N 重必须以**同一时刻**的资产数为准。

下列时间区间都指：该网格点上，对所有资产求得的 `g>0` 区间，经 `merge_intervals` 合并之后的结果。间隙统计应复用（或与之等价）现有 `gap_statistics`，以便与星座分析口径可对照，但覆盖主路径的区间来源必须是 Access 标量，而不是星座分析里的旧可见性函数。

#### （1）简单覆盖率

- **定义**：被至少覆盖一次的网格点数 / 网格点总数。即现有 `coverage_ratio` 的口径：`visible_seconds > 0` 或合并区间非空。
- **单位**：无量纲，界面显示为百分数（保留一位小数即可，与现面板一致）。
- **同时给出**：`covered_points`、`total_points`、`uncovered_points`。摘要中注明「等经纬网格的点数比例，未做面积加权」。
- **通过准则**：对人工构造场景（例如分析窗内一颗卫星对某一小区域始终满足仰角，或约束强到全部不可见），后端报告的比例必须等于测试代码独立计数的结果（容差 0）。
- **测试思路**：全覆盖 / 全未覆盖两个极端；再加一个「只有部分点被覆盖」的矩形区域，断言点数与比例。

#### （2）平均 / 最大重访

- **定义**（单点，与现有 `gap_statistics` 一致）：
  - 合并后区间数 ≥ 2：重访间隙 = 相邻两窗之间的内部间隙；平均为这些间隙的算术平均，最大为其中最大者；
  - 恰有 1 个区间：平均 = 最大 = `分析总时长 − 该区间时长`（分析窗内的未覆盖时间）；
  - 0 个区间：平均 = 最大 = 分析总时长。
- **区域级平均重访**：对「区间数 ≥ 2」的点取单点平均重访的算术平均；若没有这样的点，则对「至少被覆盖一次」的点取单点平均重访的算术平均；若全区无覆盖，区域平均重访 = 分析总时长。区域级最大重访 = 所有点单点最大重访的最大值（无覆盖时等于分析总时长）。
- **单位**：秒（s）。界面可用 `Xh Ym` / `Ym Zs` 格式化，但后端与 CSV 必须保留秒。
- **通过准则**：构造两个已知起止的覆盖窗（例如用极大仰角约束以外的几何、或在测试里对受控标量 / 已知轨道窗口），断言内部间隙与解析值之差不超过约定容差（若做了边沿加细，建议 ≤ 0.05 s 或与阶段 2 / 3 窗口边沿容差一致；若仅用粗步长而不加细，容差不得宽于一个 `step_seconds`，并在报告中写明）。
- **测试思路**：双窗口点、单窗口点、无窗口点各一；区域级汇总与手工平均一致。不要用 Space-Track 实星当唯一依据。

#### （3）N 重覆盖

- **定义**：在时刻 t、网格点 p，瞬时重数 `k(p,t)` = 当时满足 `g>0` 的**资产数**（卫星或传感器各计 1，按定义中的资产列表）。用户参数 `n_fold` 默认 2。
  - **N 重覆盖率**：存在至少一瞬 `k(p,t) ≥ N` 的网格点数 / 总点数。
  - **N 重时间占比（区域平均）**：各点「`k≥N` 的时长 / 分析总时长」的算术平均。
- **单位**：覆盖率为无量纲百分数；时间占比为无量纲百分数（或同时给平均秒数）。报告中必须同时给出 `n_fold` 的取值。
- **禁止**：把「先后被不同资产覆盖、但从未同时可见」的点算进 N 重覆盖率。现有 `multi_covered_points` 属于这种累计口径，不得继续当作本 FOM。
- **通过准则**：两资产窗口完全错开时，N=2 的覆盖率应为 0（容差 0 或一个采样步长以内的数值噪声需在测试里说明并尽量消除）；两资产窗口完全重叠的区域，N=2 覆盖率应与简单覆盖率一致。
- **测试思路**：上述错开 / 重叠两例；再测 `n_fold` 大于资产数时应在校验期拒绝；N=2 默认值的往返序列化。

报告中除三种 FOM 外，可以保留已有的可见时长、最大仰角、分资产统计，作为摘要辅助，不算新的 FOM 品种。不要再加第三种以上的「官方指标」。

### 5.5 UI：插入阶段 1 四区壳，结果进树 / 表 / 地图着色 / 摘要 / CSV

必须使用既有壳，不得另起布局。

| 位置 | 必须做到 |
|------|----------|
| 对象树 | 把「覆盖定义」分组从写死的 `· 0` 换成真实列表，空态文案保留给「一条都没有」的时候。可选中、显示启用状态。行为对齐 Access 定义。 |
| 右栏属性 / 覆盖页签 | 选中定义后可编辑 §5.1 字段并保存到场景；可触发计算。现有 `CoveragePanel` 可升级为「编辑当前定义 + 仍允许一次性快捷计算」，不要再做一个互不相干的第三套表单。 |
| 中区三维 | 用后端点值做网格着色。必须提供**图例**（色标与当前指标、单位、最大 / 最小值）。至少支持按「可见时长」着色，并支持按「最大重访」或「瞬时最大重数 / N 重时长」切换；默认可见时长即可。未覆盖点的表示要在图例里说明（例如不着色或单独一档）。 |
| 中区地面轨迹下方摘要 | 在已有覆盖摘要中展示三种官方 FOM（简单覆盖率、平均 / 最大重访、N 重覆盖率及 N），以及点数、分析窗（北京时间）和参考系。空态不得把地图压成细缝。 |
| 结果表 | 主视图结果表或右栏表至少能列出点的纬经度、是否覆盖、可见时长、重访、最大重数或 N 重时长。不必一次渲染全部 5 000 行，可分页或先列重要点，但导出必须是全量后端结果。 |
| 简单曲线（如现有 Access 曲线槽位） | 后端提供「瞬时简单覆盖率（当时被覆盖点数 / 总点数）随时间」的采样，前端只绘图。横轴必须是分析区间，不得误用可见总时长。 |
| 时间线 | 显示该定义的分析窗。若用户在表中选中某个网格点，可在时间线上画出该点的合并覆盖区间。不要尝试为全部网格点各画一条轨道。 |
| 恢复与清除 | 选中带有效 `last_job_id` 的定义时，恢复最近一次成功 `coverage` 结果（表、摘要、着色、图例、曲线）。无效 / 失败 job 不得假装恢复。切换到另一条定义、空定义或非覆盖对象时，覆盖着色与摘要不得把上一次结果留在错误的定义上。阶段 3 那条「切到地面站时 Access 时间线残留」不在本阶段必改范围，不要借机大改时间线框架。 |
| CSV | 见下。 |

CSV 建议至少两份或一张宽表，但必须能从同一 job 导出：

1. **摘要行或文件头信息**：定义名、分析窗 `start_utc` / `end_utc` / `start_beijing` / `end_beijing`、步长、网格步长、资产、约束、三种 FOM、`n_fold`、`reference_frame`、`ut1_source`。
2. **逐点表**：纬经度、`covered`、`visible_seconds`、`access_count`、单点平均 / 最大重访秒、`max_fold` 或 N 重时长、最大仰角等。

复用 `beijing_clock`。界面继续 `formatBeijingDateTime`。不要在 CSV 单元格里只给带 `Z` 的 UTC 而不给北京时间。

三维图例必须来自后端报告中的指标范围（或与报告一致的线性色标约定），禁止前端按自己重算的统计量另定一套值域还声称与摘要一致。

### 5.6 API 与异步任务

- 继续 `POST /api/v1/jobs`，`kind: "coverage"`，走 `tokio::spawn` + `spawn_blocking` + `computation_jobs`。不要新 kind，除非旧 params 实在无法兼容——若新 kind，必须同时保留旧 `coverage` 或做兼容解析，并在本阶段说明。
- 推荐扩展 `CoverageParams`：优先 `coverage_definition_id`（从当前场景定义取区域 / 资产 / 时间窗 / 约束，类似阶段 3 的 `access_definition_id`）；同时保留内联的 `satellite_ids` + `region` 等旧字段，使现有面板不立刻作废。若带了定义 id，以定义为准。
- 新字段（资产列表、lighting、range、`n_fold`）必须在 `validate_params` 中校验。
- 计算成功后，把 `last_job_id` 写回对应定义并随场景保存（对齐 Access）。不要只把 id 放在前端内存里。
- 导出：`GET /api/v1/jobs/{id}/csv` 必须输出 §5.5 的新列。权限、缓存、取消、配额沿用现逻辑。
- 不要引入 Redis，不要改登录与 JWT 分工：前端可自动进工作台，API 仍然要令牌。

### 5.7 测试清单与旧门禁

全部加入默认 `cargo test --offline`，与阶段 1+2+3 同一条门。仓库没有 `.github/workflows`，不要撰写或假设 CI 配置。

**既有门禁（必须继续通过）**：最近一次在阶段 3 工作区实测为 49 项。包括但不限于阶段 2 的椭球遮挡 / Access 边沿 / 传感器视场 / Walker / FSL 等，以及阶段 3 的定义往返、非法参与方、距离约束、日照 / 本影符号与窗口分割、`search_scalar` 边沿等。不得删除、重命名后跳过、或改断言来「适应」新覆盖内核。若重构 `AccessEngine` 可见性导致必须改测试的调用方式，断言口径不得放松。

**本阶段至少新增**（名称可微调，意图必须覆盖）：

1. `coverage_definitions_default_to_empty_for_old_scenarios`：旧 JSON 无该字段时为空数组。
2. `coverage_definition_roundtrips_with_defaults`：含传感器资产、`n_fold`、lighting 的定义往返后字段不丢。
3. `invalid_coverage_definitions_are_rejected`：空资产、非法区域、引用缺失对象、点数超上限、非法 `n_fold` / lighting。
4. `coverage_grid_limit_is_enforced`：点数 > 5 000（或实施后写明的同一上限）时返回错误，且错误含当前点数与上限。
5. `simple_coverage_ratio_matches_independent_point_count`：简单覆盖率与独立计数一致。
6. `revisit_gaps_match_constructed_windows`：双窗 / 单窗 / 空窗的平均、最大重访符合 §5.4。
7. `n_fold_requires_simultaneous_visibility`：错开窗口时 N=2 覆盖率为 0；重叠时与简单覆盖率一致。
8. `coverage_intervals_match_access_at_coincident_station`：网格点与地面站重合、约束相同时，覆盖区间与 `compute_access_general` 窗口在约定容差内一致。这是复用引擎的核心回归。
9. `sensor_asset_is_tighter_than_host_satellite`：窄视场传感器资产的覆盖点数或可见时长不大于、且在构造场景中明显小于仅用宿主卫星的结果。
10. **网格规模 / 性能说明测试或基准**：至少对「默认量级」（约 10³ 点、1 颗卫星、数小时、60 s 步长）给出可重复的 `cargo test`（可设时间上限，需在普通开发机上稳定通过）；并在 `doc/KST_时间与参考系说明.md` 或本阶段实现说明中写清 5 000 点上限下的粗略成本与建议步长。不要用「在我机器上好像挺快」代替书面说明。若评估后需要下调上限，必须在实现说明里写理由，并同步前端提示与测试；不得无声降低。

前端没有项目级单测传统，本阶段不强制新写前端自动化测试。验收靠后端门禁 + Supervisor 目视。

### 5.8 文档

允许在 `doc/KST_时间与参考系说明.md` 增加一小节，说明覆盖网格的时间与参考系沿用阶段 1、约束沿用阶段 3、三种 FOM 的定义与「非等面积」口径。这是对已跟踪说明文档的补充，不是新的计划书。

**禁止**修改：整体计划 v1.2、阶段 1 / 2 / 3 计划书、任何验收 / 跟进 / 目视记录、历史 `KST_Phase4_*.md`。

不要在产品文案或文档里使用 HPOP、不要逐字复制 STK Help。图例和摘要用中文把「简单覆盖率」「平均重访」「最大重访」「N 重覆盖」写清楚即可，不必堆砌英文模块名。若同时提供英文界面，翻译这些已有术语，不要改成 STK 专有短语的照搬。

---

## 6. 技术与架构约束

1. 计算全部在 Rust（Axum）后端；Vue 3 + Cesium 只渲染后端轨迹、窗口、网格和报告。
2. 时间与参考系继续阶段 1：`stkcraft-time 0.2.1` 统一时间，`stkcraft-geocalc 0.2.2` 用于坐标和（仅在边沿加细时）`search_scalar*`。不得假设存在公开 TEME 帧名。
3. 不得把 `satellite.js` 作为主传播器。不得升级 `sgp4` 到 2.x，不得引入 nyx-space，不得把 CSPICE 链入产品或测试。
4. `STKCraft-SpaceEnv` 不整库接入；日食几何仅可作实现参考。本阶段太阳约束继续用阶段 3 已落地的 `sunlight_margin`。`STKCraft-MathLib4` 不用。`STKCraft_web` 不用、不换栈、不用其品牌资产。
5. Space-Track 不作本阶段生产或测试数据源。演示场景或本地构造对象即可。
6. 开发用 `deploy/docker-compose.yml` 中虽可能有 redis 服务，后端源码当前未把它作为计算任务队列，本阶段不得接上。
7. 登录与鉴权的临时调试措施由 Jeffrey 在适当时机调整，本周期、本阶段都不改。
8. 品牌仍是 OSKT，本阶段不重开全量重命名。
9. 分化点仍是浏览器多用户、场景共享、异步任务和 API，不是把 STK 模块清单对齐一遍。

---

## 7. 开发顺序（强制建议）

1. 在 `ScenarioData` 增加 `coverage_definitions` 及校验 / 往返测试（先不要删旧 `compute_coverage` 的对外报告字段，以免前端立刻中断）。
2. 把 Access 标量求值抽成覆盖可调用的共享接口；用「重合地面站」对照测试锁住口径。
3. 重写 `compute_coverage` 生产路径：缓存传播、粗网格求 `g(t)`、合并区间、计算三种 FOM；废弃 `point_visibility` 作为生产实现。保留或扩展 `CoverageReport`，新增重访与 N 重字段。
4. 扩展 `CoverageParams` / `validate_params` / CSV（含北京时间列）；定义 id 与 `last_job_id` 写回。
5. 前端：对象树接通、定义编辑保存、摘要与表展示新 FOM、三维着色切换 + **图例**、曲线与时间线、恢复 / 清除。
6. 补齐 §5.7 测试，并写网格上限与性能说明。
7. 全量 `cargo test --offline`，确认 阶段 1+2+3 旧用例与新用例同一门通过。
8. 自检：未改登录、未改已发布计划书、未提交除非 Jeffrey 明确要求（本计划书不授权 commit）。

---

## 8. 验收标准（全部满足方可通过；供 Supervisor 逐项执行）

代码与测试：

- [ ] 场景中可创建、保存、再次打开至少一条 CoverageDefinition（含区域、资产、时间窗、网格步长）。旧场景缺少该字段仍能打开。
- [ ] 资产抽查：至少一组「仅卫星」、一组「传感器作为资产」能完成计算；传感器路径明显不弱于「视场未生效」的整星路径（构造场景中应更严）。
- [ ] 三种 FOM 均由后端计算，并在摘要中可见；N 重是同时可见，而不是先后可见的累计口径。
- [ ] 网格超上限被拒绝，错误可理解；上限与性能有书面说明。
- [ ] `cargo test --offline` 退出码 0；阶段 1+2+3 既有用例仍在默认门中且通过；§5.7 新测试通过。不得撰造 CI 通过证明。
- [ ] 重合点上的覆盖区间与 Access 窗口在约定容差内一致。

工作台目视：

- [ ] 仍自动进入工作台，四区布局仍在，产品名 OSKT；登录临时策略未被改动。
- [ ] 对象树出现可保存的覆盖定义；刷新或再打开场景后定义还在；选中后可看到与保存时一致的参数。
- [ ] 计算后，对象树选中态、地图下摘要、结果表、三维着色与图例、CSV（抽查表头含 UTC 与北京时间列）来自同一次后端结果；界面时间为 `YYYY-MM-DD HH:mm:ss` 并标注 UTC+08:00 / 北京时间。
- [ ] 三维网格有图例；空态摘要不把地面轨迹压成细缝。
- [ ] 选中带 `last_job_id` 的定义可恢复成功结果；切换到空定义或另一条定义时，不得把上一张网格留在错误对象上。
- [ ] 未把工作台推倒，未另起覆盖专用布局。

明确不作为本阶段通过障碍：

- 定位相机偏远。
- 阶段 3 观察项：从 Access 结果切到地面站时，时间线 / 三维 Access 高亮可能残留。
- 内部 JSON `format_utc` 仍为 RFC3339 / Z。
- 线上是否已包含未提交的阶段 3 / 4 代码。
- 历史文件 `KST_Phase4_开发计划书_v1.0.md` 是否仍存在（应当仍存在且未被改）。

---

## 9. 明确禁止事项

- 禁止在前端重算轨道、覆盖网格或 FOM。
- 禁止用固定步长仰角采样冒充「已复用 Access 引擎」；禁止对全栅格只跑 `search_scalar*` 来填格。
- 禁止做体积覆盖、姿态覆盖或完整 STK FOM 库。
- 禁止地形遮挡。
- 禁止把 `multi_covered_points` 继续标成「N 重覆盖」。
- 禁止假装从 STKCraft 仓库「接入了现成覆盖模块」。
- 禁止改登录临时策略，禁止读取或把 `backend/.env` 写入文档、日志或计划书。
- 禁止升级 `sgp4` 2.x、引入 nyx-space、链入 CSPICE、把 Space-Track 当生产源。
- 禁止使用 HPOP 命名，禁止抄袭 STK 皮肤或逐字复制 STK Help。
- 禁止引入 Redis 作为本阶段任务队列。
- 禁止修改已发布的整体计划、阶段 1 / 2 / 3 计划书、任何验收 / 跟进 / 目视记录，以及历史 `doc/KST_Phase4_*.md`。
- 禁止擅自 commit / push（除非 Jeffrey 在本阶段开发之外另行明确要求）。本计划书不构成提交授权。
- 禁止把定位相机或阶段 3 时间线残留写成必须项。
- 禁止自行缩减必须项后声称阶段 4 完成。

---

## 10. 评审节点

| 节点 | 检查重点 | 不通过处理 |
|------|----------|------------|
| 阶段 4 中期 | `coverage_definitions` 已能随场景保存；`compute_coverage` 已走 Access 标量；简单覆盖率对照测试通过 | 不得开始宣称三种 FOM 或界面完成 |
| 阶段 4 结束 | §8 全部验收标准，含三种 FOM、图例、导出、旧测试门、目视 | 整改后重验；未完成必须项不得进入阶段 5 |

---

## 11. 参考与附录

- 整体计划：`doc/KST_主流程加深与专业工作台_整体开发计划_v1.2.md` §4.4、§5、§6
- 阶段 3 计划书（本周期，只读）：`doc/KST_主流程加深_阶段3_开发计划书_v1.0.md`
- 阶段 3 目视验收（只读）：`doc/KST_主流程加深_阶段3_目视验收记录.md`
- 时间与参考系说明（可追加覆盖小节，不得改历史口径）：`doc/KST_时间与参考系说明.md`
- 现状代码（当前工作区）：`backend/src/orbit.rs`（`AccessEngine`、`compute_access_general`、`compute_coverage`、`gap_statistics`）、`backend/src/scenario.rs`、`backend/src/routes/jobs.rs`、`frontend/src/components/CoveragePanel.vue`、`frontend/src/components/ObjectTree.vue`、`frontend/src/composables/useCesiumViewer.ts`、`frontend/src/views/SituationView.vue`
- 历史 Phase 4 计划（上一周期，只读、勿改）：`doc/KST_Phase4_开发计划书_v1.0.md`
- 已授权参考仓库用法以整体计划 §6.2 为准
- 网格与事件窗口概念可参考 Orekit（Apache-2.0），实现必须放在 KST，禁止把项目改写成 Java

---

**文档结束**

本计划书为阶段 4 的强制执行依据。TRAE 在收到本文件后按 §7 实施；如对任何必须项有异议，须先提交变更说明并经 Supervisor 确认，不得自行扩大或缩减范围。完成后通知 Supervisor 验收，通过后方可进入阶段 5（若仍有残留且决定开展）。
