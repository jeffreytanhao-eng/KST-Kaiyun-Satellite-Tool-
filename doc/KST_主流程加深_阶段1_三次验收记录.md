# KST 阶段 1 三次验收记录

**验收依据**：
1. `D:\project\KST\doc\KST_主流程加深_阶段1_开发计划书_v1.2.md` 第 7 节（及第 3.9 节地面轨迹必须项）
2. `D:\project\KST\doc\KST_主流程加深_阶段1_二次验收跟进_v1.0.md`（与 `/workspace/kst-docs/KST_主流程加深_阶段1_二次验收跟进_v1.0.md` 同一份）

不以 TRAE 自称验收为通过证明。不以 v1.0 / v1.1 计划为标准。原 v1.2 计划书与整体计划 v1.2 本次未被修改（阶段 1 计划书时间戳仍为 2026-12-01 14:06:07 Asia/Shanghai，长度 27429 字节，不在 `git status` 的已修改列表中）。

**上次记录**：`/workspace/kst-docs/phase1-acceptance-notes-v2.md`。本文件为独立三次记录，未覆盖或修改 v1 / v2 记录，也未修改任何开发计划书。  
**代码状态**：工作区相对 `origin/main` 仍全部未提交。HEAD 仍为 `8f3bfe3`（2026-12-01 11:06:27 +0800，`feat: 测试阶段跳过登录页自动进入工作台`）。`SituationView.vue` 相对 HEAD 现为 +740 行（二次验收时约 +721）。本验收只读，未改产品源码，未提交、未部署；未读取或摘录 `backend/.env` 中的密钥值。  
**验收时间**：2026-12-01，时区 Asia/Shanghai（UTC+8）。

**TRAE 自验材料**：`doc/` 下未见单独的 TRAE 自验报告或新的 changelog。`doc/KST_时间与参考系说明.md` 已更新为文档版本 v1.2（文件时间 2026-12-01 16:29:11，21103 字节），变更栏写明“按二次验收 2.1–2.4 收尾”。将其视为待核主张，下文已对照代码与测试。二次验收记录与跟进文档仍是 15:44:13 放入 `doc/` 的 Supervisor 文件。

---

## 总体结论：有条件通过（CONDITIONAL PASS）

二次验收跟进文档第 2 节的四项必须开发项，在本次源码与测试复核中均已关闭，不再构成代码层面的未完成项。说明文档已按代码改正历元差与 AFSPC 表述，并补上工作台与地面轨迹专章。本地 `cargo test --offline` 现为 **18** 项全部通过（上次 15 项），新增 Geocalc TEME→J2000 golden 与 ERFA 的 GMST82 / 极移矩阵对照；SGP4-VER 已改经生产入口 `orbit::prepare` / `orbit::propagate_teme`。极移实现、地面轨迹三项布局、产品名 OSKT、登录自动进工作台的临时策略，均仍保持或已加强。

还不能改为干净通过，唯一未关上的验收门是**工作台目视核验**。v1.2 第 7 节最后一条，以及跟进文档第 3 节，要求对着运行界面确认底图加载与对齐、窗口拉伸后的留白、覆盖摘要位置、空场景、定位与日期格式等。验收时办公电脑上虽有 `kst-server` 进程，但本轮不能安全驱动用户图形界面，仓库中也没有本轮工作台截图，故不能把目视项记为通过。计算与文档问题已不是挡住阶段 1 的理由；在目视完成前，阶段 1 仍是有条件通过。

---

## 自二次验收以来落地的改动

