# KST 主流程加深 阶段 4 验收记录

**版本**: v1.0  
**日期**: 2026-12-02  
**时间**: 2026-12-02 13:42–13:58（Asia/Shanghai）  
**产品名**: OSKT（仓库目录仍为 KST）  
**验收方**: Supervisor（独立重读源码并独立重跑测试，不以 TRAE 自称为通过证明）  
**被验收计划书**: `doc/KST_主流程加深_阶段4_开发计划书_v1.0.md`（48329 字节，2026-12-02 11:09:08，Asia/Shanghai；本验收未改该文件，也未改历史 `doc/KST_Phase4_开发计划书_v1.0.md`）  
**结论**: **通过**  
**一句话理由**: CoverageDefinition 可随场景保存并再次打开，三种基础 FOM 由 Rust 按计划口径计算且界面/CSV 一致，填格走「资产只传播一次 + 粗时间网格 + 局部边沿细化」而未对全栅格调用 `search_scalar*`，阶段 1+2+3 旧测试门仍在同一条 `cargo test --offline` 中通过；工作台目视已抽查通过。

---

## 1. 范围与基线

- 仓库：`D:\project\KST`
- HEAD：`1016236`（`feat: 阶段1时间参考系深化与阶段2内核测试门`，2026-12-01 17:47:42 +0800）。`origin/main` 与 HEAD 对齐。
- 工作区：阶段 3 与阶段 4 的产品改动仍未提交。已修改 13 个已跟踪文件（`backend/src/{link,orbit,routes/jobs,scenario,time}.rs`、`doc/KST_时间与参考系说明.md`、以及前端 `jobs.ts` / `scenarios.ts` / `ObjectTree.vue` / `useCesiumViewer.ts` / `i18n/index.ts` / `stores/scenario.ts` / `SituationView.vue`）。未跟踪文档含阶段 3 验收材料与本阶段计划书。本验收**没有** commit / push，也没有改产品代码。
- 运行中的开发服务（未停止、未重启）：
  - 后端 `kst-server` PID 28768，启动于 2026-12-02 11:43:23（Asia/Shanghai），可执行文件 `D:\project\KST\backend\target\debug\kst-server.exe` 写于 11:43:22，晚于 `orbit.rs`（11:41:42）等阶段 4 源码。
  - 前端 Vite PID 20840，启动于 2026-12-02 09:47:28（Asia/Shanghai），监听 `[::1]:5173`；源码在磁盘上更新后由开发服务器直接提供。
- 登录策略、已发布计划书 / 旧验收记录、历史 `KST_Phase4_*.md` 均未改。未读、未改 `.env`。未附着 Jeffrey 已打开的 Chrome。

---

## 2. 独立测试重跑

- 命令：在 `D:\project\KST\backend` 执行 `cargo test --offline`
- 开始：2026-12-02 13:42:45 Asia/Shanghai
- 结束：2026-12-02 13:43:59 Asia/Shanghai
- 结果：`59 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.15s`
- 退出码：`0`
- 编译约 1 分 08 秒。PowerShell 把 `Compiling kst-server...` 写成 `NativeCommandError`，**不是测试失败**。
- 阶段 3 工作区当时为 49 项。本次默认门中仍能看到阶段 1/2/3 既有用例（frames / 椭球遮挡 / Access 边沿与传感器视场 / Walker / FSL / 时间 EOP / 验证集 / Access 定义往返等），并新增覆盖相关用例，例如：
  - `coverage_definitions_default_to_empty_for_old_scenarios`
  - `coverage_definition_roundtrips_with_sensor_asset`
  - `invalid_coverage_definitions_are_rejected`
  - `coverage_grid_limit_is_enforced`
  - `simple_coverage_ratio_matches_independent_point_count`
  - `revisit_gaps_match_constructed_windows`
  - `n_fold_requires_simultaneous_visibility`
  - `coverage_intervals_match_access_at_coincident_station`
  - `sensor_asset_is_tighter_than_host_satellite`
  - `coverage_grid_scale_is_within_time_budget`

---

## 3. 必须项关闭情况（代码 + 测试）

