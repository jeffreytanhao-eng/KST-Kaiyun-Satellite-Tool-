# KST 主流程加深 阶段 3 开发计划书（严格实施版）

**版本**: v1.0  
**日期**: 2026-12-01  
**文档类型**: 供 TRAE 直接实施的阶段详细计划书  
**产品名**: OSKT（仓库与项目目录名仍为 KST，本阶段不重开全量重命名）  
**称呼**: 对产品负责人称 Jeffrey，不称郝老师  
**依据**: `doc/KST_主流程加深与专业工作台_整体开发计划_v1.2.md` §4.3（通用 Access 与可保存定义）  
**前置条件**: 阶段 1（含 2026-12-01 目视验收）与阶段 2（内核测试门）均已 **PASS**  
**基线仓库**: `D:\project\KST`（GitHub：`https://github.com/jeffreytanhao-eng/KST-Kaiyun-Satellite-Tool-`）  
**强制原则**：
- 必须项未完成，不得宣称阶段 3 完成，也不得自行缩减范围后声称通过。
- 所有 Access 窗口、约束与曲线采样必须在 Rust 后端完成，前端只负责展示与交互。
- 不得推倒阶段 1 四区工作台，不得重开阶段 2 已关闭的 Access 边界加细 / 椭球遮挡 / 传感器 FOV / Walker / FSL 测试门；上述测试以及阶段 1 对照必须继续通过同一条 `cargo test --offline` 门。
- 本文件不得与整体计划 v1.2 的必须项、禁止事项冲突。如需调整必须项，须先提交变更说明并经 Supervisor 确认。

---

## 1. 阶段 3 在整体计划中的位置与总体目标

本周期开发顺序已由整体计划 v1.2 锁定：阶段 1 交付统一时间 / 参考系与四区工作台骨架，阶段 2 守住现有内核测试门，**阶段 3 把 Access 从「卫星–地面站的一次性任务」提升为可保存的对象间分析，并接入已有对象浏览器**。阶段 4 的 CoverageDefinition / FOM 复用本阶段 Access 标量引擎，故本阶段不得开始覆盖对象化。

阶段 3 结束后，用户应当能够：

- 在场景中创建、保存、再次打开至少一组星地 Access 与一组星星 Access（参与者、约束、时间窗一并持久化）。
- 将传感器作为参与者（继续基于现有 `SensorObject`），而不是仅仅把它当作星地计算上的可选附加约束。
- 在既有仰角、方位、椭球遮挡、视场之上，使用距离约束和本文件指定的一种太阳约束；计算全在 Rust 中完成。
- 窗口边界由 `stkcraft-geocalc 0.2.2` 公开的 `search_scalar` / `search_scalar_with_decreasing` / `search_scalar_constraint` 搜索得到，而不是只用固定步长粗采样代替边界搜索。
- 在阶段 1 工作台中，从对象树选中该 Access 定义，并在时间线、结果表、简单曲线、三维高亮中看到与同一次后端结果一致的窗口；可导出 CSV。

阶段 2 验收记录曾写明「当时不能开始阶段 3」，原因是阶段 1 目视尚未关闭。该条件已于 2026-12-01 目视验收关闭。本计划书是阶段 3 的实施依据，不是对历史验收记录的修改。

---

## 2. 目标与非目标

### 2.1 必须（P0）

| 优先级 | 项 | 说明 |
|--------|----|------|
| **P0** | 可保存 Access 定义 | 扩展 `ScenarioData`，随场景 JSONB 持久化；支持创建、编辑、删除、保存后再打开 |
| **P0** | 卫星–卫星 Access | 两个不同卫星对象之间的窗口，地球椭球遮挡仍生效 |
| **P0** | 传感器作为参与者 | 至少支持传感器–地面站、传感器–卫星；视场约束随参与者自动生效 |
| **P0** | 距离约束 | 可选最小 / 最大斜距（km），在 Rust 中参与窗口判定 |
| **P0** | 一种太阳约束 | 本阶段选定「参与卫星的地影（本影）/ 日照」，见 §5.3；不做半影、不做第二种太阳约束 |
| **P0** | `search_scalar*` 窗口搜索 | 生产路径必须走 Geocalc 通用标量搜索 API；回调使用 KST 传播器与阶段 1 统一帧 |
| **P0** | 结果多视图一致 | 对象树、时间线、结果表、简单曲线、三维高亮、CSV 均展示同一次后端结果 |
| **P0** | 既有测试门 | 阶段 1+2 的 `cargo test --offline` 继续全部通过 |

既有仰角、方位、椭球遮挡、传感器视场不是本阶段新发明的约束，但必须继续作用于适用的参与方组合，并与新约束一起进入同一搜索引擎。

### 2.2 明确非目标（本阶段不做）

