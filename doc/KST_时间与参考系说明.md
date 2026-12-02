# KST 时间与参考系说明（阶段 1）

**版本**：v1.2  
**日期**：2026-12-01  
**适用代码**：`backend/src/time.rs`、`backend/src/frames.rs`、`backend/src/orbit.rs`、`backend/src/numerical.rs`、`backend/src/verification.rs`、`frontend/src/views/SituationView.vue`、`frontend/src/composables/useCesiumViewer.ts`、`frontend/src/utils/time.ts`、`frontend/src/i18n/index.ts`  
**对应计划**：《KST 主流程加深 阶段 1 开发计划书》v1.2 第 3.1–3.6、3.9 节
  
**v1.2 变更**：按二次验收 2.1–2.4 收尾——补充 Geocalc MIT golden 与 ERFA 公开向量的独立 TEME→地固对照；SGP4 历元差统一由 `TimeContext::minutes_since_epoch` 给出，生产与 SGP4-VER 均走 AFSPC 兼容模式并经 `orbit::prepare` / `orbit::propagate_teme`；补全工作台与地面轨迹说明；Access 窗口与 Space-Track 历元统一为北京时间显示。  
**v1.1 变更**：关闭 v1.1 验收中遗留的极移缺口——从同一份 `finals2000A.all` 解析 `xp/yp` 并应用到 TEME→地固系；更新对应测试、元数据与误差说明，并同步地面轨迹视图要求。

本文说明 KST 当前使用的时间尺度、时间源、两套参考系路径、误差边界、对照测试与依赖评估结论。所有时间与帧转换均在 Rust 后端完成，前端只展示后端结果。

---

## 1. 时间上下文

### 1.1 统一入口

`backend/src/time.rs` 提供全项目共用的 `TimeContext`，在进程启动时由 `time::init(&config)` 初始化，并通过 `time::shared()` 复用同一实例（`OnceLock`，不会在每个采样点重复解析 LSK/EOP 文件）。

`orbit.rs`（SGP4、Access、覆盖、传播对比）、`numerical.rs`（初步数值传播）与报告出口都从该上下文取：

- UTC → TAI / TT / ET 的转换；
- UT1−UTC 与儒略日 UT1；
- 基于 UT1 的 GMST；
- `J2000 → IAU_EARTH` 帧旋转及其旋转率。

SGP4 历元差由 `TimeContext::minutes_since_epoch` 统一提供：按 UTC 连续时间差（`chrono`，微秒精度）计算，不含闰秒跳变；需要跨闰秒的绝对时标换算必须走 ET/TAI 接口。旧的全局简化 GMST（把 UTC 当 UT1）已不再是默认主路径。

### 1.2 时间尺度

| 尺度 | 用途 | 来源 |
|------|------|------|
| UTC | 接口输入/输出、报告与界面显示 | 用户输入、任务参数 |
| TAI / TT | 中间换算 | `stkcraft-time` 闰秒表 |
| ET（TDB 近似） | Geocalc 帧转换与 PCK 求值 | `stkcraft_time::convert::utc_to_et` |
| UT1 | GMST 计算 | `stkcraft_time::convert::ut1_minus_utc`，可选 EOP |

### 1.3 闰秒表（LSK）

- 默认：`LeapSecondTable::builtin()`，即 `naif0012.tls` 快照，可离线运行测试与默认部署。
- 生产：设置环境变量 `KST_LSK_PATH` 指向部署的官方 LSK 文件；显式配置但读取/解析失败时启动报错，不会静默回退。

### 1.4 EOP（UT1 与极移）

- 支持 IERS `finals2000A.all`（及 `stkcraft-time` 支持的 finals 系列）格式。
- 设置环境变量 `KST_EOP_PATH` 指向文件即可加载；未配置时进入「UTC≈UT1」模式。
- EOP 的 `UT1−UTC` 由 `stkcraft_time::EopTable::from_finals2000a` 线性插值；超出覆盖范围时 `TimeContext::julian_ut1` 回退到 UTC 并输出一次告警，不中断任务。
- **极移 `xp/yp`**：`stkcraft-time 0.2.1` 的 `EopTable` 只公开 `UT1−UTC`，因此 KST 从同一份 finals 文件补充解析（`time::PolarMotionTable`）：
  - 取 Bulletin A 的 x 列（第 19–27 列）与 y 列（第 28–36 列，0 基、不含端点），单位角秒；
  - 按 UTC MJD 线性插值，覆盖范围外不外推，越界时该历元不应用极移；
  - 解析失败（文件不含极移列）时继续以「仅 UT1」运行并输出告警，不阻止启动。