- `TimeContext::minutes_since_epoch`：统一提供 SGP4 历元差（UTC 连续时间差、微秒精度、不含闰秒）；`orbit::propagate_teme` 改为调用该函数，不再在轨道模块内用毫秒直接相减。
- 生产路径改为 AFSPC 兼容模式：`Constants::from_elements_afspc_compatibility_mode` + `propagate_afspc_compatibility_mode`。
- `verification::sgp4_ver_matches_teme_vectors` 改为经 `orbit::prepare` 与 `orbit::propagate_teme`，用 TLE 历元加分钟数构造 UTC 时刻。
- 新增 `backend/tests/data/geocalc_teme_golden.csv`（取自 STKCraft-Geocalc `tests/golden/earth_orientation.csv` 的 `teme_inverse` 旋转块，MIT）及测试 `teme_rotation_matches_geocalc_golden`。
- `frames.rs` 新增 `gmst82_matches_erfa_reference`、`polar_motion_matrix_matches_erfa_reference`（ERFA `t_erfa_c.c` 公开向量，仅内联常量，不链接 ERFA）。
- Access 窗口、Space-Track 历元改为 `formatBeijingDateTime`；`formatUtcString` 已从 `SituationView.vue` 移除。`LinkPanel.vue`、`RadarPanel.vue`、`ReportPanel.vue` 同步改用同一函数。
- 《时间与参考系说明》升为文档 v1.2，新增第 6 章（四区工作台、对象树空态、视图切换、底图与投影、覆盖摘要、体验修复、时间显示、OSKT）。
- 地面轨迹布局与极移实现仍在，未见回退。

---

## 二次验收跟进清单（第 2 节）逐项结论

| 跟进项 | 状态 | 证据 |
|---|---|---|
| 2.1 独立 TEME→地固对照（Geocalc golden 或 satkit/ERFA 向量复核；内部 30 km 互比不能替代） | **已关闭**（有范围说明） | `verification::teme_rotation_matches_geocalc_golden` 用 5 个历元的 Geocalc `teme_inverse` 旋转块，与 `frames::teme_to_j2000_rotation` 逐元素比较，容差 1e-9，本次测试通过。`frames::tests::gmst82_matches_erfa_reference` 对 `JD_UT1=2453736.5` 与 ERFA `eraGmst82` 参考值比较，容差 5e-12 rad，通过。`polar_motion_matrix_matches_erfa_reference` 与 ERFA `eraPom00` 参考矩阵比较（文档与注释写明 `s'≈0`，省略约 1e-11 的 s' 交叉项），通过。这满足跟进项“Geocalc 源码仓 golden，或测试中用 ERFA 做向量复核”。残留：仍没有把某一 TEME 位置向量经完整 TEME→PEF→（可选极移）与 satkit `qteme2itrf` 做端到端比对；Geocalc golden 验证的是 TEME→J2000（数值路径岁差/章动），地球固连侧的独立对照是 GMST82 与极移矩阵分件。说明文档变更栏写“独立 TEME→地固对照”，正文表格则写得更准确。内部 `teme_frame_paths_agree_within_frame_bias`（30 km）仍保留，只作框架差记录，不再当作独立对照。无 satkit 依赖，符合既有评估。 |
| 2.2 对齐 SGP4 主路径与验证，并改正说明文档中不成立的句子 | **已关闭** | `orbit.rs` 约 252–272 行：生产 `prepare` / `propagate_teme` 使用 AFSPC 兼容模式，历元差经 `TimeContext::minutes_since_epoch`（`time.rs` 约 297–309 行）。SGP4-VER 测试经同一入口，不再直接调用 crate 的 AFSPC API。说明文档已删除“chrono 毫秒历元差已不再是默认主路径”“历元差与 GMST 均由 TimeContext 给出”这类过满句子，改为如实写明：历元差是时间上下文提供的 UTC 连续时间差（仍基于 chrono、微秒、不含闰秒；跨闰秒须走 ET/TAI），且生产路径使用 AFSPC 兼容模式，不把该模式概括为整个 sgp4 crate。 |
| 2.3 补全说明文档中的工作台与地面轨迹 | **已关闭**（有小处不精确） | 说明文档现为 v1.2，适用代码已列入前端文件，第 6 章覆盖跟进项要求的四区布局、分析入口迁入右栏、对象树 Access/覆盖空态、三维/表/轨迹切换、底图路径与 TMS y 翻转、等距圆柱对齐、`meet` 留边、摘要在下方、体验修复、OSKT、时间格式现状。小处：6.1 把工作台概括为「标题栏 + 左栏 + 中区 + 右栏」，未把底部时间线写进该条结构句（6.7 仍提到播放时钟）；6.6「传感器提供近景视角」偏满，上次代码复核指出定位飞向母星且 `minimumZoomDistance = 500 km`，须目视确认；第 7 节 satkit 段仍有“后续若需要……可用 ERFA 在测试代码中离线比对”，而 ERFA 向量测试已经加入。这些不足以把 2.3 重新打开。 |
| 2.4 统一时间显示 | **已关闭** | 前端 `src` 下已无 `toLocaleString`、已无 `formatUtcString`。Access 窗口起止改为 `formatBeijingDateTime`（`SituationView.vue` 约 2043、2048 行）。Space-Track 历元经 `formatSpaceTrackEpoch`：无时区时按 UTC 补 `Z`，再显示北京时间（约 1262–1266、2440 行）。任务/协作/组织以及链路、雷达、报告生成时间同样使用该函数。后端接口与 CSV 仍为 UTC，说明文档 6.7 已写明。列头是否标注 `UTC+08:00` 取决于 i18n（`windowStart` / `windowEnd`），须目视确认，但不影响“不再用 UTC/`Z` 原样字符串与时间线混排”这一必须项。 |

