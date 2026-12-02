//! 统一时间上下文：闰秒表（LSK）、可选 EOP/UT1，以及全项目共用的地球定向入口。
//!
//! 本模块是 SGP4、初步数值传播、Access、覆盖与报告的共同时间源。所有时间尺度
//! 转换都通过 `stkcraft-time` 完成，不再由 `chrono` Unix 毫秒与简化 GMST 各算各的。
//!
//! - LSK：默认使用 `LeapSecondTable::builtin()`（`naif0012.tls` 快照）；
//!   可用 `KST_LSK_PATH` 指向部署的官方 LSK 文件。
//! - EOP：可选。`KST_EOP_PATH` 指向 IERS `finals2000A.all` 时加载 UT1-UTC；
//!   未配置时按「UTC≈UT1」退化，并在元数据中明确提示误差边界。
//! - GMST：由 UT1 儒略日按 IAU-1982 表达式计算，见 [`crate::frames`]。

use std::sync::OnceLock;

use chrono::{DateTime, Datelike, NaiveDateTime, TimeZone, Timelike, Utc};
use serde::{Deserialize, Serialize};
use stkcraft_geocalc::{
    frame::{FrameRotation, Frames},
    pck::Pck,
};
use stkcraft_time::{
    convert::{et_to_utc, ut1_minus_utc as convert_ut1_minus_utc, utc_to_et, utc_to_tai},
    Calendar, EopTable, LeapSecondTable, TimeError, UtcDateTime,
};

use crate::config::Config;
use crate::frames;

/// 地球半径、引力常数与 IAU_EARTH 定向参数（内联 PCK，避免运行时依赖外部内核）。
const EARTH_PCK: &str = r#"\begindata
BODY399_RADII     = ( 6378.1366 6378.1366 6356.7519 )
BODY399_GM        = ( 398600.435507 )
BODY399_POLE_RA   = ( 0.0 -0.641 0.0 )
BODY399_POLE_DEC  = ( 90.0 -0.557 0.0 )
BODY399_PM        = ( 190.147 360.9856235 0.0 )
\begintext
"#;

/// 无 EOP 时的误差边界说明（文档与接口共用）。
pub const UT1_FALLBACK_NOTE: &str = "未加载 IERS EOP，按 UTC≈UT1 处理。DUT1 最大约 ±0.9 s，\
对应地球固连系位置误差约为数十米至数公里量级（取决于历元、经度与轨道高度；GEO 高于 LEO），\
极移未应用，另可引入约十米量级偏差。该数值为量级提示，不是实测保证；精密任务请配置 KST_EOP_PATH。";

/// EOP（UT1 与极移）均已加载时的说明。
pub const EOP_LOADED_NOTE: &str = "已加载 IERS finals2000A EOP：UT1-UTC 与极移 xp/yp 均按历元插值，\
并应用于 TEME→地固系转换。剩余偏差主要来自 EOP 插值与预测期不确定度，通常为厘米至米量级。";

/// EOP 只解析到 UT1、未解析到极移列时的说明。
pub const EOP_UT1_ONLY_NOTE: &str = "已加载 EOP 的 UT1-UTC，但未解析到极移（xp/yp）；\
地固系位置仍有约十米量级偏差。";

/// 角秒 → 弧度。
const ARCSEC_TO_RAD: f64 = std::f64::consts::PI / (180.0 * 3600.0);

/// `finals2000A.all` 的一行极移样本（角度单位：角秒）。
#[derive(Debug, Clone, Copy)]
struct PolarMotionSample {
    mjd: f64,
    xp_arcsec: f64,
    yp_arcsec: f64,
}

/// IERS `finals2000A.all` 的极移表（Bulletin A 的 xp/yp 列）。
///
/// `stkcraft-time` 的 `EopTable` 只暴露 UT1-UTC，因此极移由 KST 从同一份
/// finals 文件补充解析：x 位于第 19-27 列、y 位于第 28-36 列（0 基，不含端点），
/// 单位为角秒。查询按 UTC MJD 线性插值，不在覆盖范围外做外推。
#[derive(Debug, Clone)]
pub struct PolarMotionTable {
    samples: Vec<PolarMotionSample>,
}