- **地形遮挡 / 地形掩蔽**（整体计划 §4.3 已禁止本阶段做）。
- **前端单独过滤或重算约束**（不得在 JavaScript 中再算一遍窗口当作真值）。
- **等待 Geocalc 出现现成的 Access 对象模型**；也不得为切换 `Fov` / `find_target_in_fov` 而强行先做完整 SPK/IK 适配。
- **CoverageDefinition、FigureOfMerit、阶段 4 覆盖对象化**。
- **重开或改写阶段 2 已通过的内核测试主题**（可以增加新测试；不得借机重写椭球遮挡、视场或 FSL 算法）。
- **重做四区工作台布局**；不得另起一套 Access 专用界面。
- **修改登录临时策略**（含自动进入工作台 / `ensureSession` / `/login` 重定向到 `/situation`）。
- **升级 `sgp4` 到 2.x；引入 nyx-space；将 CSPICE 链入产品或测试；把 Space-Track 作为生产或测试数据源（若无 ToS 评审）**。
- **在产品中使用 HPOP 命名**；不得把初步数值传播器或本阶段太阳模型宣传为 HPOP / STK Lighting。
- **抄袭 STK 皮肤、窗口术语堆砌，或逐字复制 STK Help**。
- **全量产品重命名**；品牌继续为 OSKT。
- **把定位相机偏远（目视验收已知观察）列为必须修复项**。
- **把 `compute_access` 内部 `format_utc`（RFC3339 / Z）扩成必须改写的生产项**。API JSON 可继续使用 RFC3339/Z 作为机器时间戳；界面继续用 `formatBeijingDateTime`。CSV 见 §5.5。
- **引入 Redis**。异步任务继续使用现有 `tokio::spawn` + `spawn_blocking` + PostgreSQL `computation_jobs` 缓存。开发用 `deploy/docker-compose.yml` 中虽有 redis 服务，后端源码当前未使用 Redis，本阶段不得接上。
- **覆盖、宣布替代或修改** 历史文件 `doc/KST_Phase3_开发计划书_v1.0.md`（那是 2026-11-25 的数值传播 / 姿态 / 链路阶段文档，与本周期阶段 3 不是同一份文件）。也不得修改任何已发布的整体计划或阶段 1 / 阶段 2 计划书、验收记录。

---

## 3. 基线（2026-12-01 实测，勿假设仍为 `8f3bfe3`）

本节数字与状态均在办公电脑仓库、GitHub API 与线上站点实测，不是沿用阶段 2 计划书撰写时的旧 HEAD。

### 3.1 仓库与远程

| 项 | 实测结果 |
|----|----------|
| 本地路径 | `D:\project\KST`，分支 `main` |
| **HEAD** | `1016236019270f64f2e4823b9cdf0326bf7268f1`（短哈希 `1016236`） |
| 说明 | `feat: 阶段1时间参考系深化与阶段2内核测试门` |
| 作者 / 提交者 | `jeffreytanhao-eng <jeffreytanhao@hotmail.com>` |
| 提交时间 | **2026-12-01 17:47:42（Asia/Shanghai，UTC+8）**（git `AuthorDate`/`CommitDate` 为 `2026-12-01 17:47:42 +0800`，GitHub API 为 `2026-12-01T09:47:42Z`） |
| 工作区 | `git status`：`nothing to commit, working tree clean`；无未推送、无未拉取 |
| 与 origin | `main` 已与 `origin/main` 同步；远程同一 SHA |
| 远程 | `https://github.com/jeffreytanhao-eng/KST-Kaiyun-Satellite-Tool-.git` |
| 项目 CI | 本地无 `.github` 目录；GitHub `actions_list` 返回 `total_count: 0`；`get_file_contents` 对 `.github` 报不存在。**验收仍以本地 `cargo test --offline` 为准，不得撰造 CI。** |
| 父提交 | `8f3bfe3`（`feat: 测试阶段跳过登录页自动进入工作台`）已包含在当前历史上，不再是 HEAD |

该提交同时纳入了阶段 1 时间 / 参考系与工作台、阶段 2 内核测试门，以及相应 `doc` 说明（含目视验收记录与阶段 2 验收记录）。此前计划书中「HEAD 仍为 `8f3bfe3`、存在未提交改动」的陈述已经过时，实施时必须以本表为准。

### 3.2 线上部署抽查（http://39.106.193.166/）

本次抽查未尝试登录，也未改任何鉴权策略。

| 项 | 实测结果 |
|----|----------|
| 首页 | HTTP 200，`nginx/1.27.5`，标题 **「OSKT · 空间任务分析与仿真平台」** |
| 静态资源 `Last-Modified` | `Tue, 01 Dec 2026 10:07:29 GMT`，即 **2026-12-01 18:07:29（Asia/Shanghai）**，晚于上述提交时间，与「推送后部署」时间线相符 |
| 前端包 | `/assets/index-Bk4niMeG.js`（约 1 118 577 字节）；工作台文案含「覆盖摘要」「地面轨迹」「时刻（北京时间）」「UTC+08:00」；路由为 `/login` **重定向到** `/situation`，并调用 `ensureSession`（与本地跳过登录的临时策略一致） |
| 与本地 `frontend/dist` | 办公电脑上的 `frontend/dist/index.html` 引用的是 `index-Cln5Lekt.js` / `index-B68Cq0O9.css`，与线上哈希不同。这只说明本地 dist 不是这次生产镜像的构建产物（Docker 会重新构建前端），**不能**据此判断线上未更新 |
| 后端健康检查 | `GET /api/v1/health` → HTTP 200，`{"service":"kst-server","status":"ok","version":"0.1.0"}` |
| 鉴权抽查 | `GET /api/v1/auth/me`、`GET /api/v1/jobs`、`GET /api/v1/scenarios` 在无令牌时返回 HTTP 401，`{"error":{"code":"unauthorized","message":"缺少认证信息"}}`。前端虽自动进入工作台，后端 API 仍要 JWT；本阶段不得改这一分工 |

**结论**：本地与 GitHub 已干净对齐到 `1016236`。线上前端资源的时间戳与工作台 / OSKT / 跳过登录线索，与这次推送后的部署相符；后端服务存活。健康检查的 `version` 仍为 `0.1.0`，**不能单独用该字段密码学级别地证明后端二进制精确等于 `1016236`**。实施与验收以仓库 HEAD `1016236` 为代码基线；若现场发现线上后端行为与该提交明显不一致，如实记录，不得停下本阶段开发，也不得悄悄改登录策略去「验证」线上。

### 3.3 阶段前提

- 阶段 1：时间 / 参考系对照、四区工作台、地面轨迹底图与北京时间显示已通过（含 2026-12-01 目视，记录在 `doc/KST_主流程加深_阶段1_目视验收记录.md`）。
- 阶段 2：Supervisor 独立重跑 `cargo test --offline` 为 40 项通过、0 失败，记录在 `doc/KST_主流程加深_阶段2_验收记录.md`。本阶段开始前与结束后，同一命令必须仍为退出码 0。