跟进文档第 5 节“完成标准”中，与代码和测试相关的条款已满足；与“可在运行界面中核对”相关的条款见下节，仍为未核验。

---

## v1.2 第 7 节必须项（相对二次验收的变化）

上次已通过且本轮未见回退的项（时间上下文接入主路径、参考系标注、无 EOP 提示、EOP 加载、不称 HPOP、satkit 评估、主路径仍可用、前端不承担分析换帧、四区工作台代码、分析入口迁入、对象树空态、地面轨迹三项代码、产品名 OSKT、任务列表已不用美式 `toLocaleString`）仍视为通过或维持上次结论。下列为需更新或仍部分通过的项：

| 必须项 | 本次状态 | 说明 |
|---|---|---|
| 主路径不再用互不相干的 chrono + 简化 GMST 作为默认实现 | 通过 | GMST 仍由 TimeContext 基于 UT1 给出。SGP4 历元差已收到 `TimeContext::minutes_since_epoch`。实现仍用 chrono 的 UTC 连续差，但已集中、并在文档中写清不含闰秒的边界。 |
| TEME→地固系已实现且有自动化对照；无主路径 `pxform("TEME", …)` | 通过 | 仍无 `pxform("TEME"`。独立对照见 2.1。极移仍施加于 `teme_to_pef`。 |
| `cargo test` 含 SGP4-VER、二体、J2、有/无 EOP | 通过 | 见测试节；SGP4-VER 已走生产入口。本次 18 项全部通过。 |
| 场景列表可区分；时间格式一致；产品名统一 | 通过（待目视） | 时间格式代码已统一为北京时间。OSKT 未改回混用。 |
| 地面轨迹底图、占满中区、摘要在下方 | 通过（代码仍在，待目视） | `baseMapTiles`、`track-view` 纵向铺满、`.track-coverage` 在地图下方，`preserveAspectRatio="xMidYMid meet"` 仍在。 |
| Supervisor 可通过测试、说明文档抽检及工作台界面核验完成验收 | 部分通过 | 测试与文档抽检已做。工作台目视未做，本条不能勾完。 |

---

## 极移、登录、历史计划书、Git

- **极移**：仍关闭。`PolarMotionTable`、`propagate_state` 传入 `polar_motion_radians`、`polar_motion_tilts_pef_position` 与 finals 解析测试均在，且本次测试通过。
- **登录自动进工作台**：仍保持不变。`frontend/src/router`、`frontend/src/stores/auth.ts` 未出现在改动列表；`SituationView.vue` 约 1292 行仍有「测试阶段跳过登录页，退出登录入口暂时隐藏」。
- **Phase 2 / Phase 3 v1.0 计划书**：仍各只有 2 行“HPOP 风格”改为“初步数值积分、不等同 HPOP”。只记录，未还原、未再改。是否纳入提交由 Jeffrey 决定。
- **Git**：HEAD `8f3bfe3`，分支 `main`，与 `origin/main` 一致，工作区改动均未提交。新增未跟踪文件包括 `backend/tests/data/geocalc_teme_golden.csv`、`backend/src/{frames,time,verification}.rs`、`frontend/src/utils/time.ts` 及各阶段计划/说明/二次验收文档。本轮新改的已跟踪文件还包括 `LinkPanel.vue`、`RadarPanel.vue`、`ReportPanel.vue`。