impl PolarMotionTable {
    /// 解析 `finals2000A.all`。缺少 xp/yp 列或全部为缺测标记时返回错误。
    pub fn from_finals2000a(text: &str) -> Result<Self, String> {
        let mut samples = Vec::new();
        for line in text.lines() {
            let Some(mjd_field) = line.get(6..15) else {
                continue;
            };
            let Ok(mjd) = mjd_field.trim().parse::<f64>() else {
                continue;
            };
            if !mjd.is_finite() {
                continue;
            }
            let Some(xp) = parse_arcsec(line.get(18..27)) else {
                continue;
            };
            let Some(yp) = parse_arcsec(line.get(27..36)) else {
                continue;
            };
            samples.push(PolarMotionSample {
                mjd,
                xp_arcsec: xp,
                yp_arcsec: yp,
            });
        }
        if samples.is_empty() {
            return Err("EOP 文件中未找到可用的极移列（xp/yp）".to_string());
        }
        samples.sort_by(|a, b| a.mjd.total_cmp(&b.mjd));
        samples.dedup_by(|a, b| (a.mjd - b.mjd).abs() < 1e-9);
        Ok(Self { samples })
    }

    /// 样本条数（仅测试使用）。
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// 按 UTC MJD 插值取得极移（弧度）。超出覆盖范围返回 `None`。
    pub fn xp_yp_radians(&self, mjd_utc: f64) -> Option<(f64, f64)> {
        let first = *self.samples.first()?;
        let last = *self.samples.last()?;
        // 允许半天容差，避免边界日因取整退化到「无极移」。
        if mjd_utc < first.mjd - 0.5 || mjd_utc > last.mjd + 0.5 {
            return None;
        }
        let sample = if mjd_utc <= first.mjd {
            first
        } else if mjd_utc >= last.mjd {
            last
        } else {
            let index = self.samples.partition_point(|sample| sample.mjd < mjd_utc);
            let before = self.samples[index - 1];
            let after = self.samples[index];
            let span = after.mjd - before.mjd;
            let ratio = if span.abs() < f64::EPSILON {
                0.0
            } else {
                (mjd_utc - before.mjd) / span
            };
            PolarMotionSample {
                mjd: mjd_utc,
                xp_arcsec: before.xp_arcsec + ratio * (after.xp_arcsec - before.xp_arcsec),
                yp_arcsec: before.yp_arcsec + ratio * (after.yp_arcsec - before.yp_arcsec),
            }
        };
        Some((
            sample.xp_arcsec * ARCSEC_TO_RAD,
            sample.yp_arcsec * ARCSEC_TO_RAD,
        ))
    }
}

/// 解析固定列的角秒值；空列与非有限值视为缺测。
fn parse_arcsec(field: Option<&str>) -> Option<f64> {
    let value = field?.trim().parse::<f64>().ok()?;
    if value.is_finite() && value.abs() < 10.0 {
        Some(value)
    } else {
        None
    }
}

/// 时间上下文元数据，随传播/Access/覆盖报告返回前端。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeMetadata {
    pub leap_second_source: String,
    pub eop_source: Option<String>,
    pub eop_loaded: bool,
    /// 是否已解析并应用极移（xp/yp）。
    #[serde(default)]
    pub polar_motion_applied: bool,
    pub ut1_source: String,
    pub note: String,
}

/// 共享时间上下文。
pub struct TimeContext {
    lsk: LeapSecondTable,
    eop: Option<EopTable>,
    eop_source: Option<String>,
    polar_motion: Option<PolarMotionTable>,
    leap_second_source: String,
    frames: Frames,
    pck: Pck,
}

impl TimeContext {
    /// 仅使用内置 LSK，不加载 EOP（测试与默认离线模式）。
    pub fn builtin() -> Result<Self, String> {
        let lsk = LeapSecondTable::builtin().map_err(time_error)?;
        let pck = Pck::from_text(EARTH_PCK)
            .map_err(|err| format!("内置地球 PCK 解析失败：{err}"))?;
        Ok(Self {
            lsk,
            eop: None,
            eop_source: None,
            polar_motion: None,
            leap_second_source: "builtin(naif0012.tls)".to_string(),
            frames: Frames::new(),
            pck,
        })
    }