- 元数据 `time_context` 中，`eop_loaded` 表示 UT1 已加载，`polar_motion_applied` 表示极移已解析并应用；`note` 会区分「UT1 + 极移」「仅 UT1」「UTC≈UT1」三种状态。前端与报告展示 `note` 即可，不应把仅 UT1 模式当作精密地固系。

### 1.5 退化模式提示

未加载 EOP 时，所有传播、Access、覆盖与传播对比报告都会带上：

```
ut1_source = "UTC≈UT1（未加载 EOP）"
note        = "未加载 IERS EOP，按 UTC≈UT1 处理。DUT1 最大约 ±0.9 s，……极移未应用……"
```

前端与报告必须展示该提示，禁止把退化模式当作精密 UT1。

---

## 2. 参考系路径（分道）

接口、CSV 与报告中的坐标必须带参考系名称，不再使用不加限定的「ECEF」。

### 2.1 SGP4 路径：TEME → PEF（ITRF/PEF 类地固系）

```
TLE --sgp4 0.2.x--> TEME 位置/速度
     --R3(GMST82(JD_UT1)) 与 ω×r--> PEF
     --W(xp, yp)（已加载极移时）--> ITRF 方向地固系
```

- GMST 使用 Vallado 的 IAU-1982 表达式：

  ```
  θ = 67310.54841 + (876600h + 8640184.812866)·T + 0.093104·T² − 6.2e-6·T³  （秒）
  T = (JD_UT1 − 2451545.0) / 36525
  ```

- 位置：`r_PEF = R3(θ) · r_TEME`。
- 速度：`v_PEF = R3(θ) · v_TEME + [ω·y_PEF, −ω·x_PEF, 0]`，`ω = 7.29211514670698e-5 rad/s`。  
  速度必须扣除地球自转，旧实现遗漏该项（LEO 量级约 0.5 km/s），不得带入默认主路径。
- 极移：已加载 `xp/yp` 时再施加 `r_ITRF = W · r_PEF`，其中 `W = R2(−xp)·R1(−yp)`（SOFA `pom00` 的小角度形式，`s'≈0`，见 `frames::polar_motion_matrix`）。极移的时间导数对位置/速度影响远小于米级，按常量矩阵旋转。极移对 LEO 位置约为米至十余米量级。
- 输出标注：`ITRF/PEF（TEME→GMST82 + 可选极移，基于 UT1）`；是否实际应用极移以 `time_context.polar_motion_applied` 为准。

实现位置：`backend/src/frames.rs`（`gmst82_radians`、`teme_to_pef`），调用入口 `orbit::propagate_state`。  
**未** 使用 `pxform("TEME", …)`：`stkcraft-geocalc 0.2.2` 未把 TEME 帧公开到帧表，禁止把未公开能力当主实现。

### 2.2 初步数值传播路径：J2000 → IAU_EARTH

- 初始状态：SGP4 给出 TEME 状态，经 `frames::teme_to_j2000_rotation(et)`（IAU-76 岁差 + IAU-80 章动，仅旋转、忽略帧旋转率）转到 J2000。
- 积分：J2000 惯性系，DOPRI5 自适应步长，力模型为二体 + J2 + NRLMSISE-00 大气阻力。**该传播器是「初步数值传播器」，不等同 HPOP**，未引入球谐重力、第三体、光压、潮汐、协方差等。
- 地固输出：`stkcraft_geocalc::Frames::pxform_with_derivative("J2000", "IAU_EARTH", et, Some(&pck))`，速度按 `v_ecef = R·v_j2000 + Ṙ·r_j2000` 计入帧旋转率。
- 输出标注：`IAU_EARTH（J2000 积分）`。

### 2.3 混合场景

同一场景中 SGP4 卫星（PEF）与数值卫星（IAU_EARTH）同时参与 Access/覆盖时，报告标注 `FRAME_MIXED_EARTH = 混合：SGP4=PEF，初步数值=IAU_EARTH`。  
**两套地固实现不可混用为同一坐标真值**，跨路径比较必须先统一到同一路径。