---

## 测试结果

**命令**：办公电脑 `LAPTOP-F2L2DTF0`，目录 `D:\project\KST\backend`，工具链 `stable-x86_64-pc-windows-gnu`。

```text
cargo test --offline
```

**时间**（Asia/Shanghai）：开始 2026-12-01 16:58:07，结束 16:58:18，约 10.9 s。其中编译 9.45 s，测试 0.07 s。  
**退出码**：0。PowerShell 将 cargo 写到 stderr 的进度与 warning 显示为 `NativeCommandError`，不是测试失败。

**结果**：`running 18 tests`，**18 passed；0 failed；0 ignored；0 measured；0 filtered out**。

相对二次验收新增并通过：

- `frames::tests::gmst82_matches_erfa_reference`
- `frames::tests::polar_motion_matrix_matches_erfa_reference`
- `verification::teme_rotation_matches_geocalc_golden`

`verification::sgp4_ver_matches_teme_vectors` 仍通过，且已改为生产入口。其余原有测试（二体、J2、EOP/GMST、极移解析、框架差、数值初值等）均仍为 ok。

编译告警 2 条仍在既有 `backend/src/policy.rs`（未使用字段与函数），与本阶段无直接关系。未跑前端自动化测试，未用完整 IERS 文件做启动加载试验。测试离线。

依赖：`stkcraft-time 0.2.1`，`stkcraft-geocalc 0.2.2`，`sgp4 0.2.x`（lock 中仍为 0.2.1），无 satkit，无 sgp4 2.x。`Cargo.toml` 仅增加 dev-dependency `toml = "0.8"`，与上次相同。

---

## 说明文档与代码

文档 `doc/KST_时间与参考系说明.md`（v1.2，16:29:11）与当前代码总体一致，二次验收指出的不成立表述已改正，工作台第 6 章已补上。上文 2.1 / 2.3 中的用词过满或小处遗漏（变更栏“TEME→地固”、6.1 未点明底栏时间线、satkit 段“后续若需要 ERFA”、6.6 近景措辞）建议在下次改说明时顺手收紧，不必为此重开必须开发项，也不要去改计划书。

---

## 目视状态：尚未核验

未启动或操作用户图形界面。验收过程中曾观察到 `D:\project\KST\backend\target\debug\kst-server.exe` 在运行，但不能据此判断浏览器里的工作台已打开，也没有本轮界面截图。因此跟进文档第 3 节 10 条仍全部待 Jeffrey 或后续对着运行界面核对，尤其是：

1. 地面轨迹 Natural Earth 底图是否实际出现、压暗后是否可辨；
2. 轨迹与播放头是否与海岸线/经纬网对齐，跨 180° 是否正确断开；
3. 中区放大后是否不再是小缩略图，`meet` 留边是否可接受；
4. 覆盖摘要是否在地图正下方，空态是否没有把地图压成细缝；
5. 图上不能编辑对象；
6. 空场景地球、定位距离、传感器近景；
7. 同名场景、日期时间是否已全部为北京时间格式，不再出现美式写法；
8. 顶栏 OSKT，中英文布局；
9. Access / 覆盖 / 传播对比 / 报告仍能跑通，无 EOP 时有提示；
10. 启动后仍自动进入工作台，且无退出登录入口。

---

## 提交前仍须 Jeffrey 决定

- 历史 `doc/KST_Phase2_开发计划书_v1.0.md`、`doc/KST_Phase3_开发计划书_v1.0.md` 的两处 HPOP 用词清理是否纳入本次提交。不要再改这两份历史计划的其它内容。
- 全部改动仍未提交。建议在完成目视核验后再把阶段 1 合入主线。

---

## 附录

- 未改项目源码与任何开发计划书，未提交，未部署，未读取密钥值，未覆盖 v1 / v2 验收记录。
- 未做前端构建或 E2E，未在浏览器中操作工作台。