    /// 按配置路径加载 LSK 与 EOP。未配置路径时使用内置 LSK、UTC≈UT1。
    pub fn from_config(config: &Config) -> Result<Self, String> {
        let mut context = Self::builtin()?;
        if let Some(path) = config.lsk_path.as_deref().filter(|value| !value.trim().is_empty()) {
            let text = std::fs::read_to_string(path)
                .map_err(|err| format!("读取 LSK 文件失败（{path}）：{err}"))?;
            context.lsk = LeapSecondTable::from_lsk(&text)
                .map_err(|err| format!("解析 LSK 文件失败（{path}）：{err}"))?;
            context.leap_second_source = format!("file:{path}");
        }
        if let Some(path) = config.eop_path.as_deref().filter(|value| !value.trim().is_empty()) {
            let text = std::fs::read_to_string(path)
                .map_err(|err| format!("读取 EOP 文件失败（{path}）：{err}"))?;
            let eop = EopTable::from_finals2000a(&text)
                .map_err(|err| format!("解析 EOP 文件失败（{path}）：{err}"))?;
            context = context.with_eop(eop, &format!("file:{path}"));
            match PolarMotionTable::from_finals2000a(&text) {
                Ok(table) => context.polar_motion = Some(table),
                Err(err) => tracing::warn!(
                    "EOP 文件未提供极移列，地固系将不应用极移（{path}）：{err}"
                ),
            }
        }
        Ok(context)
    }

    /// 注入一个 EOP 表（测试或外部预加载使用）。
    pub fn with_eop(mut self, eop: EopTable, source: &str) -> Self {
        self.eop = Some(eop);
        self.eop_source = Some(source.to_string());
        self
    }

    /// 是否已加载 EOP。
    pub fn eop_available(&self) -> bool {
        self.eop.is_some()
    }

    /// 是否已加载极移表。
    pub fn polar_motion_available(&self) -> bool {
        self.polar_motion.is_some()
    }

    /// 当前历元的极移 `(xp, yp)`（弧度）。未加载或越界时返回 `None`。
    pub fn polar_motion_radians(&self, time: DateTime<Utc>) -> Option<(f64, f64)> {
        let mjd = Self::julian_utc(time) - 2_400_000.5;
        self.polar_motion.as_ref()?.xp_yp_radians(mjd)
    }

    /// 时间上下文元数据。
    pub fn metadata(&self) -> TimeMetadata {
        let eop_loaded = self.eop_available();
        let polar = self.polar_motion_available();
        TimeMetadata {
            leap_second_source: self.leap_second_source.clone(),
            eop_source: self.eop_source.clone(),
            eop_loaded,
            polar_motion_applied: polar,
            ut1_source: match (eop_loaded, polar) {
                (true, true) => "IERS finals2000A（UT1-UTC 与极移 xp/yp 插值）".to_string(),
                (true, false) => "IERS finals2000A（UT1-UTC 插值）".to_string(),
                (false, _) => "UTC≈UT1（未加载 EOP）".to_string(),
            },
            note: match (eop_loaded, polar) {
                (true, true) => EOP_LOADED_NOTE.to_string(),
                (true, false) => EOP_UT1_ONLY_NOTE.to_string(),
                (false, _) => UT1_FALLBACK_NOTE.to_string(),
            },
        }
    }

    /// `chrono` UTC 时刻 → `stkcraft-time` 民用 UTC。
    fn utc_datetime(&self, time: DateTime<Utc>) -> UtcDateTime {
        UtcDateTime::new(
            time.year(),
            time.month() as u8,
            time.day() as u8,
            time.hour() as u8,
            time.minute() as u8,
            f64::from(time.second()) + f64::from(time.nanosecond()) / 1e9,
        )
    }