### 2.4 PEF 与 IAU_EARTH 的框架差

在 J2000 历元附近（2026 年）固定历元实测：同一 TEME 状态分别经「TEME→GMST82→PEF」与「TEME→J2000→IAU_EARTH」得到的地固位置差约 **14.47 km**（约 0.1°，在 7000 km 高度上）。

该差值不是岁差/章动实现错误，而是两套地球定向模型的定义差别：`IAU_EARTH` 使用简化的极轴模型与 W 角多项式，`PEF/GMST82` 使用 UT1 历书角。两者都各自自洽，但分别属于不同约定。  
因此：

- SGP4 结果不得用 `J2000 → IAU_EARTH` 冒充；
- 传播对比功能把两条路径统一到 `J2000 → IAU_EARTH` 后比较，报告参考系因此为 `IAU_EARTH（J2000 积分）`；
- 本文档与测试 (`verification::teme_frame_paths_agree_within_frame_bias`) 记录该量级，供后续排查引用。

---

## 3. 误差边界

### 3.1 无 EOP（UTC≈UT1）

DUT1 = UT1−UTC，量级不超过 ±0.9 s。它造成的地固系经度误差为 `δθ = ω·|DUT1| ≤ 6.6e-5 rad`，对应位置误差约 `r·δθ`：

| 轨道/位置 | 半径量级 | 仅 DUT1 的位置误差量级 |
|-----------|----------|------------------------|
| 地面站 | 6 378 km | ≤ 约 0.42 km |
| LEO | 7 000 km | ≤ 约 0.46 km |
| MEO | 26 000 km | ≤ 约 1.7 km |
| GEO | 42 164 km | ≤ 约 2.8 km |

极移未应用时，`xp/yp` 典型量级 0.1–0.5 arcsec（≈ 5e-7–2.4e-6 rad）：

- LEO：约 4–17 m；
- GEO：约 20–100 m。

上述数字是量级推算，不是实测保证；实际误差随历元、经度、轨道高度变化。

配置 `KST_EOP_PATH` 并成功解析到极移列后，上述 DUT1 与极移两项误差由 EOP 插值消除，剩余偏差主要来自：

- EOP 观测/发布的插值误差与预测期不确定度（`UT1−UTC` 与 `xp/yp` 各自随 finals 文件版本变化）；
- 本实现的地球定向为 GMST82 + 极移，不含 LOD 等更高阶项。

因此不能据此宣称达到厘米级定轨；精密任务仍应使用与任务时段匹配的最新 EOP，并在说明中记录文件版本与覆盖期。

### 3.2 SGP4 固有误差

`sgp4 0.2.x` 只提供 TEME 输出，KST 的生产主路径统一使用 AFSPC 兼容模式：

- `orbit::prepare` 调用 `Constants::from_elements_afspc_compatibility_mode`；
- `orbit::propagate_teme` 调用 `propagate_afspc_compatibility_mode`；
- SGP4-VER 测试也经 `orbit::prepare` 与 `orbit::propagate_teme`，不另走一套 API。

AFSPC 模式与改进模式只在深空 Lyddane 分支存在差异；KST 不把该模式概括为整个 `sgp4` crate 的行为。TLE 精度随发布时长衰减，轨道高度与大气密度模型影响显著；深空（24h 以上周期）适用性有限。KST 不宣称 SGP4 结果优于其模型本身。

### 3.3 初步数值传播器

力模型为二体 + J2 + NRLMSISE-00 阻力，**不含** HPOP 级力模型。适用短弧、LEO 量级的趋势与对比演示，不用于精密定轨或长期预报。禁止把其结果宣传为 HPOP 或与 STK HPOP 对等。

---

## 4. 旧实现变更与结果差异说明

阶段 1 前的主路径：

- 在轨道模块内直接用 `chrono` 毫秒散算 SGP4 历元差；
- GMST 用简化式且把 UTC 当 UT1；
- TEME→地固只做位置旋转，速度未扣除地球自转。

阶段 1 后：

- 历元差统一由 `TimeContext::minutes_since_epoch` 给出（UTC 连续时间差、微秒精度、不含闰秒；跨闰秒的绝对时标必须走 ET/TAI），GMST 基于 UT1；
- 速度补上 `ω×r` 项（LEO 量级约 0.5 km/s，方向与地固系旋转一致）；
- 位置会随 DUT1 变化数百米至数公里（视高度，见 3.1）。