---

## 4. 现状盘点（以 `1016236` 源码为准）

### 4.1 能计算，但不能作为场景对象保存

当前 Access 是一次性异步任务，不是场景里的一等对象。

- `backend/src/scenario.rs` 中 `ScenarioData` 只有 `satellites`、`ground_stations`、`sensors`、`constellations`，**没有** Access 定义列表。场景整体以 PostgreSQL `scenarios.data` JSONB 存储（`backend/migrations/0002_phase1.sql`）。
- 前端 `frontend/src/api/scenarios.ts` 的 `ScenarioData` 同样只有上述四类。`frontend/src/stores/scenario.ts` 在创建 / 更新场景时提交完整 `data`。若本阶段只改后端、不扩展前端类型并在每次保存时带上新字段，定义会被写回时丢掉。这是必须同时改两端的原因。
- 计算入口：`POST /api/v1/jobs`，`kind: "access"`（`backend/src/routes/jobs.rs`，`frontend/src/stores/scenario.ts` 的 `runAccess`）。任务走 `tokio::spawn` → `spawn_blocking` → `orbit::compute_access`，结果进 `computation_jobs`；缓存键由 kind + params + 场景 data 哈希得到（`compute_cache_key`），保留期由 `KST_JOB_CACHE_HOURS` 控制。关闭或刷新页面后，定义本身不会出现在对象树里，只能在历史任务里翻到一次计算结果。

### 4.2 参与方与报告结构仍是「一颗卫星 + 一座地面站」

`orbit::compute_access` 签名（`backend/src/orbit.rs`）固定为：

```text
compute_access(data, satellite_id, ground_station_id, start, end, step_seconds, options)
```

`AccessParams` / `AccessReport` / 前端 `AccessReport` 同样硬编码 `satellite_id` + `ground_station_id`。不存在卫星–卫星路径。

传感器目前**不是参与者**，只是可选约束：`AccessOptions.sensor_id` 必须绑定到该卫星且已启用；`sensor::sees` 判定地面站是否落入视场。`AccessContext` 只持有一个地面站位置与一套站心基。对象树里的传感器分组与 Access 页签里的「可选传感器」下拉，都还是这个模型。

### 4.3 已有约束，没有距离与太阳约束

`AccessOptions` 仅有 `min_elevation_deg`、`azimuth_min_deg` / `azimuth_max_deg`、`sensor_id`。`evaluate` 顺序为：仰角 → `earth_occluded`（椭球解析求交，常数 `EARTH_RADII`）→ 方位（可跨 0°）→ 传感器视场。约束标签常量为 `min_elevation`、`azimuth_range`、`earth_occlusion`、`sensor_fov`。

斜距已在 `look_angles_with_basis` 中算出来，但被丢弃（`let (elevation, azimuth, _) = ...`），没有最小 / 最大距离约束。

太阳方向已有低精度实现 `attitude::sun_direction_ecef`（约 0.01°，供对日姿态与三维显示；文档写明高精度星历可后续接入，本阶段不得借此链入 CSPICE）。**没有**地影 / 日照 Access 约束，也没有站日角或凌日角约束。

### 4.4 窗口边界仍是「固定步长采样 + 本地二分」，尚未使用 `search_scalar`

`compute_access` 按 `step_seconds` 采样，状态翻转时调用私有 `refine_boundary`（28 次二分）。阶段 2 测试（`access_edges_are_consistent_between_coarse_and_fine_steps` 等，边沿容差 0.05 s）覆盖的就是这条路径。

仓库内对 `search_scalar` 的引用数为 **0**。`stkcraft-geocalc = "0.2.2"` 已在 `backend/Cargo.toml` 中，公开 API（本地 crate 源 `stkcraft-geocalc-0.2.2/src/search/finder.rs`）包括：

```text
search_scalar(evaluate, windows, condition, reference, options) -> Result<Vec<Interval>, GeoError>
search_scalar_with_uddc(...)
search_scalar_with_decreasing(...)
search_scalar_constraint(evaluate, windows, constraint, options)
```

- `Interval` / 回调自变量的文档单位是 **TDB 秒，J2000 起算**。
- `Condition` 含 `GreaterThan` / `LessThan` / `Equal` 及若干极值条件。
- `FinderOptions { step, tolerance, adjustment }`；`search_scalar_constraint` 还支持线性 `Range { lower, upper }`。
- `find_distance`、`find_target_in_fov` 等专用入口依赖 SPK 体 ID，**本阶段禁止为了调用它们而先做完整 SPK/IK 适配**。只使用通用 `search_scalar*`，回调里自己算标量。

阶段 1 已提供换时接口：`TimeContext::et(&self, time: DateTime<Utc>) -> Result<f64, String>`（`backend/src/time.rs`，UTC → ET/TDB 秒，J2000 起算）。

### 4.5 工作台已有槽位，结果展示不完整

阶段 1 四区壳已交付，Access 入口已迁到右栏「Access」页签，不必再做一个侧栏。

- 对象树（`frontend/src/components/ObjectTree.vue` 约 158–163 行）预留了「Access 定义」分组，但写死 `· 0` 和空态 `noAccessDefinitions`。覆盖定义分组同样空着，**本阶段不要去填覆盖定义**。
- 右栏可计算星地 Access，表格用 `formatBeijingDateTime` 显示窗口起止，列头为「开始（UTC+08:00）」等；可调用 `GET /api/v1/jobs/{id}/csv` 导出。
- 三维（`frontend/src/composables/useCesiumViewer.ts`）已有 `highlightAccess`：窗口内轨道弧段着色，播放头落在窗口内时画卫星–地面站连线。实现绑定 `satellite_id` + `ground_station_id`，星星 Access 必须一般化，而不是另做一套渲染器。
- 底栏时间线（`SituationView.vue` 的 `timeline-bar`）目前只有传播回放时钟与滑块，**没有**把 Access 窗口画成可点选的区间。
- `frontend/package.json` 没有图表库。没有任何 Access 标量曲线。曲线数据必须由后端随报告提供，前端只绘图。

