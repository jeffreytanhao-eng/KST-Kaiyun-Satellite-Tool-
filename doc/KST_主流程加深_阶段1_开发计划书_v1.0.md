# KST 主流程加深 阶段 1 开发计划书（严格实施版）

**版本**: v1.0  
**日期**: 2026-12-01  
**所属周期**: 《KST 主流程加深与专业工作台 整体开发计划》v1.0  
**前置条件**: 整体计划已确认；本阶段不依赖阶段 2–5 的功能，但本阶段的对照测试须可被阶段 2 纳入同一验收门。  
**目标**: 统一 SGP4、初步数值传播、Access 与覆盖所使用的时间和参考系，建立可重复对照，并写清适用边界。  
**强制原则**:
- 不得因本阶段改造导致现有传播、Access、覆盖、报告等主路径不可用。
- 所有时间转换、帧转换与轨道传播计算必须在 Rust 后端完成，前端只展示后端结果。
- 必须使用已锁定的 `stkcraft-time 0.2.1` 与 `stkcraft-geocalc 0.2.2` 完成本阶段必须项，不得无理由改用另一套时间库作为主路径。
- 所有“必须”项未完成不得宣称阶段 1 完成，不得自行缩减对照测试后声称通过。
- 数值传播器继续称为「初步数值传播器」，禁止在代码注释、API、界面、报告或文档中称为 HPOP，或暗示已对等 STK HPOP。
- 如对任何必须项有异议，须先提交变更说明并经 Supervisor 确认。

---

## 1. 阶段 1 总体目标

阶段 1 结束后，产品应做到：

- SGP4、初步数值传播、Access、覆盖共用同一时间上下文（闰秒 LSK，可选 EOP/UT1），不再由 `chrono` Unix 毫秒与简化 GMST 各算各的。
- 参考系路径被明确区分并在文档与 API 中写清：
  - SGP4：TEME →（基于 UT1 的 GMST，可选极移）→ ITRF/PEF 类地固系；
  - 开普勒演示 / 初步数值积分：先规定惯性系（如 J2000），再使用 Geocalc 已支持的地球定向转换。
- 具备可重复的自动对照：SGP4-VER（只比 TEME）、二体解析解、J2 量级、有/无 EOP 时的时间与 GMST 差异量级。
- 文档（及报告或界面中的简要说明）给出适用轨道、适用期限，以及无 EOP、无极移时的误差边界。

本阶段**不**改造 Access/覆盖算法，**不**做工作台改版，**不**升级力模型。但 Access、覆盖、数值传播的**调用入口**必须改用新的时间与帧上下文，避免下一阶段仍走旧路径。

---

## 2. 功能范围与优先级

| 优先级 | 功能模块 | 必须/可选 | 说明 |
|--------|----------|-----------|------|
| **P0** | 共享时间上下文 | 必须 | 以 `stkcraft-time` 为唯一主路径时间源，统一 UTC/TAI/TT/ET/UT1 |
| **P0** | 主路径接入 | 必须 | `orbit.rs`、`numerical.rs` 及 Access/覆盖所用传播入口改用该上下文 |
| **P0** | 参考系分道 | 必须 | SGP4 与 J2000/IAU_EARTH 路径分开，禁止不加限定地统称「ECEF」 |
| **P0** | TEME→地固系 | 必须 | 在 KST 内实现 Vallado 路径，或对照后谨慎复用 satkit；禁止调用未公开的 `pxform("TEME", …)` |
| **P0** | SGP4-VER 对照 | 必须 | 公开验证集上只比较 TEME 位置/速度 |
| **P0** | 二体与 J2 对照 | 必须 | 二体解析解；J2 量级对照（解析或 GMAT/Orekit 量级，不与 HPOP 比） |
| **P0** | 误差与术语文档 | 必须 | 适用边界、无 EOP/无极移误差说明；统一「初步数值传播器」用语 |
| **P1** | 可选 EOP 加载 | 必须 | 生产可加载 IERS `finals2000A.all`（或等价 finals 文件）得到 UT1 与极移；测试可用夹具 |
| **P1** | 报告/接口标注 | 必须 | 输出坐标时标注参考系；无 EOP 时给出简要误差提示 |
| **P2** | 向 SpaceLibre 反馈 | 可选 | 可记录希望 Geocalc 公开 TEME 帧，但不作为本阶段完成条件 |