因此同一场景的历史结果与新结果**会有可见差异**，这是时间与帧修正导致的预期变化，不是回归缺陷。旧 `gmst_radians` / `teme_to_ecef` 简化实现已从默认主路径移除。

---

## 5. 测试与复现

在 `backend` 目录执行：

```powershell
cargo test
```

阶段 1 对照测试（`backend/src/verification.rs`、`backend/src/space.rs`、`backend/src/frames.rs`、`backend/src/time.rs`）：

| 测试 | 内容 | 判据 |
|------|------|------|
| `verification::sgp4_ver_matches_teme_vectors` | Vallado/CelesTrak SGP4-VER，经生产入口 `orbit::prepare` / `orbit::propagate_teme`，只比较 TEME 位置/速度 | 位置 < 1e-6 km，速度 < 1e-9 km/s，覆盖 > 100 个有效状态 |
| `verification::teme_rotation_matches_geocalc_golden` | Geocalc `teme_inverse` golden（TEME→J2000），独立对照岁差/章动 | 5 个历元（±1e10、±2e9、0 s）逐元素 < 1e-9 |
| `frames::tests::gmst82_matches_erfa_reference` | ERFA `eraGmst82(2400000.5, 53736.0)` 公开向量 | < 5e-12 rad（常数截断差约 1.5e-12） |
| `frames::tests::polar_motion_matrix_matches_erfa_reference` | ERFA `eraPom00` 公开向量 | 对角 < 1e-11、非对角 < 2e-11（`s'≈0` 近似） |
| `space::tests::two_body_*` | 二体解析解（周期、能量、近远地点半径） | 周期闭合与能量守恒 |
| `verification::j2_acceleration_has_expected_magnitude` | J2 与中心引力比值 | 与 `1.5·J2·(Re/r)²` 量级一致 |
| `verification::teme_frame_paths_agree_within_frame_bias` | PEF 与 IAU_EARTH 框架差 | 实测约 14.47 km，阈值 < 30 km |
| `verification::numerical_seed_is_consistent_with_sgp4` | 数值初值与 TEME→J2000→IAU_EARTH 链路一致 | < 0.01 km |
| `time::tests::gmst_fixed_epoch_matches_iau82_regression` | 固定历元 GMST | 与 IAU-82 回归值一致（< 1e-7°），不随机器时区变化 |
| `time::tests::eop_shifts_ut1_and_gmst` | EOP 注入后 UT1 与 GMST 偏移 | `UT1−UTC = 0.1 s`，GMST 偏移 ≈ `ω·0.1` |
| `time::tests::finals_polar_motion_columns_are_parsed_and_interpolated` | finals 极移列解析与插值 | 41684 行 x=0.120733″、y=0.009786″；中点取均值；越界返回 `None` |
| `time::tests::polar_motion_table_feeds_metadata` | 极移接入 `TimeContext` | 按 MJD 取到极移，`polar_motion_applied = true` |
| `frames::tests::polar_motion_tilts_pef_position` | 极移矩阵施加 | 7000 km 处 z 位移 `−xp·r`；零极移与不施加极移等价 |

测试数据：

- `backend/tests/data/sgp4_ver.toml`：取自 `sgp4` crate 0.2.1 的 `test_cases.toml`（MIT），原始数据为 Vallado/CelesTrak SGP4-VER。仅用于回归，不随发行包分发实时星历；使用 CelesTrak 数据须遵守其使用政策与限频。
- 测试全部离线运行，不访问外网；LSK 使用内置快照，EOP 使用测试内构造的夹具；极移解析测试使用 `stkcraft-time` 仓库测试中的三行真实 `finals2000A.all` 片段（含 `73 110` 这类两位月/日行，用于校验固定列解析）。
- Geocalc golden（`tests/golden/earth_orientation.csv`）仍未随 `stkcraft-geocalc 0.2.2` 发布包提供；本仓库从 Geocalc 源码仓库获取该文件（MIT），把其中 `teme_inverse` 行的旋转块保存为 `backend/tests/data/geocalc_teme_golden.csv`，作为独立 TEME→J2000 对照。该 golden 由 CSPICE `zzteme` 校验。
- ERFA 公开测试向量（`liberfa/erfa` `src/t_erfa_c.c`，BSD-3-Clause）以常量形式内联在 `backend/src/frames.rs`，不链接 ERFA、不进入运行时依赖；satkit 仍按计划不引入。
- IERS/NAIF 数据不是 MIT，不得再许可为 KST 自有代码；部署时按来源条款单独存放。

