# KST 主流程加深 阶段 3 验收记录

**验收依据**：
1. `D:\project\KST\doc\KST_主流程加深_阶段3_开发计划书_v1.0.md`（与 `/workspace/kst-docs/KST_主流程加深_阶段3_开发计划书_v1.0.md` 为同一份；SHA256 `B647E3677AB3BFD99222D854A713CF92554488A666AB0B8422C65541E3A3A46D`，42608 字节，办公机时间 2026-12-01 18:24:15，Asia/Shanghai）。重点为第 2、5、8 节。
2. 《KST 主流程加深与专业工作台 整体开发计划》v1.2 第 4.3 节「通用 Access 与可保存定义」。

不以 TRAE 自称验收，也不以 `doc/KST_时间与参考系说明.md` 新增的第 11 节为通过证明。本次重新阅读了当前源码，并独立重跑 `cargo test --offline`。验收过程中未修改任何开发计划书（整体计划 v1.0/v1.1/v1.2、阶段 1 各版计划与验收 / 跟进 / 目视记录、阶段 2 计划书与验收记录、刚发布的阶段 3 计划书、历史 `KST_Phase2_开发计划书_v1.0.md` / `KST_Phase3_开发计划书_v1.0.md`）。未改产品代码，未提交、未部署；未读取或摘录 `backend/.env`。历史文件 `doc/KST_Phase3_开发计划书_v1.0.md` 不是本周期计划，未当作验收依据，也未改动。

**代码状态**：HEAD 仍为计划书基线 `1016236019270f64f2e4823b9cdf0326bf7268f1`（`1016236`，2026-12-01 17:47:42 +0800，`feat: 阶段1时间参考系深化与阶段2内核测试门`）。分支 `main`，跟踪 `origin/main`。相对基线没有新提交；阶段 3 开发全部仍在工作区，尚未 commit。本验收只读。

**验收时间**：2026-12-02，时区 Asia/Shanghai（UTC+8）。本次没有做工作台目视。

---

## 总体结论：有条件通过（CONDITIONAL PASS）

阶段 3 的计算内核与可保存定义已经落地：`ScenarioData.access_definitions` 随场景 JSONB 持久化；生产路径的窗口边沿走 `stkcraft-geocalc` 的 `search_scalar`，回调使用 `TimeContext::et()` / `utc_from_et()` 与 KST 传播器；星地、星星、传感器作为参与者、距离约束、参与卫星地影（本影）/ 日照均在 Rust 中求值；旧 API `compute_access(satellite_id, ground_station_id)` 与 `POST /api/v1/jobs` 的 `satellite_id` + `ground_station_id` 仍兼容。Supervisor 独立重跑 `cargo test --offline` 为 **49 项通过、0 失败、0 忽略**，退出码 0；阶段 1+2 原有 40 项全部仍在默认门里并通过。未见地形遮挡、CoverageDefinition 对象化、登录策略改动、Redis、`sgp4` 2.x、nyx-space / CSPICE、把 Space-Track 当生产源，也未见 HPOP 命名。

不能给干净「通过」，是因为工作台结果绑定还有必须补上的代码缺口，而不是只差目视：

1. 定义会写入 `last_job_id`，但再次打开场景或从对象树选中该定义时，**没有**按计划书 §5.1 用该 id 把成功任务结果恢复到表 / 曲线 / 时间线 / 三维。`select()` 会 `resetResults()`，选中定义只回填表单。
2. 切换到另一条定义、或该定义尚无结果时，**不会清空**当前 `accessReport`，上一次窗口可能残留在表、曲线、时间线与三维弧段上，与「空结果不得残留上一次定义的弧段」不符。
3. 右栏简单曲线的横轴使用了 `report.total_duration_seconds`（各窗口时长之和），而采样点的 `t_seconds` 是相对整个分析区间的。窗口总时长小于分析跨度时，曲线会被横向拉偏，甚至画出视口。

这三项需要开发补上，故另写跟进文档 `KST_主流程加深_阶段3_验收跟进_v1.0.md`。补完并由 Supervisor 重验（含工作台目视）后，才宜进入阶段 4。

