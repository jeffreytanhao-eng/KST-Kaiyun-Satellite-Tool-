# KST 阶段 1 二次验收记录

**验收依据**：`D:\project\KST\doc\KST_主流程加深_阶段1_开发计划书_v1.2.md` 第 7 节，以及第 3.9 节地面轨迹必须项。不以 v1.0 / v1.1 计划、不以 TRAE 说明文档为通过证明。  
**被验收说明**：`D:\project\KST\doc\KST_时间与参考系说明.md`（文件时间 2026-12-01 14:37:08 Asia/Shanghai，14997 字节；文档内版本号仍写 v1.1）。  
**上次验收**：`/workspace/kst-docs/phase1-acceptance-notes.md`（有条件通过）。本文件为独立二次记录，未覆盖或修改上次记录，也未修改任何开发计划书。  
**代码状态**：工作区相对 `origin/main` 仍未提交。HEAD 仍为 `8f3bfe3`（2026-12-01 11:06:27 +0800，`feat: 测试阶段跳过登录页自动进入工作台`）。`SituationView.vue` 相对 HEAD 现为 +721 行（上次约 +579）。本验收只读，未改 `D:\project\KST` 下任何文件，未提交、未部署；未读取或摘录 `backend/.env` 中的密钥值。  
**验收时间**：2026-12-01，时区 Asia/Shanghai（UTC+8）。

---

## 总体结论：有条件通过（CONDITIONAL PASS）

相对第一次验收，本轮有实质改进，但不能改为干净通过。地面轨迹三项（2D 地理底图、主图占满中间可用区、覆盖摘要改到地图下方）在 Vue/CSS 中已经明确实现：使用项目既有 `public/tiles/earth` 的 EPSG:4326 / geodetic 1 级 4×2 瓦片（Natural Earth II），与等距圆柱经纬度共用同一坐标系；`.track-view` 纵向铺满中区，摘要在图下且 `flex: none`。极移缺口已关闭：KST 自行从同一份 `finals2000A.all` 解析 `xp/yp` 并施加到 `teme_to_pef`，新增 3 个测试均通过。本地 `cargo test --offline` 现为 15 项全部通过。登录自动进工作台的临时策略未见改动。产品显示名仍为 OSKT。

第一次验收留下的计算与文档问题大多仍在：第 3.3 节要求的独立 TEME→地固对照（Geocalc golden 或 satkit / ERFA 向量复核）仍未做，说明文档改为解释 golden 不在 0.2.2 发布包内，并继续把 satkit/ERFA 推到“后续可选”；SGP4 的 `minutes_since_epoch` 仍用 `chrono` 毫秒差，说明文档仍写“已不再是默认主路径”，甚至写“历元差与 GMST 均由 TimeContext 给出”，与代码不符；SGP4-VER 测试仍走 crate 的 AFSPC API，不经过 `orbit::propagate_teme`，生产路径仍是 `Constants::from_elements`。说明文档虽声称对应计划 3.9、并写“同步地面轨迹视图要求”，正文仍几乎只写时间与参考系，没有工作台 3.7–3.9 的实现说明。Access 窗口与 SpaceTrack 历元仍用 `formatUtcString`（UTC/`Z`），与时间线的北京时间格式不一致。因此阶段 1 仍是有条件通过；后续若需整改，应另写跟进文档，不要改 v1.1 / v1.2 计划书。

---

## 第 7 节必须项对照表（对 v1.2）

