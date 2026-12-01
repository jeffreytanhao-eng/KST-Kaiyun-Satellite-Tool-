//! 阶段 1 自动化对照测试。
//!
//! 数据来源与条款：
//! - `tests/data/sgp4_ver.toml` 为 Vallado/CelesTrak **SGP4-VER** 验证集，
//!   取自 MIT 许可的 `sgp4` crate 测试夹具（`test_cases.toml`）；本测试只比较
//!   TEME 位置/速度，不掺入任何帧转换，也不把实时星历整目录打包。
//! - J2 对照使用公开的 J2 解析表达式，仅比较量级，不与 HPOP 比较。
//! - 帧一致性对照使用 `stkcraft-geocalc` 的 `J2000 → IAU_EARTH` 公开能力。
//! - 独立 TEME→J2000 对照使用 `tests/data/geocalc_teme_golden.csv`，数据取自
//!   [STKCraft-Geocalc](https://github.com/spacelibres/STKCraft-Geocalc) 的
//!   `tests/golden/earth_orientation.csv`（MIT 许可，golden 由 CSPICE `zzteme`
//!   校验）；本测试只取 `teme_inverse` 行的旋转块，不调用 Geocalc 私有模块。
//! - GMST82 与极移矩阵对照使用 ERFA 公开测试向量（`liberfa/erfa`
//!   `src/t_erfa_c.c`，BSD-3-Clause），向量见 `frames.rs` 内联测试。

use chrono::{TimeZone, Utc};
use serde::Deserialize;
use crate::numerical;
use crate::orbit;
use crate::time;

#[derive(Deserialize)]
struct TestCases {
    list: Vec<TestCase>,
}

#[derive(Deserialize)]
struct TestCase {
    line1: String,
    line2: String,
    states: Vec<State>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum State {
    Ok {
        time: f64,
        position: [f64; 3],
        velocity: [f64; 3],
        #[allow(dead_code)]
        date: Option<toml::value::Datetime>,
    },
    Err {
        time: f64,
        error: String,
    },
}

/// SGP4-VER：只比较 TEME 位置与速度。
///
/// 与生产路径一致：经 `orbit::prepare`（AFSPC 兼容模式）初始化，再调用
/// `orbit::propagate_teme`；测试只构造 UTC 时刻，历元差由时间上下文给出。
#[test]
fn sgp4_ver_matches_teme_vectors() {
    let cases: TestCases =
        toml::from_str(include_str!("../tests/data/sgp4_ver.toml")).expect("解析 SGP4-VER 夹具");
    let mut compared = 0usize;
    for case in &cases.list {
        let satellite: crate::scenario::SatelliteObject = serde_json::from_value(
            serde_json::json!({
                "id": "sgp4-ver",
                "name": "SGP4-VER",
                "tle_line1": case.line1,
                "tle_line2": case.line2,
            }),
        )
        .expect("构造验证卫星");
        let (elements, constants) = orbit::prepare(&satellite).expect("生产路径初始化 SGP4");
        let epoch = chrono::DateTime::<Utc>::from_naive_utc_and_offset(elements.datetime, Utc);
        for state in &case.states {
            match state {
                State::Ok {
                    time,
                    position,
                    velocity,
                    ..
                } => {
                    let target =
                        epoch + chrono::Duration::microseconds((*time * 60.0 * 1e6).round() as i64);
                    let (actual_position, actual_velocity) =
                        orbit::propagate_teme(&elements, &constants, target)
                            .expect("验证集状态应可传播");
                    for index in 0..3 {
                        assert!(
                            (position[index] - actual_position[index]).abs() < 1e-6,
                            "TEME 位置偏差：{position:?} vs {actual_position:?}"
                        );
                        assert!(
                            (velocity[index] - actual_velocity[index]).abs() < 1e-9,
                            "TEME 速度偏差：{velocity:?} vs {actual_velocity:?}"
                        );
                    }
                    compared += 1;
                }
                State::Err { time, error } => {
                    let target =
                        epoch + chrono::Duration::microseconds((*time * 60.0 * 1e6).round() as i64);
                    match orbit::propagate_teme(&elements, &constants, target) {
                        Ok(_) => panic!("验证集期望传播失败，但实际成功"),
                        Err(actual) => assert!(
                            actual.contains(error),
                            "传播错误不符：{actual} vs {error}"
                        ),
                    }
                }
            }
        }
    }
    assert!(compared > 100, "SGP4-VER 有效状态过少：{compared}");
}

/// 独立对照：TEME→J2000 旋转与 Geocalc golden 一致。
///
/// 数据为 `tests/data/geocalc_teme_golden.csv` 中的 `teme_inverse` 旋转块，
/// 来源与许可见文件头。该对照不经过本项目任何内部互比，直接验证岁差/章动
/// 实现与公开 golden 的逐元素一致性。
#[test]
fn teme_rotation_matches_geocalc_golden() {
    let mut compared = 0usize;
    for line in include_str!("../tests/data/geocalc_teme_golden.csv").lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("et,") {
            continue;
        }
        let mut fields = line.split(',').map(str::trim);
        let et: f64 = fields.next().expect("缺少 et").parse().expect("et 非数值");
        let mut expected = [[0.0_f64; 3]; 3];
        for row in &mut expected {
            for value in row {
                *value = fields
                    .next()
                    .expect("缺少矩阵元素")
                    .parse()
                    .expect("矩阵元素非数值");
            }
        }
        let actual = crate::frames::teme_to_j2000_rotation(et);
        for i in 0..3 {
            for j in 0..3 {
                assert!(
                    (actual[i][j] - expected[i][j]).abs() < 1e-9,
                    "TEME→J2000 与 golden 不符（et={et}, [{i}][{j}]）：{} vs {}",
                    actual[i][j],
                    expected[i][j]
                );
            }
        }
        compared += 1;
    }
    assert!(compared >= 3, "Geocalc golden 行数过少：{compared}");
}