---

## 测试（Supervisor 独立重跑）

| 项 | 结果 |
|----|------|
| 命令 | 在 `backend` 目录执行 `cargo test --offline` |
| 开始 | 2026-12-02 09:33:40（Asia/Shanghai，UTC+8） |
| 结束 | 2026-12-02 09:34:13（Asia/Shanghai，UTC+8） |
| 耗时 | 约 33.18 秒（编译 25.83 秒；测试执行 0.07 秒） |
| 退出码 | 0 |
| 结果行 | `test result: ok. 49 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` |
| 外网 / 数据库 / `.env` | 不需要；夹具均在仓库内 |
| 标准错误 | `policy.rs` 中既有的 2 条 `dead_code` 警告（`ScenarioAccess` 字段、未使用的 `details`），不是测试失败。PowerShell 把 cargo stderr 标成 NativeCommandError 亦不视为失败。 |

相对阶段 2 的 40 项，新增 **9** 项，全部在同一次默认门中跑过：

- `orbit::tests::satellite_pair_uses_occlusion_for_far_and_near_geometry`
- `orbit::tests::invalid_participant_pairs_are_rejected`
- `orbit::tests::sensor_participant_narrows_ground_access`
- `orbit::tests::distance_constraint_shrinks_windows`
- `orbit::tests::sunlight_margin_signs_follow_earth_shadow_geometry`
- `orbit::tests::lighting_constraint_partitions_long_star_pair`
- `scenario::tests::access_definitions_default_to_empty_for_old_scenarios`
- `scenario::tests::access_definition_roundtrips_with_defaults`
- `scenario::tests::invalid_access_definitions_are_rejected`

阶段 1 原有 18 项（`time` 4、`frames` 6、`verification` 5、`space` 3）与阶段 2 原有 22 项全部仍在，且均已通过；没有 `#[ignore]`，也没有改成默认不跑的 feature。仓库根目录仍无 `.github/workflows`，符合「若本来没有，不必发明一套」；验收以本次本地命令为准。

---

## 相对基线的实际改动（均未提交）

相对 `1016236`，工作区改动 13 个已跟踪文件（+2791 / −173），另有未跟踪的阶段 3 计划书本身：

| 路径 | 说明 |
|------|------|
| `backend/src/scenario.rs` | `ScenarioData.access_definitions`、`AccessDefinition` / `AccessParticipant`、校验与 serde 往返测试 |
| `backend/src/orbit.rs` | 通用 `compute_access_general`、约束余量、`search_scalar` 生产路径、报告采样、地影模型与新测试；`compute_access` 改为兼容包装；`refine_boundary` 留在 `compute_access_sampled_legacy`（测试对照，不作为生产唯一路径） |
| `backend/src/routes/jobs.rs` | `from` / `to`、距离、`lighting`、`access_definition_id`；旧 `satellite_id` + `ground_station_id` 兼容；生产调用 `compute_access_general`；CSV 增加北京时间列与一般化参与者列 |
| `backend/src/time.rs` | 新增 `TimeContext::utc_from_et`，基于 `stkcraft-time` 的 `et_to_utc`，与 `et()` 共用 LSK |
| `backend/src/link.rs` | 测试夹具补 `access_definitions: Vec::new()`，非算法改写 |
| `doc/KST_时间与参考系说明.md` | 增补第 11 节（定义存储、`search_scalar` 时间轴、地影模型、CSV 列、测试项数），属于计划书允许的说明文档范围 |
| `frontend/src/api/scenarios.ts` | 前端 `AccessDefinition` 类型；`emptyScenarioData()` 含空的 `access_definitions` |
| `frontend/src/api/jobs.ts` | `AccessReport` / `AccessSample` 等类型扩展 |
| `frontend/src/stores/scenario.ts` | 保存 / 删除定义；`runAccess` 支持 `from` / `to` 与新约束；构造 / 更新 `data` 的路径保留 `access_definitions` |
| `frontend/src/components/ObjectTree.vue` | Access 定义分组显示真实数量与名称，可启用 / 选中 / 删除；覆盖分组仍为占位「· 0」 |
| `frontend/src/views/SituationView.vue` | 右栏 Access 页签：保存定义、参与者种类、约束、计算、表、SVG 曲线、导出 CSV；底栏时间线叠加窗口 |
| `frontend/src/composables/useCesiumViewer.ts` | `highlightAccess` 按 `from` / `to` 一般化，传感器连到宿主卫星位置 |
| `frontend/src/i18n/index.ts` | 中英文案；结果表列头为「开始 / 结束（UTC+08:00）」；品牌仍为 OSKT |