---

## 3. 详细功能要求（必须严格执行）

### 3.1 共享时间上下文（P0）

**要求**：

- 在 `backend` 抽取可被 `orbit.rs`、`numerical.rs`、`space.rs` 以及 Access/覆盖计算共同持有的时间上下文（可扩展现有 `space.rs` 中的 `SpaceContext`，但必须真正被轨道主路径使用，不能只留在演示模块）。
- 时间上下文至少持有：
  - `stkcraft_time::LeapSecondTable`（生产优先 `from_lsk` 加载官方/部署的 LSK；测试可用 `builtin()`，即 `naif0012.tls` 快照）；
  - 可选 `stkcraft_time::EopTable`；
  - 推荐经 `stkcraft_time::contract::TimeContext` 输出 `NaifEt`。
- SGP4 历元差、GMST、数值积分步长时间、Access/覆盖采样与窗口搜索使用的历元，全部由该上下文给出。
- 替换 `orbit.rs` 中用 `chrono` 直接计算 SGP4 `minutes_since_epoch` 以及 `gmst_radians` 的主路径。GMST 必须基于 UT1；有 EOP 时使用 time 库的 UTC↔UT1 能力（如 `convert::utc_to_ut1` / `ut1_minus_utc`）。
- 无 EOP 时允许退化为「UTC≈UT1」，但必须在文档和报告/接口说明中写明该假设及误差边界，禁止静默当作精密 UT1。

**禁止**：

- 禁止主路径继续混用两套互不相干的时间约定。
- 禁止运行时为取 UT1 而随意高频访问外网；EOP/LSK 须可离线部署。
- 禁止把演示用的 `space.rs` 转换直接当作 SGP4 已完成统一。

### 3.2 参考系分道与坐标 API（P0）

**要求**：

- 文档和 Rust API/注释中明确两套路径，输出字段或类型名应能区分，而不是都叫「ECEF」：
  1. **SGP4 路径**：传播结果先在 TEME 下给出；转到地固系时使用本节 3.3 的 TEME 变换（GMST 基于 UT1，可选极移）。
  2. **开普勒演示 / 初步数值积分路径**：状态在规定的惯性系（推荐 J2000）中积分或解析传播，地固转换使用 `stkcraft_geocalc::Frames::pxform_with_derivative("J2000", "IAU_EARTH", et, Some(&pck))` 等已公开、已在 `space.rs` 使用的能力。
- 大地坐标转换继续使用已接入的 `stkcraft_geocalc` 能力（如 `to_coordinates` / `CoordinateSystem::Geodetic`）。地球 PCK 可继续使用现有内联或可部署文本（如已有 `EARTH_PCK`）。
- 现有 `orbit.rs` 的简化 `gmst_radians` / `teme_to_ecef`（IAU 1982 GMST、把 UTC 当 UT1、速度未扣除地球自转等已知简化）不得再作为默认主路径。若暂时保留，只能作为对照或特性开关，默认关闭，并在注释中标明「已弃用的简化实现」。

**禁止**：

- 禁止把 `J2000 → IAU_EARTH` 直接套到 SGP4 主路径，当作 TEME 地固系。
- 禁止在接口、CSV、报告中继续输出不加参考系限定的「ECEF」。

### 3.3 TEME → 地固系（P0）

**现状约束（必须遵守）**：

- `stkcraft-geocalc 0.2.2` 内部存在 TEME 变换与相关 golden，但 `earth_orientation::teme` 为 `pub(crate)`，内置帧表没有名为 `TEME` 的公开帧。
- **禁止**编写或合并 `Frames::pxform("TEME", "ITRF93")` 这类尚未被公开 API 支持的调用作为主实现。`ITRF93` 即使在帧表中，通常也依赖地球二元 PCK，不得假定开箱即用。

**要求**：