### 4.6 时间显示约定（沿用，不重开争论）

`doc/KST_时间与参考系说明.md` §6.7 写明：后端接口里的时间字段仍可以是带 `Z` 的 RFC3339；界面（播放时钟、结果表、Access 窗口、Space-Track 历元）统一为北京时间。目视验收确认界面已使用 `formatBeijingDateTime`（`YYYY-MM-DD HH:mm:ss`，产品时区 `Asia/Shanghai`），并标注 UTC+08:00 / 北京时间。

`orbit.rs` 的 `format_utc` 仍输出 RFC3339/Z，阶段 2 将其列为范围外观察项。本阶段：**不要无故把该内部格式化函数扩成必改项**。JSON 字段可继续用 RFC3339/Z；前端继续用 `formatBeijingDateTime`。CSV 作为给人看的导出，须在保留 UTC 列的同时增加北京时间列，见 §5.5。

---

## 5. 详细功能要求（必须严格执行）

### 5.1 可保存的 Access 对象模型与场景持久化

**决断**：定义落在场景 JSONB 里，不新建 Access 专用表，也不引入 Redis。计算仍走现有 `computation_jobs`。

在 `backend/src/scenario.rs` 的 `ScenarioData` 增加：

```rust
#[serde(default)]
pub access_definitions: Vec<AccessDefinition>,
```

建议字段（名称可在不改变语义的前提下微调，但必须可 serde 往返，旧场景缺省为 `[]`）：

| 字段 | 说明 |
|------|------|
| `id` / `name` / `enabled` / 可选 `color` | 与现有场景对象一致；`id` 在场景内唯一 |
| `from` / `to` | 参与者：`{ kind: "satellite" \| "ground_station" \| "sensor", id: string }`，且 `from.id != to.id` |
| `start` / `end` | 分析时间窗（UTC RFC3339）。定义保存的是窗口本身，不把「现在起 12 小时」这种相对时间悄悄写死后再无法复现 |
| `step_seconds` | 粗搜索步长，并作为曲线采样步长；**不是**窗口边沿的最终精度来源 |
| `min_elevation_deg` 等既有约束 | 仰角、方位上下限、是否启用椭球遮挡（星地默认启用；星星默认启用 LOS 椭球遮挡） |
| `min_range_km` / `max_range_km` | 可选距离约束 |
| `lighting` | `none`（默认）/ `in_sunlight` / `in_umbra`，见 §5.3 |
| `last_job_id`（可选） | 最近一次成功任务 id，便于再次打开时拉取历史结果；结果本体仍在 `computation_jobs`，避免把大报告复制进场景 JSON |

前端必须同步扩展 `frontend/src/api/scenarios.ts` 的 `ScenarioData`、`emptyScenarioData()` 以及所有构造 / 更新 `data` 的路径，保证保存场景时 **不会丢弃** `access_definitions`。校验：数量上限建议不超过 100（与地面站同量级）；参与者必须指向本场景已有对象；传感器参与者须已绑定宿主卫星。

持久化路径复用现有场景 API（`PUT /api/v1/scenarios/{id}` 等），不另开一套 Access CRUD 资源也可以，只要对象树的新建 / 编辑 / 删除最终都写回场景。若为了权限或校验清晰而增加嵌套路由，不得绕过现有场景写权限与组织配额。

再次打开场景时：对象树列出定义；选中后右栏加载参与者与约束；若 `last_job_id` 仍有效且任务成功，则恢复该结果到表 / 曲线 / 时间线 / 三维，并允许「再次计算」。

### 5.2 参与方组合

必须支持：

1. **卫星–地面站**（以及地面站–卫星，语义相同，报告里参与者顺序与定义一致）。
2. **卫星–卫星**（两个不同的 `SatelliteObject`，传播器可分别为 SGP4 或初步数值传播器；混用时报告继续使用阶段 1 的 `FRAME_MIXED_EARTH` 标注约定）。
3. **传感器作为参与者**：至少 **传感器–地面站**、**传感器–卫星**。传感器继续使用现有 `SensorObject`（圆锥 / 矩形视场、指向模式、`max_range_km`、宿主 `satellite_id`）。以传感器为参与者时，视场判定自动生效（该传感器必须「看见」对方），不再只出现在「给卫星再勾一个可选传感器」的旧 UI 里。

本阶段不新增独立的「地面目标」对象类型，地面侧继续用地面站。传感器–传感器不是必须项，做了须有测试，做不了不得阻塞星地 / 星星 / 传感器–地面站 / 传感器–卫星的验收。

旧 API 兼容：`AccessParams` 继续接受现有 `satellite_id` + `ground_station_id`（视为 `from=satellite`、`to=ground_station`），避免已有任务面板、报告里的 Access 调用立即失败。新调用优先使用 `from` / `to`。`AccessReport` 须一般化参与者字段（例如 `from_id` / `from_name` / `from_kind` 与对应的 `to_*`）；旧的 `satellite_*` / `ground_station_*` 可在星地情况下继续填充，以便旧前端字段暂时仍能读到，但新 UI 不得再假设对方一定是地面站。

约束适用性：

| 约束 | 星地 | 星星 | 传感器参与 |
|------|------|------|------------|
| 最小仰角、方位 | 对地面站一侧生效 | 不适用，不得因缺仰角而报错 | 对方或己方为地面站时，对地面站一侧生效 |
| 地球椭球遮挡 | 默认启用 | 默认启用（视线与地球椭球求交） | 默认启用 |
| 传感器视场 | 仅当参与者是传感器，或旧字段仍提供了 `sensor_id` | 仅当某一侧是传感器 | 作为参与者时必须启用 |
| 距离 | 适用 | 适用 | 适用；与传感器自带 `max_range_km` 同时存在时，有效上限取更严者 |
| 地影 / 日照 | 对卫星（及传感器宿主卫星）生效，地面站不评地影 | 两侧卫星都须满足所选条件 | 对宿主卫星生效 |