固定历元回归：J2000 历元（2000-01-01 12:00:00 UTC）的 GMST 为 280.4606°；注入 `UT1−UTC = 0.1 s` 的 EOP 夹具后，UT1 偏移 0.1 s、GMST 偏移约 `ω·0.1 s`。极移解析回归使用 MJD 41684（1973-01-02）的 x=0.120733″、y=0.009786″。

---

## 6. 界面工作台与地面轨迹（阶段 1）

### 6.1 四区工作台

工作台固定为「标题栏 + 左栏 + 中区 + 右栏」：

- 标题栏：OSKT 品牌、产品副标题、语言切换、当前用户名；测试阶段按临时策略隐藏退出登录入口。
- 左栏：场景下拉与新建/示例/导入/导出/设置/删除，Space-Track 导入，以及对象树。
- 中区：视图切换（三维 / 结果表 / 地面轨迹）、参考系徽标、EOP 退化徽标与「传播」按钮。
- 右栏：属性、Access、覆盖、传播、链路、环境、AI、星座、雷达、报告、任务、协作、组织等页签。

原独立或浮动的分析入口统一迁入右栏页签，不再占用中区地图。对象树保留「Access 定义」「覆盖定义 / FOM」两个预留分组，当前为 0 项时显示对应空态文案，不出现空白分组。

### 6.2 对象树与空态

卫星、地面站、传感器三个分组分别在自己的列表为空时显示提示（`noSatellites` / `noStations` / `noSensors`）；两个定义分组显示 `noAccessDefinitions` / `noCoverageDefinitions`。场景本身为空时，三维视图仍显示地球，便于继续添加对象。

### 6.3 视图切换

- 三维视图常驻挂载，切换到其他视图时只做显隐，避免重建 Cesium Viewer。
- 结果表按所选卫星显示采样时刻、经纬度与高度，采样时间统一为北京时间。
- 地面轨迹为自绘 SVG，不依赖 Cesium。

### 6.4 地面轨迹底图与投影

- 底图来源：`frontend/public/tiles/earth/1/{x}/{tmsY}.jpg`，4×2 共 8 块 TMS 瓦片；`tmsY = 0` 为南半球，`tmsY = 1` 为北半球，对应 SVG 的 `y = 90` 与 `y = 0`（SVG 向下为南）。
- 投影：等距圆柱（经纬度直接映射），`x = lon + 180`，`y = 90 − lat`，`viewBox="0 0 360 180"`。
- 对齐：SVG 使用 `preserveAspectRatio="xMidYMid meet"`，容器维持 2:1，屏幕宽高比不一致时留边而不拉伸底图；瓦片自身 `preserveAspectRatio="none"` 仅用于精确铺满各自 90×90 网格单元，不改变整体投影。
- 可读性：`.track-dim` 黑色叠加层压暗底图，轨道线加粗并带光晕，保证轨道位于地球图层之上清晰可见。
- 经度回绕：后端轨迹经度可能超出 ±180°，前端用 `wrapLongitude` 归一化，并在跨越 ±180° 时拆成多段，避免连线横穿整张地图。

### 6.5 覆盖摘要与布局

地面轨迹视图占满中区，覆盖摘要移到地图下方的横向条（`track-coverage`），不再挤占地图高度。无覆盖结果时显示空态标题与提示（`noCoverageResult` / `coverageEmptyHint`），并继续显示参考系说明。

### 6.6 体验修复

- 空场景仍显示地球，便于定位与添加对象。
- 定位按钮对准当前选中对象，传感器提供近景视角。
- 场景下拉对同名场景追加短 id 后缀，避免无法区分。
- 对象显示名、页签标题与提示文案统一。
- 时间显示统一（见 6.7）。

### 6.7 时间显示现状