- 在 KST 中实现 Vallado 所述 TEME→PEF/ITRF 类变换（GMST82 + 可选极移），或在完成对照后谨慎使用 `satkit::frametransform::qteme2itrf`（MIT OR Apache-2.0）。
- 若引入 `satkit` 依赖，必须在实现说明中写清：仅用于帧变换（及可选对照），不替代 `stkcraft-time` 作为时间源，不把 satkit 传播器改成 KST 默认传播器，避免与 Geocalc 帧栈双轨失控。
- 必须用下列数据做回归（至少一组自动化测试）：
  - Geocalc 仓库中可合法使用的 golden（如 `tests/golden/earth_orientation.csv`、`tests/golden/sgp4_teme.csv`，遵守其 MIT 仓库与数据说明）；
  - 以及 satkit 或 ERFA 中可复核的量级/向量对照。
- 变换须同时处理位置；速度转换必须写清是否扣除地球自转、结果落在哪个坐标系。现有实现中“速度未扣除地球自转”的问题不得原样带进默认主路径。

### 3.4 对照测试（P0）

必须新增可重复的 `cargo test`（建议放在 `backend/tests/`，测试数据放在 `backend/tests/data/` 或同等目录，并在文档中注明来源与使用条款）：

1. **SGP4-VER（只比 TEME）**  
   - 使用 Vallado/CelesTrak 配套验证集（常见文件 `SGP4-VER.TLE`、`tcppver.out`）。  
   - 比较 `sgp4` crate（当前锁定 0.2.x）输出的 TEME 位置/速度与参考向量。  
   - **先不掺帧转换**，以免把传播误差和帧误差混在一起。  
   - 不得在本阶段把 `sgp4` 升级到 2.x。

2. **二体解析解**  
   - 将现有 `space.rs` 开普勒演示逻辑提升为测试（周期、半径/能量或位置闭合精度）。  
   - 明确该测试属于 J2000（或文档规定的惯性系）路径，不属于 SGP4/TEME 路径。

3. **J2 量级**  
   - 对初步数值传播器的 J2 项做量级或解析/参考对照（可采用公开解析量级，或与 GMAT/Orekit 的二体+J2 结果比量级）。  
   - 禁止用「接近 STK HPOP」作为判据。

4. **时间与 GMST/UT1**  
   - 有/无 EOP 夹具时，检查 UT1-UTC 与 GMST 差异处于合理量级；  
   - 至少固定一组已知历元的回归值，避免测试随机器时区变化。

测试数据须离线入库或在文档中给出可重复的获取步骤。使用 CelesTrak 时须遵守其使用政策与限频，禁止把实时星历整目录塞进发行包。IERS、NAIF 数据不是 MIT，不得再许可为自有代码。

### 3.5 可选 EOP 加载与误差说明（P1，必须交付）

**要求**：

- 支持从配置路径或环境变量加载 IERS finals 格式 EOP（推荐 `finals2000A.all`）。time 仓库若提供 `tools/fetch_eop.py` 或 `EopTable::from_finals2000a*`，应优先复用，不要另造不兼容格式。
- 默认行为（无文件）必须安全、可启动，并进入「UTC≈UT1、无极移」模式，同时在：
  - `doc` 或 `backend` 说明文档（本阶段必须新增或更新一篇简短说明，例如 `doc/KST_时间与参考系说明.md`）；
  - 分析报告或 API 元数据中的简要提示；  
  写明该模式的适用性与误差边界。
- 误差说明至少应覆盖：无 EOP 时 DUT1 与极移可能造成的地固系位置误差量级（应用测试或文献量级给出范围，并注明取决于历元与轨道高度，禁止虚构精确到米的未验证数字）。若本阶段实测了简化旧实现与新实现的差异，应把测量方法和结果写入说明文档。

### 3.6 术语、接口标注与文档（P0 / P1）

**要求**：

- 全面检索后端、前端和 `doc` 中将数值传播器称为 HPOP 的文案，改为「初步数值传播器」或等价准确名称。
- 传播、Access、覆盖、CSV、报告中凡输出地固系或惯性系坐标，须标注参考系名称（如 TEME、J2000、ITRF/PEF 类地固系，名称与实现一致即可）。
- 新增或更新说明文档，内容至少包括：时间尺度、LSK/EOP 来源与加载方式、两套参考系路径、TEME 变换假设、测试如何运行、适用轨道与期限。