未改：`frontend/src/router/index.ts`、`frontend/src/stores/auth.ts`（测试阶段跳过登录页的临时策略仍在）、`backend/Cargo.toml` / `Cargo.lock`、`frontend/package.json`（曲线用 SVG，未引入图表库）。

依赖锁定仍为：`sgp4` **0.2.1**，`stkcraft-time` **0.2.1**，`stkcraft-geocalc` **0.2.2**。

---

## 对照阶段 3 计划书第 2 / 5 / 8 节逐项结论

| 必须项 | 结论 | 证据 |
|--------|------|------|
| 可保存 Access 定义（`ScenarioData.access_definitions`，随场景 JSONB 保存；创建 / 编辑 / 删除；前端 empty / update 路径不丢定义；再次打开可恢复参与者、约束、时间窗） | **部分关闭** | 后端：`scenario.rs` 中 `ScenarioData.access_definitions`，`#[serde(default)]`，上限 100，校验参与者存在、id 唯一、时间窗与约束。测试：`access_definitions_default_to_empty_for_old_scenarios`、`access_definition_roundtrips_with_defaults`、`invalid_access_definitions_are_rejected`。前端：`emptyScenarioData()`、`saveAccessDefinition` / `deleteAccessDefinition`、示例场景与星座追加路径均保留该字段；对象树显示真实数量。**未关闭部分**：再次打开或选中定义时，不按 `last_job_id` 恢复计算结果（见跟进文档）。 |
| 卫星–卫星 Access，地球椭球遮挡仍生效 | **已关闭** | `compute_access_general` 支持两侧卫星；默认 `occlude_earth=true`。`satellite_pair_uses_occlusion_for_far_and_near_geometry`：同面 180° 对穿窗口数为 0，同面 30° 至少一扇窗口，并给出窗口内最小 / 最大斜距。`invalid_participant_pairs_are_rejected`：同一卫星 id、地面站–地面站被拒绝。星星缺仰角不会报错（无地面站时不强制仰角）。 |
| 传感器作为参与者（至少传感器–地面站、传感器–卫星），视场随参与者自动生效 | **已关闭**（传感器–卫星缺专项测试，见观察项） | `resolve_access_side` 对 `sensor` 同时解析宿主卫星，并自动加入视场余量。UI 的 `accessKindOptions` 含 `satellite` / `ground_station` / `sensor`。`sensor_participant_narrows_ground_access`：传感器–地面站相对纯仰角窗口两端各缩短 60 秒以上。代码路径同样适用于传感器–卫星，但没有单独夹具。旧字段 `sensor_id` 仍可绑到卫星参与方。与传感器 `max_range_km` 同时存在时，余量取更严者。 |
| 距离约束 `min_range_km` / `max_range_km` | **已关闭** | 选项、定义与任务参数均已增加；非法上下限在 `validate` / `AccessParams` / `compute_access_general` 中拒绝。`distance_constraint_shrinks_windows`：只改斜距区间时窗口缩短，窗口内最小 / 最大斜距落在 200–1200 km（容差 1e-3 km）。 |
| 太阳约束必须是参与卫星地影（本影）/ 日照；默认 none；半影不做；复用 `attitude::sun_direction_ecef` | **已关闭**（API 用词为 `sunlight` / `umbra`，见观察项） | 实现的是本影锥 / 日照，不是地面光照或凌日角。`sunlight_margin` 使用赤道半径与 `SUN_ANGULAR_TAN`（约 0.2666°），太阳方向调用 `attitude::sun_direction_ecef`。`lighting != "none"` 时仅对卫星本体（含传感器宿主）求值；星星取两侧余量的更严者；`umbra` 对日照余量取反。默认 `"none"`，阶段 2 夹具仍通过。`sunlight_margin_signs_follow_earth_shadow_geometry` 用固定几何验证符号；`lighting_constraint_partitions_long_star_pair` 显示日照与地影窗口都会出现，且地影窗口中点不满足日照。未见半影状态或第二种太阳约束。 |
| 生产路径窗口边沿必须走 `search_scalar*`；`refine_boundary` 不得再作为生产唯一路径 | **已关闭** | `compute_access_general`（`orbit.rs` 约 1411–1428 行）调用 `stkcraft_geocalc::finder::search_scalar`，自变量为 `TimeContext::et()`，回调经 `utc_from_et` 再走 KST 传播器；`FinderOptions { step: step_seconds, tolerance: 1e-3, adjustment: 0.0 }`，`Condition::GreaterThan`，阈值 0.0。`compute_access` 与 `jobs.rs` 的 `"access"` 分支均进入该函数。`refine_boundary` 仅留在 `compute_access_sampled_legacy`（`#[allow(dead_code)]`，注释写明对照用途）。阶段 2 边沿四项（粗/细 0.05 s、边沿翻转、端点钉住、视场驱动边沿）仍通过同一生产入口。 |
| 结果多视图一致：对象树、时间线、结果表、简单曲线、三维高亮、CSV；界面北京时间；CSV 含 UTC 与北京时间列 | **部分关闭** | 同一次成功任务的 `AccessReport` 是展示真源，前端不再重算窗口。对象树、右栏表（`formatBeijingDateTime`，列头标注 UTC+08:00）、SVG 斜距 / 仰角曲线、底栏可点击窗口带、`highlightAccess`（颜色沿用 `#ffb74d`，星星两星连线，传感器连宿主）、`GET /api/v1/jobs/{id}/csv`（`start_utc` / `end_utc` + `start_beijing` / `end_beijing`，格式 `YYYY-MM-DD HH:mm:ss`，UTF-8 BOM，含参与者、约束、参考系、`ut1_source`）均已出现。JSON 仍用 RFC3339/Z。**未关闭部分**：再打开 / 切换定义不恢复或不清空结果；曲线横轴误用窗口总时长（见跟进文档）。CSV 列名未在表头另行写上 `UTC+08:00` / Asia/Shanghai，记入观察项，不单独作为未关闭理由。 |
| 既有测试门（阶段 1+2）继续全部通过 | **已关闭** | 同一次 `cargo test --offline`：40 项旧用例全部仍在并已通过，另加 9 项新测试，合计 49。 |
| 旧 API `satellite_id` + `ground_station_id` 兼容 | **已关闭** | `compute_access` 包装为星地 `AccessParticipant` 后调用 `compute_access_general`。`AccessParams::resolve` 在没有 `access_definition_id` 或显式 `from` / `to` 时，回退到旧字段。报告仍填 `satellite_id` / `ground_station_id` 以便兼容。 |
| 非目标：地形遮挡、CoverageDefinition、改登录、升级 sgp4、引入 nyx-space / CSPICE / Redis、Space-Track 当生产源、HPOP 命名、改已发布计划书 | **已关闭** | 工作区无登录文件改动；临时跳过登录策略仍在。无 Redis / nyx / CSPICE 新依赖。`sgp4` 仍为 0.2.1。对象树覆盖分组仍为占位 0，`ScenarioData` 未增加 `coverage_definitions`。未见地形遮挡逻辑，也未见把初步数值传播器或地影模型称作 HPOP。已发布计划书的 git 状态干净（仅阶段 3 计划书本身仍为未跟踪文件，内容哈希与发布时一致）。 |