| 必须项 | 结论 | 证据 |
|--------|------|------|
| 可保存 CoverageDefinition，建议落在 ScenarioData JSONB；前端保存路径不丢字段；再打开还在 | **关闭** | `ScenarioData.coverage_definitions`（`scenario.rs`，`#[serde(default)]`）。前端 `ScenarioData` / `emptyScenarioData` / `saveData` 均带上该字段。旧场景缺字段反序列化为空数组（测试通过）。目视：刷新后再打开，对象树仍有两条定义，选中带 `last_job_id` 的定义可恢复同一计算结果。 |
| 区域 / 资产 / 时间窗 / 网格分辨率；超上限拒绝 | **关闭** | 定义含 `region`、`assets`、`start`/`end`、`grid_step_deg`。保存与计算均校验 `MAX_COVERAGE_POINTS = 5_000`，错误含当前点数与上限。界面预估「165 / 5000」，并写明最终以后端 5000 点上限为准。 |
| 资产可为卫星或传感器；传感器自动带视场 | **关闭** | `CoverageAsset.kind = satellite \| sensor`。`compute_coverage_general` 为传感器资产缓存 `SensorFrame` 并走 `combine_side_margins` 的视场余量。测试 `sensor_asset_is_tighter_than_host_satellite` 通过。目视抽查为三颗卫星资产。 |
| 复用 Access 标量引擎；禁止只在前端过滤 | **关闭** | 网格点构造为虚拟 `GroundStationObject`，与资产一起调用与 Access 相同的 `combine_side_margins`（仰角、椭球遮挡、距离、太阳约束、传感器视场）。生产路径是 Rust `compute_coverage_general`；Cesium 只按后端点值着色。对照测试 `coverage_intervals_match_access_at_coincident_station` 通过。 |
| 填格算法：资产只传播一次 + 粗时间网格，禁止对每个网格点跑完整 `search_scalar*` | **关闭** | `compute_coverage_general`：同一宿主卫星只 `prepare` / 传播一次并缓存采样状态；在 `step_seconds` 粗网格上求 `g`/`ok`；由符号变化生成区间，仅在边沿做局部二分（`refine_visibility_boundary`，24 次）。`search_scalar` 仍只出现在 `compute_access_general`。旧 `point_visibility` 生产路径已不存在；`jobs.rs` 的 `kind: "coverage"` 走 `compute_coverage_general`。星座分析仍用自己的 `visibility_intervals`，未被改造成 CoverageDefinition。 |
| 三种基础 FOM，定义/单位/准则与计划一致，不要做成一长串 STK FOM | **关闭** | 简单覆盖率 = 至少覆盖一次的点数 / 总点数。平均/最大重访复用 `gap_statistics`（≥2 窗取内部间隙；1 窗 = 总时长−窗长；0 窗 = 总时长）；区域平均优先对「区间数≥2」的点取平均，否则对已覆盖点平均，全区无覆盖则为总时长。N 重按同一时刻 `k(p,t)` 扫描，`n_fold_coverage_ratio` 为曾达到同时刻 N 重的点数比；`multi_covered_points` 仍保留但注释明确不是官方 N 重，界面展示的是 `n_fold_coverage_ratio`。目视中简单覆盖率 80.6%（133/165），N=2 覆盖率仅 1.8%，与「同时可见」口径相符。 |
| 网格着色 + 图例 + 数值摘要 + 导出；插入既有四区壳 | **关闭** | 三维可按可见时长 / 最大重访 / N 重时长着色，图例含指标名、0–最大值、以及「未覆盖点不着色」。中区地面轨迹下方摘要与右栏、结果表、CSV 来自同一次 job。未另起覆盖专用布局。 |
| 网格上限与性能说明 | **关闭** | 上限仍为 5000，未无声下调。`doc/KST_时间与参考系说明.md` §11.6 写了成本模型、`coverage_grid_scale_is_within_time_budget` 口径与 5000 点粗估。 |
| 时间：界面 `formatBeijingDateTime`；CSV 同时有 UTC 与北京时间列 | **关闭** | 界面时钟与表单为 `YYYY-MM-DD HH:mm:ss` 并标注 UTC+08:00 / 北京时间。CSV 文件头与逐点列均有 `start_utc`/`end_utc` 与 `start_beijing`/`end_beijing`（本次抽查：`2026-12-02T05:52:40.388Z` → `2026-12-02 13:52:40`）。 |
| 既有测试门 | **关闭** | 见 §2。仓库无项目 CI，未撰造 CI。 |
| 非目标仍成立 | **关闭** | 无地形遮挡实现；未改登录；未引入 Redis；`Cargo.toml` 的 `sgp4 = "0.2"` 与 HEAD 相同，未升 2.x；未引入 nyx-space / 未把 CSPICE 链入产品；文档中的 HPOP / CSPICE 用语仍是「不是 HPOP、未链入 CSPICE」的既有澄清。历史 Phase 4 计划书仍为 8495 字节、2026-11-26 09:38:49，未改。 |