/// J2 摄动量级：赤道处 J2 与中心引力之比应约为 `1.5·J2·(Re/r)²`。
#[test]
fn j2_acceleration_has_expected_magnitude() {
    let satellite: crate::scenario::SatelliteObject = serde_json::from_value(serde_json::json!({
        "id": "test",
        "name": "test",
        "tle_line1": "1 00005U 58002B   00179.78495062  .00000023  00000-0  28098-4 0  4753",
        "tle_line2": "2 00005  34.2682 348.7242 1859667 331.7664  19.3264 10.82419157413667"
    }))
    .expect("构造测试卫星");

    let position = [7_000.0, 0.0, 0.0];
    let velocity = [0.0, 7.5, 0.0];
    let now = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();

    let with_j2 = numerical::acceleration(position, velocity, now, &satellite, true, false)
        .expect("J2 加速度");
    let without_j2 = numerical::acceleration(position, velocity, now, &satellite, false, false)
        .expect("二体加速度");

    let central = without_j2[0];
    let j2 = with_j2[0] - central;
    let ratio = (j2 / central).abs();
    let expected = 1.5 * 1.082_626_68e-3 * (6_378.136_6_f64 / 7_000.0).powi(2);
    assert!(
        (ratio - expected).abs() < 1e-6,
        "J2 量级异常：{ratio} vs {expected}"
    );
}