---

## 4. 技术与架构约束

1. **依赖版本（锁定，除非 Supervisor 书面同意）**：
   - `stkcraft-time = "0.2.1"`
   - `stkcraft-geocalc = "0.2.2"`
   - `sgp4` 保持现有 0.2.x，不升级到 2.x
2. **计算位置**：时间、帧、传播全部在 Rust。禁止用前端 JS 重算 GMST 或 TEME 变换后当作分析真值。
3. **现有模块落点（以仓库当前结构为准，实现时可等效调整但须在说明中记录）**：
   - `backend/src/space.rs`：已有 `stkcraft-time` / `geocalc` 的演示级使用，可扩展但不得充当唯一接入点。
   - `backend/src/orbit.rs`：`gmst_radians`、`teme_to_ecef`、`propagate_state`、Access/覆盖入口，必须改挂新上下文。
   - `backend/src/numerical.rs`：积分时间与输出坐标必须改挂新上下文，并标明惯性系。
   - `backend/Cargo.toml` / `Cargo.lock`：记录任何新增依赖（如 satkit）及理由。
4. **性能**：时间上下文应可复用，禁止每个采样点重新解析 LSK/EOP 文件。
5. **数据部署**：LSK、EOP、PCK、SGP4-VER 夹具的路径与默认行为必须可在无外网环境下运行测试（至少内置或随仓库提供允许分发的最小夹具）。

---

## 5. 推荐开源与数据（强制评估并记录）