| 必须项（v1.2 第 7 节） | 状态 | 证据 | 残留风险 |
|---|---|---|---|
| 存在被 `orbit.rs`、`numerical.rs` 及 Access/覆盖入口共同使用的时间上下文，主路径不再用互不相干的 `chrono` + 简化 GMST 作为默认实现 | 部分通过 | `TimeContext` 仍由 `time::init` / `time::shared` 提供；`orbit.rs` 的 GMST、Access/覆盖/对比元数据，以及 `numerical.rs` 的 ET/换帧，继续走该上下文。`propagate_state` 现额外传入 `context.polar_motion_radians(time)`。 | **SGP4 历元差仍为 chrono**，未见本轮修改：`orbit.rs` `propagate_teme` 约 268–271 行仍是 `(time.naive_utc() - elements.datetime).num_milliseconds() / 60_000.0`，再 `constants.propagate(...)`。`frontend/src/utils/time.ts` 时间戳仍为 2026-12-01 12:29:50，与此无关。 |
| SGP4 路径与 J2000/IAU_EARTH 路径在文档和 API 中已分开，输出坐标带参考系标注 | 通过 | `FRAME_SGP4_EARTH` 已改为 `ITRF/PEF（TEME→GMST82 + 可选极移，基于 UT1）`。报告/CSV/前端仍带 `reference_frame` 与时间元数据；前端 `TimeMetadata` 增加可选字段 `polar_motion_applied`。 | 内部函数名仍大量使用 `ecef`。无覆盖率变化。 |
| TEME→地固系已实现且有自动化对照；代码中不存在作为主路径的 `pxform("TEME", …)` | 部分通过 | `frames::teme_to_pef` 现接受 `polar_motion_rad: Option<(f64, f64)>`，有极移时再乘 `polar_motion_matrix`（SOFA `pom00` 小角度形式）。仍无 `pxform("TEME"`。单元测试 `teme_to_pef_subtracts_earth_rotation`、`polar_motion_tilts_pef_position` 已通过。 | **独立对照仍缺**。`verification::teme_frame_paths_agree_within_frame_bias` 仍是内部 PEF 与 `TEME→J2000→IAU_EARTH` 互比，阈值仍 `< 30 km`。说明文档第 5 节承认 Geocalc 发布包没有所举 golden，并把 satkit/ERFA 写成后续可选，这不能替代计划书 3.3 的必须对照。 |
| `cargo test` 包含：SGP4-VER TEME 对照、二体解析解、J2 量级、有/无 EOP 的时间/GMST 量级或固定历元回归 | 通过（有质量保留） | 见下节。原 12 项仍在，并新增极移 3 项，共 15 项全部通过。 | SGP4-VER 仍不经过 `orbit::propagate_teme`，生产仍非 AFSPC 模式（详见遗留项）。 |
| 无 EOP 时可正常运行，并在说明文档与报告/API 中提示「UTC≈UT1」及误差边界 | 通过 | 无 `KST_EOP_PATH` 时仍为 UTC≈UT1；`note` 现区分「UT1 + 极移」「仅 UT1」「UTC≈UT1」三种。说明文档 1.4–1.5、3.1 已更新。 | 前端徽章依赖传播结果中的 `time_context`，需目视。 |
| 支持从配置或环境变量加载 IERS finals EOP | 通过 | `KST_LSK_PATH` / `KST_EOP_PATH` 仍由 `config.rs` 读取（只确认键名，未读值）。`from_config` 在加载 UT1 的同时尝试 `PolarMotionTable::from_finals2000a`；极移解析失败时告警并以「仅 UT1」继续，不阻止启动。越界不外推。 | 未用完整真实 `finals2000A.all` 做启动加载试验，只跑了文档所述三行片段夹具。 |
| 数值传播器在代码、界面与文档中均不称为 HPOP | 通过 | 抽检未见回退为 HPOP 称呼。 | Phase 2/3 v1.0 计划书的两处用词清理仍在，见下文，不还原。 |
| 已评估 satkit 并记录采用或仅对照的理由 | 通过（对照仍未做） | 说明文档第 6 节评估结论与上次相同：不引入运行时依赖。`Cargo.lock` 仍无 satkit。 | 评估“不采用实现”已写清，但计划仍要求可用 satkit 或 ERFA 做测试对照，目前测试代码仍未做。 |
| 现有传播、Access、覆盖、报告主路径仍可用；结果变化须在说明中解释 | 通过（未做联调） | 入口结构未拆掉。说明文档第 4 节仍解释速度 ω×r 与 DUT1 差异；本轮还说明加载极移后会再旋转。 | 未做端到端联调。 |
| 前端未承担分析用帧转换；无新的轨道专业模块 | 通过 | 2D 底图只是展示已有传播采样，未在浏览器侧重算 GMST/TEME。未引入 GIS 栈或完整二维工作台。 | 无。 |
| 默认主界面为四区工作台；对象可选中，属性与时间线可用 | 通过（待目视） | 四区网格布局仍在 `SituationView.vue`。 | 窄屏与中英文切换需目视。 |
| 现有 Access、覆盖、传播对比、报告等入口可从工作台打开 | 通过（待目视） | 右侧标签结构仍在。 | 需在运行中的工作台点一遍。 |
| 对象树已为 Access/覆盖定义预留空态 | 通过 | `ObjectTree.vue` 预留分组未见撤销。 | 仍只是前端空态。 |
| 空场景可见地球；定位相机距离可用；近景可辨认传感器锥或脚印 | 部分通过（代码有处理，目视未做） | `useCesiumViewer.ts` 的地球底色、影像回退、`flyToLocation` 2500/4000 km、`minimumZoomDistance = 500 km`、传感器轮廓等与上次相同，本轮未再作为重点改动。 | 必须目视。500 km 最小缩放可能限制近看脚印。 |
| 场景列表无无法区分的重复项；任务时间格式与时间线一致；产品显示名已统一 | 部分通过 | 同名追加短 id、`loadList` 按 id 去重仍在。任务列表/协作/组织已用 `formatBeijingDateTime`。前端 `src` 下已搜不到 `toLocaleString`。标题与顶栏仍为 OSKT。 | **Access 窗口与 SpaceTrack 历元仍用 `formatUtcString`**（`SituationView.vue` 约 1262、2040、2045、2437 行）：把 `T` 换成空格并保留 `Z`，与时间线的 `YYYY-MM-DD HH:mm:ss（UTC+08:00）` 不一致。`utils/time.ts` 本轮未改。 |
| 中间主视图可在三维与至少一个结果视图之间切换或分栏 | 通过（待目视） | 仍为 `3d` / `table` / `track` 切换。三维 `v-show` 常驻。 | 需目视切换后 Cesium 尺寸与时间线同步。 |
| **地面轨迹视图具有与轨迹对齐的 2D 地图底图；轨迹图（含底图）占满中间主视图可用区域；覆盖摘要位于地图下方，不再占用右侧** | 通过（代码明确实现，待目视确认观感） | 见下节分项。 | 瓦片加载失败时只剩深色底 + 经纬网；`preserveAspectRatio="xMidYMid meet"` 在非 2:1 窗格中可能上下或左右留边；压暗层透明度 0.42 可能让底图偏暗。均需目视。 |
| Supervisor 可通过本地 `cargo test`、说明文档抽检，以及工作台界面核验完成验收 | 部分通过 | 测试已重跑并通过；说明文档已抽检；工作台仍未目视。 | 计算遗留项与界面目视未关闭前，不能勾完本条。 |