/// TEME→PEF（GMST82）与 TEME→J2000→IAU_EARTH 应在同一量级一致。
///
/// 两条链路分别代表 SGP4 主路径与 J2000/IAU_EARTH 路径；若 TEME→J2000 的
/// 岁差/章动实现有误，误差会达到数十公里以上。
#[test]
fn teme_frame_paths_agree_within_frame_bias() {
    // 走生产入口，确保与 SGP4 主路径使用同一套 AFSPC 兼容模式。
    let satellite: crate::scenario::SatelliteObject = serde_json::from_value(serde_json::json!({
        "id": "frame-paths",
        "name": "frame-paths",
        "tle_line1": "1 00005U 58002B   00179.78495062  .00000023  00000-0  28098-4 0  4753",
        "tle_line2": "2 00005  34.2682 348.7242 1859667 331.7664  19.3264 10.82419157413667"
    }))
    .expect("构造测试卫星");
    let (elements, constants) = orbit::prepare(&satellite).expect("生产路径初始化 SGP4");
    let now = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();

    let (teme_position, teme_velocity) =
        orbit::propagate_teme(&elements, &constants, now).expect("TEME 状态");
    let gmst = time::shared().gmst_radians(now);
    let (pef_position, _) =
        crate::frames::teme_to_pef(teme_position, teme_velocity, gmst, None);

    let (j2000_position, j2000_velocity) = time::shared()
        .teme_to_j2000_state(teme_position, teme_velocity, now)
        .expect("TEME→J2000");
    let (iau_position, _) = time::shared()
        .j2000_to_iau_earth_state(j2000_position, j2000_velocity, now)
        .expect("J2000→IAU_EARTH");

    let error = ((pef_position[0] - iau_position[0]).powi(2)
        + (pef_position[1] - iau_position[1]).powi(2)
        + (pef_position[2] - iau_position[2]).powi(2))
    .sqrt();
    eprintln!("PEF 与 IAU_EARTH 位置差：{error:.3} km");
    // 该差值主要来自 IAU_EARTH 的简化极轴/本初子午线模型（旧式 W 角）与
    // TEME/GMST82 的框架差异，约 0.1° 量级；若岁差/章动实现有误会达到数十公里。
    assert!(error < 30.0, "帧链路偏差过大：{error} km");
}

/// 初步数值传播器初值应与 SGP4 在起点附近一致（J2000 与 TEME 的帧链路自洽）。
#[test]
fn numerical_seed_is_consistent_with_sgp4() {
    let satellite: crate::scenario::SatelliteObject = serde_json::from_value(serde_json::json!({
        "id": "test",
        "name": "test",
        "tle_line1": "1 00005U 58002B   00179.78495062  .00000023  00000-0  28098-4 0  4753",
        "tle_line2": "2 00005  34.2682 348.7242 1859667 331.7664  19.3264 10.82419157413667",
        "enable_j2": true,
        "enable_drag": false
    }))
    .expect("构造测试卫星");
    let start = Utc.with_ymd_and_hms(2024, 1, 1, 12, 0, 0).unwrap();
    let track = numerical::propagate(&satellite, start, 600.0, 60.0).expect("数值传播");
    assert!(!track.states.is_empty());
    assert_eq!(track.reference_frame, crate::frames::FRAME_NUMERICAL_EARTH);

    let (elements, constants) = orbit::prepare(&satellite).expect("SGP4 准备");
    let (teme_position, teme_velocity) =
        orbit::propagate_teme(&elements, &constants, start).expect("TEME");
    // 与数值初值使用同一条 TEME→J2000→IAU_EARTH 链路，验证初值换算自洽。
    let (j2000_position, j2000_velocity) = time::shared()
        .teme_to_j2000_state(teme_position, teme_velocity, start)
        .expect("TEME→J2000");
    let (expected, _) = time::shared()
        .j2000_to_iau_earth_state(j2000_position, j2000_velocity, start)
        .expect("J2000→IAU_EARTH");
    let seeded = track.states[0].position;
    let error = ((expected[0] - seeded[0]).powi(2)
        + (expected[1] - seeded[1]).powi(2)
        + (expected[2] - seeded[2]).powi(2))
    .sqrt();
    eprintln!("数值初值与 SGP4 同链路地固位置差：{error:.6} km");
    assert!(error < 0.01, "数值积分初值偏差过大：{error} km");
}