`last_job_id` 写回方式与 Access 对齐：计算成功后由前端把 job id 写进定义并 `saveData` 落盘，而不是只留在内存。刷新后再打开可恢复同一 job `cc29460c-...` 的 80.6% / 133/165 结果。

---

## 4. 目视结论（摘要）

目视已执行，详细逐项与截图见单独文件：

- `doc/KST_主流程加深_阶段4_目视验收记录.md`
- 盒子副本：`/workspace/kst-docs/KST_主流程加深_阶段4_目视验收记录.md`
- 截图：`/workspace/kst-docs/phase4-visual/`，以及办公电脑 `C:\Users\tanha\agent-tools\kst-phase4-visual-shots\`

六项必须目视均通过：自动进入工作台且产品名为 OSKT、四区布局仍在；CoverageDefinition 可创建保存并出现在对象树，刷新后再打开还在；一次覆盖计算后地面轨迹/网格/摘要可见且空态未把地图压成细缝（空态摘要条高 64 px，轨迹视图总高仍约 1048 px）；三种 FOM 可区分，简单覆盖率 80.6% 合理，平均/最大重访与 N 重均有计算结果；同一次结果在树选中态、摘要/表、地图着色中一致，时间为北京时间格式；未推倒工作台。

临时场景：`阶段4目视验收-临时场景`。覆盖定义：`阶段4目视-覆盖-卫星`、`阶段4目视-覆盖-空定义对照`。不需要的话可以删除。未导入 Space-Track。

---

## 5. 观察项（不阻塞本阶段通过，故不另写跟进文档）

1. **瞬时覆盖率曲线可能按「资产×点」累加**：`instant_counts[index] += 1` 写在资产循环内，多资产同时覆盖同一网格点时，后端曲线的瞬时覆盖率可能超过 1。前端绘图对比率做了 `[0, 1]` 夹紧，本次目视曲线横坐标铺满分析窗、纵坐标未见越界。官方简单覆盖率（点数比）不受此影响。若后续修改，应改为按点去重计数。
2. **`n_fold` 允许为 1**：计划书写的是默认 2 且 2 ≤ N ≤ 资产数；实现与界面允许 `[1, 资产数]`。默认值仍为 2，大于资产数会被拒绝。属更宽松的校验，未改 FOM 定义。
3. **中区摘要未写「等经纬网格、未做面积加权」**，也未在摘要条内重复分析窗北京时间（分析窗在右栏表单与时间线，参考系在摘要条右侧）。空态文案 `coverageEmptyHint` 仍只提到「覆盖率、覆盖点与最长可见时长」，未点名三种 FOM。
4. **CSV 建议头信息不完整**：已有三种 FOM、`n_fold`、分析窗 UTC/北京时间列；定义名、资产列表、约束、网格步长、`reference_frame` / `ut1_source` 未全部出现在注释行（后两项在逐点列中）。
5. 旧文件 `frontend/src/components/CoveragePanel.vue` 仍在仓库但已不再被引用；定义编辑已并入右栏「覆盖」页签，不是另起第三套互不相干的生产表单。
6. 定位相机偏远、阶段 3「切到地面站时时间线/三维可能残留」按计划不作为本阶段障碍。启动时控制台有一条 Cesium 404 与地形轮廓警告，不影响本次验收项。

---

## 6. 确认

- 未改产品代码，未 commit / push。
- 未改已发布计划书、旧验收/跟进/目视记录、历史 `KST_Phase4_开发计划书_v1.0.md`。
- 未改登录策略，未读/改 `.env`，未引入 Redis，未停止或重启已在跑的前端/后端，未动 Jeffrey 已打开的 Chrome。
- 本记录只验收阶段 4；不授权进入阶段 5 以外的额外开发，也不对工作区做提交。

**文档结束**