- 后端接口、报告与 CSV 仍以 UTC 为准（Access 窗口为带 `Z` 的 RFC3339）。
- 前端统一用 `frontend/src/utils/time.ts` 的 `formatBeijingDateTime`，固定 `Asia/Shanghai` 时区、`YYYY-MM-DD HH:mm:ss`。
- 播放时钟与结果表采样时间显示北京时间并附 `（UTC+08:00）`。
- Access 窗口起止已从原来的 UTC 原样字符串改为北京时间，列头标注 `UTC+08:00`；Space-Track 的 `EPOCH` 不带时区，前端按 UTC 解析后再换算为北京时间。
- 链路、雷达窗口的开始时间与报告生成时间同样改用 `formatBeijingDateTime`，不再保留各面板自己的 `formatUtcString` 实现。

### 6.8 OSKT 名称

界面产品名为 OSKT（标题、logo `alt` 与副标题），与仓库名 KST 区分；本文档其余部分仍以 KST 指代工程与后端服务。

---

## 7. 依赖与开源评估

| 项目 | 结论 | 说明 |
|------|------|------|
| `stkcraft-time 0.2.1` | 采用 | 唯一主路径时间源（LSK、UT1、ET） |
| `stkcraft-geocalc 0.2.2` | 采用 | J2000→IAU_EARTH、PCK、大地坐标 |
| `sgp4 0.2.x` | 维持 | TLE→TEME；不升级 2.x |
| satkit | **评估后不采用** | 见下 |
| ERFA / SOFA | 仅参考 | 不链接进发行 |

### satkit 评估结论

- satkit 提供 `qteme2itrf` 等 TEME↔ITRF 变换，可作为独立对照来源。
- **未引入依赖，也未复制其代码作为主实现**，原因：
  1. KST 已有 Geocalc 帧栈，同时接入 satkit 会形成两套帧实现，难以界定哪套是分析真值；
  2. 本阶段只需 TEME→PEF 的 Vallado 路径，已在 `frames.rs` 内实现并有 SGP4-VER 与框架差测试；
  3. 引入 satkit 还会带来其时间/传播模块，存在被误用为第二传播器的风险。
- 后续若需要独立复核，可用 satkit 或 ERFA 在**测试代码**中离线比对，不进入运行时依赖。

---

## 8. 适用轨道与期限

- SGP4 路径：LEO/MEO/GEO 的 TLE 传播；精度随 TLE 龄期衰减，通常建议数天内使用，深空目标需按 SGP4 深空分支评估。
- 初步数值传播：短弧（小时至 1–2 天）、LEO 量级、J2 与阻力为主的场景；不适合精密轨道确定与长期预报。
- 时间上下文：内置 LSK 覆盖到 `naif0012.tls` 发布时；EOP 覆盖以所加载 finals 文件为准，超出范围会回退并告警。

---

## 9. 部署配置

| 环境变量 | 说明 | 默认 |
|----------|------|------|
| `KST_LSK_PATH` | 官方 LSK 文件路径 | 内置 `naif0012.tls` 快照 |
| `KST_EOP_PATH` | IERS `finals2000A.all` 路径 | 不加载，UTC≈UT1 |

`finals2000A.all` 体积较大，建议与 LSK 一起放在部署目录并通过环境变量指定，不提交进仓库。

---

## 10. 阶段 2 内核测试门（2026-12-01）

阶段 2 只增加自动测试，不改变生产算法与前端。测试门与阶段 1 的时间 / 参考系对照共用同一条命令：

```powershell
cd backend
cargo test --offline
```

最近一次结果：**40 项测试全部通过**，其中阶段 1 原有 18 项（`time`、`frames`、`verification`、`space`）保持不变，阶段 2 新增 22 项。

| 模块 | 新增测试数 | 覆盖主题 |
|------|-----------|----------|
| `backend/src/orbit.rs` | 8 | 椭球遮挡 4 组已知几何（对穿、同侧、赤道/极区扁率、端点阈值）；`compute_access` 的 60 s vs 10 s 边沿一致性（容差 0.05 s）、边沿不在粗网格、边沿两侧约束翻转、分析端点钉 0/总时长、传感器视场触发的窗口边沿（20 s vs 5 s） |
| `backend/src/sensor.rs` | 5 | 圆锥视轴 / 半角边界（含边界）/ 越界；矩形水平与垂直半视场、角点不被圆锥公式误判；最大作用距离（含等号）；视轴后方与点积为 0；`nadir` 生产指向经 `frame_at` 生成视基 |
| `backend/src/constellation.rs` | 6 | Walker Delta 24/3/1 的 RAAN 与平近点角解析式；Walker Star 18/6/1 的 180° 展宽；相位因子 0 vs 1 的面间错开；固定历元重复生成 TLE 逐星一致；非法输入返回 `Err`；生成的 TLE 可被 `sgp4` 0.2.x 解析 |
| `backend/src/link.rs` | 3 | FSL 独立公式黄金值（2.2 GHz/1 GHz/12 GHz × 100–2000 km，偏差 ≤ 1e-6 dB）；FSL 字段与大气、方向图隔离；报告窗口均值与逐点算术平均一致（≤ 1e-9 dB） |