星星报告不要继续强行输出无意义的「最大仰角」作为唯一品质量。星地可保留 `max_elevation_deg`；星星应至少给出窗口内最小 / 最大斜距（由后端计算）。

### 5.3 约束：距离 + 一种太阳约束

#### 距离

在 `AccessOptions` / 定义 / 任务参数中增加可选 `min_range_km`、`max_range_km`（千米，须为有限正数；只填一端表示单边约束；下限不得大于上限）。标量为参与者之间的地固系斜距。窗口内须满足该区间。约束标签建议：`range`。

#### 太阳约束：参与卫星的地影（本影）/ 日照

**决断（必须按此实现，不要改成另一种太阳约束）**：本阶段只做 **参与卫星是否处于地球本影（umbra）**，配置为：

- `lighting: "none"`：不加太阳约束（默认，保证旧用例与阶段 2 夹具行为不变）。
- `lighting: "in_sunlight"`：参与卫星不在本影（日照，含半影；本阶段不单独建模半影）。
- `lighting: "in_umbra"`：参与卫星位于本影。

验收时必须能打开 `in_sunlight` 或 `in_umbra` 并看到窗口因此变少或边沿移动，而不是只有字段没有效果。

**为何选地影而不是地面光照或凌日角**：

1. 整体计划 §4.3 的举例是「地影或站日/星日几何」。本阶段必须同时交付星地与星星，**地面目标光照对星星不适用**；凌日角 / 太阳排斥角更贴近光学传感器指向，但视场已是既有约束，若把唯一太阳约束做成仅对传感器有效，无传感器的星地 / 星星将无法验收。
2. 地影可对所有卫星类参与方（卫星或传感器宿主）统一定义，星星则要求两侧都满足所选条件。
3. 现成的 `attitude::sun_direction_ecef` 可复用，不必引入 SPICE 或新的太阳星历依赖。
4. 本影可用连续标量（地影余量）交给 `search_scalar` 求过零，符合本阶段窗口搜索要求。
5. 半影需要更细的日 / 地角半径与亮度模型，不纳入必须范围，避免膨胀。

**模型与误差说明（写进简短注释或《时间与参考系说明》增补段即可）**：

- 太阳方向：复用 `attitude::sun_direction_ecef`（低精度约 0.01°）。地日距离按 1 AU 处理（该函数目前只给出方向）。
- 本影用圆锥（或等价的本影半角）判定，地球半径使用 `orbit.rs` 已有的 WGS84/IAU 赤道半径常数；太阳角半径取常值约 0.2666°。允许用「夜侧 + 本影半角」的标准几何，但必须有可重复的单元测试，不得只在前端写一个开关。
- 产品用语用「地影（本影）」「日照」，不要堆砌 STK Lighting / Umbra 专有界面文案，也不要把该模型宣传为高精度交食预报。
- 约束标签建议：`lighting_umbra`。前端 `constraintLabel` 增加对应中英文案。

地形、大气折射、地球亮圈、月亮地影均不做。

全部约束只在 Rust 中求值。前端只展示开关、数值与结果标签。

### 5.4 `search_scalar*` 的用途与接口

生产路径的窗口边沿必须来自 Geocalc 通用搜索 API，禁止再用「固定步长采样 + `refine_boundary`」作为唯一边沿算法。`refine_boundary` 可以留在测试对照里，但新的 `compute_access`（或其后继函数）不得只走它。

推荐实现（允许在不改变语义的前提下调整组合方式，但须在代码注释中写清）：

1. 为每个启用的约束定义**余量标量**（大于 0 表示该约束满足）。例如：仰角余量 = 当前仰角 − 最小仰角；距离余量取到区间边界的差；地影余量为「本影锥外为正」（`in_sunlight`）或取反（`in_umbra`）；遮挡 / 方位 / 视场可用连续近似或在边界附近给出符号正确的余量，避免纯 0/1 方波导致搜索失效。
2. 组合标量 `g(t) = min(各启用约束余量)`。Access 成立当且仅当 `g(t) > 0`。
3. 将分析窗转换为搜索自变量，调用例如：

```rust
stkcraft_geocalc::search_scalar(
    |et| Ok(g_at_et(et)),
    &[Interval { start: et_start, end: et_end }],
    Condition::GreaterThan,
    0.0,
    FinderOptions { step: step_seconds, tolerance, adjustment: 0.0 },
)
```

距离双边约束也可对斜距使用 `search_scalar_constraint` + `ScalarConstraint::Range`，再与其他窗口求交；最终窗口必须是所有启用约束的交集。

4. 回调内部：用阶段 1 的 `TimeContext` 把搜索自变量转成 UTC，再走 KST 的 SGP4 / 初步数值传播与既有帧转换，在与当前 Access 报告相同的地固系里计算几何。禁止在回调里调用依赖 SPK 体 ID 的 `find_distance` / `find_target_in_fov`。不必把 TLE 写成 SPK。

**时间轴**：优先使用 `TimeContext::et()`，与 crate 文档中的 TDB 秒（J2000 起算）一致。若仓库尚无 ET→UTC 逆变换，允许增加小型、可单测的辅助函数（必须基于 `stkcraft-time`，禁止手写闰秒表）。也可以在测试中证明「以分析起点起算的 UTC 秒」作为自变量时，边沿容差仍满足 0.05 s，并在注释中写明；不得 silently 混用两套时间轴。

`FinderOptions.step` 使用定义中的 `step_seconds`（须能分辨窗口特征，沿用现有过密采样保护 `MAX_SAMPLES` 的精神，避免把步长设到搜索无法负担）。`tolerance` 应明显严于 0.05 s 测试容差（建议 ≤ 1e-3 s 量级），使阶段 2 的边沿一致性测试在换引擎后仍能通过。