    /// UTC → ET（TDB 秒，J2000 起算）。
    pub fn et(&self, time: DateTime<Utc>) -> Result<f64, String> {
        utc_to_et(
            &self.utc_datetime(time),
            Calendar::Gregorian,
            &self.lsk,
        )
        .map_err(time_error)
    }

    /// ET（TDB 秒，J2000 起算）→ UTC。
    ///
    /// 供 `search_scalar*` 回调把 ET 自变量换回 UTC；与 [`Self::et`] 使用同一
    /// LSK，保证正反变换一致。
    pub fn utc_from_et(&self, et: f64) -> Result<DateTime<Utc>, String> {
        let value = et_to_utc(et, Calendar::Gregorian, &self.lsk).map_err(time_error)?;
        let seconds = value.second.floor().clamp(0.0, 59.0) as u32;
        let nanos = ((value.second - value.second.floor()) * 1.0e9).round() as u32;
        let base = chrono::Utc
            .with_ymd_and_hms(
                value.year,
                value.month as u32,
                value.day as u32,
                value.hour as u32,
                value.minute as u32,
                seconds,
            )
            .single()
            .ok_or_else(|| format!("ET {et} 对应的 UTC 时间非法"))?;
        Ok(base + chrono::Duration::nanoseconds(i64::from(nanos.min(999_999_999))))
    }

    /// UTC 儒略日。
    pub fn julian_utc(time: DateTime<Utc>) -> f64 {
        let seconds = time.timestamp() as f64 + f64::from(time.timestamp_subsec_nanos()) / 1e9;
        2_440_587.5 + seconds / 86_400.0
    }

    /// SGP4 历元差（分钟），统一由时间上下文提供。
    ///
    /// SGP4/TLE 使用 UTC 连续时间差，不含闰秒；跨闰秒的绝对时标换算必须走
    /// ET/TAI 接口。这里保留 `chrono` 的 UTC 差（微秒精度），避免各调用点
    /// 自行用毫秒相减。
    pub fn minutes_since_epoch(epoch: NaiveDateTime, time: DateTime<Utc>) -> f64 {
        let epoch_utc = DateTime::<Utc>::from_naive_utc_and_offset(epoch, Utc);
        let duration = time.signed_duration_since(epoch_utc);
        duration
            .num_microseconds()
            .map(|value| value as f64 / 60_000_000.0)
            .unwrap_or_else(|| duration.num_milliseconds() as f64 / 60_000.0)
    }

    /// UT1-UTC（秒）。未加载 EOP 或历元超出 EOP 覆盖范围时返回 `Err`。
    pub fn ut1_minus_utc(&self, time: DateTime<Utc>) -> Result<f64, String> {
        let eop = self
            .eop
            .as_ref()
            .ok_or_else(|| "未加载 EOP".to_string())?;
        let epoch = utc_to_tai(&self.utc_datetime(time), Calendar::Gregorian, &self.lsk)
            .map_err(time_error)?;
        convert_ut1_minus_utc(epoch, &self.lsk, eop).map_err(time_error)
    }

    /// UT1 儒略日。无 EOP 或历元越界时退化为 UTC，并在首次退化时输出警告。
    pub fn julian_ut1(&self, time: DateTime<Utc>) -> f64 {
        let utc = Self::julian_utc(time);
        match self.ut1_minus_utc(time) {
            Ok(dut1) => utc + dut1 / 86_400.0,
            Err(err) => {
                if self.eop.is_some() {
                    warn_once(&format!("EOP 不覆盖当前历元，已退化为 UTC≈UT1（{err}）"));
                }
                utc
            }
        }
    }

    /// GMST82（弧度，基于 UT1）。
    pub fn gmst_radians(&self, time: DateTime<Utc>) -> f64 {
        frames::gmst82_radians(self.julian_ut1(time))
    }

    /// J2000 → IAU_EARTH（含旋转率），供初步数值传播器输出地固系。
    pub fn j2000_to_iau_earth(&self, et: f64) -> Result<FrameRotation, String> {
        self.frames
            .pxform_with_derivative("J2000", "IAU_EARTH", et, Some(&self.pck))
            .map_err(|err| format!("J2000→IAU_EARTH 帧转换失败：{err}"))
    }