| 类别 | 项目 / 数据 | 用途 | 本阶段要求 |
|------|-------------|------|------------|
| 时间 | `stkcraft-time` 0.2.1 | 主时间源 | **必须采用** |
| 坐标 / 搜索 | `stkcraft-geocalc` 0.2.2 | 公开坐标 API、后续窗口搜索预留 | **必须采用**（本阶段用坐标与对照；不要求完成 Access 改造） |
| 传播 | `sgp4` 0.2.x | TLE → TEME | **维持现有版本** |
| 帧对照/可选实现 | [satkit](https://github.com/ssmichael1/satkit) | TEME↔ITRF 对照或谨慎复用 `qteme2itrf` | **必须评估**；采用或对照须写入说明 |
| 对照 | [ERFA](https://github.com/liberfa/erfa) / SOFA | 时标与帧的独立复核 | 建议用于对照，不强制链接进发行 |
| 验证数据 | Vallado/CelesTrak SGP4-VER | TEME 向量 | **必须采用**（遵守来源条款与 CelesTrak 使用政策） |
| EOP | IERS `finals2000A.all` | UT1、极移 | **必须支持加载** |
| 仅参考 | Orekit、GMAT | J2/二体量级 | 可选对照，禁止改写成 Java 或引入 GMAT 为运行依赖 |
| 禁止 | nyx-space（AGPL）、hifitime 作为第二套主时间源、CSPICE 链接进发行 | — | **不得依赖** |

评估结论写在阶段实现说明或 `doc` 短文中即可，但不可省略 satkit 一项。

---

## 6. 开发顺序（强制建议）

1. 建立共享时间上下文（LSK，测试用 `builtin`）。
2. 将 `orbit.rs` / `numerical.rs` 的历元与采样时间切换到该上下文；SGP4 的 `minutes_since_epoch` 先在 TEME 路径上跑通。
3. 实现 TEME→地固系（含速度约定），用 golden / satkit / ERFA 对照。
4. 接入 SGP4-VER（只比 TEME）。
5. 提升二体解析测试；补充 J2 量级测试。
6. 实现 EOP 可选加载；补有/无 EOP 的 GMST/UT1 测试。
7. Access/覆盖/报告出口改用同一上下文，并标注参考系。
8. 撰写《时间与参考系说明》，清理 HPOP 误称与含糊「ECEF」文案。
9. 全量 `cargo test` 与主路径回归（现有传播/Access/覆盖调用仍能完成，结果差异须可解释）。

---

## 7. 验收标准（全部满足方可通过）

- [ ] 存在被 `orbit.rs`、`numerical.rs` 及 Access/覆盖入口共同使用的时间上下文，主路径不再用互不相干的 `chrono` + 简化 GMST 作为默认实现。
- [ ] SGP4 路径与 J2000/IAU_EARTH 路径在文档和 API 中已分开，输出坐标带参考系标注。
- [ ] TEME→地固系已实现且有自动化对照；代码中不存在作为主路径的 `pxform("TEME", …)`。
- [ ] `cargo test` 包含：SGP4-VER TEME 对照、二体解析解、J2 量级、有/无 EOP 的时间/GMST 量级或固定历元回归。
- [ ] 无 EOP 时可正常运行，并在说明文档与报告/API 中提示「UTC≈UT1」及误差边界。
- [ ] 支持从配置或环境变量加载 IERS finals EOP。
- [ ] 数值传播器在代码、界面与文档中均不称为 HPOP。
- [ ] 已评估 satkit 并记录采用或仅对照的理由。
- [ ] 现有传播、Access、覆盖、报告主路径仍可用；若数值结果相对旧实现发生变化，须在说明中解释原因（帧或时间修正），不得 silently 忽略。
- [ ] 前端未承担分析用帧转换；本阶段无工作台大改，也无新的专业模块。
- [ ] Supervisor 可在本地通过 `cargo test` 与文档抽检完成验收。

---

## 8. 明确禁止事项

- 禁止把本阶段做成「只接入 crate、主路径仍走旧 `teme_to_ecef`」。
- 禁止调用 Geocalc 未公开的 TEME 帧名 API 作为默认实现。
- 禁止将数值传播器宣传为 HPOP，或引入球谐重力、第三体、光压、潮汐、协方差等 HPOP 级力模型。
- 禁止升级 `sgp4` 到 2.x。
- 禁止整库接入 `STKCraft-SpaceEnv`、使用空仓库 `STKCraft-MathLib4`、将技术栈替换为 `STKCraft_web`。
- 禁止依赖 nyx-space，或将 CSPICE 链接进产品。
- 禁止把 Access 通用化、CoverageDefinition、工作台改版并入本阶段作为完成条件（可预留接口，但不得扩大必须项）。
- 禁止修改登录临时调试策略。
- 禁止复制 STK Help 原文或专有示例作为文档。
- 禁止擅自缩减必须项后宣称阶段 1 完成。

---

## 9. 评审节点

| 节点 | 检查重点 | 不通过处理 |
|------|----------|------------|
| 阶段 1 中期 | 时间上下文已挂到 `orbit.rs`/`numerical.rs`；TEME 对照或 SGP4-VER 至少一项可运行 | 不得开始文案清理了事，须先补测试 |
| 阶段 1 结束 | 第 7 节全部验收标准 | 整改后重新验收；未通过不得开始阶段 3 的 Access 加深 |

阶段 2（最小测试网）可在本阶段测试骨架上扩展 Access/视场/Walker/FSL，但阶段 1 本身必须先完成时间与参考系对照。

---

## 10. 参考与附录

- 整体计划：`doc/KST_主流程加深与专业工作台_整体开发计划_v1.0.md` 第 4.1、第 6 节
- 现有代码基础：`backend/src/space.rs`、`backend/src/orbit.rs`、`backend/src/numerical.rs`、`backend/Cargo.toml`
- 时间与坐标：`stkcraft-time` 0.2.1、`stkcraft-geocalc` 0.2.2
- 验证数据：CelesTrak / Vallado SGP4-VER 说明 <https://celestrak.org/publications/AIAA/2006-6753/faq.php> ；CelesTrak 使用政策 <https://celestrak.org/usage-policy.php>
- EOP：IERS `finals2000A.all`；优先复用 stkcraft-time 的加载接口
- 帧对照：satkit、ERFA
- Supervisor 验收：以本计划书第 7 节为准，在 TRAE 宣布完成后进行

---

**文档结束**

本计划书为阶段 1 强制执行依据。TRAE 开发过程中如需调整必须项、依赖版本或参考系方案，须先提交变更说明并经 Supervisor 确认，不得自行降级对照测试或恢复简化帧作为默认实现。