换引擎后，阶段 2 已有用例（粗/细步长边沿差 ≤ 0.05 s、边沿不在粗网格上、边沿两侧约束翻转、分析端点钉在 0 / 总时长、传感器视场驱动边沿）必须仍通过。若失败，只允许做最小修正；禁止借此重写遮挡或视场算法。

允许为私有求值函数增加与阶段 2 类似的小型测试钩子（`pub(crate)` 或 `#[cfg(test)]`），禁止借测试钩子做算法大改写。

### 5.5 结果展示、曲线、三维、CSV 与时间约定

同一次 `kind: "access"` 成功任务的 `AccessReport` 是唯一真源。前端不得再算窗口。

报告在现有窗口列表与汇总统计之外，必须增加由后端生成的曲线采样，例如：

```text
samples: [{ t_seconds, elevation_deg?, range_km, lighting_margin?, g, ok }, ...]
```

步长使用定义中的 `step_seconds`（可与搜索步长相同）。星星采样可以没有仰角。前端用这些点画**简单曲线**（至少斜距–时间；星地再画仰角–时间；若启用太阳约束，可再画地影余量）。`frontend/package.json` 目前无图表库，**优先用 SVG / Canvas 轻量绘制**，不要为这一条曲线引入重量级图表依赖；若确需开源库，必须是 MIT/Apache-2.0，并在说明中记录，体积与许可须可接受。

展示要求：

- **对象树**：Access 定义分组显示真实数量与名称；可启用 / 禁用、选中、删除；选中后右栏进入该定义，中区 / 底栏 / 三维跟随其最近一次结果（若有）。
- **时间线**：在现有底栏滑块上叠加窗口区间（可点击跳到窗口开始），时钟继续用北京时间。不要重做底栏布局。
- **结果表**：窗口序号、起止（`formatBeijingDateTime`）、时长、星地最大仰角或星星最小/最大斜距、约束标签。
- **三维**：扩展现有 `highlightAccess`（颜色 `#ffb74d` 可沿用）：窗口弧段 + 播放头处于窗口内时的参与者连线。星星画两星连线；传感器参与者连线连到宿主卫星位置。不要另起渲染框架。
- **CSV**：继续走 `GET /api/v1/jobs/{id}/csv`。在现有 UTC 列（`start_utc` / `end_utc`）之外，增加北京时间列（`start_beijing` / `end_beijing`，格式 `YYYY-MM-DD HH:mm:ss`，并在表头或单独列标明 `UTC+08:00` / Asia/Shanghai），使导出与表格所见一致。列须一般化参与者（不要只能写 `satellite,ground_station`），并包含约束、参考系、`ut1_source`。UTF-8 BOM 可保留。JSON API 字段不必改成北京时间字符串。

前后端展示必须与同一次后端结果一致（窗口个数、起止秒、时长）。空结果时表、曲线、时间线、三维均为空态，不得残留上一次定义的弧段。

### 5.6 API、数据库与异步任务

- 路由前缀保持 `/api/v1`。健康检查 `/api/v1/health` 已在线上验证。任务：`POST /api/v1/jobs`、`GET /api/v1/jobs/{id}`、`GET /api/v1/jobs/{id}/csv`。
- `kind` 仍为 `"access"`，扩展参数而不是新造一种 kind（以免任务面板与缓存出现两套 Access）。
- 新参数：`from` / `to`、`min_range_km` / `max_range_km`、`lighting`，以及可选 `access_definition_id`（仅用于回写 `last_job_id`，计算真源仍是 params + 当前场景对象星历）。
- 校验失败返回现有 `AppError::BadRequest` 风格中文错误（未选参与者、同类对象 id 相同、传感器未绑定、距离上下限非法、`lighting` 非法等）。
- 缓存、取消、进度、保留清理沿用 `computation_jobs` 与 `0004_phase5.sql` 已有列，不引入 Redis，不改 JWT / 登录。
- 若 JSONB 默认与 `#[serde(default)]` 已足够兼容旧场景，**不必**为 Access 定义单开迁移；只有在确实需要部分索引或约束时才新增 `0005_*.sql`，且不得破坏 `0001`–`0004`。

同步计算路由 `POST /api/v1/compute/state` 与本阶段无关，不要顺便改造。

### 5.7 UI：插入阶段 1 四区壳

- 左：对象树真实列出 Access 定义；覆盖定义分组保持空态占位，文案不要改成「即将推出」之外的承诺，更不要在本阶段实现覆盖对象。
- 右：在现有 Access 页签扩展，不要新建顶层页签或浮动窗口。可保存 / 另存定义、选择参与者种类与对象、编辑约束与时间窗、计算、看表与曲线、导出 CSV。一次性「只算不算保存」可以保留，但验收必须以可保存定义为准。
- 中：三维高亮；不要把曲线或表格挤占地面轨迹主图为默认主视图。曲线放在右栏结果区（或选中定义后的属性/结果区）即可。
- 底：时间线叠加窗口，布局不改。
- 中英文文案走 `frontend/src/i18n/index.ts`。品牌仍是 OSKT。不要重开登录入口。

### 5.8 测试清单与旧门禁

在 `backend` 目录执行 **`cargo test --offline`**（无需外网、无需数据库、无需 `.env`）必须退出码 0。仓库仍无项目 CI，验收以该本地命令为准。

**新增（必须，均可失败、有固定夹具与容差）**：