    /// TEME 状态 → J2000 状态（只做旋转，忽略帧旋转率）。
    pub fn teme_to_j2000_state(
        &self,
        position: [f64; 3],
        velocity: [f64; 3],
        time: DateTime<Utc>,
    ) -> Result<([f64; 3], [f64; 3]), String> {
        let et = self.et(time)?;
        let rotation = frames::teme_to_j2000_rotation(et);
        Ok((
            frames::mat_vec(&rotation, &position),
            frames::mat_vec(&rotation, &velocity),
        ))
    }

    /// J2000 状态 → IAU_EARTH 状态（位置与速度均做旋转，速度含旋转率项）。
    pub fn j2000_to_iau_earth_state(
        &self,
        position: [f64; 3],
        velocity: [f64; 3],
        time: DateTime<Utc>,
    ) -> Result<([f64; 3], [f64; 3]), String> {
        let et = self.et(time)?;
        let rotation = self.j2000_to_iau_earth(et)?;
        let rotated_position = frames::mat_vec(&rotation.rotation, &position);
        let rotated_velocity = frames::mat_vec(&rotation.rotation, &velocity);
        let transport = frames::mat_vec(&rotation.rotation_dot, &position);
        Ok((
            rotated_position,
            [
                rotated_velocity[0] + transport[0],
                rotated_velocity[1] + transport[1],
                rotated_velocity[2] + transport[2],
            ],
        ))
    }

}

fn time_error(err: TimeError) -> String {
    format!("时间转换失败：{err}")
}

fn warn_once(message: &str) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static WARNED: AtomicBool = AtomicBool::new(false);
    if !WARNED.swap(true, Ordering::Relaxed) {
        tracing::warn!("{message}");
    }
}

static SHARED: OnceLock<TimeContext> = OnceLock::new();

/// 进程启动时初始化共享时间上下文。
pub fn init(config: &Config) -> Result<(), String> {
    let context = TimeContext::from_config(config)?;
    SHARED
        .set(context)
        .map_err(|_| "时间上下文已被初始化".to_string())
}