---

## 地面轨迹三项（v1.2 第 3.9 / 第 7 节新增行）

### 1. 2D 地图底图，经纬度与底图对齐 — 代码上通过

`SituationView.vue` 约 880–898、1451–1463 行：在 `viewBox="0 0 360 180"` 的 SVG 中铺 8 张 `<image>` 瓦片，来源为既有 `public/tiles/earth/1/{x}/{tmsY}.jpg`（4×2）。`tilemapresource.xml` 写明：`SRS=EPSG:4326`，`profile=geodetic`，范围 `[-180,-90]–[180,90]`，摘要为 “Natural Earth II (public domain) global equirectangular tiles”。1 级 `units-per-pixel=0.3515625`、瓦片 256 px，正好是经度 4 张、纬度 2 张。代码按 TMS 惯例把 `y=0`（南半球）放到 SVG `y=90`，`y=1`（北半球）放到 `y=0`，并与轨迹的等距圆柱公式（经度 `[-180,180]→x[0,360]`，纬度 `[90,-90]→y[0,180]`）共用同一坐标系。跨 180° 经线的轨迹会拆段（`groundTrackSegments`），避免横穿整图。这是真实的地理栅格底图，不是空白框或装饰性小 SVG。未引入完整 GIS，图上也没有创建/拖动/编辑对象的交互，符合“不是完整二维地图工作台”。

### 2. 轨迹图占满中间可用区域 — 代码上通过，观感待目视

`.track-view` 为 `position: absolute; inset: 0; flex-direction: column`，占据工具条以下的整个中区。`.track-canvas-wrap` 与 `.track-canvas` 均为 `flex: 1; width: 100%; min-height: 0`。覆盖摘要 `.track-coverage` 为 `flex: none`（约 64 px 量级），图例在地图与摘要之间且 `flex: none`，不再把主图挤成左上角小块。窗口变大时，弹性布局会使 SVG 元素随之变大。