1. **`search_scalar` 边沿**：在阶段 2 已有星地夹具上，生产路径（新引擎）与「粗 60 s / 细 10 s」边沿差仍 ≤ 0.05 s；边沿不落在粗网格上；边沿两侧组合标量变号；分析端点仍钉在 0 / 总时长。
2. **卫星–卫星**：固定两星夹具，在已知几何下出现至少一扇因椭球遮挡而断开或闭合的窗口；两颗同一卫星 id 必须被拒绝。
3. **距离约束**：只改变 `min_range_km` / `max_range_km` 时窗口缩短或消失；边界点余量符号可测。
4. **地影约束**：构造日照与本影两侧的简单几何（可使用固定时刻 + 已知位置，不必依赖真实交食年表），`in_sunlight` 与 `in_umbra` 窗口互补且不重叠（除可能的边界容差）；`none` 与未加约束的旧行为一致。
5. **传感器作为参与者**：传感器–地面站的窗口边沿仍由视场驱动（可对照阶段 2 的 `access_sensor_fov_drives_window_edges` 精神，20 s vs 5 s 或等价容差）。
6. **定义持久化**：`AccessDefinition` 经 `ScenarioData` serde 往返后字段不变；缺省旧 JSON 不含该字段时反序列化为空列表。

夹具优先复用阶段 2 固定历元（`2026-01-01T00:00:00Z` 生成的 TLE + 星下点地面站），不从 Space-Track 拉数，不碰 `.env`。关键容差：窗口边沿 0.05 s；距离 / 地影几何测试须写明所用容差，不得「看着眼大概对」。

**旧门禁（必须仍全部出现在默认测试集中，不得 `#[ignore]`，不得改成默认不跑的 feature）**：

- 阶段 1 对照：`time`、`frames`、`verification`、`space` 既有项（阶段 2 验收时共 18 项）。
- 阶段 2：椭球遮挡 4 组、Access 边沿 4 组（含传感器视场边沿）、Walker 相关、FSL 相关、传感器 `sees` 相关。实施结束时在报告中写明本次 `cargo test --offline` 的通过项数；若因本阶段新增测试而使总数大于 40，须列出新增项名称，不得用「还是 40」掩饰少跑。

### 5.9 文档

允许在 `doc/KST_时间与参考系说明.md` 增加一小段，说明 Access 定义存于场景 JSONB、`search_scalar` 时间轴、地影模型与误差、CSV 的 UTC / 北京时间列。这与阶段 2 对说明文档的允许范围相同。

**禁止修改**：整体计划 v1.0/v1.1/v1.2，阶段 1 各版计划书与验收 / 跟进 / 目视记录，阶段 2 计划书与验收记录，历史 `KST_Phase2_开发计划书_v1.0.md`、`KST_Phase3_开发计划书_v1.0.md` 及其它历史计划 / 开源评估。历史 `KST_Phase3_开发计划书_v1.0.md` 不得覆盖、不得宣布被本文件替代；两份文档分期对象不同，仅文件名都含「阶段3 / Phase3」，实施时只认本文件名：`KST_主流程加深_阶段3_开发计划书_v1.0.md`。

---

## 6. 技术与架构约束

1. **依赖版本（锁定，除非 Supervisor 书面同意）**：`stkcraft-time = "0.2.1"`，`stkcraft-geocalc = "0.2.2"`，`sgp4` 保持 0.2.x。不把 satkit、nyx-space、CSPICE 新增为产品或测试的运行时 / 链接依赖。阶段 1 已用的 ERFA 向量、Geocalc golden、SGP4-VER 夹具可继续使用。
2. **计算位置**：窗口、约束、曲线采样只在 Rust 中计算。Cesium 只渲染后端结果。
3. **架构保持**：浏览器 + Rust API + Cesium 渲染 + 场景 JSONB + PostgreSQL + 后端强制权限。异步任务：`tokio::spawn` + `spawn_blocking` + `computation_jobs` 缓存。不引入 Redis，不换栈。
4. **对标策略**：沿对象模型与 Access 主流程做深。差异化仍是浏览器多用户、场景共享、异步任务和 API，不是 STK 模块清单对齐。禁止整库替换为 STKCraft_web，禁止复制 STK Help。
5. **现有模块落点（实施时应优先改这些文件，而不是平行再写一套引擎）**：
   - `backend/src/scenario.rs`：`AccessDefinition` 与校验
   - `backend/src/orbit.rs`：通用 `compute_access`、约束余量、`search_scalar` 接入、报告采样
   - `backend/src/attitude.rs`：复用 `sun_direction_ecef`，不要复制第二份太阳方向
   - `backend/src/sensor.rs`：复用 `frame_at` / `sees`
   - `backend/src/time.rs`：ET 换算；必要时增加可测的逆变换
   - `backend/src/routes/jobs.rs`：参数、校验、调度、CSV
   - `frontend/src/api/scenarios.ts`、`frontend/src/api/jobs.ts`、`frontend/src/stores/scenario.ts`
   - `frontend/src/components/ObjectTree.vue`、`frontend/src/views/SituationView.vue`、`frontend/src/composables/useCesiumViewer.ts`、`frontend/src/i18n/index.ts`、`frontend/src/utils/time.ts`（显示仍用 `formatBeijingDateTime`）
6. **秘密**：不得读取、打印、提交或把 `backend/.env`、`deploy/.env` 中的口令、JWT、AI 或 Space-Track 凭据写入文档、测试或前端。测试不依赖这些文件。

---

## 7. 开发顺序（强制建议）

1. 扩展 `ScenarioData` / 前端类型与空默认值，先打通定义的保存与再打开（即使此时计算仍是旧星地路径）。
2. 把 `compute_access` 的生产边沿切换到 `search_scalar*`，用阶段 2 既有测试看好 0.05 s 门。
3. 一般化参与者，实现卫星–卫星与椭球遮挡，再做传感器参与者。
4. 加入距离约束与地影约束及对应测试。
5. 扩展 `AccessReport` 采样、CSV、任务参数兼容。
6. 工作台：对象树、右栏编辑 / 计算、时间线区间、曲线、三维一般化。
7. 全量 `cargo test --offline`，并做星地 + 星星 + 传感器参与的手工界面核对（本地工作台即可）。不改登录，不把未完成项推到阶段 4。