第 8 节界面目视条款（创建 / 保存 / 再打开后的交互观感）本次未做桌面核验，且已被上面的代码缺口挡住；故不把「只差目视」当作当前状态。

---

## 观察项（不是本阶段跟进的必须整改清单）

1. **太阳约束枚举名与计划书字面值不同。** 计划书写 `none` / `in_sunlight` / `in_umbra`；实现与文档、前端、测试统一使用 `none` / `sunlight` / `umbra`。约束种类并未被改成地面光照或凌日角，默认 `none` 也不改变旧用例。若要与计划书字面完全对齐，可在后续加别名，不作为本次「改选太阳约束种类」的失败。
2. **地影测试略窄于 §5.8 第 4 条的字面要求。** 有固定几何的余量符号测试，也有长弧段上日照 / 地影窗口划分与中点不重叠；但没有显式断言 `none` 与未加约束的窗口集合一致，也没有验证两类窗口在容差内完全互补。结合默认值与阶段 2 夹具仍通过，主题可以关闭。以后若要收紧，再补这两处即可。
3. **传感器–卫星没有单独自动测试。** 引擎与右栏种类选择已经支持该组合，计划书测试清单第 5 条只强制了传感器–地面站。建议补一个夹具，但不阻塞本项关闭。
4. **混用 SGP4 与初步数值传播器时，`compute_access_general` 把参考系标成 `FRAME_NUMERICAL_EARTH`，而不是阶段 1 约定的 `FRAME_MIXED_EARTH`。** 同文件里覆盖等旧路径仍使用混合标注。这是报告标签，不是窗口算法错误。
5. **CSV 已同时输出 UTC 列与北京时间列，但表头是 `start_beijing` / `end_beijing`，没有像计划书建议的那样在表头或单独列标明 `UTC+08:00` / Asia/Shanghai。** 说明文档第 11.4 节写了该时区，界面表头已标注。属文案缺口。
6. **右栏曲线在启用太阳约束时没有另画地影余量。** 计划书用的是「可再画」，不是必须。
7. **`TimeContext::utc_from_et` 没有单独往返测试**，正反变换经由 `search_scalar` 边沿用例间接覆盖。
8. 说明文档第 11.3 节把模型写成「圆柱本影近似」，同时提到太阳视半径修正；源码用的是赤道半径本影锥（`EARTH_RADII[0] - d * SUN_ANGULAR_TAN`），与计划书允许的圆锥 / 本影半角一致。
9. **改动都还没有提交。** 是否纳入提交仍由产品负责人决定。本次验收没有改任何已发布计划书，也没有 commit。
10. 仓库仍然没有项目级 CI，与计划一致。定位相机偏远、内部 `format_utc` 仍为 RFC3339/Z，按计划不是本阶段失败项。