保留风险：SVG 使用 `preserveAspectRatio="xMidYMid meet"`，在窗格宽高比不是 2:1 时，地图内容会在已铺满的画布内留出深色边（letterbox），而不是拉伸变形。这比旧的左上角缩略图好，但是否被视作“占满”，需目视确认。瓦片 `<image>` 使用 `preserveAspectRatio="none"` 填满各自 90×90 的 viewBox 格子，与等距圆柱一致。

### 3. 覆盖摘要在地图正下方、横向占满中区 — 代码上通过

右侧 `.track-side` 已去掉。摘要块 `.track-coverage` 位于 `track-canvas-wrap` 之后，横向使用中区宽度；有结果时显示覆盖率/点数/最长可见，无结果时用短空态（`noCoverageResult` + `coverageEmptyHint`），`min-height: 64px`，`flex: none`，按代码不会把地图压成一条细缝。需目视确认空态在窄/高窗口下仍如此。

---

## 第一次验收遗留项：关闭或仍开放

| 上次遗留 | 本次状态 | 说明 |
|---|---|---|
| 1. 独立 TEME→地固对照（Geocalc golden 或 satkit/ERFA），不能只做内部 30 km 互比 | **仍开放** | 未新增独立对照测试。说明文档第 5 节解释 `stkcraft-geocalc 0.2.2` 发布包没有 `earth_orientation.csv` / `sgp4_teme.csv`，帧回归仍只用 SGP4-VER TEME 向量（且不经 KST 入口）和内部 `J2000→IAU_EARTH` 交叉链路，并把 satkit/ERFA 留作后续可选。理由可记录，但不能把第 3.3 节必须项勾掉，除非产品负责人在单独跟进文档中书面接受降级。 |
| 2. SGP4 主路径与验证对齐：`minutes_since_epoch` 仍用 chrono；SGP4-VER 走 AFSPC、不经 `propagate_teme`；生产 `from_elements` 与 AFSPC 不一致；文档称 chrono 已退出主路径 | **仍开放** | `orbit.rs` `propagate_teme` / `prepare()` 与 `verification::sgp4_ver_matches_teme_vectors` 均未见对准。说明文档 1.1 仍写“旧的 chrono Unix 毫秒历元差……已不再是默认主路径”，第 4 节更写“历元差与 GMST 均由 TimeContext 给出”，与代码直接矛盾。第 3.2 节仍写“`sgp4 0.2.x` 采用 AFSPC 兼容模式”，但生产是 `Constants::from_elements` + `propagate`。 |
| 3. 说明文档须覆盖工作台 3.7–3.9，不能只写时间与参考系 | **仍开放** | 文档现声称对应计划 v1.2 的 3.1–3.6、**3.9**，变更说明有“同步地面轨迹视图要求”，但正文仍无四区工作台、结果切换、底图/尺寸/摘要位置、体验修复、产品名 OSKT、时间格式的实现说明。适用代码列表甚至没写前端文件。 |
| 4. Access 窗口 / SpaceTrack 历元仍用 `formatUtcString`，与时间线北京时间不一致 | **仍开放** | 上述调用点仍在；任务列表的美式 `toLocaleString` 上次已改，本次确认前端 `src` 下已无 `toLocaleString`。 |
| 5. 极移未应用（若已在文档写明可接受） | **已关闭** | 已实现 `time::PolarMotionTable`（Bulletin A 的 xp 第 19–27 列、yp 第 28–36 列，0 基、角秒，按 UTC MJD 线性插值，越界不外推）。`orbit::propagate_state` 将其传入 `teme_to_pef`。元数据增加 `polar_motion_applied`。相关 3 个测试已通过。未配置 EOP 时仍不应用极移，文档有三种状态说明。 |
| 6. Phase 2 / Phase 3 v1.0 计划书用词修改 | **仍在，仅记录，不还原** | `doc/KST_Phase2_开发计划书_v1.0.md`、`doc/KST_Phase3_开发计划书_v1.0.md` 仍是各 2 行“HPOP 风格”改为“初步数值积分、不等同 HPOP”。是否纳入提交由产品负责人决定。按本次要求，不在原计划上再改。 |
| 7. 登录自动进工作台必须保持不变 | **仍保持不变** | `git status` 未见 `frontend/src/router`、`frontend/src/stores/auth.ts` 改动。`SituationView.vue` 约 1289 行仍有「测试阶段跳过登录页，退出登录入口暂时隐藏」。HEAD 仍是该临时策略的提交。 |