/// 获取共享时间上下文；测试或未显式初始化时使用内置 LSK。
pub fn shared() -> &'static TimeContext {
    SHARED.get_or_init(|| {
        TimeContext::builtin().expect("内置时间上下文初始化失败")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use stkcraft_time::eop::EopSample;

    fn utc(year: i32, month: u32, day: u32, hour: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(year, month, day, hour, 0, 0)
            .single()
            .expect("合法 UTC 时刻")
    }

    fn manual_gmst_degrees(time: DateTime<Utc>) -> f64 {
        // 旧实现的 IAU-82 表达式，仅用于回归对照。
        let days = time.timestamp_millis() as f64 / 86_400_000.0 - 10_957.5;
        let centuries = days / 36_525.0;
        (280.460_618_37
            + 360.985_647_366_29 * days
            + 0.000_387_933 * centuries * centuries
            - centuries * centuries * centuries / 38_710_000.0)
            .rem_euclid(360.0)
    }

    #[test]
    fn gmst_fixed_epoch_matches_iau82_regression() {
        let context = TimeContext::builtin().expect("builtin");
        for time in [
            utc(2000, 1, 1, 12),
            utc(2026, 1, 1, 0),
            utc(2026, 12, 1, 8),
        ] {
            let gmst = context.gmst_radians(time).to_degrees();
            let expected = manual_gmst_degrees(time);
            let difference = (gmst - expected).rem_euclid(360.0);
            let difference = difference.min(360.0 - difference);
            assert!(
                difference < 1e-7,
                "GMST 偏差过大：{gmst}° vs {expected}°"
            );
        }
    }

    #[test]
    fn eop_shifts_ut1_and_gmst() {
        let time = utc(2026, 1, 1, 0);
        let mjd = TimeContext::julian_utc(time) - 2_400_000.5;
        let eop = EopTable::new(vec![
            EopSample {
                mjd: mjd - 1.0,
                ut1_minus_utc: 0.1,
                observed: true,
            },
            EopSample {
                mjd: mjd + 1.0,
                ut1_minus_utc: 0.1,
                observed: true,
            },
        ])
        .expect("EOP 表");

        let without = TimeContext::builtin().expect("builtin");
        let with = TimeContext::builtin()
            .expect("builtin")
            .with_eop(eop, "test");
        assert!(!without.eop_available());
        assert!(with.eop_available());

        let dut1 = with.ut1_minus_utc(time).expect("UT1-UTC");
        assert!((dut1 - 0.1).abs() < 1e-9, "UT1-UTC = {dut1}");

        let jd_utc = TimeContext::julian_utc(time);
        let jd_ut1 = with.julian_ut1(time);
        assert!(
            (jd_ut1 - jd_utc - 0.1 / 86_400.0).abs() < 2e-9,
            "UT1 儒略日偏移异常：{}",
            jd_ut1 - jd_utc
        );

        let delta = with.gmst_radians(time) - without.gmst_radians(time);
        let expected = frames::EARTH_ROTATION_RAD_S * 0.1;
        assert!(
            (delta - expected).abs() < 1e-7,
            "EOP 引起的 GMST 变化异常：{delta} vs {expected}"
        );
        assert!(with.metadata().eop_loaded);
        assert!(!without.metadata().eop_loaded);
        assert!(!with.metadata().polar_motion_applied);
    }

    /// 三行真实 `finals2000A.all` 片段（含两位月/日的 `73 110` 行）。
    const FINALS_SNIPPET: &str = "\
73 1 2 41684.00 I  0.120733 0.009786  0.136966 0.015902  I 0.8084178 0.0002710  0.0000 0.1916  P    -0.766    0.199    -0.720    0.300
73 1 3 41685.00 I  0.118980 0.011039  0.135656 0.013616  I 0.8056163 0.0002710  3.5563 0.1916  P    -0.751    0.199    -0.701    0.300
73 110 41692.00 I  0.106616 0.011233  0.126675 0.007850  I 0.7829389 0.0002710  3.6924 0.2189  P    -0.822    0.199    -0.574    0.300
";

    #[test]
    fn finals_polar_motion_columns_are_parsed_and_interpolated() {
        let table = PolarMotionTable::from_finals2000a(FINALS_SNIPPET).expect("极移表");
        assert_eq!(table.len(), 3);

        // 第一行：x=0.120733″、y=0.009786″（Bulletin A 列）。
        let (xp, yp) = table.xp_yp_radians(41_684.0).expect("首日极移");
        assert!((xp - 0.120733 * ARCSEC_TO_RAD).abs() < 1e-12, "xp={xp}");
        assert!((yp - 0.009786 * ARCSEC_TO_RAD).abs() < 1e-12, "yp={yp}");

        // 41684 与 41685 的中点应为两行均值。
        let (xp_mid, _) = table.xp_yp_radians(41_684.5).expect("插值");
        let expected = (0.120733 + 0.118980) / 2.0 * ARCSEC_TO_RAD;
        assert!((xp_mid - expected).abs() < 1e-12, "xp_mid={xp_mid}");

        // 覆盖范围之外不外推。
        assert!(table.xp_yp_radians(41_600.0).is_none());
        assert!(table.xp_yp_radians(42_000.0).is_none());
    }

    #[test]
    fn polar_motion_table_feeds_metadata() {
        let time = utc(1973, 1, 2, 0);
        let mjd = TimeContext::julian_utc(time) - 2_400_000.5;
        assert!((mjd - 41_684.0).abs() < 1e-6, "MJD={mjd}");

        let mut context = TimeContext::builtin().expect("builtin");
        context.polar_motion = Some(PolarMotionTable::from_finals2000a(FINALS_SNIPPET).expect("表"));
        let (xp, yp) = context.polar_motion_radians(time).expect("极移");
        assert!((xp - 0.120733 * ARCSEC_TO_RAD).abs() < 1e-12);
        assert!((yp - 0.009786 * ARCSEC_TO_RAD).abs() < 1e-12);
        assert!(context.metadata().polar_motion_applied);
    }
}