---

## 关于阶段 4

**现在不能开始。** 阶段 3 是有条件通过，须先按跟进文档补上结果恢复、切换定义时的空态清理，以及曲线横轴，再由 Supervisor 重验（建议同时做工作台目视）。整体计划规定阶段 4 的 CoverageDefinition / FOM 复用本阶段 Access 标量引擎，不得带着这些缺口进入覆盖对象化。

---

## Git 与文件

- HEAD：`1016236019270f64f2e4823b9cdf0326bf7268f1`（`1016236`），与计划书基线一致
- 分支：`main`，跟踪 `origin/main`
- 工作区：13 个已跟踪文件已修改，均未暂存；`doc/KST_主流程加深_阶段3_开发计划书_v1.0.md` 未跟踪。没有新的 commit。
- 阶段 3 计划书文件哈希与发布时一致：SHA256 `B647E3677AB3BFD99222D854A713CF92554488A666AB0B8422C65541E3A3A46D`，42608 字节，时间 2026-12-01 18:24:15（Asia/Shanghai）
- 本验收记录：`KST_主流程加深_阶段3_验收记录.md`（与 `phase3-acceptance-notes.md` 内容一致）
- 因必须项仍有代码缺口，另撰写 `KST_主流程加深_阶段3_验收跟进_v1.0.md`