---

## 测试结果

**命令**：办公电脑 `LAPTOP-F2L2DTF0`，目录 `D:\project\KST\backend`，工具链 `stable-x86_64-pc-windows-gnu`。执行：

```text
cargo test --offline
```

**时间**（Asia/Shanghai）：开始 2026-12-01 15:39:27，结束 15:40:15，约 48.7 s。其中编译 44.31 s，测试 0.08 s。  
**退出码**：0。PowerShell 将 cargo 写到 stderr 的进度与 warning 显示为 `NativeCommandError`，不是测试失败。

**结果**：`running 15 tests`，**15 passed；0 failed；0 ignored；0 measured；0 filtered out**。

| 测试 | 结果 | 备注 |
|---|---|---|
| `frames::tests::gmst_at_j2000_noon_matches_reference` | ok | 原有 |
| `frames::tests::polar_motion_tilts_pef_position` | ok | **新增** |
| `time::tests::finals_polar_motion_columns_are_parsed_and_interpolated` | ok | **新增**；文档称用 finals 片段（含 `73 110` 行）校验列解析 |
| `frames::tests::teme_to_pef_subtracts_earth_rotation` | ok | 现以 `polar_motion_rad = None` 调用 |
| `frames::tests::teme_rotation_is_orthonormal` | ok | 原有 |
| `verification::j2_acceleration_has_expected_magnitude` | ok | 原有 |
| `time::tests::polar_motion_table_feeds_metadata` | ok | **新增** |
| `space::tests::two_body_energy_and_apsides_are_consistent` | ok | 原有 |
| `space::tests::period_matches_analytic_two_body` | ok | 原有 |
| `time::tests::gmst_fixed_epoch_matches_iau82_regression` | ok | 原有 |
| `verification::teme_frame_paths_agree_within_frame_bias` | ok | 仍为内部互比，阈值 30 km |
| `space::tests::j2000_to_iau_earth_is_sane` | ok | 原有 |
| `time::tests::eop_shifts_ut1_and_gmst` | ok | 该夹具仅注入 UT1，断言 `polar_motion_applied = false` |
| `verification::numerical_seed_is_consistent_with_sgp4` | ok | 原有 |
| `verification::sgp4_ver_matches_teme_vectors` | ok | 仍走 AFSPC API，不经 `propagate_teme` |

编译告警 2 条仍在既有 `backend/src/policy.rs`，与本阶段无直接关系。未跑前端测试，未用完整 IERS 文件做启动试验。测试离线，未访问外网。

依赖版本抽检与上次相同：`stkcraft-time 0.2.1`，`stkcraft-geocalc 0.2.2`，`sgp4 0.2.1`，无 satkit，无 sgp4 2.x。

---

## TRAE 说明文档与代码对照

文档已从 12105 字节增至 14997 字节，主要补了极移实现、三种退化/加载状态、极移测试表，以及“Geocalc golden 不在发布包内”的说明。极移部分与 `time.rs` / `frames.rs` / `orbit::propagate_state` 基本相符，对应测试也已通过。

**仍不准确或过满**：

1. 「旧的 chrono Unix 毫秒历元差……已不再是默认主路径」（1.1 节）以及「历元差与 GMST 均由 TimeContext 给出」（第 4 节）——历元差仍是 chrono 毫秒，这两句不成立。
2. 「`sgp4 0.2.x` 采用 AFSPC 兼容模式」——测试如此，生产 `prepare()` 并非 AFSPC 模式。
3. 把 SGP4-VER 写成对 KST 传播路径的对照——实现仍只比对 crate 夹具与 crate AFSPC API。
4. 文档版本写“v1.1”、变更栏写“关闭 v1.1 验收中遗留的极移缺口……并同步地面轨迹视图要求”，但正文没有地面轨迹/工作台章节，容易被当成 UI 已在文档中验收。
5. 将 satkit/ERFA 对照表述为“后续可选”，与计划书 3.3 / 第 5 节的必须评估并宜做对照不完全同义。