确定性与离线约束：

- 全部测试在无数据库、无外网、不读取 `backend/.env` 的条件下运行；时间上下文在未初始化时使用内置 LSK，UTC≈UT1 并给出既有告警。
- Access / 链路场景夹具的 TLE 由 `constellation::generate` 在固定历元 `2026-01-01T00:00:00Z` 生成，地面站取自同一轨道 t=600 s 的星下点，保证窗口内存在一次确定过境。
- 星座稳定性只断言 TLE 第一、二行；卫星 / 星座的 `Uuid::new_v4()` 不作为真值。
- 关键容差：Access 边沿 0.05 s、传感器边界 1e-9°、TLE 角度 1e-4°（字段精度 4 位小数）、FSL 1e-6 dB、窗口均值 1e-9 dB、轨道周期 1e-9 min。
- 本阶段未发现需要修正的生产内核缺陷；除测试代码外未改动传播、Access、覆盖、链路与前端。

CI 现状：仓库根目录仍无 `.github/workflows` 等项目级 CI，本阶段按要求不新建 CI，只以本地 `cargo test --offline` 作为验收必要步骤；若后续出现可用 CI，应把同一测试门接入。

---

## 11. 阶段 3 Access 定义与时间轴（2026-12-01）

阶段 3 把 Access 从「卫星–地面站的一次性任务」扩展为可保存的对象间分析。本节只记录与时间 / 参考系直接相关的实现约定。

### 11.1 Access 定义持久化

- 定义随场景数据存放在 `ScenarioData.access_definitions` 字段，作为场景 JSONB 的一部分保存，不新增数据表。
- 单条定义包含：`id`、`name`、`enabled`、`color`、`from` / `to`（`kind` 为 `satellite` / `ground_station` / `sensor`，`id` 为对象 id）、`start` / `end`（RFC3339）、`step_seconds`、`min_elevation_deg`、`azimuth_min_deg` / `azimuth_max_deg`、`min_range_km` / `max_range_km`、`lighting`（`none` / `sunlight` / `umbra`）、`occlude_earth`。
- 历史场景没有该字段时按空数组反序列化，不影响既有数据；后端 `validate()` 负责参与者类型、同类互斥、时间窗、步长与约束范围的校验。

### 11.2 `search_scalar` 时间轴

- 生产路径使用 `stkcraft-geocalc 0.2.2` 的 `finder::search_scalar` 搜索窗口边沿。回调自变量 `et` 的单位是 **TDB 秒、J2000 起算**，与 `TimeContext::et()` 一致。
- 回调内先由 `TimeContext::utc_from_et(et)` 还原 UTC，再换算为「距本次分析起点的 UTC 秒」，供 KST 传播器与阶段 1 统一帧使用；不手写闰秒表，也不混用两套时间轴。
- 窗口搜索步长取定义中的 `step_seconds`，边沿容差 1e-3 s；窗口端点距分析边界 1e-3 s 以内时钉到 0 / 总时长，避免出现零长窗口。
- 旧的固定步长二分实现保留为阶段 2 回归对照（`compute_access_sampled_legacy`），不参与生产调用。

### 11.3 地影模型与误差

- 光照约束使用圆柱本影近似：以太阳方向与地心距判断卫星处于日照还是地影，并计入太阳视半径（`tan 0.2666°`）带来的半影前过渡修正；**不计算半影亮度渐变，也不实现第二种太阳约束**（站日角 / 凌日角不在本阶段范围）。
- 地影边沿的时间不确定度与 `step_seconds`、卫星轨道高度相关；在 60 s 步长下，边沿位置误差量级与阶段 2 的 0.05 s 边界容差同源。需要更精细的边沿时应减小步长。
- 太阳方向沿用 `attitude::sun_direction_ecef` 的低精度实现（约 0.01°），未接入高精度太阳星历，也未链入 CSPICE。