---

## 8. 验收标准（全部满足方可通过；供 Supervisor 逐项执行）

- [ ] 代码基线声明为 `1016236` 之后的本阶段提交（或明确的后续 SHA），且未把历史 `KST_Phase3_开发计划书_v1.0.md` 或任何已发布计划书改掉。
- [ ] 在 `backend` 目录执行 `cargo test --offline`，退出码 0；阶段 1+2 旧用例全部仍在并已通过；§5.8 新增测试全部通过。说明中写明项数。
- [ ] 可在工作台创建 Access 定义，保存场景并重新打开后，参与者、约束、时间窗仍在；对象树「Access 定义」数量不再写死为 0。
- [ ] 至少一组星地、一组星星定义可再次计算；传感器作为参与者的一组定义可计算且视场生效。
- [ ] 距离约束与地影约束（`in_sunlight` 或 `in_umbra`）在界面打开后，窗口与后端报告、测试一致变化。
- [ ] 生产路径窗口边沿来自 `search_scalar*`（代码可被 Supervisor 核对），不是只用固定步长粗采样。
- [ ] 选中定义后，对象树、时间线区间、结果表、曲线、三维高亮与 CSV 反映同一次后端结果；表与时间线为北京时间（`YYYY-MM-DD HH:mm:ss`，标注 UTC+08:00）；CSV 同时含 UTC 列与北京时间列。
- [ ] 未做地形遮挡；未在前端单独算约束；未实现 CoverageDefinition；未改登录临时策略；未升级 `sgp4` 到 2.x；未引入 nyx-space / CSPICE / Redis；未把 Space-Track 当生产或测试源；未使用 HPOP 命名；未克隆 STK 皮；未重开全量重命名。
- [ ] 若仍无项目 CI，说明中如实记录，且未以此省略本地 `cargo test --offline`。若实施期间出现本仓库自有 CI，则须跑同一离线测试门。
- [ ] 定位相机偏远、内部 `format_utc` 仍为 RFC3339/Z，不是本阶段失败项；但界面与 CSV 显示须符合 §5.5。

界面验收须看交互与信息结构，而不仅检查接口是否存在。未通过项须整改后重验，不得带着阶段 1–2 测试失败进入本阶段功能验收，也不得开始阶段 4。

---

## 9. 明确禁止事项

- 禁止修改已发布的整体计划、阶段 1 / 阶段 2 计划书与验收记录，以及历史 `KST_Phase3_开发计划书_v1.0.md`。
- 禁止修改登录自动进入工作台 / 跳过登录页的临时调试策略。
- 禁止升级 `sgp4` 到 2.x；禁止引入 nyx-space；禁止将 CSPICE 链入产品或测试；禁止把 Space-Track 作为生产或测试数据源；禁止在产品中使用 HPOP 命名；禁止抄袭 STK 皮肤或逐字复制 STK Help。
- 禁止只在前端过滤约束；禁止用固定步长粗采样代替 `search_scalar*` 边界搜索；禁止等待 Geocalc Access 对象模型；禁止为 `Fov` / `find_target_in_fov` 强行先做完整 SPK/IK 适配。
- 禁止做地形遮挡；禁止实现 CoverageDefinition / 阶段 4；禁止重做四区布局。
- 禁止引入 Redis；禁止读取或泄露 `backend/.env` 等秘密。
- 禁止借测试钩子或「顺便重构」重写阶段 2 已覆盖的遮挡、视场、Walker、FSL 算法。
- 禁止擅自缩减必须项后宣称完成；禁止宣称本阶段结束后已对等 STK 11。

---

## 10. 评审节点

| 节点 | 通过标准 | 不通过则 |
|------|----------|----------|
| 阶段 3 中期 | 可保存 Access 定义已出现在对象树并可随场景再打开；`search_scalar*` 已接入生产路径，阶段 2 边沿测试仍通过 | 不得开始覆盖对象化，也不得宣称「搜索已完成」却仍只走 `refine_boundary` |
| 阶段 3 结束 | 星地 / 星星 / 传感器参与 / 距离 / 地影约束 + 工作台多视图与 CSV 一致；`cargo test --offline` 含旧门禁全部通过 | 整改后由 Supervisor 重验，不得进入阶段 4 |

TRAE 认为某必须项无法按本文件实施时，须先提交变更说明，不得自行改选太阳约束种类或删减星星 / 可保存定义。

---

## 11. 参考与附录

- 整体计划：`doc/KST_主流程加深与专业工作台_整体开发计划_v1.2.md` §4.3、§5、§6、§7
- 阶段 1 计划与目视：`doc/KST_主流程加深_阶段1_开发计划书_v1.2.md`、`doc/KST_主流程加深_阶段1_目视验收记录.md`
- 阶段 2 计划与验收（测试门风格、CI 约定、观察项）：`doc/KST_主流程加深_阶段2_开发计划书_v1.0.md`、`doc/KST_主流程加深_阶段2_验收记录.md`
- 时间与参考系：`doc/KST_时间与参考系说明.md`（尤其 §6.7 时间显示；Access / CSV / 参考系命名）
- 历史同名易混文件（**只读、勿改、勿替代**）：`doc/KST_Phase3_开发计划书_v1.0.md`
- 已授权 crate：`stkcraft-time 0.2.1`、`stkcraft-geocalc 0.2.2`（`search_scalar*` 在 `src/search/finder.rs`）
- 线上抽查仅作基线记录：http://39.106.193.166/ ；实施与回归以本地仓库 `1016236` 为起点

---

**文档结束**

本文件为阶段 3 的唯一实施依据。TRAE 在实施前应再次确认仓库 HEAD，若已超过 `1016236` 且工作区不干净，须在开工说明中如实写出，不得回退他人提交，也不得把本文件未写的功能一并实施。