**仍缺失**：四区工作台、分析入口迁入、对象树空态、空场景/定位/传感器、重复场景名、时间格式（含仍用 `formatUtcString` 的位置）、产品名 OSKT、地面轨迹底图/尺寸/摘要位置。这些应写入说明文档或单独的实现说明，而不是去改计划书。

---

## 若需再改：给 TRAE 的跟进项（请另写跟进文档，不要改 v1.1 / v1.2 计划书）

1. **独立 TEME→地固对照**：在测试中加入 Geocalc 源码仓可合法使用的 golden，或 satkit / ERFA 向量复核。若产品负责人接受“本阶段不做独立帧对照、仅保留内部交叉链路”，在单独跟进文档中书面确认，不要改原计划书。
2. **对齐 SGP4 主路径与验证**：`minutes_since_epoch` 改由时间上下文给出，或改正说明文档并写清 chrono UTC 差的适用边界；SGP4-VER 应经过 `orbit::propagate_teme`（或同等入口）；生产与验证是否使用 AFSPC 模式必须一致，并改掉说明文档中不成立的句子。
3. **补全说明文档的工作台与 3.9 内容**（四区布局、结果切换、底图来源与投影、摘要位置、体验修复、OSKT、时间格式残留），或另写一篇界面实现说明。
4. **统一时间显示**：Access 窗口、SpaceTrack 历元与时间线使用同一套 `formatBeijingDateTime`，或明确标注 UTC 并统一样式。
5. **目视工作台**，尤其是地面轨迹底图是否加载、是否与轨迹对齐、是否仍有大块留白、空态摘要是否过厚、以及上次已列的空场景/定位/传感器/日期/分析入口。
6. **提交范围**：全部改动仍未提交。Phase 2/3 v1.0 计划书的术语修改是否纳入，由产品负责人在跟进说明里决定，不要再直接改那些历史计划的其它内容。

登录自动进工作台的临时调试策略应继续保持不变。

---

## 仍需目视的界面检查

本验收不能驱动浏览器，以下只能根据代码判断“有实现”，不能声称屏幕观感已完全达到要求：

1. 切换到地面轨迹后，Natural Earth 底图是否实际出现（8 张 1 级 jpg 是否 404）；压暗后大陆/海岸线是否仍可辨。
2. 轨迹、播放头标记是否与海岸线/经纬网对齐（抽查如经度 0、纬度 0，以及跨 180° 的轨迹是否正确断开）。
3. 中区放大、缩窄时，地图是否明显变大，是否不再是左上角小图；`meet` 带来的上下或左右深色边是否可接受。
4. 覆盖摘要是否在地图正下方、横向铺满；无覆盖结果时的短空态是否没有把地图压成细缝。
5. 图上不能编辑对象（代码上没有，目视确认没有误加交互）。
6. 空场景地球、三亚等地定位距离、传感器近景、同名场景下拉、任务列表与时间线日期、顶栏 OSKT、中英文布局。
7. Access / 覆盖 / 传播对比 / 报告在新布局中仍能跑通；无 EOP 提示是否出现。
8. 启动后是否仍自动进入工作台，且无退出登录入口。

---

## 附录：抽检范围与未做事项

- 已再核 git 状态与 diff 统计：`SituationView.vue` +721；新增/更新的后端文件时间包括 `orbit.rs` 14:18:54、`verification.rs` 14:18:57、`time.rs` 14:40:55、说明文档 14:37:08、`SituationView.vue` 14:40:35（Asia/Shanghai）。未跟踪文件集合与上次相同（无新的前端资源文件；底图复用已有 `frontend/public/tiles/earth`）。
- 已读 v1.2 第 3.9、第 7 节，以及更新后的说明文档全文。
- 已重点核 `SituationView.vue` 地面轨迹模板与 CSS、`baseMapTiles`、`tilemapresource.xml`、`orbit::propagate_teme` / `propagate_state`、`verification.rs`、`time.rs` 极移表、`frames.rs`、`utils/time.ts`。
- 未改项目文件，未提交，未部署，未读取密钥值，未覆盖上次验收记录，未修改任何开发计划书。
- 未做前端构建或 E2E，未在浏览器中打开工作台，未用完整 IERS 文件做启动加载试验。