### 11.4 CSV 时间列

Access CSV 同时输出 `start_utc` / `end_utc`（带 `Z` 的 RFC3339，供程序处理）与 `start_beijing` / `end_beijing`（`UTC+08:00`，格式 `YYYY-MM-DD HH:mm:ss`，供人工阅读），与界面结果表、时间线、播放时钟的北京时间显示保持一致。

### 11.5 测试门结果

同一命令 `cargo test --offline` 在阶段 3 结束后为 **49 项全部通过**：阶段 1 的 18 项、阶段 2 的 22 项保持不变，阶段 3 新增 9 项。

| 模块 | 新增测试数 | 覆盖主题 |
|------|-----------|----------|
| `backend/src/orbit.rs` | 6 | 卫星–卫星椭球遮挡（对穿 0 窗口 / 近距有窗口）、非法参与者组合拒绝、传感器参与者收窄星地窗口、距离约束收缩窗口、日照余量符号随地影几何变化、光照约束在长弧段上的窗口划分 |
| `backend/src/scenario.rs` | 3 | 旧场景缺省为空气组、定义默认值往返、非法定义被拒绝 |

仓库仍无项目级 CI，验收继续以本地 `cargo test --offline` 退出码 0 为准。

### 11.6 覆盖网格成本与上限（阶段 4）

- 网格上限保持 `MAX_COVERAGE_POINTS = 5_000`。点数为 `(纬度步数 + 1) × (经度步数 + 1)` 的等经纬计数，不做面积加权；超过上限时后端拒绝，并在错误信息中给出实际点数与上限。
- 填格主算法的成本由「网格点数 × 参与资产数 × 时间采样数」决定；卫星本体每个只传播一次并缓存位置 / 速度，传感器指向也只按时间缓存，与网格点无关。边沿细化只发生在符号变化处（每条区间最多两次二分），不会退化为全栅格窗口搜索。
- 实测口径：`coverage_grid_scale_is_within_time_budget` 在默认开发机上以约 861 个网格点、1 颗卫星、3 小时分析窗、60 s 步长（181 个采样）运行，耗时远低于测试内 30 s 预算。按线性估算，5 000 点、单资产、3 小时、60 s 步长的成本约为上述规模的 6 倍；多资产按资产数近似线性增长。
- 建议：需要 5 000 点级别时优先使用 60 s 或更大的 `step_seconds`；需要更细时间边沿时缩小区域或减少资产，而不是把步长降到秒级后仍铺满 5 000 点。传感器资产不额外增加传播成本，但每条采样都要计算一次视场余量。
- 三种基础 FOM 均复用合并区间与 `gap_statistics`：简单覆盖率为网格点数比例；平均 / 最大重访按合并区间内部空隙统计；N 重覆盖按同一时刻满足 `g > 0` 的资产数扫描得到，不使用「分时累计」的 `multi_covered_points` 冒充。
- 覆盖曲线按采样时刻对网格点去重：同一时刻多资产同时覆盖同一点只计一次，因此 `curve[].covered_points` 不超过 `total_points`、`coverage_ratio` 不超过 1；官方简单覆盖率仍为「至少覆盖一次的点数 / 总点数」。中区覆盖摘要与 AI 摘要均写明该口径为等经纬网格、点数比、未做面积加权，并给出平均 / 最大重访与 N 重覆盖字段。

---

## 12. 参考

- 阶段 1 计划书：`doc/KST_主流程加深_阶段1_开发计划书_v1.2.md`
- 整体计划：`doc/KST_主流程加深与专业工作台_整体开发计划_v1.2.md`
- Vallado, *Fundamentals of Astrodynamics and Applications*（TEME、GMST82、PEF）
- CelesTrak / Vallado SGP4-VER：<https://celestrak.org/publications/AIAA/2006-6753/faq.php>
- CelesTrak 使用政策：<https://celestrak.org/usage-policy.php>
- IERS `finals2000A.all`
- STKCraft-Geocalc golden：<https://github.com/spacelibres/STKCraft-Geocalc/blob/main/tests/golden/earth_orientation.csv>（MIT）
- ERFA 测试向量：<https://github.com/liberfa/erfa/blob/master/src/t_erfa_c.c>（BSD-3-Clause）

---

**文档结束**
