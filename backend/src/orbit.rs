use chrono::{DateTime, Duration as ChronoDuration, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sgp4::{Constants, Elements};
use stkcraft_geocalc::coords::{to_coordinates, CoordinateSystem};
use stkcraft_geocalc::finder::{search_scalar, Condition, FinderOptions, Interval};
use stkcraft_geocalc::GeoError;

use crate::attitude;
use crate::numerical::{self, IntegrationStats, NumericalState, NumericalTrack};
use crate::scenario::{
    AccessParticipant, CoverageAsset, GroundStationObject, ScenarioData, SatelliteObject,
    SensorObject, PARTICIPANT_GROUND_STATION, PARTICIPANT_SATELLITE, PARTICIPANT_SENSOR,
};
use crate::sensor;

/// WGS84/IAU 地球赤道半径与极半径（km）。
const EARTH_RADII: [f64; 3] = [6378.1366, 6378.1366, 6356.7519];
/// 单个任务的采样点上限，避免异常请求拖垮服务。
const MAX_SAMPLES: usize = 20_000;
/// 覆盖网格点上限。
pub const MAX_COVERAGE_POINTS: usize = 5_000;

const FALLBACK_COLORS: [&str; 6] = [
    "#4fc3f7", "#ffb74d", "#81c784", "#e57373", "#ba68c8", "#4db6ac",
];

pub const CONSTRAINT_ELEVATION: &str = "min_elevation";
pub const CONSTRAINT_AZIMUTH: &str = "azimuth_range";
pub const CONSTRAINT_OCCLUSION: &str = "earth_occlusion";
pub const CONSTRAINT_SENSOR: &str = "sensor_fov";
pub const CONSTRAINT_RANGE: &str = "range_limit";
pub const CONSTRAINT_LIGHTING: &str = "sun_lighting";

/// 太阳视半径的正切（约 0.2666°），用于地影（本影）判定。
const SUN_ANGULAR_TAN: f64 = 0.004654;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackSample {
    pub t_seconds: f64,
    pub longitude_deg: f64,
    pub latitude_deg: f64,
    pub altitude_km: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SatelliteTrack {
    pub satellite_id: String,
    pub name: String,
    pub color: String,
    /// 该轨迹所在的地球固连系名称（SGP4 为 PEF，数值积分为 IAU_EARTH）。
    #[serde(default)]
    pub reference_frame: String,
    pub samples: Vec<TrackSample>,
}

/// 传感器在某采样时刻的指向基，供三维视场渲染使用。
#[derive(Debug, Clone, Serialize)]
pub struct SensorSample {
    pub t_seconds: f64,
    pub boresight: [f64; 3],
    pub right: [f64; 3],
    pub up: [f64; 3],
}

#[derive(Debug, Clone, Serialize)]
pub struct SensorTrack {
    pub sensor_id: String,
    pub sensor_name: String,
    pub satellite_id: String,
    pub color: String,
    pub shape: String,
    pub half_angle_deg: f64,
    pub horizontal_fov_deg: f64,
    pub vertical_fov_deg: f64,
    pub max_range_km: f64,
    pub pointing_mode: String,
    pub samples: Vec<SensorSample>,
}

/// 卫星姿态采样（本体三轴 + 四元数，均为地固系）。
#[derive(Debug, Clone, Serialize)]
pub struct AttitudeSample {
    pub t_seconds: f64,
    pub x: [f64; 3],
    pub y: [f64; 3],
    pub z: [f64; 3],
    pub quaternion: [f64; 4],
}

/// 单颗卫星的姿态序列。
#[derive(Debug, Clone, Serialize)]
pub struct AttitudeTrack {
    pub satellite_id: String,
    pub name: String,
    pub color: String,
    pub mode: String,
    pub samples: Vec<AttitudeSample>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PropagationReport {
    pub start: String,
    pub end: String,
    pub step_seconds: f64,
    /// 报告默认参考系；逐星轨迹仍以 `reference_frame` 为准。
    #[serde(default)]
    pub reference_frame: String,
    #[serde(default)]
    pub time_context: Option<crate::time::TimeMetadata>,
    pub satellites: Vec<SatelliteTrack>,
    #[serde(default)]
    pub sensor_tracks: Vec<SensorTrack>,
    #[serde(default)]
    pub attitude_tracks: Vec<AttitudeTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessWindow {
    pub index: u32,
    pub start_utc: String,
    pub end_utc: String,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub duration_seconds: f64,
    pub max_elevation_deg: f64,
    /// 窗口内观测到的最小斜距（km）。
    #[serde(default)]
    pub min_range_km: f64,
    /// 窗口内观测到的最大斜距（km）。
    #[serde(default)]
    pub max_range_km: f64,
    /// 该窗口满足的约束类型。
    #[serde(default)]
    pub constraints: Vec<String>,
}

/// Access 标量采样：供前端绘制简单曲线，全部由后端计算。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessSample {
    pub t_seconds: f64,
    /// 存在地面站参与方时的仰角（度）。
    #[serde(default)]
    pub elevation_deg: Option<f64>,
    pub range_km: f64,
    /// 太阳约束余量（km，>0 为日照，<0 为本影）；未启用时为 `None`。
    #[serde(default)]
    pub lighting_margin_km: Option<f64>,
    /// 组合约束余量，正值为满足全部约束。
    pub g: f64,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessReport {
    /// 兼容旧星地接口：卫星侧对象 id（卫星或传感器宿主）。
    pub satellite_id: String,
    pub satellite_name: String,
    /// 兼容旧星地接口：地面站 id；非星地组合为空字符串。
    pub ground_station_id: String,
    pub ground_station_name: String,
    /// 起始参与者。
    #[serde(default)]
    pub from_id: String,
    #[serde(default)]
    pub from_name: String,
    /// `satellite`、`ground_station` 或 `sensor`。
    #[serde(default)]
    pub from_type: String,
    #[serde(default)]
    pub to_id: String,
    #[serde(default)]
    pub to_name: String,
    #[serde(default)]
    pub to_type: String,
    /// 参与者对应的卫星本体 id（传感器为其宿主卫星，地面站为空）。
    #[serde(default)]
    pub from_body_id: Option<String>,
    #[serde(default)]
    pub to_body_id: Option<String>,
    pub min_elevation_deg: f64,
    pub start: String,
    pub end: String,
    pub step_seconds: f64,
    pub window_count: u32,
    pub total_duration_seconds: f64,
    pub longest_window_seconds: f64,
    #[serde(default)]
    pub constraints: Vec<String>,
    #[serde(default)]
    pub azimuth_min_deg: Option<f64>,
    #[serde(default)]
    pub azimuth_max_deg: Option<f64>,
    #[serde(default)]
    pub min_range_km: Option<f64>,
    #[serde(default)]
    pub max_range_km: Option<f64>,
    /// `none`、`sunlight` 或 `umbra`。
    #[serde(default)]
    pub lighting: String,
    #[serde(default)]
    pub sensor_id: Option<String>,
    #[serde(default)]
    pub sensor_name: Option<String>,
    /// 卫星位置所在的地球固连系名称。
    #[serde(default)]
    pub reference_frame: String,
    #[serde(default)]
    pub time_context: Option<crate::time::TimeMetadata>,
    pub windows: Vec<AccessWindow>,
    /// 分析区间内的标量采样（步长同 `step_seconds`）。
    #[serde(default)]
    pub samples: Vec<AccessSample>,
}

/// 多约束 Access 的可选条件。
#[derive(Debug, Clone, Default, Deserialize)]
pub struct AccessOptions {
    #[serde(default)]
    pub min_elevation_deg: Option<f64>,
    #[serde(default)]
    pub azimuth_min_deg: Option<f64>,
    #[serde(default)]
    pub azimuth_max_deg: Option<f64>,
    #[serde(default)]
    pub sensor_id: Option<String>,
    /// 最小斜距（km）。
    #[serde(default)]
    pub min_range_km: Option<f64>,
    /// 最大斜距（km）。
    #[serde(default)]
    pub max_range_km: Option<f64>,
    /// 太阳约束：`none`、`sunlight` 或 `umbra`。
    #[serde(default)]
    pub lighting: Option<String>,
    /// 是否启用地球椭球遮挡，默认启用。
    #[serde(default)]
    pub occlude_earth: Option<bool>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CoverageRegion {
    pub min_latitude_deg: f64,
    pub max_latitude_deg: f64,
    pub min_longitude_deg: f64,
    pub max_longitude_deg: f64,
}

/// 单个网格点的一段合并覆盖区间（相对分析起始的秒数）。
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CoverageInterval {
    pub start_seconds: f64,
    pub end_seconds: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoveragePoint {
    pub latitude_deg: f64,
    pub longitude_deg: f64,
    pub visible_seconds: f64,
    pub access_count: u32,
    pub max_elevation_deg: f64,
    pub covered: bool,
    /// 平均重访间隔（秒）：相邻覆盖区间之间空档的平均值。
    #[serde(default)]
    pub mean_revisit_seconds: f64,
    /// 最大重访间隔（秒）：最长空档；分析窗首尾未覆盖部分也计入。
    #[serde(default)]
    pub max_revisit_seconds: f64,
    /// 瞬时最大重数（同一时刻可覆盖该点的资产数）。
    #[serde(default)]
    pub max_fold: u32,
    /// 瞬时重数达到 N 的累计时长（秒）。
    #[serde(default)]
    pub n_fold_seconds: f64,
    /// 是否曾经达到 N 重覆盖。
    #[serde(default)]
    pub n_fold_covered: bool,
    /// 合并后的覆盖区间，供时间线与表内明细使用。
    #[serde(default)]
    pub intervals: Vec<CoverageInterval>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoverageReport {
    pub satellite_ids: Vec<String>,
    pub satellite_names: Vec<String>,
    pub start: String,
    pub end: String,
    pub step_seconds: f64,
    pub min_elevation_deg: f64,
    pub region: CoverageRegion,
    pub grid_step_deg: f64,
    pub total_points: usize,
    pub covered_points: usize,
    pub uncovered_points: usize,
    /// 至少被两颗资产（分时累计）覆盖过的点；不等同于同时刻的 N 重覆盖。
    pub multi_covered_points: usize,
    pub coverage_ratio: f64,
    pub average_visible_seconds: f64,
    pub max_visible_seconds: f64,
    pub total_visible_seconds: f64,
    /// 覆盖定义 id；一次性快捷计算时为空。
    #[serde(default)]
    pub definition_id: Option<String>,
    /// N 重覆盖的 N。
    #[serde(default)]
    pub n_fold: u32,
    /// 区域平均重访间隔（秒）。
    #[serde(default)]
    pub mean_revisit_seconds: f64,
    /// 区域内单点最大重访间隔的最大值（秒）。
    #[serde(default)]
    pub max_revisit_seconds: f64,
    /// 曾达到 N 重覆盖的网格点占比。
    #[serde(default)]
    pub n_fold_coverage_ratio: f64,
    /// N 重覆盖累计时长占分析窗的比例（对全部网格点平均）。
    #[serde(default)]
    pub n_fold_time_ratio: f64,
    /// 生效的太阳约束：`none`、`sunlight` 或 `umbra`。
    #[serde(default)]
    pub lighting: String,
    #[serde(default)]
    pub occlude_earth: bool,
    #[serde(default)]
    pub min_range_km: Option<f64>,
    #[serde(default)]
    pub max_range_km: Option<f64>,
    /// 本定义生效的约束名称列表。
    #[serde(default)]
    pub constraints: Vec<String>,
    /// 参与计算的资产显示名。
    #[serde(default)]
    pub asset_names: Vec<String>,
    /// 分析窗总时长（秒）。
    #[serde(default)]
    pub analysis_total_seconds: f64,
    #[serde(default)]
    pub satellite_stats: Vec<CoverageSatelliteStat>,
    /// 覆盖点位置所在的地球固连系名称。
    #[serde(default)]
    pub reference_frame: String,
    #[serde(default)]
    pub time_context: Option<crate::time::TimeMetadata>,
    /// 瞬时简单覆盖率曲线（逐采样时刻）。
    #[serde(default)]
    pub curve: Vec<CoverageCurveSample>,
    pub points: Vec<CoveragePoint>,
}

/// 瞬时简单覆盖率曲线采样。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoverageCurveSample {
    pub t_seconds: f64,
    pub start_utc: String,
    pub covered_points: usize,
    pub total_points: usize,
    pub coverage_ratio: f64,
}

/// 单颗卫星在覆盖区域内的协同统计。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoverageSatelliteStat {
    pub satellite_id: String,
    pub satellite_name: String,
    pub covered_points: usize,
    pub coverage_ratio: f64,
    pub total_visible_seconds: f64,
    pub max_visible_seconds: f64,
}

fn format_utc(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn color_of(satellite: &SatelliteObject, index: usize) -> String {
    if satellite.color.trim().is_empty() {
        FALLBACK_COLORS[index % FALLBACK_COLORS.len()].to_string()
    } else {
        satellite.color.clone()
    }
}

fn sensor_color(sensor: &SensorObject, index: usize) -> String {
    if sensor.color.trim().is_empty() {
        FALLBACK_COLORS[index % FALLBACK_COLORS.len()].to_string()
    } else {
        sensor.color.clone()
    }
}

/// 解析 TLE 并构建 SGP4 传播器。
pub(crate) fn prepare(satellite: &SatelliteObject) -> Result<(Elements, Constants<'_>), String> {
    let line1 = satellite.tle_line1.trim();
    let line2 = satellite.tle_line2.trim();
    let elements = Elements::from_tle(
        Some(satellite.name.clone()),
        line1.as_bytes(),
        line2.as_bytes(),
    )
    .map_err(|err| format!("卫星 {} 的 TLE 解析失败：{err}", satellite.name))?;
    // 生产路径与 SGP4-VER 对照统一使用 AFSPC 兼容模式；两者仅对 Lyddane
    // 深空轨道有差异，统一后验证结果可代表生产行为。
    let constants = Constants::from_elements_afspc_compatibility_mode(&elements)
        .map_err(|err| format!("卫星 {} 的 SGP4 初始化失败：{err}", satellite.name))?;
    Ok((elements, constants))
}

/// 格林尼治平恒星时（弧度，基于 UT1，统一由时间上下文给出）。
pub(crate) fn gmst_radians(time: DateTime<Utc>) -> f64 {
    crate::time::shared().gmst_radians(time)
}

/// 传播单个时刻并返回 TEME 位置与速度（km、km/s）。SGP4 的原始输出。
pub(crate) fn propagate_teme(
    elements: &Elements,
    constants: &Constants,
    time: DateTime<Utc>,
) -> Result<([f64; 3], [f64; 3]), String> {
    let minutes_since_epoch = crate::time::TimeContext::minutes_since_epoch(elements.datetime, time);
    let prediction = constants
        .propagate_afspc_compatibility_mode(minutes_since_epoch)
        .map_err(|err| format!("SGP4 传播失败：{err}"))?;
    Ok((prediction.position, prediction.velocity))
}

/// 传播单个时刻并返回地固系位置与速度（km、km/s）。
///
/// 路径为 `TEME →（GMST82，基于 UT1）→ PEF`，速度已扣除地球自转；
/// 若已加载 EOP 极移，则再旋转到 ITRF 方向。
pub(crate) fn propagate_state(
    elements: &Elements,
    constants: &Constants,
    time: DateTime<Utc>,
) -> Result<([f64; 3], [f64; 3]), String> {
    let (position_teme, velocity_teme) = propagate_teme(elements, constants, time)?;
    let context = crate::time::shared();
    let gmst = context.gmst_radians(time);
    Ok(crate::frames::teme_to_pef(
        position_teme,
        velocity_teme,
        gmst,
        context.polar_motion_radians(time),
    ))
}

/// 传播单个时刻并返回 TEME→PEF 后的位置（km）。
fn propagate_ecef(
    elements: &Elements,
    constants: &Constants,
    time: DateTime<Utc>,
) -> Result<[f64; 3], String> {
    propagate_state(elements, constants, time).map(|(position, _)| position)
}

/// ECEF 位置 → [经度(度), 纬度(度), 高度(km)]。
pub(crate) fn ecef_to_geodetic(position: [f64; 3]) -> Result<[f64; 3], String> {
    to_coordinates(
        position,
        CoordinateSystem::Geodetic,
        Some(EARTH_RADII),
        399,
    )
    .map(|[longitude, latitude, altitude]| {
        [longitude.to_degrees(), latitude.to_degrees(), altitude]
    })
    .map_err(|err| format!("大地坐标转换失败：{err}"))
}

/// 地面站大地坐标 → 地固系位置（km）。
pub fn station_ecef(station: &GroundStationObject) -> [f64; 3] {
    geodetic_to_ecef(
        station.latitude_deg,
        station.longitude_deg,
        station.altitude_km,
    )
}

pub(crate) fn geodetic_to_ecef(latitude_deg: f64, longitude_deg: f64, altitude_km: f64) -> [f64; 3] {
    let equatorial = EARTH_RADII[0];
    let flattening = (EARTH_RADII[0] - EARTH_RADII[2]) / EARTH_RADII[0];
    let eccentricity_sq = flattening * (2.0 - flattening);

    let latitude = latitude_deg.to_radians();
    let longitude = longitude_deg.to_radians();
    let (sin_lat, cos_lat) = latitude.sin_cos();
    let (sin_lon, cos_lon) = longitude.sin_cos();

    let prime_vertical = equatorial / (1.0 - eccentricity_sq * sin_lat * sin_lat).sqrt();
    [
        (prime_vertical + altitude_km) * cos_lat * cos_lon,
        (prime_vertical + altitude_km) * cos_lat * sin_lon,
        (prime_vertical * (1.0 - eccentricity_sq) + altitude_km) * sin_lat,
    ]
}

fn look_angles_with_basis(
    satellite_ecef: [f64; 3],
    station_position: [f64; 3],
    up: [f64; 3],
    east: [f64; 3],
    north: [f64; 3],
) -> (f64, f64, f64) {
    let range_vector = [
        satellite_ecef[0] - station_position[0],
        satellite_ecef[1] - station_position[1],
        satellite_ecef[2] - station_position[2],
    ];
    let range = (range_vector[0] * range_vector[0]
        + range_vector[1] * range_vector[1]
        + range_vector[2] * range_vector[2])
        .sqrt();

    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

    let elevation = if range > 0.0 {
        (dot(range_vector, up) / range)
            .clamp(-1.0, 1.0)
            .asin()
            .to_degrees()
    } else {
        90.0
    };
    let azimuth = dot(range_vector, east)
        .atan2(dot(range_vector, north))
        .to_degrees()
        .rem_euclid(360.0);

    (elevation, azimuth, range)
}

fn sample_count(total_seconds: f64, step_seconds: f64) -> Result<usize, String> {
    if !(step_seconds.is_finite()) || step_seconds <= 0.0 {
        return Err("采样步长必须为正数".into());
    }
    let count = (total_seconds / step_seconds).floor() as usize + 1;
    if count > MAX_SAMPLES {
        return Err(format!(
            "采样点过多（{count}），请增大步长或缩短时间范围"
        ));
    }
    Ok(count.max(1))
}

/// 判断地面站到卫星的视线是否被地球遮挡（椭球解析求交）。
pub(crate) fn earth_occluded(from: [f64; 3], to: [f64; 3]) -> bool {
    let a = EARTH_RADII[0];
    let c = EARTH_RADII[2];
    let directions = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let scale = [1.0 / (a * a), 1.0 / (a * a), 1.0 / (c * c)];

    let quadratic_a = directions[0] * directions[0] * scale[0]
        + directions[1] * directions[1] * scale[1]
        + directions[2] * directions[2] * scale[2];
    let quadratic_b = 2.0
        * (from[0] * directions[0] * scale[0]
            + from[1] * directions[1] * scale[1]
            + from[2] * directions[2] * scale[2]);
    let quadratic_c =
        from[0] * from[0] * scale[0] + from[1] * from[1] * scale[1] + from[2] * from[2] * scale[2]
            - 1.0;

    let discriminant = quadratic_b * quadratic_b - 4.0 * quadratic_a * quadratic_c;
    if discriminant <= 1e-12 || quadratic_a <= 0.0 {
        return false;
    }
    let root = discriminant.sqrt();
    let t1 = (-quadratic_b - root) / (2.0 * quadratic_a);
    let t2 = (-quadratic_b + root) / (2.0 * quadratic_a);
    (0.02..0.98).contains(&t1) || (0.02..0.98).contains(&t2)
}

fn target_ecef(data: &ScenarioData, sensor: &SensorObject) -> Option<[f64; 3]> {
    if sensor.pointing_mode != "target" {
        return None;
    }
    let station_id = sensor.target_station_id.as_deref()?;
    data.ground_station(station_id).map(station_ecef)
}

/// 轨道状态来源：SGP4 直接传播，或数值积分序列 Hermite 插值。
pub(crate) enum StateSource<'a> {
    Sgp4 {
        elements: &'a Elements,
        constants: &'a Constants<'a>,
    },
    Numerical {
        states: &'a [NumericalState],
    },
}

impl StateSource<'_> {
    pub(crate) fn state_at(
        &self,
        start: DateTime<Utc>,
        t_seconds: f64,
    ) -> Result<([f64; 3], [f64; 3]), String> {
        match self {
            StateSource::Sgp4 {
                elements,
                constants,
            } => {
                let time =
                    start + ChronoDuration::milliseconds((t_seconds * 1000.0).round() as i64);
                propagate_state(elements, constants, time)
            }
            StateSource::Numerical { states } => numerical::interpolate(states, t_seconds)
                .map(|state| (state.position, state.velocity))
                .ok_or_else(|| "数值积分序列为空".to_string()),
        }
    }
}

fn satellite_attitude(
    satellite: &SatelliteObject,
    position: [f64; 3],
    velocity: [f64; 3],
    time: DateTime<Utc>,
) -> Option<attitude::AttitudeFrame> {
    attitude::compute(satellite, position, velocity, time)
}


/// 计算场景内卫星在时间窗口内的地固系轨迹。
pub fn propagate_scenario(
    data: &ScenarioData,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    step_seconds: f64,
    satellite_ids: Option<&[String]>,
) -> Result<PropagationReport, String> {
    let total_seconds = (end - start).num_milliseconds() as f64 / 1000.0;
    if total_seconds <= 0.0 {
        return Err("结束时间必须晚于开始时间".into());
    }
    let count = sample_count(total_seconds, step_seconds)?;

    let mut tracks = Vec::new();
    let mut sensor_tracks = Vec::new();
    let mut attitude_tracks = Vec::new();

    for (index, satellite) in data.satellites.iter().enumerate() {
        let selected = match satellite_ids {
            Some(ids) => ids.iter().any(|id| id == &satellite.id),
            None => satellite.enabled,
        };
        if !selected {
            continue;
        }

        // 数值积分卫星先完成一次完整积分，之后按采样时刻取值。
        let numerical_track = if satellite.propagator_type == "numerical" {
            Some(numerical::propagate(
                satellite,
                start,
                total_seconds,
                step_seconds,
            )?)
        } else {
            None
        };
        let sgp4 = if numerical_track.is_none() {
            Some(prepare(satellite)?)
        } else {
            None
        };
        let reference_frame = if numerical_track.is_some() {
            crate::frames::FRAME_NUMERICAL_EARTH
        } else {
            crate::frames::FRAME_SGP4_EARTH
        };
        let source = match (&numerical_track, &sgp4) {
            (Some(track), _) => StateSource::Numerical {
                states: &track.states,
            },
            (None, Some((elements, constants))) => StateSource::Sgp4 {
                elements,
                constants,
            },
            _ => return Err("传播器初始化失败".into()),
        };

        let sensors: Vec<&SensorObject> = data.sensors_of(&satellite.id).collect();
        let sensor_targets: Vec<Option<[f64; 3]>> = sensors
            .iter()
            .map(|sensor| target_ecef(data, sensor))
            .collect();

        let mut samples = Vec::with_capacity(count);
        let mut attitude_samples = Vec::with_capacity(count);
        let mut sensor_samples: Vec<Vec<SensorSample>> = sensors
            .iter()
            .map(|_| Vec::with_capacity(count))
            .collect();
        let mut previous_longitude: Option<f64> = None;

        for sample_index in 0..count {
            let t_seconds = sample_index as f64 * step_seconds;
            let time = start + ChronoDuration::milliseconds((t_seconds * 1000.0).round() as i64);
            let (ecef, velocity) = source.state_at(start, t_seconds)?;
            let [mut longitude, latitude, altitude] = ecef_to_geodetic(ecef)?;

            // 经度展开，避免 ±180° 跳变导致三维轨迹横穿地球。
            if let Some(previous) = previous_longitude {
                while longitude - previous > 180.0 {
                    longitude -= 360.0;
                }
                while longitude - previous < -180.0 {
                    longitude += 360.0;
                }
            }
            previous_longitude = Some(longitude);

            let attitude = satellite_attitude(satellite, ecef, velocity, time);
            if let Some(frame) = &attitude {
                attitude_samples.push(AttitudeSample {
                    t_seconds,
                    x: frame.x,
                    y: frame.y,
                    z: frame.z,
                    quaternion: frame.quaternion,
                });
            }

            for (sensor_index, sensor) in sensors.iter().enumerate() {
                if let Some(frame) = sensor::frame_at(
                    sensor,
                    ecef,
                    latitude,
                    longitude,
                    sensor_targets[sensor_index],
                    attitude.as_ref(),
                ) {
                    sensor_samples[sensor_index].push(SensorSample {
                        t_seconds,
                        boresight: frame.boresight,
                        right: frame.right,
                        up: frame.up,
                    });
                }
            }

            samples.push(TrackSample {
                t_seconds,
                longitude_deg: longitude,
                latitude_deg: latitude,
                altitude_km: altitude,
            });
        }

        for (sensor_index, sensor) in sensors.iter().enumerate() {
            sensor_tracks.push(SensorTrack {
                sensor_id: sensor.id.clone(),
                sensor_name: sensor.name.clone(),
                satellite_id: satellite.id.clone(),
                color: sensor_color(sensor, index),
                shape: sensor.shape.clone(),
                half_angle_deg: sensor.half_angle_deg,
                horizontal_fov_deg: sensor.horizontal_fov_deg,
                vertical_fov_deg: sensor.vertical_fov_deg,
                max_range_km: sensor.max_range_km,
                pointing_mode: sensor.pointing_mode.clone(),
                samples: std::mem::take(&mut sensor_samples[sensor_index]),
            });
        }

        attitude_tracks.push(AttitudeTrack {
            satellite_id: satellite.id.clone(),
            name: satellite.name.clone(),
            color: color_of(satellite, index),
            mode: satellite.attitude_mode.clone(),
            samples: attitude_samples,
        });

        tracks.push(SatelliteTrack {
            satellite_id: satellite.id.clone(),
            name: satellite.name.clone(),
            color: color_of(satellite, index),
            reference_frame: reference_frame.to_string(),
            samples,
        });
    }

    Ok(PropagationReport {
        start: format_utc(start),
        end: format_utc(end),
        step_seconds,
        reference_frame: crate::frames::FRAME_SGP4_EARTH.to_string(),
        time_context: Some(crate::time::shared().metadata()),
        satellites: tracks,
        sensor_tracks,
        attitude_tracks,
    })
}

#[derive(Debug, Clone, Copy)]
struct ConstraintSample {
    ok: bool,
    elevation_deg: f64,
}

struct AccessContext<'a> {
    source: StateSource<'a>,
    satellite: &'a SatelliteObject,
    start: DateTime<Utc>,
    station_position: [f64; 3],
    up: [f64; 3],
    east: [f64; 3],
    north: [f64; 3],
    min_elevation: f64,
    azimuth_range: Option<(f64, f64)>,
    sensor: Option<&'a SensorObject>,
    sensor_target: Option<[f64; 3]>,
}

impl AccessContext<'_> {
    fn evaluate(&self, t_seconds: f64) -> Result<ConstraintSample, String> {
        let time =
            self.start + ChronoDuration::milliseconds((t_seconds * 1000.0).round() as i64);
        let (ecef, velocity) = self.source.state_at(self.start, t_seconds)?;
        let (elevation, azimuth, _) = look_angles_with_basis(
            ecef,
            self.station_position,
            self.up,
            self.east,
            self.north,
        );

        let mut ok = elevation >= self.min_elevation;
        if ok {
            ok = !earth_occluded(self.station_position, ecef);
        }
        if ok {
            if let Some((minimum, maximum)) = self.azimuth_range {
                ok = az_in_range(azimuth, minimum, maximum);
            }
        }
        if ok {
            if let Some(sensor) = self.sensor {
                ok = match ecef_to_geodetic(ecef) {
                    Ok([longitude, latitude, _]) => {
                        let attitude =
                            satellite_attitude(self.satellite, ecef, velocity, time);
                        sensor::frame_at(
                            sensor,
                            ecef,
                            latitude,
                            longitude,
                            self.sensor_target,
                            attitude.as_ref(),
                        )
                        .map(|frame| sensor::sees(sensor, &frame, ecef, self.station_position))
                        .unwrap_or(false)
                    }
                    Err(_) => false,
                };
            }
        }

        Ok(ConstraintSample {
            ok,
            elevation_deg: elevation,
        })
    }
}

fn az_in_range(value: f64, minimum: f64, maximum: f64) -> bool {
    if minimum <= maximum {
        value >= minimum && value <= maximum
    } else {
        value >= minimum || value <= maximum
    }
}

/// 在状态发生变化的时间区间内二分细化边界，避免固定步长带来的边界误差。
fn refine_boundary<F>(mut low: f64, mut high: f64, ok_low: bool, mut evaluate: F) -> Result<f64, String>
where
    F: FnMut(f64) -> Result<ConstraintSample, String>,
{
    for _ in 0..28 {
        let middle = (low + high) / 2.0;
        if evaluate(middle)?.ok == ok_low {
            low = middle;
        } else {
            high = middle;
        }
    }
    Ok((low + high) / 2.0)
}

/// 已准备的卫星传播器：SGP4 或数值积分序列。
enum PreparedBody<'a> {
    Sgp4 {
        elements: Elements,
        constants: Constants<'a>,
    },
    Numerical(NumericalTrack),
}

impl PreparedBody<'_> {
    fn state_at(&self, start: DateTime<Utc>, t_seconds: f64) -> Result<([f64; 3], [f64; 3]), String> {
        match self {
            PreparedBody::Sgp4 {
                elements,
                constants,
            } => {
                let time =
                    start + ChronoDuration::milliseconds((t_seconds * 1000.0).round() as i64);
                propagate_state(elements, constants, time)
            }
            PreparedBody::Numerical(track) => numerical::interpolate(&track.states, t_seconds)
                .map(|state| (state.position, state.velocity))
                .ok_or_else(|| "数值积分序列为空".to_string()),
        }
    }
}

/// 解析后的 Access 参与方。
struct AccessSide<'a> {
    /// `satellite`、`ground_station` 或 `sensor`。
    kind: &'static str,
    id: String,
    name: String,
    /// 卫星本体（传感器为其宿主卫星，地面站为空）。
    body: Option<&'a SatelliteObject>,
    station: Option<&'a GroundStationObject>,
    sensor: Option<&'a SensorObject>,
    sensor_target: Option<[f64; 3]>,
    body_index: Option<usize>,
}

struct SideState {
    position: [f64; 3],
    sensor_frame: Option<sensor::SensorFrame>,
}

#[derive(Debug, Clone, Copy)]
struct AccessEval {
    g: f64,
    elevation_deg: Option<f64>,
    range_km: f64,
    lighting_margin_km: Option<f64>,
    ok: bool,
}

/// 通用 Access 标量引擎：两个参与方 + 可选距离 / 太阳约束。
struct AccessEngine<'a> {
    start: DateTime<Utc>,
    total_seconds: f64,
    from: AccessSide<'a>,
    to: AccessSide<'a>,
    bodies: Vec<PreparedBody<'a>>,
    min_elevation: Option<f64>,
    azimuth_range: Option<(f64, f64)>,
    occlude_earth: bool,
    min_range_km: Option<f64>,
    max_range_km: Option<f64>,
    lighting: String,
}

fn vec_norm(value: [f64; 3]) -> f64 {
    sensor::dot(value, value).sqrt()
}

fn separation_margin(range: f64, minimum: Option<f64>, maximum: Option<f64>) -> f64 {
    let mut margin = f64::INFINITY;
    if let Some(minimum) = minimum {
        margin = margin.min(range - minimum);
    }
    if let Some(maximum) = maximum {
        margin = margin.min(maximum - range);
    }
    margin
}

fn circular_distance_deg(left: f64, right: f64) -> f64 {
    let raw = (left - right).abs() % 360.0;
    raw.min(360.0 - raw)
}

fn azimuth_margin(value: f64, minimum: f64, maximum: f64) -> f64 {
    let distance = circular_distance_deg(value, minimum)
        .min(circular_distance_deg(value, maximum));
    if az_in_range(value, minimum, maximum) {
        distance
    } else {
        -distance
    }
}

/// 椭球遮挡余量（km）：>0 表示视线不穿过地球。
///
/// 做法是把线段变换到「椭球→单位球」的缩放空间，取 `t∈[0.02, 0.98]` 内
/// 到地心距离的最小值（凸二次函数闭式解），与 `earth_occluded` 的端点阈值一致。
fn occlusion_margin(from: [f64; 3], to: [f64; 3]) -> f64 {
    let equatorial = EARTH_RADII[0];
    let polar = EARTH_RADII[2];
    let scaled_from = [
        from[0] / equatorial,
        from[1] / equatorial,
        from[2] / polar,
    ];
    let scaled_to = [to[0] / equatorial, to[1] / equatorial, to[2] / polar];
    let direction = [
        scaled_to[0] - scaled_from[0],
        scaled_to[1] - scaled_from[1],
        scaled_to[2] - scaled_from[2],
    ];
    let quadratic_a = sensor::dot(direction, direction);
    if quadratic_a <= 1e-18 {
        return (vec_norm(scaled_from) - 1.0) * equatorial;
    }
    let quadratic_b = 2.0 * sensor::dot(scaled_from, direction);
    let vertex = -quadratic_b / (2.0 * quadratic_a);
    let t = vertex.clamp(0.02, 0.98);
    let point = [
        scaled_from[0] + direction[0] * t,
        scaled_from[1] + direction[1] * t,
        scaled_from[2] + direction[2] * t,
    ];
    (vec_norm(point) - 1.0) * equatorial
}

/// 日照余量（km）：>0 为日照，<0 为本影（地影）。
fn sunlight_margin(position: [f64; 3], sun_direction: [f64; 3]) -> f64 {
    let radius = vec_norm(position);
    if radius <= 0.0 {
        return -1.0;
    }
    // d 为沿背日方向的投影；d<=0 表示卫星位于向阳侧。
    let d = -sensor::dot(position, sun_direction);
    if d <= 0.0 {
        return radius - EARTH_RADII[0];
    }
    let perpendicular = (radius * radius - d * d).max(0.0).sqrt();
    let umbra_radius = EARTH_RADII[0] - d * SUN_ANGULAR_TAN;
    perpendicular - umbra_radius
}

/// 传感器视场余量：>0 在视场内，<0 在视场外（含超出最大距离与后方目标）。
fn sensor_margin(
    sensor: &SensorObject,
    frame: &sensor::SensorFrame,
    host_ecef: [f64; 3],
    target_ecef: [f64; 3],
) -> f64 {
    let direction = [
        target_ecef[0] - host_ecef[0],
        target_ecef[1] - host_ecef[1],
        target_ecef[2] - host_ecef[2],
    ];
    let range = vec_norm(direction);
    if !range.is_finite() || range <= 0.0 {
        return -1.0e9;
    }
    let mut margin = sensor.max_range_km - range;
    let unit = match sensor::normalize(direction) {
        Some(value) => value,
        None => return -1.0e9,
    };
    let along = sensor::dot(unit, frame.boresight);
    if along <= 0.0 {
        return margin.min(-1.0);
    }
    match sensor.shape.as_str() {
        "rectangular" => {
            let horizontal = sensor::dot(unit, frame.right).atan2(along).to_degrees();
            let vertical = sensor::dot(unit, frame.up).atan2(along).to_degrees();
            let horizontal_margin = sensor.horizontal_fov_deg / 2.0 - horizontal.abs();
            let vertical_margin = sensor.vertical_fov_deg / 2.0 - vertical.abs();
            margin = margin.min(horizontal_margin).min(vertical_margin);
        }
        _ => {
            let angle = along.clamp(-1.0, 1.0).acos().to_degrees();
            margin = margin.min(sensor.half_angle_deg - angle);
        }
    }
    margin
}

impl AccessEngine<'_> {
    fn side_state(&self, side: &AccessSide, t_seconds: f64) -> Result<SideState, String> {
        let (position, velocity) = match (side.body, side.body_index) {
            (Some(_), Some(index)) => self.bodies[index].state_at(self.start, t_seconds)?,
            (_, _) => {
                let station = side
                    .station
                    .ok_or_else(|| "Access 参与方缺少位置来源".to_string())?;
                (station_ecef(station), [0.0, 0.0, 0.0])
            }
        };

        let sensor_frame = match (side.body, side.sensor) {
            (Some(satellite), Some(sensor)) => {
                let time = self.start
                    + ChronoDuration::milliseconds((t_seconds * 1000.0).round() as i64);
                let attitude = satellite_attitude(satellite, position, velocity, time);
                let geodetic = ecef_to_geodetic(position)?;
                sensor::frame_at(
                    sensor,
                    position,
                    geodetic[1],
                    geodetic[0],
                    side.sensor_target,
                    attitude.as_ref(),
                )
            }
            _ => None,
        };

        Ok(SideState {
            position,
            sensor_frame,
        })
    }

    fn evaluate(&self, t_seconds: f64) -> Result<AccessEval, String> {
        let t_seconds = t_seconds.clamp(0.0, self.total_seconds);
        let from = self.side_state(&self.from, t_seconds)?;
        let to = self.side_state(&self.to, t_seconds)?;
        Ok(combine_side_margins(
            &self.from,
            &from,
            &self.to,
            &to,
            self.min_elevation,
            self.azimuth_range,
            self.occlude_earth,
            self.min_range_km,
            self.max_range_km,
            &self.lighting,
            self.start,
            t_seconds,
        ))
    }

    fn scalar_at_et(&self, et: f64) -> Result<f64, String> {
        let time = crate::time::shared().utc_from_et(et)?;
        let t_seconds = (time - self.start).num_microseconds().map(|value| value as f64 / 1.0e6)
            .unwrap_or_else(|| (time - self.start).num_milliseconds() as f64 / 1000.0);
        self.evaluate(t_seconds).map(|sample| sample.g)
    }
}

/// 共享的约束余量合成：Access 与覆盖网格共用同一套口径。
///
/// 输入为两侧参与方及其当前状态，输出组合余量 `g`、仰角、斜距与太阳余量。
/// 覆盖栅格调用它，避免复制第二份约束公式。
#[allow(clippy::too_many_arguments)]
fn combine_side_margins(
    from_side: &AccessSide,
    from: &SideState,
    to_side: &AccessSide,
    to: &SideState,
    min_elevation: Option<f64>,
    azimuth_range: Option<(f64, f64)>,
    occlude_earth: bool,
    min_range_km: Option<f64>,
    max_range_km: Option<f64>,
    lighting: &str,
    start: DateTime<Utc>,
    t_seconds: f64,
) -> AccessEval {
    let delta = [
        to.position[0] - from.position[0],
        to.position[1] - from.position[1],
        to.position[2] - from.position[2],
    ];
    let range = vec_norm(delta);

    // 地面站参与方的仰角 / 方位角。
    let mut elevation_deg = None;
    let mut azimuth_deg = None;
    if let Some(station) = from_side.station {
        let latitude = station.latitude_deg.to_radians();
        let longitude = station.longitude_deg.to_radians();
        let (sin_lat, cos_lat) = latitude.sin_cos();
        let (sin_lon, cos_lon) = longitude.sin_cos();
        let (elevation, azimuth, _) = look_angles_with_basis(
            to.position,
            from.position,
            [cos_lat * cos_lon, cos_lat * sin_lon, sin_lat],
            [-sin_lon, cos_lon, 0.0],
            [-sin_lat * cos_lon, -sin_lat * sin_lon, cos_lat],
        );
        elevation_deg = Some(elevation);
        azimuth_deg = Some(azimuth);
    } else if let Some(station) = to_side.station {
        let latitude = station.latitude_deg.to_radians();
        let longitude = station.longitude_deg.to_radians();
        let (sin_lat, cos_lat) = latitude.sin_cos();
        let (sin_lon, cos_lon) = longitude.sin_cos();
        let (elevation, azimuth, _) = look_angles_with_basis(
            from.position,
            to.position,
            [cos_lat * cos_lon, cos_lat * sin_lon, sin_lat],
            [-sin_lon, cos_lon, 0.0],
            [-sin_lat * cos_lon, -sin_lat * sin_lon, cos_lat],
        );
        elevation_deg = Some(elevation);
        azimuth_deg = Some(azimuth);
    }

    let mut margins: Vec<f64> = Vec::new();
    if let (Some(minimum), Some(elevation)) = (min_elevation, elevation_deg) {
        margins.push(elevation - minimum);
    }
    if let (Some((minimum, maximum)), Some(azimuth)) = (azimuth_range, azimuth_deg) {
        margins.push(azimuth_margin(azimuth, minimum, maximum));
    }
    if occlude_earth {
        margins.push(occlusion_margin(from.position, to.position));
    }
    let distance = separation_margin(range, min_range_km, max_range_km);
    if distance.is_finite() {
        margins.push(distance);
    }
    if let (Some(sensor), Some(frame)) = (from_side.sensor, from.sensor_frame) {
        margins.push(sensor_margin(sensor, &frame, from.position, to.position));
    }
    if let (Some(sensor), Some(frame)) = (to_side.sensor, to.sensor_frame) {
        margins.push(sensor_margin(sensor, &frame, to.position, from.position));
    }

    // 太阳约束：对所有卫星本体（含传感器宿主）都须满足。
    let mut lighting_margin_km = None;
    if lighting != "none" {
        let time = start + ChronoDuration::milliseconds((t_seconds * 1000.0).round() as i64);
        let sun = attitude::sun_direction_ecef(time);
        let mut combined = f64::INFINITY;
        if from_side.body.is_some() {
            combined = combined.min(sunlight_margin(from.position, sun));
        }
        if to_side.body.is_some() {
            combined = combined.min(sunlight_margin(to.position, sun));
        }
        if combined.is_finite() {
            lighting_margin_km = Some(combined);
            margins.push(if lighting == "umbra" {
                -combined
            } else {
                combined
            });
        }
    }

    let g = margins
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min);
    let g = if g.is_finite() { g } else { 1.0 };

    AccessEval {
        g,
        elevation_deg,
        range_km: range,
        lighting_margin_km,
        ok: g > 0.0,
    }
}

/// 解析单个参与方；传感器会同时解析其宿主卫星。
fn resolve_access_side<'a>(
    data: &'a ScenarioData,
    participant: &AccessParticipant,
) -> Result<AccessSide<'a>, String> {
    match participant.kind.as_str() {
        PARTICIPANT_SATELLITE => {
            let satellite = data
                .satellite(&participant.id)
                .ok_or_else(|| format!("场景中不存在卫星 {}", participant.id))?;
            Ok(AccessSide {
                kind: PARTICIPANT_SATELLITE,
                id: satellite.id.clone(),
                name: satellite.name.clone(),
                body: Some(satellite),
                station: None,
                sensor: None,
                sensor_target: None,
                body_index: None,
            })
        }
        PARTICIPANT_GROUND_STATION => {
            let station = data
                .ground_station(&participant.id)
                .ok_or_else(|| format!("场景中不存在地面站 {}", participant.id))?;
            Ok(AccessSide {
                kind: PARTICIPANT_GROUND_STATION,
                id: station.id.clone(),
                name: station.name.clone(),
                body: None,
                station: Some(station),
                sensor: None,
                sensor_target: None,
                body_index: None,
            })
        }
        PARTICIPANT_SENSOR => {
            let sensor = data
                .sensor(&participant.id)
                .ok_or_else(|| format!("场景中不存在传感器 {}", participant.id))?;
            let satellite = data
                .satellite(&sensor.satellite_id)
                .ok_or_else(|| format!("传感器 {} 的宿主卫星不存在", sensor.name))?;
            Ok(AccessSide {
                kind: PARTICIPANT_SENSOR,
                id: sensor.id.clone(),
                name: sensor.name.clone(),
                body: Some(satellite),
                station: None,
                sensor: Some(sensor),
                sensor_target: target_ecef(data, sensor),
                body_index: None,
            })
        }
        other => Err(format!("未知的 Access 参与方类型：{other}")),
    }
}

/// 计算任意两个参与者之间的 Access 窗口（生产路径，`search_scalar` 边界搜索）。
pub fn compute_access_general<'a>(
    data: &'a ScenarioData,
    from: &AccessParticipant,
    to: &AccessParticipant,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    step_seconds: f64,
    options: &AccessOptions,
) -> Result<AccessReport, String> {
    let total_seconds = (end - start).num_milliseconds() as f64 / 1000.0;
    if total_seconds <= 0.0 {
        return Err("结束时间必须晚于开始时间".into());
    }
    let count = sample_count(total_seconds, step_seconds)?;

    let mut from_side = resolve_access_side(data, from)?;
    let mut to_side = resolve_access_side(data, to)?;

    if from_side.kind == PARTICIPANT_GROUND_STATION && to_side.kind == PARTICIPANT_GROUND_STATION {
        return Err("Access 不支持地面站–地面站组合".into());
    }
    if from_side.kind == PARTICIPANT_SENSOR && to_side.kind == PARTICIPANT_SENSOR {
        return Err("Access 不支持传感器–传感器组合".into());
    }
    if from_side.id == to_side.id && from_side.kind == to_side.kind {
        return Err("Access 起止对象不能相同".into());
    }
    for side in [&from_side, &to_side] {
        if let Some(sensor) = side.sensor {
            if !sensor.enabled {
                return Err(format!("传感器 {} 未启用", sensor.name));
            }
        }
    }

    // 旧接口的「可选传感器」绑定到卫星参与方。
    if let Some(sensor_id) = options.sensor_id.as_deref() {
        let sensor = data
            .sensor(sensor_id)
            .ok_or_else(|| format!("场景中不存在传感器 {sensor_id}"))?;
        if !sensor.enabled {
            return Err("所选传感器未启用".into());
        }
        let attached = if from_side
            .body
            .map(|satellite| satellite.id == sensor.satellite_id)
            .unwrap_or(false)
        {
            Some(&mut from_side)
        } else if to_side
            .body
            .map(|satellite| satellite.id == sensor.satellite_id)
            .unwrap_or(false)
        {
            Some(&mut to_side)
        } else {
            None
        };
        match attached {
            Some(side) => {
                side.sensor = Some(sensor);
                side.sensor_target = target_ecef(data, sensor);
            }
            None => return Err("所选传感器未绑定到任一卫星参与方".into()),
        }
    }

    // 仰角默认取地面站自身的最小仰角。
    let min_elevation = options.min_elevation_deg.or_else(|| {
        from_side
            .station
            .map(|station| station.min_elevation_deg)
            .or_else(|| to_side.station.map(|station| station.min_elevation_deg))
    });
    if let Some(minimum) = min_elevation {
        if !minimum.is_finite() || !(0.0..=90.0).contains(&minimum) {
            return Err("最小仰角需在 [0, 90] 度内".into());
        }
        if from_side.station.is_none() && to_side.station.is_none() {
            return Err("仰角约束需要地面站参与方".into());
        }
    }

    let azimuth_range = match (options.azimuth_min_deg, options.azimuth_max_deg) {
        (Some(minimum), Some(maximum)) => {
            if !minimum.is_finite()
                || !maximum.is_finite()
                || !(0.0..=360.0).contains(&minimum)
                || !(0.0..=360.0).contains(&maximum)
                || (minimum - maximum).abs() < 1e-9
            {
                return Err("方位角范围需为 [0, 360] 度内的两个不同值".into());
            }
            if from_side.station.is_none() && to_side.station.is_none() {
                return Err("方位角约束需要地面站参与方".into());
            }
            Some((minimum, maximum))
        }
        (None, None) => None,
        _ => return Err("方位角范围需同时填写上下限".into()),
    };

    for (value, label) in [
        (options.min_range_km, "最小斜距"),
        (options.max_range_km, "最大斜距"),
    ] {
        if let Some(value) = value {
            if !value.is_finite() || !(0.0..=1.0e9).contains(&value) {
                return Err(format!("{label}需为非负有限值"));
            }
        }
    }
    if let (Some(minimum), Some(maximum)) = (options.min_range_km, options.max_range_km) {
        if minimum >= maximum {
            return Err("最小斜距必须小于最大斜距".into());
        }
    }

    let lighting = options
        .lighting
        .clone()
        .unwrap_or_else(|| "none".to_string());
    if !matches!(lighting.as_str(), "none" | "sunlight" | "umbra") {
        return Err("太阳约束需为 none、sunlight 或 umbra".into());
    }

    // 收集至多两个不同的卫星本体，准备传播器。
    let mut bodies: Vec<PreparedBody<'a>> = Vec::new();
    let mut body_ids: Vec<String> = Vec::new();
    for side in [&mut from_side, &mut to_side] {
        if let Some(satellite) = side.body {
            if let Some(index) = body_ids.iter().position(|id| id == &satellite.id) {
                side.body_index = Some(index);
                continue;
            }
            let prepared = if satellite.propagator_type == "numerical" {
                PreparedBody::Numerical(numerical::propagate(
                    satellite,
                    start,
                    total_seconds,
                    step_seconds,
                )?)
            } else {
                let (elements, constants) = prepare(satellite)?;
                PreparedBody::Sgp4 {
                    elements,
                    constants,
                }
            };
            body_ids.push(satellite.id.clone());
            side.body_index = Some(bodies.len());
            bodies.push(prepared);
        }
    }

    let use_numerical_frame = bodies
        .iter()
        .any(|body| matches!(body, PreparedBody::Numerical(_)));

    let mut constraints = Vec::new();
    if min_elevation.is_some() {
        constraints.push(CONSTRAINT_ELEVATION.to_string());
    }
    if options.occlude_earth.unwrap_or(true) {
        constraints.push(CONSTRAINT_OCCLUSION.to_string());
    }
    if azimuth_range.is_some() {
        constraints.push(CONSTRAINT_AZIMUTH.to_string());
    }
    if from_side.sensor.is_some() || to_side.sensor.is_some() {
        constraints.push(CONSTRAINT_SENSOR.to_string());
    }
    if options.min_range_km.is_some() || options.max_range_km.is_some() {
        constraints.push(CONSTRAINT_RANGE.to_string());
    }
    if lighting != "none" {
        constraints.push(CONSTRAINT_LIGHTING.to_string());
    }

    let engine = AccessEngine {
        start,
        total_seconds,
        from: from_side,
        to: to_side,
        bodies,
        min_elevation,
        azimuth_range,
        occlude_earth: options.occlude_earth.unwrap_or(true),
        min_range_km: options.min_range_km,
        max_range_km: options.max_range_km,
        lighting,
    };

    let et_start = crate::time::shared().et(start)?;
    let et_end = crate::time::shared().et(end)?;
    if !et_start.is_finite() || !et_end.is_finite() || et_end <= et_start {
        return Err("分析区间的 ET 转换失败".into());
    }
    let intervals = search_scalar(
        |et| {
            engine
                .scalar_at_et(et)
                .map_err(|_| GeoError::BadSearch("KST Access 求值失败"))
        },
        &[Interval {
            start: et_start,
            end: et_end,
        }],
        Condition::GreaterThan,
        0.0,
        FinderOptions {
            step: step_seconds,
            tolerance: 1e-3,
            adjustment: 0.0,
        },
    )
    .map_err(|err| format!("Access 窗口搜索失败：{err}"))?;

    let mut windows = Vec::new();
    for interval in intervals {
        let start_time = crate::time::shared().utc_from_et(interval.start)?;
        let end_time = crate::time::shared().utc_from_et(interval.end)?;
        let mut start_seconds =
            (start_time - start).num_microseconds().unwrap_or(0) as f64 / 1.0e6;
        let mut end_seconds = (end_time - start).num_microseconds().unwrap_or(0) as f64 / 1.0e6;
        if start_seconds <= 1e-3 {
            start_seconds = 0.0;
        }
        if (total_seconds - end_seconds).abs() <= 1e-3 {
            end_seconds = total_seconds;
        }
        start_seconds = start_seconds.clamp(0.0, total_seconds);
        end_seconds = end_seconds.clamp(0.0, total_seconds);
        if end_seconds <= start_seconds {
            continue;
        }

        let mut max_elevation = f64::NEG_INFINITY;
        let mut min_range = f64::INFINITY;
        let mut max_range = 0.0_f64;
        let mut cursor = start_seconds;
        while cursor < end_seconds {
            let sample = engine.evaluate(cursor)?;
            if let Some(elevation) = sample.elevation_deg {
                max_elevation = max_elevation.max(elevation);
            }
            min_range = min_range.min(sample.range_km);
            max_range = max_range.max(sample.range_km);
            cursor += step_seconds;
        }
        let sample = engine.evaluate(end_seconds)?;
        if let Some(elevation) = sample.elevation_deg {
            max_elevation = max_elevation.max(elevation);
        }
        min_range = min_range.min(sample.range_km);
        max_range = max_range.max(sample.range_km);
        if !max_elevation.is_finite() {
            max_elevation = 0.0;
        }
        if !min_range.is_finite() {
            min_range = 0.0;
        }

        windows.push(AccessWindow {
            index: windows.len() as u32 + 1,
            start_utc: format_utc(
                start + ChronoDuration::milliseconds((start_seconds * 1000.0).round() as i64),
            ),
            end_utc: format_utc(
                start + ChronoDuration::milliseconds((end_seconds * 1000.0).round() as i64),
            ),
            start_seconds,
            end_seconds,
            duration_seconds: end_seconds - start_seconds,
            max_elevation_deg: max_elevation,
            min_range_km: min_range,
            max_range_km: max_range,
            constraints: constraints.clone(),
        });
    }

    let mut samples = Vec::with_capacity(count);
    for index in 0..count {
        let t_seconds = index as f64 * step_seconds;
        let sample = engine.evaluate(t_seconds)?;
        samples.push(AccessSample {
            t_seconds,
            elevation_deg: sample.elevation_deg,
            range_km: sample.range_km,
            lighting_margin_km: sample.lighting_margin_km,
            g: sample.g,
            ok: sample.ok,
        });
    }

    let total_duration: f64 = windows.iter().map(|window| window.duration_seconds).sum();
    let longest = windows
        .iter()
        .map(|window| window.duration_seconds)
        .fold(0.0_f64, f64::max);

    let legacy_satellite = [&engine.from, &engine.to]
        .into_iter()
        .find(|side| side.body.is_some())
        .map(|side| (side.body.unwrap().id.clone(), side.body.unwrap().name.clone()));
    let legacy_station = [&engine.from, &engine.to]
        .into_iter()
        .find(|side| side.station.is_some())
        .map(|side| (side.id.clone(), side.name.clone()));
    let sensor_side = [&engine.from, &engine.to]
        .into_iter()
        .find(|side| side.sensor.is_some());

    Ok(AccessReport {
        satellite_id: legacy_satellite
            .as_ref()
            .map(|item| item.0.clone())
            .unwrap_or_default(),
        satellite_name: legacy_satellite
            .as_ref()
            .map(|item| item.1.clone())
            .unwrap_or_default(),
        ground_station_id: legacy_station
            .as_ref()
            .map(|item| item.0.clone())
            .unwrap_or_default(),
        ground_station_name: legacy_station
            .as_ref()
            .map(|item| item.1.clone())
            .unwrap_or_default(),
        from_id: engine.from.id.clone(),
        from_name: engine.from.name.clone(),
        from_type: engine.from.kind.to_string(),
        to_id: engine.to.id.clone(),
        to_name: engine.to.name.clone(),
        to_type: engine.to.kind.to_string(),
        from_body_id: engine.from.body.map(|satellite| satellite.id.clone()),
        to_body_id: engine.to.body.map(|satellite| satellite.id.clone()),
        min_elevation_deg: min_elevation.unwrap_or(0.0),
        start: format_utc(start),
        end: format_utc(end),
        step_seconds,
        window_count: windows.len() as u32,
        total_duration_seconds: total_duration,
        longest_window_seconds: longest,
        constraints,
        azimuth_min_deg: azimuth_range.map(|(minimum, _)| minimum),
        azimuth_max_deg: azimuth_range.map(|(_, maximum)| maximum),
        min_range_km: options.min_range_km,
        max_range_km: options.max_range_km,
        lighting: engine.lighting.clone(),
        sensor_id: sensor_side.map(|side| side.sensor.unwrap().id.clone()),
        sensor_name: sensor_side.map(|side| side.sensor.unwrap().name.clone()),
        reference_frame: if use_numerical_frame {
            crate::frames::FRAME_NUMERICAL_EARTH
        } else {
            crate::frames::FRAME_SGP4_EARTH
        }
        .to_string(),
        time_context: Some(crate::time::shared().metadata()),
        windows,
        samples,
    })
}

/// 计算卫星与地面站的 Access 窗口（旧签名兼容入口）。
pub fn compute_access(
    data: &ScenarioData,
    satellite_id: &str,
    ground_station_id: &str,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    step_seconds: f64,
    options: &AccessOptions,
) -> Result<AccessReport, String> {
    let from = AccessParticipant {
        kind: PARTICIPANT_SATELLITE.to_string(),
        id: satellite_id.to_string(),
    };
    let to = AccessParticipant {
        kind: PARTICIPANT_GROUND_STATION.to_string(),
        id: ground_station_id.to_string(),
    };
    compute_access_general(data, &from, &to, start, end, step_seconds, options)
}

/// 阶段 2 的固定步长 + 二分细化实现，保留为回归对照；生产路径使用
/// [`compute_access`]（`search_scalar` 边界搜索）。
#[allow(dead_code)]
fn compute_access_sampled_legacy(
    data: &ScenarioData,
    satellite_id: &str,
    ground_station_id: &str,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    step_seconds: f64,
    options: &AccessOptions,
) -> Result<AccessReport, String> {
    let satellite = data
        .satellite(satellite_id)
        .ok_or_else(|| format!("场景中不存在卫星 {satellite_id}"))?;
    let station = data
        .ground_station(ground_station_id)
        .ok_or_else(|| format!("场景中不存在地面站 {ground_station_id}"))?;

    let min_elevation = options
        .min_elevation_deg
        .unwrap_or(station.min_elevation_deg);
    if !min_elevation.is_finite() || !(0.0..=90.0).contains(&min_elevation) {
        return Err("最小仰角需在 [0, 90] 度内".into());
    }

    let azimuth_range = match (options.azimuth_min_deg, options.azimuth_max_deg) {
        (Some(minimum), Some(maximum)) => {
            if !minimum.is_finite()
                || !maximum.is_finite()
                || !(0.0..=360.0).contains(&minimum)
                || !(0.0..=360.0).contains(&maximum)
                || (minimum - maximum).abs() < 1e-9
            {
                return Err("方位角范围需为 [0, 360] 度内的两个不同值".into());
            }
            Some((minimum, maximum))
        }
        (None, None) => None,
        _ => return Err("方位角范围需同时填写上下限".into()),
    };

    let sensor = match options.sensor_id.as_deref() {
        Some(id) => {
            let sensor = data
                .sensor(id)
                .ok_or_else(|| format!("场景中不存在传感器 {id}"))?;
            if sensor.satellite_id != satellite.id {
                return Err("所选传感器未绑定到该卫星".into());
            }
            if !sensor.enabled {
                return Err("所选传感器未启用".into());
            }
            Some(sensor)
        }
        None => None,
    };

    let total_seconds = (end - start).num_milliseconds() as f64 / 1000.0;
    if total_seconds <= 0.0 {
        return Err("结束时间必须晚于开始时间".into());
    }
    let count = sample_count(total_seconds, step_seconds)?;

    let numerical_track = if satellite.propagator_type == "numerical" {
        Some(numerical::propagate(
            satellite,
            start,
            total_seconds,
            step_seconds,
        )?)
    } else {
        None
    };
    let sgp4 = if numerical_track.is_none() {
        Some(prepare(satellite)?)
    } else {
        None
    };
    let source = match (&numerical_track, &sgp4) {
        (Some(track), _) => StateSource::Numerical {
            states: &track.states,
        },
        (None, Some((elements, constants))) => StateSource::Sgp4 {
            elements,
            constants,
        },
        _ => return Err("传播器初始化失败".into()),
    };

    let station_position = station_ecef(station);
    let latitude = station.latitude_deg.to_radians();
    let longitude = station.longitude_deg.to_radians();
    let (sin_lat, cos_lat) = latitude.sin_cos();
    let (sin_lon, cos_lon) = longitude.sin_cos();

    let mut constraints = vec![
        CONSTRAINT_ELEVATION.to_string(),
        CONSTRAINT_OCCLUSION.to_string(),
    ];
    if azimuth_range.is_some() {
        constraints.push(CONSTRAINT_AZIMUTH.to_string());
    }
    if sensor.is_some() {
        constraints.push(CONSTRAINT_SENSOR.to_string());
    }

    let context = AccessContext {
        source,
        satellite,
        start,
        station_position,
        up: [cos_lat * cos_lon, cos_lat * sin_lon, sin_lat],
        east: [-sin_lon, cos_lon, 0.0],
        north: [-sin_lat * cos_lon, -sin_lat * sin_lon, cos_lat],
        min_elevation,
        azimuth_range,
        sensor,
        sensor_target: sensor.and_then(|item| target_ecef(data, item)),
    };

    struct ActiveWindow {
        start_seconds: f64,
        max_elevation_deg: f64,
    }

    let mut windows = Vec::new();
    let mut active: Option<ActiveWindow> = None;
    let mut previous: Option<(f64, ConstraintSample)> = None;

    let push_window = |start_seconds: f64,
                       end_seconds: f64,
                       max_elevation_deg: f64,
                       windows: &mut Vec<AccessWindow>| {
        let end_seconds = end_seconds.max(start_seconds);
        let index = windows.len() as u32 + 1;
        windows.push(AccessWindow {
            index,
            start_utc: format_utc(
                start + ChronoDuration::milliseconds((start_seconds * 1000.0).round() as i64),
            ),
            end_utc: format_utc(
                start + ChronoDuration::milliseconds((end_seconds * 1000.0).round() as i64),
            ),
            start_seconds,
            end_seconds,
            duration_seconds: end_seconds - start_seconds,
            max_elevation_deg,
            min_range_km: 0.0,
            max_range_km: 0.0,
            constraints: constraints.clone(),
        });
    };

    for sample_index in 0..count {
        let t_seconds = sample_index as f64 * step_seconds;
        let current = context.evaluate(t_seconds)?;

        if current.ok {
            match active.as_mut() {
                Some(window) => {
                    if current.elevation_deg > window.max_elevation_deg {
                        window.max_elevation_deg = current.elevation_deg;
                    }
                }
                None => {
                    let start_seconds = match previous {
                        Some((previous_t, previous_sample)) if !previous_sample.ok => {
                            refine_boundary(previous_t, t_seconds, false, |time| {
                                context.evaluate(time)
                            })?
                        }
                        _ => t_seconds,
                    };
                    active = Some(ActiveWindow {
                        start_seconds,
                        max_elevation_deg: current.elevation_deg,
                    });
                }
            }
        } else if let Some(window) = active.take() {
            let end_seconds = match previous {
                Some((previous_t, previous_sample)) if previous_sample.ok => {
                    refine_boundary(previous_t, t_seconds, true, |time| context.evaluate(time))?
                }
                _ => t_seconds,
            };
            push_window(
                window.start_seconds,
                end_seconds,
                window.max_elevation_deg,
                &mut windows,
            );
        }

        previous = Some((t_seconds, current));
    }

    if let Some(window) = active.take() {
        push_window(
            window.start_seconds,
            total_seconds,
            window.max_elevation_deg,
            &mut windows,
        );
    }

    let total_duration: f64 = windows.iter().map(|window| window.duration_seconds).sum();
    let longest = windows
        .iter()
        .map(|window| window.duration_seconds)
        .fold(0.0_f64, f64::max);

    Ok(AccessReport {
        satellite_id: satellite.id.clone(),
        satellite_name: satellite.name.clone(),
        ground_station_id: station.id.clone(),
        ground_station_name: station.name.clone(),
        from_id: satellite.id.clone(),
        from_name: satellite.name.clone(),
        from_type: PARTICIPANT_SATELLITE.to_string(),
        to_id: station.id.clone(),
        to_name: station.name.clone(),
        to_type: PARTICIPANT_GROUND_STATION.to_string(),
        from_body_id: Some(satellite.id.clone()),
        to_body_id: None,
        min_elevation_deg: min_elevation,
        start: format_utc(start),
        end: format_utc(end),
        step_seconds,
        window_count: windows.len() as u32,
        total_duration_seconds: total_duration,
        longest_window_seconds: longest,
        constraints,
        azimuth_min_deg: azimuth_range.map(|(minimum, _)| minimum),
        azimuth_max_deg: azimuth_range.map(|(_, maximum)| maximum),
        min_range_km: options.min_range_km,
        max_range_km: options.max_range_km,
        lighting: options
            .lighting
            .clone()
            .unwrap_or_else(|| "none".to_string()),
        sensor_id: sensor.map(|item| item.id.clone()),
        sensor_name: sensor.map(|item| item.name.clone()),
        reference_frame: if numerical_track.is_some() {
            crate::frames::FRAME_NUMERICAL_EARTH
        } else {
            crate::frames::FRAME_SGP4_EARTH
        }
        .to_string(),
        time_context: Some(crate::time::shared().metadata()),
        windows,
        samples: Vec::new(),
    })
}

/// 按 id 列表或启用状态筛选卫星。
fn select_satellites<'a>(
    data: &'a ScenarioData,
    satellite_ids: Option<&[String]>,
) -> Result<Vec<&'a SatelliteObject>, String> {
    let mut satellites = Vec::new();
    for satellite in &data.satellites {
        let selected = match satellite_ids {
            Some(ids) => ids.iter().any(|id| id == &satellite.id),
            None => satellite.enabled,
        };
        if selected {
            satellites.push(satellite);
        }
    }
    if satellites.is_empty() {
        return Err("请至少选择一颗卫星".into());
    }
    Ok(satellites)
}

/// 一次性传播所选卫星的地固系位置序列。
fn satellite_positions(
    satellites: &[&SatelliteObject],
    start: DateTime<Utc>,
    total_seconds: f64,
    step_seconds: f64,
    sample_count: usize,
) -> Result<Vec<Vec<[f64; 3]>>, String> {
    let mut positions = Vec::with_capacity(satellites.len());
    for satellite in satellites {
        let series: Vec<[f64; 3]> = if satellite.propagator_type == "numerical" {
            numerical::propagate(satellite, start, total_seconds, step_seconds)?
                .states
                .into_iter()
                .map(|state| state.position)
                .collect()
        } else {
            let (elements, constants) = prepare(satellite)?;
            let mut values = Vec::with_capacity(sample_count);
            for sample_index in 0..sample_count {
                let t_seconds = sample_index as f64 * step_seconds;
                let time =
                    start + ChronoDuration::milliseconds((t_seconds * 1000.0).round() as i64);
                values.push(propagate_ecef(&elements, &constants, time)?);
            }
            values
        };
        positions.push(series);
    }
    Ok(positions)
}

/// 网格点计数：与覆盖计算使用的等经纬网格生成规则一致。
pub fn coverage_point_count(region: &CoverageRegion, grid_step_deg: f64) -> usize {
    if !grid_step_deg.is_finite() || grid_step_deg <= 0.0 {
        return usize::MAX;
    }
    let latitude_steps = ((region.max_latitude_deg - region.min_latitude_deg) / grid_step_deg)
        .ceil()
        .max(0.0) as usize;
    let longitude_steps = ((region.max_longitude_deg - region.min_longitude_deg) / grid_step_deg)
        .ceil()
        .max(0.0) as usize;
    (latitude_steps + 1) * (longitude_steps + 1)
}

/// 覆盖计算请求：可由定义驱动，也可承载旧的一次性快捷参数。
#[derive(Debug, Clone)]
pub struct CoverageRequest {
    pub definition_id: Option<String>,
    pub region: CoverageRegion,
    pub grid_step_deg: f64,
    pub step_seconds: f64,
    pub min_elevation_deg: f64,
    pub occlude_earth: bool,
    pub min_range_km: Option<f64>,
    pub max_range_km: Option<f64>,
    pub lighting: String,
    pub n_fold: u32,
    pub assets: Vec<CoverageAsset>,
}

struct ResolvedCoverageAsset<'a> {
    kind: &'static str,
    id: String,
    name: String,
    host: &'a SatelliteObject,
    sensor: Option<&'a SensorObject>,
    sensor_target: Option<[f64; 3]>,
    body_index: usize,
}

fn resolve_coverage_assets<'a>(
    data: &'a ScenarioData,
    assets: &[CoverageAsset],
) -> Result<Vec<ResolvedCoverageAsset<'a>>, String> {
    let mut resolved = Vec::new();
    for asset in assets {
        match asset.kind.as_str() {
            PARTICIPANT_SATELLITE => {
                let satellite = data
                    .satellite(&asset.id)
                    .ok_or_else(|| format!("场景中不存在卫星 {}", asset.id))?;
                if !satellite.enabled {
                    continue;
                }
                resolved.push(ResolvedCoverageAsset {
                    kind: PARTICIPANT_SATELLITE,
                    id: satellite.id.clone(),
                    name: satellite.name.clone(),
                    host: satellite,
                    sensor: None,
                    sensor_target: None,
                    body_index: 0,
                });
            }
            PARTICIPANT_SENSOR => {
                let sensor = data
                    .sensor(&asset.id)
                    .ok_or_else(|| format!("场景中不存在传感器 {}", asset.id))?;
                if !sensor.enabled {
                    continue;
                }
                let satellite = data.satellite(&sensor.satellite_id).ok_or_else(|| {
                    format!(
                        "传感器 {} 的宿主卫星 {} 不存在",
                        sensor.name, sensor.satellite_id
                    )
                })?;
                if !satellite.enabled {
                    continue;
                }
                let sensor_target = match (&sensor.target_station_id, sensor.pointing_mode.as_str()) {
                    (Some(station_id), "target") => Some(
                        data.ground_station(station_id)
                            .map(station_ecef)
                            .unwrap_or([0.0, 0.0, 0.0]),
                    ),
                    _ => None,
                };
                resolved.push(ResolvedCoverageAsset {
                    kind: PARTICIPANT_SENSOR,
                    id: sensor.id.clone(),
                    name: sensor.name.clone(),
                    host: satellite,
                    sensor: Some(sensor),
                    sensor_target,
                    body_index: 0,
                });
            }
            other => return Err(format!("覆盖资产类型无效：{other}")),
        }
    }
    if resolved.is_empty() {
        return Err("没有启用的覆盖资产，请启用至少一颗卫星或一个传感器".into());
    }
    Ok(resolved)
}

/// 计算传感器资产在给定时刻的指向基；卫星资产返回 `None`。
fn coverage_sensor_frame(
    asset: &ResolvedCoverageAsset,
    position: [f64; 3],
    velocity: [f64; 3],
    start: DateTime<Utc>,
    t_seconds: f64,
) -> Result<Option<sensor::SensorFrame>, String> {
    let Some(sensor) = asset.sensor else {
        return Ok(None);
    };
    let time = start + ChronoDuration::milliseconds((t_seconds * 1000.0).round() as i64);
    let attitude = satellite_attitude(asset.host, position, velocity, time);
    let geodetic = ecef_to_geodetic(position)?;
    Ok(sensor::frame_at(
        sensor,
        position,
        geodetic[1],
        geodetic[0],
        asset.sensor_target,
        attitude.as_ref(),
    ))
}

fn coverage_asset_state_at(
    asset: &ResolvedCoverageAsset,
    bodies: &[PreparedBody],
    start: DateTime<Utc>,
    t_seconds: f64,
) -> Result<SideState, String> {
    let (position, velocity) = bodies[asset.body_index].state_at(start, t_seconds)?;
    let sensor_frame = coverage_sensor_frame(asset, position, velocity, start, t_seconds)?;
    Ok(SideState {
        position,
        sensor_frame,
    })
}

/// 二分细化可见性边界；`ok_low` 表示 `low` 端点的可见性。
fn refine_visibility_boundary<F>(
    mut low: f64,
    mut high: f64,
    ok_low: bool,
    evaluate: &mut F,
) -> Result<f64, String>
where
    F: FnMut(f64) -> Result<bool, String>,
{
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        if evaluate(middle)? == ok_low {
            low = middle;
        } else {
            high = middle;
        }
    }
    Ok((low + high) / 2.0)
}

/// 依据采样布尔序列生成覆盖区间，并在边界处做局部二分细化。
fn collect_visibility_intervals<F>(
    visible: &[bool],
    step_seconds: f64,
    total_seconds: f64,
    evaluate: &mut F,
) -> Result<Vec<(f64, f64)>, String>
where
    F: FnMut(f64) -> Result<bool, String>,
{
    let mut intervals = Vec::new();
    let mut index = 0;
    while index < visible.len() {
        if !visible[index] {
            index += 1;
            continue;
        }
        let start = if index == 0 {
            0.0
        } else {
            refine_visibility_boundary(
                (index as f64 - 1.0) * step_seconds,
                index as f64 * step_seconds,
                false,
                evaluate,
            )?
        };
        let mut end_index = index;
        while end_index + 1 < visible.len() && visible[end_index + 1] {
            end_index += 1;
        }
        let end = if end_index + 1 >= visible.len() {
            total_seconds
        } else {
            refine_visibility_boundary(
                end_index as f64 * step_seconds,
                (end_index as f64 + 1.0) * step_seconds,
                true,
                evaluate,
            )?
        };
        if end > start {
            intervals.push((start, end));
        }
        index = end_index + 1;
    }
    Ok(intervals)
}

/// 对单个网格点的多资产区间做扫描，得到瞬时最大重数与 N 重累计时长。
fn fold_statistics(
    asset_intervals: &[Vec<(f64, f64)>],
    total_seconds: f64,
    n_fold: u32,
) -> (u32, f64) {
    let mut events: Vec<(f64, i32)> = Vec::new();
    for intervals in asset_intervals {
        for (start, end) in intervals {
            if *end > *start + 1e-9 {
                events.push((start.max(0.0), 1));
                events.push((end.min(total_seconds), -1));
            }
        }
    }
    if events.is_empty() {
        return (0, 0.0);
    }
    events.sort_by(|left, right| {
        left.0
            .partial_cmp(&right.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut current = 0_i32;
    let mut max_fold = 0_u32;
    let mut n_fold_seconds = 0.0_f64;
    let mut index = 0;
    while index < events.len() {
        let time = events[index].0;
        while index < events.len() && (events[index].0 - time).abs() <= 1e-9 {
            current += events[index].1;
            index += 1;
        }
        let next_time = if index < events.len() {
            events[index].0
        } else {
            total_seconds
        };
        if current > 0 {
            max_fold = max_fold.max(current as u32);
            if current as u32 >= n_fold {
                n_fold_seconds += (next_time - time).max(0.0);
            }
        }
    }
    (max_fold, n_fold_seconds)
}

/// 区域网格覆盖计算（定义驱动）：复用 Access 约束余量 `g`，输出三种基础 FOM。
///
/// 填格主算法：每颗资产本体只传播一次并缓存位置 / 传感器指向，再在粗时间网格上
/// 逐格求 `g`，由符号变化生成区间并局部细化；`search_scalar` 只沿用 Access 窗口
/// 语义，不用于逐格搜索。
pub fn compute_coverage_general(
    data: &ScenarioData,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    request: &CoverageRequest,
) -> Result<CoverageReport, String> {
    let region = request.region;
    if !region.min_latitude_deg.is_finite()
        || !region.max_latitude_deg.is_finite()
        || !region.min_longitude_deg.is_finite()
        || !region.max_longitude_deg.is_finite()
        || !(-90.0..=90.0).contains(&region.min_latitude_deg)
        || !(-90.0..=90.0).contains(&region.max_latitude_deg)
        || !(-180.0..=180.0).contains(&region.min_longitude_deg)
        || !(-180.0..=180.0).contains(&region.max_longitude_deg)
        || region.min_latitude_deg >= region.max_latitude_deg
        || region.min_longitude_deg >= region.max_longitude_deg
    {
        return Err("覆盖区域需为合法的经纬度范围（最小值必须小于最大值）".into());
    }
    if !request.grid_step_deg.is_finite() || !(0.1..=30.0).contains(&request.grid_step_deg) {
        return Err("网格步长需在 [0.1, 30] 度内".into());
    }
    if !request.min_elevation_deg.is_finite()
        || !(0.0..=90.0).contains(&request.min_elevation_deg)
    {
        return Err("最小仰角需在 [0, 90] 度内".into());
    }
    if !matches!(request.lighting.as_str(), "none" | "sunlight" | "umbra") {
        return Err("太阳约束需为 none、sunlight 或 umbra".into());
    }
    for (value, label) in [
        (request.min_range_km, "最小斜距"),
        (request.max_range_km, "最大斜距"),
    ] {
        if let Some(value) = value {
            if !value.is_finite() || value < 0.0 {
                return Err(format!("{label}需为非负有限值"));
            }
        }
    }
    if let (Some(minimum), Some(maximum)) = (request.min_range_km, request.max_range_km) {
        if minimum >= maximum {
            return Err("最小斜距必须小于最大斜距".into());
        }
    }

    let total_seconds = (end - start).num_milliseconds() as f64 / 1000.0;
    if total_seconds <= 0.0 {
        return Err("结束时间必须晚于开始时间".into());
    }
    let step_seconds = request.step_seconds;
    let sample_count = sample_count(total_seconds, step_seconds)?;

    let point_count = coverage_point_count(&region, request.grid_step_deg);
    if point_count > MAX_COVERAGE_POINTS {
        return Err(format!(
            "网格点数为 {point_count}，超过上限 {MAX_COVERAGE_POINTS}，请增大网格步长或缩小区域"
        ));
    }

    let mut assets = resolve_coverage_assets(data, &request.assets)?;
    if request.n_fold < 1 || request.n_fold as usize > assets.len() {
        return Err(format!(
            "N 重覆盖参数需在 [1, 已启用资产数 {}] 内",
            assets.len()
        ));
    }

    // 准备资产本体传播器；同一卫星只准备一次。
    let mut body_ids: Vec<String> = Vec::new();
    let mut bodies: Vec<PreparedBody> = Vec::new();
    for asset in assets.iter_mut() {
        if let Some(index) = body_ids.iter().position(|id| id == &asset.host.id) {
            asset.body_index = index;
            continue;
        }
        let prepared = if asset.host.propagator_type == "numerical" {
            PreparedBody::Numerical(numerical::propagate(
                asset.host,
                start,
                total_seconds,
                step_seconds,
            )?)
        } else {
            let (elements, constants) = prepare(asset.host)?;
            PreparedBody::Sgp4 {
                elements,
                constants,
            }
        };
        body_ids.push(asset.host.id.clone());
        asset.body_index = bodies.len();
        bodies.push(prepared);
    }

    // 每个卫星本体只传播一次，缓存全部采样时刻的位置 / 速度。
    let mut body_states: Vec<Vec<([f64; 3], [f64; 3])>> = Vec::with_capacity(bodies.len());
    for body in &bodies {
        let mut states = Vec::with_capacity(sample_count);
        for index in 0..sample_count {
            states.push(body.state_at(start, index as f64 * step_seconds)?);
        }
        body_states.push(states);
    }

    // 传感器指向只依赖时间，与网格点无关，先按资产缓存。
    let mut asset_frames: Vec<Vec<Option<sensor::SensorFrame>>> = Vec::with_capacity(assets.len());
    for asset in &assets {
        if asset.sensor.is_none() {
            asset_frames.push(Vec::new());
            continue;
        }
        let mut frames = Vec::with_capacity(sample_count);
        for index in 0..sample_count {
            let (position, velocity) = body_states[asset.body_index][index];
            frames.push(coverage_sensor_frame(
                asset,
                position,
                velocity,
                start,
                index as f64 * step_seconds,
            )?);
        }
        asset_frames.push(frames);
    }

    let latitude_steps = ((region.max_latitude_deg - region.min_latitude_deg)
        / request.grid_step_deg)
        .ceil() as usize;
    let longitude_steps = ((region.max_longitude_deg - region.min_longitude_deg)
        / request.grid_step_deg)
        .ceil() as usize;

    let mut points = Vec::with_capacity(point_count);
    let mut instant_counts = vec![0_usize; sample_count];
    let mut covered_points = 0usize;
    let mut multi_covered_points = 0usize;
    let mut n_fold_covered_points = 0usize;
    let mut total_visible = 0.0_f64;
    let mut max_visible = 0.0_f64;
    let mut revisit_multi_sum = 0.0_f64;
    let mut revisit_multi_count = 0usize;
    let mut revisit_single_sum = 0.0_f64;
    let mut revisit_single_count = 0usize;
    let mut max_revisit_overall = 0.0_f64;
    let mut n_fold_seconds_total = 0.0_f64;
    let mut asset_stats: Vec<CoverageSatelliteStat> = assets
        .iter()
        .map(|asset| CoverageSatelliteStat {
            satellite_id: asset.id.clone(),
            satellite_name: asset.name.clone(),
            covered_points: 0,
            coverage_ratio: 0.0,
            total_visible_seconds: 0.0,
            max_visible_seconds: 0.0,
        })
        .collect();

    for lat_index in 0..=latitude_steps {
        let latitude_deg = (region.min_latitude_deg + lat_index as f64 * request.grid_step_deg)
            .min(region.max_latitude_deg);
        for lon_index in 0..=longitude_steps {
            let longitude_deg = (region.min_longitude_deg
                + lon_index as f64 * request.grid_step_deg)
                .min(region.max_longitude_deg);

            let station_position = geodetic_to_ecef(latitude_deg, longitude_deg, 0.0);
            let station = GroundStationObject {
                id: "__coverage_grid__".to_string(),
                name: String::new(),
                enabled: true,
                color: String::new(),
                latitude_deg,
                longitude_deg,
                altitude_km: 0.0,
                min_elevation_deg: request.min_elevation_deg,
            };
            let station_side = AccessSide {
                kind: PARTICIPANT_GROUND_STATION,
                id: station.id.clone(),
                name: String::new(),
                body: None,
                station: Some(&station),
                sensor: None,
                sensor_target: None,
                body_index: None,
            };
            let station_state = SideState {
                position: station_position,
                sensor_frame: None,
            };

            let mut point_intervals: Vec<Vec<(f64, f64)>> = Vec::with_capacity(assets.len());
            let mut point_max_elevation = f64::NEG_INFINITY;
            let mut contributing_assets = 0usize;
            // 瞬时曲线按「该时刻该网格点是否已被任一资产覆盖」去重：
            // 多资产同时可见同一点时只计一次，避免覆盖率超过 1。
            let mut instant_seen = vec![false; sample_count];

            for (asset_index, asset) in assets.iter().enumerate() {
                let asset_side = AccessSide {
                    kind: asset.kind,
                    id: asset.id.clone(),
                    name: asset.name.clone(),
                    body: Some(asset.host),
                    station: None,
                    sensor: asset.sensor,
                    sensor_target: asset.sensor_target,
                    body_index: Some(asset.body_index),
                };

                let mut visible = vec![false; sample_count];
                let mut asset_max_elevation = f64::NEG_INFINITY;
                for index in 0..sample_count {
                    let (position, _) = body_states[asset.body_index][index];
                    let asset_state = SideState {
                        position,
                        sensor_frame: if asset.sensor.is_some() {
                            asset_frames[asset_index][index]
                        } else {
                            None
                        },
                    };
                    let evaluation = combine_side_margins(
                        &station_side,
                        &station_state,
                        &asset_side,
                        &asset_state,
                        Some(request.min_elevation_deg),
                        None,
                        request.occlude_earth,
                        request.min_range_km,
                        request.max_range_km,
                        &request.lighting,
                        start,
                        index as f64 * step_seconds,
                    );
                    if let Some(elevation) = evaluation.elevation_deg {
                        asset_max_elevation = asset_max_elevation.max(elevation);
                    }
                    visible[index] = evaluation.ok;
                    if evaluation.ok && !instant_seen[index] {
                        instant_seen[index] = true;
                        instant_counts[index] += 1;
                    }
                }

                let mut evaluate_ok = |t_seconds: f64| -> Result<bool, String> {
                    let state = coverage_asset_state_at(asset, &bodies, start, t_seconds)?;
                    Ok(combine_side_margins(
                        &station_side,
                        &station_state,
                        &asset_side,
                        &state,
                        Some(request.min_elevation_deg),
                        None,
                        request.occlude_earth,
                        request.min_range_km,
                        request.max_range_km,
                        &request.lighting,
                        start,
                        t_seconds,
                    )
                    .ok)
                };
                let mut intervals = collect_visibility_intervals(
                    &visible,
                    step_seconds,
                    total_seconds,
                    &mut evaluate_ok,
                )?;
                intervals = merge_intervals(intervals);

                let asset_visible_seconds: f64 =
                    intervals.iter().map(|(start, end)| end - start).sum();
                if asset_visible_seconds > 0.0 {
                    contributing_assets += 1;
                    let stats = &mut asset_stats[asset_index];
                    stats.covered_points += 1;
                    stats.total_visible_seconds += asset_visible_seconds;
                    stats.max_visible_seconds = stats.max_visible_seconds.max(asset_visible_seconds);
                }
                if asset_max_elevation.is_finite() {
                    point_max_elevation = point_max_elevation.max(asset_max_elevation);
                }
                point_intervals.push(intervals);
            }

            let merged = merge_intervals(
                point_intervals
                    .iter()
                    .flat_map(|intervals| intervals.iter().copied())
                    .collect(),
            );
            let visible_seconds: f64 =
                merged.iter().map(|(start, end)| end - start).sum();
            let access_count: u32 = point_intervals.iter().map(|item| item.len() as u32).sum();
            let (mean_revisit, max_revisit) = gap_statistics(&merged, total_seconds);
            let (max_fold, n_fold_seconds) =
                fold_statistics(&point_intervals, total_seconds, request.n_fold);
            let n_fold_covered = n_fold_seconds > 0.0;
            let covered = visible_seconds > 0.0;

            if !point_max_elevation.is_finite() {
                point_max_elevation = 0.0;
            }
            if contributing_assets >= 2 {
                multi_covered_points += 1;
            }
            if covered {
                covered_points += 1;
                total_visible += visible_seconds;
                max_visible = max_visible.max(visible_seconds);
            }
            if merged.len() >= 2 {
                revisit_multi_sum += mean_revisit;
                revisit_multi_count += 1;
            } else if merged.len() == 1 {
                revisit_single_sum += mean_revisit;
                revisit_single_count += 1;
            }
            if n_fold_covered {
                n_fold_covered_points += 1;
            }
            n_fold_seconds_total += n_fold_seconds;
            max_revisit_overall = max_revisit_overall.max(max_revisit);

            points.push(CoveragePoint {
                latitude_deg,
                longitude_deg,
                visible_seconds,
                access_count,
                max_elevation_deg: point_max_elevation,
                covered,
                mean_revisit_seconds: mean_revisit,
                max_revisit_seconds: max_revisit,
                max_fold,
                n_fold_seconds,
                n_fold_covered,
                intervals: merged
                    .iter()
                    .map(|(start, end)| CoverageInterval {
                        start_seconds: *start,
                        end_seconds: *end,
                    })
                    .collect(),
            });
        }
    }

    let total_points = points.len();
    let coverage_ratio = if total_points == 0 {
        0.0
    } else {
        covered_points as f64 / total_points as f64
    };
    let average_visible_seconds = if covered_points == 0 {
        0.0
    } else {
        total_visible / covered_points as f64
    };
    let mean_revisit_seconds = if revisit_multi_count > 0 {
        revisit_multi_sum / revisit_multi_count as f64
    } else if revisit_single_count > 0 {
        revisit_single_sum / revisit_single_count as f64
    } else {
        total_seconds
    };
    for stats in &mut asset_stats {
        stats.coverage_ratio = if total_points == 0 {
            0.0
        } else {
            stats.covered_points as f64 / total_points as f64
        };
    }

    let mut constraints = vec![CONSTRAINT_ELEVATION.to_string()];
    if request.occlude_earth {
        constraints.push(CONSTRAINT_OCCLUSION.to_string());
    }
    if assets.iter().any(|asset| asset.sensor.is_some()) {
        constraints.push(CONSTRAINT_SENSOR.to_string());
    }
    if request.min_range_km.is_some() || request.max_range_km.is_some() {
        constraints.push(CONSTRAINT_RANGE.to_string());
    }
    if request.lighting != "none" {
        constraints.push(CONSTRAINT_LIGHTING.to_string());
    }

    let curve = (0..sample_count)
        .map(|index| {
            let t_seconds = index as f64 * step_seconds;
            let time = start + ChronoDuration::milliseconds((t_seconds * 1000.0).round() as i64);
            let instant_covered = instant_counts[index];
            CoverageCurveSample {
                t_seconds,
                start_utc: format_utc(time),
                covered_points: instant_covered,
                total_points,
                coverage_ratio: if total_points == 0 {
                    0.0
                } else {
                    instant_covered as f64 / total_points as f64
                },
            }
        })
        .collect();

    let reference_frame = {
        let has_numerical = assets
            .iter()
            .any(|asset| asset.host.propagator_type == "numerical");
        let has_sgp4 = assets
            .iter()
            .any(|asset| asset.host.propagator_type != "numerical");
        if has_numerical && has_sgp4 {
            crate::frames::FRAME_MIXED_EARTH
        } else if has_numerical {
            crate::frames::FRAME_NUMERICAL_EARTH
        } else {
            crate::frames::FRAME_SGP4_EARTH
        }
    };

    Ok(CoverageReport {
        satellite_ids: body_ids.clone(),
        satellite_names: bodies
            .iter()
            .enumerate()
            .map(|(index, _)| {
                let id = &body_ids[index];
                assets
                    .iter()
                    .find(|asset| &asset.host.id == id)
                    .map(|asset| asset.host.name.clone())
                    .unwrap_or_else(|| id.clone())
            })
            .collect(),
        start: format_utc(start),
        end: format_utc(end),
        step_seconds,
        min_elevation_deg: request.min_elevation_deg,
        region,
        grid_step_deg: request.grid_step_deg,
        total_points,
        covered_points,
        uncovered_points: total_points.saturating_sub(covered_points),
        multi_covered_points,
        coverage_ratio,
        average_visible_seconds,
        max_visible_seconds: max_visible,
        total_visible_seconds: total_visible,
        definition_id: request.definition_id.clone(),
        n_fold: request.n_fold,
        mean_revisit_seconds,
        max_revisit_seconds: max_revisit_overall,
        n_fold_coverage_ratio: if total_points == 0 {
            0.0
        } else {
            n_fold_covered_points as f64 / total_points as f64
        },
        n_fold_time_ratio: if total_points == 0 {
            0.0
        } else {
            n_fold_seconds_total / (total_points as f64 * total_seconds)
        },
        lighting: request.lighting.clone(),
        occlude_earth: request.occlude_earth,
        min_range_km: request.min_range_km,
        max_range_km: request.max_range_km,
        constraints,
        asset_names: assets.iter().map(|asset| asset.name.clone()).collect(),
        analysis_total_seconds: total_seconds,
        satellite_stats: asset_stats,
        reference_frame: reference_frame.to_string(),
        time_context: Some(crate::time::shared().metadata()),
        curve,
        points,
    })
}

/// 供环境模型使用：按时间均匀采样卫星的地固系位置、速度与大地坐标。
pub(crate) fn sample_states(
    satellite: &SatelliteObject,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    step_seconds: f64,
) -> Result<Vec<(f64, [f64; 3], [f64; 3], [f64; 3])>, String> {
    let total_seconds = (end - start).num_milliseconds() as f64 / 1000.0;
    if total_seconds <= 0.0 {
        return Err("结束时间必须晚于开始时间".into());
    }
    let count = sample_count(total_seconds, step_seconds)?;

    if satellite.propagator_type == "numerical" {
        let track = numerical::propagate(satellite, start, total_seconds, step_seconds)?;
        let mut states = Vec::with_capacity(track.states.len());
        for state in &track.states {
            let geodetic = ecef_to_geodetic(state.position)?;
            states.push((state.t_seconds, state.position, state.velocity, geodetic));
        }
        return Ok(states);
    }

    let (elements, constants) = prepare(satellite)?;

    let mut states = Vec::with_capacity(count);
    for sample_index in 0..count {
        let t_seconds = sample_index as f64 * step_seconds;
        let time = start + ChronoDuration::milliseconds((t_seconds * 1000.0).round() as i64);
        let (position, velocity) = propagate_state(&elements, &constants, time)?;
        let geodetic = ecef_to_geodetic(position)?;
        states.push((t_seconds, position, velocity, geodetic));
    }
    Ok(states)
}

/// 传播器对比的单点结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompareSample {
    pub t_seconds: f64,
    pub sgp4_longitude_deg: f64,
    pub sgp4_latitude_deg: f64,
    pub sgp4_altitude_km: f64,
    pub numerical_longitude_deg: f64,
    pub numerical_latitude_deg: f64,
    pub numerical_altitude_km: f64,
    pub position_difference_km: f64,
    pub velocity_difference_km_s: f64,
}

/// 传播器对比统计。
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CompareStatistics {
    pub mean_position_difference_km: f64,
    pub max_position_difference_km: f64,
    pub rms_position_difference_km: f64,
    pub mean_velocity_difference_km_s: f64,
    pub max_velocity_difference_km_s: f64,
    pub rms_velocity_difference_km_s: f64,
}

/// SGP4 与数值积分对比报告。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropagationCompareReport {
    pub satellite_id: String,
    pub satellite_name: String,
    pub start: String,
    pub end: String,
    pub step_seconds: f64,
    /// 对比所用地球固连系（两条轨迹统一到 IAU_EARTH）。
    #[serde(default)]
    pub reference_frame: String,
    #[serde(default)]
    pub time_context: Option<crate::time::TimeMetadata>,
    pub numerical_model: String,
    pub j2_enabled: bool,
    pub drag_enabled: bool,
    pub integration: IntegrationStats,
    pub statistics: CompareStatistics,
    pub sgp4_track: SatelliteTrack,
    pub numerical_track: SatelliteTrack,
    pub samples: Vec<CompareSample>,
}

/// 对同一时间窗口同时计算 SGP4 与数值积分，并统计位置/速度差异。
pub fn compare_propagation(
    satellite: &SatelliteObject,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    step_seconds: f64,
) -> Result<PropagationCompareReport, String> {
    let total_seconds = (end - start).num_milliseconds() as f64 / 1000.0;
    if total_seconds <= 0.0 {
        return Err("结束时间必须晚于开始时间".into());
    }
    let count = sample_count(total_seconds, step_seconds)?;

    let (elements, constants) = prepare(satellite)?;
    let numerical = numerical::propagate(satellite, start, total_seconds, step_seconds)?;
    if numerical.states.len() != count {
        return Err("数值积分采样数量与预期不一致".into());
    }

    let mut sgp4_samples = Vec::with_capacity(count);
    let mut numerical_samples = Vec::with_capacity(count);
    let mut compare_samples = Vec::with_capacity(count);
    let mut previous_sgp4_longitude: Option<f64> = None;
    let mut previous_numerical_longitude: Option<f64> = None;

    let mut position_sum = 0.0_f64;
    let mut position_sq_sum = 0.0_f64;
    let mut position_max = 0.0_f64;
    let mut velocity_sum = 0.0_f64;
    let mut velocity_sq_sum = 0.0_f64;
    let mut velocity_max = 0.0_f64;

    for sample_index in 0..count {
        let t_seconds = sample_index as f64 * step_seconds;
        let time = start + ChronoDuration::milliseconds((t_seconds * 1000.0).round() as i64);
        let (teme_position, teme_velocity) = propagate_teme(&elements, &constants, time)?;
        // 统一换到 IAU_EARTH 后比较，避免 PEF 与 IAU_EARTH 的帧差混入传播误差。
        let (j2000_position, j2000_velocity) = crate::time::shared()
            .teme_to_j2000_state(teme_position, teme_velocity, time)?;
        let (sgp4_position, sgp4_velocity) = crate::time::shared()
            .j2000_to_iau_earth_state(j2000_position, j2000_velocity, time)?;
        let numerical_state = &numerical.states[sample_index];

        let [mut sgp4_longitude, sgp4_latitude, sgp4_altitude] =
            ecef_to_geodetic(sgp4_position)?;
        let [mut numerical_longitude, numerical_latitude, numerical_altitude] =
            ecef_to_geodetic(numerical_state.position)?;

        if let Some(previous) = previous_sgp4_longitude {
            while sgp4_longitude - previous > 180.0 {
                sgp4_longitude -= 360.0;
            }
            while sgp4_longitude - previous < -180.0 {
                sgp4_longitude += 360.0;
            }
        }
        previous_sgp4_longitude = Some(sgp4_longitude);
        if let Some(previous) = previous_numerical_longitude {
            while numerical_longitude - previous > 180.0 {
                numerical_longitude -= 360.0;
            }
            while numerical_longitude - previous < -180.0 {
                numerical_longitude += 360.0;
            }
        }
        previous_numerical_longitude = Some(numerical_longitude);

        let position_difference = distance(sgp4_position, numerical_state.position);
        let velocity_difference = distance(sgp4_velocity, numerical_state.velocity);
        position_sum += position_difference;
        position_sq_sum += position_difference * position_difference;
        position_max = position_max.max(position_difference);
        velocity_sum += velocity_difference;
        velocity_sq_sum += velocity_difference * velocity_difference;
        velocity_max = velocity_max.max(velocity_difference);

        sgp4_samples.push(TrackSample {
            t_seconds,
            longitude_deg: sgp4_longitude,
            latitude_deg: sgp4_latitude,
            altitude_km: sgp4_altitude,
        });
        numerical_samples.push(TrackSample {
            t_seconds,
            longitude_deg: numerical_longitude,
            latitude_deg: numerical_latitude,
            altitude_km: numerical_altitude,
        });
        compare_samples.push(CompareSample {
            t_seconds,
            sgp4_longitude_deg: sgp4_longitude,
            sgp4_latitude_deg: sgp4_latitude,
            sgp4_altitude_km: sgp4_altitude,
            numerical_longitude_deg: numerical_longitude,
            numerical_latitude_deg: numerical_latitude,
            numerical_altitude_km: numerical_altitude,
            position_difference_km: position_difference,
            velocity_difference_km_s: velocity_difference,
        });
    }

    let divisor = count as f64;
    let statistics = CompareStatistics {
        mean_position_difference_km: position_sum / divisor,
        max_position_difference_km: position_max,
        rms_position_difference_km: (position_sq_sum / divisor).sqrt(),
        mean_velocity_difference_km_s: velocity_sum / divisor,
        max_velocity_difference_km_s: velocity_max,
        rms_velocity_difference_km_s: (velocity_sq_sum / divisor).sqrt(),
    };

    let sgp4_track = SatelliteTrack {
        satellite_id: format!("{}::sgp4", satellite.id),
        name: format!("{} (SGP4)", satellite.name),
        color: "#4fc3f7".to_string(),
        reference_frame: crate::frames::FRAME_NUMERICAL_EARTH.to_string(),
        samples: sgp4_samples,
    };
    let numerical_track = SatelliteTrack {
        satellite_id: format!("{}::numerical", satellite.id),
        name: format!("{} (初步数值积分)", satellite.name),
        color: "#ffb74d".to_string(),
        reference_frame: crate::frames::FRAME_NUMERICAL_EARTH.to_string(),
        samples: numerical_samples,
    };

    Ok(PropagationCompareReport {
        satellite_id: satellite.id.clone(),
        satellite_name: satellite.name.clone(),
        start: format_utc(start),
        end: format_utc(end),
        step_seconds,
        reference_frame: crate::frames::FRAME_NUMERICAL_EARTH.to_string(),
        time_context: Some(crate::time::shared().metadata()),
        numerical_model: numerical.model,
        j2_enabled: numerical.j2_enabled,
        drag_enabled: numerical.drag_enabled,
        integration: numerical.stats,
        statistics,
        sgp4_track,
        numerical_track,
        samples: compare_samples,
    })
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// 星座批量分析的点统计。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevisitPointStat {
    pub latitude_deg: f64,
    pub longitude_deg: f64,
    pub access_count: u32,
    pub visible_seconds: f64,
    pub mean_gap_seconds: f64,
    pub max_gap_seconds: f64,
    pub max_elevation_deg: f64,
    pub covered: bool,
}

/// 地面站在星座下的 Access 统计。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StationAccessStat {
    pub station_id: String,
    pub station_name: String,
    pub window_count: u32,
    pub total_access_seconds: f64,
    pub mean_gap_seconds: f64,
    pub max_gap_seconds: f64,
    pub first_access_utc: Option<String>,
    pub last_access_end_utc: Option<String>,
}

/// 星座批量覆盖 / Access 分析报告。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConstellationAnalysisReport {
    pub satellite_ids: Vec<String>,
    pub satellite_names: Vec<String>,
    pub start: String,
    pub end: String,
    pub step_seconds: f64,
    pub min_elevation_deg: f64,
    pub region: CoverageRegion,
    pub grid_step_deg: f64,
    pub total_points: usize,
    pub covered_points: usize,
    pub coverage_ratio: f64,
    pub multi_covered_points: usize,
    pub mean_access_count: f64,
    pub mean_revisit_seconds: f64,
    pub max_gap_seconds: f64,
    pub station_stats: Vec<StationAccessStat>,
    pub coverage: CoverageReport,
    pub revisit_points: Vec<RevisitPointStat>,
    pub note: String,
}

/// 允许的星座分析网格点上限。
const MAX_ANALYSIS_POINTS: usize = 1_500;
/// 允许参与批量分析的卫星上限。
const MAX_ANALYSIS_SATELLITES: usize = 48;

fn visibility_intervals(
    series: &[[f64; 3]],
    station_position: [f64; 3],
    up: [f64; 3],
    east: [f64; 3],
    north: [f64; 3],
    min_elevation_deg: f64,
    step_seconds: f64,
    total_seconds: f64,
) -> (Vec<(f64, f64)>, f64) {
    let mut intervals = Vec::new();
    let mut active_start: Option<f64> = None;
    let mut previous: Option<(f64, f64, bool)> = None;
    let mut max_elevation = f64::NEG_INFINITY;

    for (index, satellite_position) in series.iter().enumerate() {
        let t_seconds = index as f64 * step_seconds;
        let (elevation, _, _) =
            look_angles_with_basis(*satellite_position, station_position, up, east, north);
        max_elevation = max_elevation.max(elevation);
        let visible =
            elevation >= min_elevation_deg && !earth_occluded(station_position, *satellite_position);

        if visible {
            if active_start.is_none() {
                let start_seconds = match previous {
                    Some((previous_t, previous_elevation, false))
                        if (elevation - previous_elevation).abs() > 1e-9 =>
                    {
                        let fraction = ((min_elevation_deg - previous_elevation)
                            / (elevation - previous_elevation))
                            .clamp(0.0, 1.0);
                        previous_t + fraction * step_seconds
                    }
                    _ => t_seconds,
                };
                active_start = Some(start_seconds);
            }
        } else if let Some(start_seconds) = active_start.take() {
            let end_seconds = match previous {
                Some((previous_t, previous_elevation, true))
                    if (previous_elevation - elevation).abs() > 1e-9 =>
                {
                    let fraction = ((previous_elevation - min_elevation_deg)
                        / (previous_elevation - elevation))
                        .clamp(0.0, 1.0);
                    previous_t + fraction * step_seconds
                }
                _ => t_seconds,
            };
            intervals.push((start_seconds, end_seconds.max(start_seconds)));
        }
        previous = Some((t_seconds, elevation, visible));
    }

    if let Some(start_seconds) = active_start {
        intervals.push((start_seconds, total_seconds));
    }
    (intervals, max_elevation)
}

fn merge_intervals(mut intervals: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    intervals.retain(|(start, end)| *end > *start + 1e-9);
    intervals.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut merged: Vec<(f64, f64)> = Vec::with_capacity(intervals.len());
    for (start, end) in intervals {
        if let Some(last) = merged.last_mut() {
            if start <= last.1 + 1e-6 {
                last.1 = last.1.max(end);
                continue;
            }
        }
        merged.push((start, end));
    }
    merged
}

/// 统计合并后窗口之间的平均/最大间隙（秒）。
fn gap_statistics(intervals: &[(f64, f64)], total_seconds: f64) -> (f64, f64) {
    if intervals.len() >= 2 {
        let mut sum = 0.0_f64;
        let mut maximum = 0.0_f64;
        for pair in intervals.windows(2) {
            let gap = (pair[1].0 - pair[0].1).max(0.0);
            sum += gap;
            maximum = maximum.max(gap);
        }
        (sum / (intervals.len() - 1) as f64, maximum)
    } else if intervals.len() == 1 {
        let gap = (total_seconds - (intervals[0].1 - intervals[0].0)).max(0.0);
        (gap, gap)
    } else {
        (total_seconds, total_seconds)
    }
}

fn interval_total(intervals: &[(f64, f64)]) -> f64 {
    intervals.iter().map(|(start, end)| (end - start).max(0.0)).sum()
}

/// 星座批量覆盖与 Access 统计。
#[allow(clippy::too_many_arguments)]
pub fn compute_constellation_analysis(
    data: &ScenarioData,
    satellite_ids: Option<&[String]>,
    station_ids: Option<&[String]>,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    step_seconds: f64,
    region: CoverageRegion,
    grid_step_deg: f64,
    min_elevation_deg: f64,
) -> Result<ConstellationAnalysisReport, String> {
    if !region.min_latitude_deg.is_finite()
        || !region.max_latitude_deg.is_finite()
        || !region.min_longitude_deg.is_finite()
        || !region.max_longitude_deg.is_finite()
        || !(-90.0..=90.0).contains(&region.min_latitude_deg)
        || !(-90.0..=90.0).contains(&region.max_latitude_deg)
        || !(-180.0..=180.0).contains(&region.min_longitude_deg)
        || !(-180.0..=180.0).contains(&region.max_longitude_deg)
        || region.min_latitude_deg >= region.max_latitude_deg
        || region.min_longitude_deg >= region.max_longitude_deg
    {
        return Err("覆盖区域需为合法的经纬度范围（最小值必须小于最大值）".into());
    }
    if !grid_step_deg.is_finite() || !(0.1..=30.0).contains(&grid_step_deg) {
        return Err("网格步长需在 [0.1, 30] 度内".into());
    }
    if !min_elevation_deg.is_finite() || !(0.0..=90.0).contains(&min_elevation_deg) {
        return Err("最小仰角需在 [0, 90] 度内".into());
    }

    let total_seconds = (end - start).num_milliseconds() as f64 / 1000.0;
    if total_seconds <= 0.0 {
        return Err("结束时间必须晚于开始时间".into());
    }
    let sample_count = sample_count(total_seconds, step_seconds)?;

    let latitude_steps = ((region.max_latitude_deg - region.min_latitude_deg) / grid_step_deg).ceil()
        as usize;
    let longitude_steps =
        ((region.max_longitude_deg - region.min_longitude_deg) / grid_step_deg).ceil() as usize;
    let point_count = (latitude_steps + 1) * (longitude_steps + 1);
    if point_count > MAX_ANALYSIS_POINTS {
        return Err(format!(
            "星座分析网格点数为 {point_count}，超过上限 {MAX_ANALYSIS_POINTS}，请增大网格步长或缩小区域"
        ));
    }

    let satellites = select_satellites(data, satellite_ids)?;
    if satellites.len() > MAX_ANALYSIS_SATELLITES {
        return Err(format!(
            "星座分析最多支持 {MAX_ANALYSIS_SATELLITES} 颗卫星，当前 {} 颗，请减少选择",
            satellites.len()
        ));
    }
    let combinations = point_count
        .saturating_mul(satellites.len())
        .saturating_mul(sample_count);
    if combinations > 200_000_000 {
        return Err(
            "计算规模过大（网格点×卫星数×采样点超过 2e8），请增大步长、缩小区域或减少卫星".into(),
        );
    }

    let positions = satellite_positions(&satellites, start, total_seconds, step_seconds, sample_count)?;
    let mut satellite_stats: Vec<CoverageSatelliteStat> = satellites
        .iter()
        .map(|satellite| CoverageSatelliteStat {
            satellite_id: satellite.id.clone(),
            satellite_name: satellite.name.clone(),
            covered_points: 0,
            coverage_ratio: 0.0,
            total_visible_seconds: 0.0,
            max_visible_seconds: 0.0,
        })
        .collect();

    let mut coverage_points = Vec::with_capacity(point_count);
    let mut revisit_points = Vec::with_capacity(point_count);
    let mut covered_points = 0usize;
    let mut multi_covered_points = 0usize;
    let mut total_visible = 0.0_f64;
    let mut max_visible = 0.0_f64;
    let mut access_sum = 0.0_f64;
    let mut revisit_sum = 0.0_f64;
    let mut revisit_count = 0usize;
    let mut max_gap = 0.0_f64;

    for lat_index in 0..=latitude_steps {
        let latitude_deg = (region.min_latitude_deg + lat_index as f64 * grid_step_deg)
            .min(region.max_latitude_deg);
        for lon_index in 0..=longitude_steps {
            let longitude_deg = (region.min_longitude_deg + lon_index as f64 * grid_step_deg)
                .min(region.max_longitude_deg);

            let station_position = geodetic_to_ecef(latitude_deg, longitude_deg, 0.0);
            let latitude = latitude_deg.to_radians();
            let longitude = longitude_deg.to_radians();
            let (sin_lat, cos_lat) = latitude.sin_cos();
            let (sin_lon, cos_lon) = longitude.sin_cos();
            let up = [cos_lat * cos_lon, cos_lat * sin_lon, sin_lat];
            let east = [-sin_lon, cos_lon, 0.0];
            let north = [-sin_lat * cos_lon, -sin_lat * sin_lon, cos_lat];

            let mut all_intervals: Vec<(f64, f64)> = Vec::new();
            let mut point_max_elevation = f64::NEG_INFINITY;
            let mut contributing = 0usize;

            for (satellite_index, series) in positions.iter().enumerate() {
                let (intervals, satellite_max_elevation) = visibility_intervals(
                    series,
                    station_position,
                    up,
                    east,
                    north,
                    min_elevation_deg,
                    step_seconds,
                    total_seconds,
                );
                let satellite_visible = interval_total(&intervals);
                if satellite_visible > 0.0 {
                    contributing += 1;
                    let stats = &mut satellite_stats[satellite_index];
                    stats.covered_points += 1;
                    stats.total_visible_seconds += satellite_visible;
                    stats.max_visible_seconds =
                        stats.max_visible_seconds.max(satellite_visible);
                }
                if satellite_max_elevation > point_max_elevation {
                    point_max_elevation = satellite_max_elevation;
                }
                all_intervals.extend(intervals);
            }

            let merged = merge_intervals(all_intervals);
            let visible_seconds = interval_total(&merged);
            let covered = !merged.is_empty();
            let (mean_gap, point_max_gap) = gap_statistics(&merged, total_seconds);
            if contributing >= 2 {
                multi_covered_points += 1;
            }
            if covered {
                covered_points += 1;
                total_visible += visible_seconds;
                max_visible = max_visible.max(visible_seconds);
                access_sum += merged.len() as f64;
                revisit_sum += mean_gap;
                revisit_count += 1;
                max_gap = max_gap.max(point_max_gap);
            }
            let max_elevation = if point_max_elevation.is_finite() {
                point_max_elevation
            } else {
                0.0
            };

            coverage_points.push(CoveragePoint {
                latitude_deg,
                longitude_deg,
                visible_seconds,
                access_count: merged.len() as u32,
                max_elevation_deg: max_elevation,
                covered,
                mean_revisit_seconds: mean_gap,
                max_revisit_seconds: point_max_gap,
                max_fold: 0,
                n_fold_seconds: 0.0,
                n_fold_covered: false,
                intervals: merged
                    .iter()
                    .map(|(start, end)| CoverageInterval {
                        start_seconds: *start,
                        end_seconds: *end,
                    })
                    .collect(),
            });
            revisit_points.push(RevisitPointStat {
                latitude_deg,
                longitude_deg,
                access_count: merged.len() as u32,
                visible_seconds,
                mean_gap_seconds: mean_gap,
                max_gap_seconds: point_max_gap,
                max_elevation_deg: max_elevation,
                covered,
            });
        }
    }

    let coverage_ratio = if coverage_points.is_empty() {
        0.0
    } else {
        covered_points as f64 / coverage_points.len() as f64
    };
    for stats in &mut satellite_stats {
        stats.coverage_ratio = if coverage_points.is_empty() {
            0.0
        } else {
            stats.covered_points as f64 / coverage_points.len() as f64
        };
    }

    let coverage = CoverageReport {
        satellite_ids: satellites.iter().map(|item| item.id.clone()).collect(),
        satellite_names: satellites.iter().map(|item| item.name.clone()).collect(),
        start: format_utc(start),
        end: format_utc(end),
        step_seconds,
        min_elevation_deg,
        region,
        grid_step_deg,
        total_points: coverage_points.len(),
        covered_points,
        uncovered_points: coverage_points.len().saturating_sub(covered_points),
        multi_covered_points,
        coverage_ratio,
        average_visible_seconds: if covered_points == 0 {
            0.0
        } else {
            total_visible / covered_points as f64
        },
        max_visible_seconds: max_visible,
        total_visible_seconds: total_visible,
        definition_id: None,
        n_fold: 0,
        mean_revisit_seconds: if revisit_count == 0 {
            0.0
        } else {
            revisit_sum / revisit_count as f64
        },
        max_revisit_seconds: max_gap,
        n_fold_coverage_ratio: 0.0,
        n_fold_time_ratio: 0.0,
        lighting: "none".to_string(),
        occlude_earth: true,
        min_range_km: None,
        max_range_km: None,
        constraints: vec![
            CONSTRAINT_ELEVATION.to_string(),
            CONSTRAINT_OCCLUSION.to_string(),
        ],
        asset_names: satellites.iter().map(|item| item.name.clone()).collect(),
        analysis_total_seconds: total_seconds,
        satellite_stats,
        reference_frame: {
            let has_numerical = satellites
                .iter()
                .any(|item| item.propagator_type == "numerical");
            let has_sgp4 = satellites
                .iter()
                .any(|item| item.propagator_type != "numerical");
            if has_numerical && has_sgp4 {
                crate::frames::FRAME_MIXED_EARTH
            } else if has_numerical {
                crate::frames::FRAME_NUMERICAL_EARTH
            } else {
                crate::frames::FRAME_SGP4_EARTH
            }
        }
        .to_string(),
        time_context: Some(crate::time::shared().metadata()),
        curve: Vec::new(),
        points: coverage_points,
    };

    // 地面站级 Access 统计。
    let stations: Vec<&GroundStationObject> = match station_ids {
        Some(ids) => data
            .ground_stations
            .iter()
            .filter(|station| ids.iter().any(|id| id == &station.id))
            .collect(),
        None => data
            .ground_stations
            .iter()
            .filter(|station| station.enabled)
            .collect(),
    };
    let mut station_stats = Vec::with_capacity(stations.len().min(20));
    for station in stations.into_iter().take(20) {
        let station_position = station_ecef(station);
        let latitude = station.latitude_deg.to_radians();
        let longitude = station.longitude_deg.to_radians();
        let (sin_lat, cos_lat) = latitude.sin_cos();
        let (sin_lon, cos_lon) = longitude.sin_cos();
        let up = [cos_lat * cos_lon, cos_lat * sin_lon, sin_lat];
        let east = [-sin_lon, cos_lon, 0.0];
        let north = [-sin_lat * cos_lon, -sin_lat * sin_lon, cos_lat];
        let min_elevation = min_elevation_deg.max(station.min_elevation_deg);

        let mut intervals = Vec::new();
        for series in &positions {
            let (series_intervals, _) = visibility_intervals(
                series,
                station_position,
                up,
                east,
                north,
                min_elevation,
                step_seconds,
                total_seconds,
            );
            intervals.extend(series_intervals);
        }
        let merged = merge_intervals(intervals);
        let total_access = interval_total(&merged);
        let (mean_gap, station_max_gap) = gap_statistics(&merged, total_seconds);
        let time_at = |seconds: f64| {
            format_utc(start + ChronoDuration::milliseconds((seconds * 1000.0).round() as i64))
        };
        station_stats.push(StationAccessStat {
            station_id: station.id.clone(),
            station_name: station.name.clone(),
            window_count: merged.len() as u32,
            total_access_seconds: total_access,
            mean_gap_seconds: mean_gap,
            max_gap_seconds: station_max_gap,
            first_access_utc: merged.first().map(|(start_seconds, _)| time_at(*start_seconds)),
            last_access_end_utc: merged.last().map(|(_, end_seconds)| time_at(*end_seconds)),
        });
    }

    Ok(ConstellationAnalysisReport {
        satellite_ids: satellites.iter().map(|item| item.id.clone()).collect(),
        satellite_names: satellites.iter().map(|item| item.name.clone()).collect(),
        start: format_utc(start),
        end: format_utc(end),
        step_seconds,
        min_elevation_deg,
        region,
        grid_step_deg,
        total_points: coverage.total_points,
        covered_points,
        coverage_ratio,
        multi_covered_points,
        mean_access_count: if revisit_count > 0 {
            access_sum / revisit_count as f64
        } else {
            0.0
        },
        mean_revisit_seconds: if revisit_count > 0 {
            revisit_sum / revisit_count as f64
        } else {
            0.0
        },
        max_gap_seconds: max_gap,
        station_stats,
        coverage,
        revisit_points,
        note: "星座级统计：覆盖率为网格点被至少一颗卫星覆盖的比例；平均重访为同一网格点相邻 Access 窗口间隙的均值；最大间隙为分析窗口内的最坏间隙。".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    use crate::constellation::{self, ConstellationRequest};
    use crate::scenario::{GroundStationObject, ScenarioData, SensorObject};

    const FIXED_EPOCH: &str = "2026-01-01T00:00:00Z";

    fn fixture_satellite() -> SatelliteObject {
        let request = ConstellationRequest {
            name: "阶段2内核测试".to_string(),
            constellation_type: "walker_delta".to_string(),
            altitude_km: 550.0,
            inclination_deg: 53.0,
            total_satellites: 2,
            planes: 1,
            phasing: 0,
            color_by_plane: false,
            epoch_utc: Some(FIXED_EPOCH.to_string()),
            satellites_per_plane: None,
        };
        constellation::generate(&request)
            .expect("按固定历元生成测试卫星")
            .satellites
            .remove(0)
    }

    fn start_time() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0)
            .single()
            .expect("构造固定起始时刻")
    }

    /// 构造一颗 550 km 卫星与星下点地面站的场景。
    /// 地面站取 t=600 s 的星下点，保证 1200 s 窗口内有一次接近正顶的过境。
    fn scenario_under_track() -> (ScenarioData, DateTime<Utc>, DateTime<Utc>) {
        let satellite = fixture_satellite();
        let start = start_time();
        let end = start + ChronoDuration::seconds(1200);
        let states = sample_states(&satellite, start, end, 10.0).expect("采样测试轨道");
        let geodetic = states
            .iter()
            .find(|(t, _, _, _)| (*t - 600.0).abs() < 1e-9)
            .expect("存在 t=600 s 采样")
            .3;
        let station = GroundStationObject {
            id: "gs-under-track".to_string(),
            name: "星下点测试站".to_string(),
            enabled: true,
            color: String::new(),
            // geodetic = [经度(度), 纬度(度), 高度(km)]
            latitude_deg: geodetic[1],
            longitude_deg: geodetic[0],
            altitude_km: 0.0,
            min_elevation_deg: 5.0,
        };
        let data = ScenarioData {
            satellites: vec![satellite],
            ground_stations: vec![station],
            sensors: Vec::new(),
            constellations: Vec::new(),
            access_definitions: Vec::new(),
            coverage_definitions: Vec::new(),
        };
        (data, start, end)
    }

    fn min_elevation_options() -> AccessOptions {
        AccessOptions {
            min_elevation_deg: Some(5.0),
            ..Default::default()
        }
    }

    // ---- 椭球遮挡（earth_occluded）----

    #[test]
    fn earth_occluded_through_earth_is_true() {
        // 视线从北极上空穿过地心到南极上空，必然与椭球相交。
        assert!(
            earth_occluded([0.0, 0.0, 8000.0], [0.0, 0.0, -8000.0]),
            "穿过地球内部的视线应判为遮挡"
        );
        assert!(
            earth_occluded([0.0, 0.0, -8000.0], [0.0, 0.0, 8000.0]),
            "反向穿过地球内部的视线应判为遮挡"
        );
    }

    #[test]
    fn earth_occluded_same_side_short_segment_is_false() {
        // 两点都在赤道上方 600~800 km，线段不进入椭球，应判为未遮挡。
        assert!(
            !earth_occluded([7000.0, 0.0, 0.0], [8000.0, 0.0, 0.0]),
            "赤道同侧短视线应判为未遮挡"
        );
        assert!(
            !earth_occluded([0.0, 0.0, 7000.0], [0.0, 0.0, 8000.0]),
            "极轴同侧短视线应判为未遮挡"
        );
    }

    #[test]
    fn earth_occluded_uses_ellipsoid_flattening() {
        // 距地轴 6370 km、平行于赤道面的视线：6370 km 介于极半径 6356.7519 km
        // 与赤道半径 6378.1366 km 之间，椭球会在 x≈±322 km 处相交，判为遮挡；
        // 若误用极半径作圆球则不会相交。
        assert!(
            earth_occluded([-10000.0, 6370.0, 0.0], [10000.0, 6370.0, 0.0]),
            "赤道方向 6370 km 掠射应因扁率判为遮挡（容差：解析求交，无额外容差）"
        );
        // 距赤道面 6370 km、平行于赤道面的视线高于极半径 6356.7519 km，
        // 不与椭球相交；若误用赤道半径作圆球则会误判遮挡。
        assert!(
            !earth_occluded([-10000.0, 0.0, 6370.0], [10000.0, 0.0, 6370.0]),
            "极区方向 6370 km 掠射应因扁率判为未遮挡"
        );
    }

    #[test]
    fn earth_occluded_pins_endpoint_t_threshold() {
        // 现行实现只接受 t ∈ (0.02, 0.98) 的交点（t 为线段参数）。
        // from=(6500,0,0) → to=(0,0,0) 时升交点 t1≈0.01876 < 0.02，被端点阈值忽略，
        // 因此即便视线进入地球也返回 false；这是对现行内核行为的回归约束。
        assert!(
            !earth_occluded([6500.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
            "t1≈0.01876 落在端点阈值外，现行实现应判为未遮挡"
        );
        // from=(6900,0,0) 时 t1≈0.0756 ∈ (0.02, 0.98)，应判为遮挡。
        assert!(
            earth_occluded([6900.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
            "t1≈0.0756 落在阈值内，应判为遮挡"
        );
    }

    // ---- Access 窗口边界细化（compute_access）----

    #[test]
    fn access_edges_are_consistent_between_coarse_and_fine_steps() {
        let (data, start, end) = scenario_under_track();
        let satellite_id = data.satellites[0].id.clone();
        let station_id = data.ground_stations[0].id.clone();

        let coarse = compute_access(
            &data,
            &satellite_id,
            &station_id,
            start,
            end,
            60.0,
            &min_elevation_options(),
        )
        .expect("60 s 步长 Access");
        let fine = compute_access(
            &data,
            &satellite_id,
            &station_id,
            start,
            end,
            10.0,
            &min_elevation_options(),
        )
        .expect("10 s 步长 Access");

        assert!(
            !coarse.windows.is_empty(),
            "1200 s 窗口内应至少有一次过境，实际窗口数 {}",
            coarse.window_count
        );
        assert_eq!(
            coarse.window_count, fine.window_count,
            "粗/细步长的窗口个数应一致"
        );
        for (coarse_window, fine_window) in coarse.windows.iter().zip(fine.windows.iter()) {
            let rise_delta = (coarse_window.start_seconds - fine_window.start_seconds).abs();
            let set_delta = (coarse_window.end_seconds - fine_window.end_seconds).abs();
            assert!(
                rise_delta <= 0.05,
                "窗口 {} 升起边沿偏差 {rise_delta} s 超过 0.05 s",
                coarse_window.index
            );
            assert!(
                set_delta <= 0.05,
                "窗口 {} 落下边沿偏差 {set_delta} s 超过 0.05 s",
                coarse_window.index
            );
        }

        // 细化确实发生：至少一个边沿不落在 60 s 粗网格点上。
        let edges: Vec<(f64, f64)> = coarse
            .windows
            .iter()
            .map(|window| (window.start_seconds, window.end_seconds))
            .collect();
        let off_grid = edges.iter().any(|(rise, set)| {
            let rise_offset = rise.rem_euclid(60.0);
            let set_offset = set.rem_euclid(60.0);
            (rise_offset > 0.01 && rise_offset < 59.99)
                || (set_offset > 0.01 && set_offset < 59.99)
        });
        assert!(
            off_grid,
            "边沿应落在粗步长网格之间，实测边沿（秒）：{edges:?}"
        );
    }

    #[test]
    fn access_refined_boundary_flips_constraint_state() {
        let (data, start, end) = scenario_under_track();
        let satellite_id = data.satellites[0].id.clone();
        let station_id = data.ground_stations[0].id.clone();
        let report = compute_access(
            &data,
            &satellite_id,
            &station_id,
            start,
            end,
            10.0,
            &min_elevation_options(),
        )
        .expect("10 s 步长 Access");
        let window = report.windows.first().expect("应存在过境窗口");

        let satellite = &data.satellites[0];
        let station = &data.ground_stations[0];
        let (elements, constants) = prepare(satellite).expect("初始化 SGP4");
        let source = StateSource::Sgp4 {
            elements: &elements,
            constants: &constants,
        };
        let latitude = station.latitude_deg.to_radians();
        let longitude = station.longitude_deg.to_radians();
        let (sin_lat, cos_lat) = latitude.sin_cos();
        let (sin_lon, cos_lon) = longitude.sin_cos();
        let context = AccessContext {
            source,
            satellite,
            start,
            station_position: station_ecef(station),
            up: [cos_lat * cos_lon, cos_lat * sin_lon, sin_lat],
            east: [-sin_lon, cos_lon, 0.0],
            north: [-sin_lat * cos_lon, -sin_lat * sin_lon, cos_lat],
            min_elevation: 5.0,
            azimuth_range: None,
            sensor: None,
            sensor_target: None,
        };

        // 边沿两侧各取 0.1 s（小步长 10 s 的一小部分），验证约束状态翻转。
        let delta = 0.1;
        let rise_before = context
            .evaluate(window.start_seconds - delta)
            .expect("升起前评估");
        let rise_after = context
            .evaluate(window.start_seconds + delta)
            .expect("升起后评估");
        assert!(
            !rise_before.ok,
            "升起时刻前 {delta} s 应不满足约束（仰角 {}°）",
            rise_before.elevation_deg
        );
        assert!(
            rise_after.ok,
            "升起时刻后 {delta} s 应满足约束（仰角 {}°）",
            rise_after.elevation_deg
        );

        let set_before = context
            .evaluate(window.end_seconds - delta)
            .expect("落下前评估");
        let set_after = context
            .evaluate(window.end_seconds + delta)
            .expect("落下后评估");
        assert!(
            set_before.ok,
            "落下时刻前 {delta} s 应满足约束（仰角 {}°）",
            set_before.elevation_deg
        );
        assert!(
            !set_after.ok,
            "落下时刻后 {delta} s 应不满足约束（仰角 {}°）",
            set_after.elevation_deg
        );
    }

    #[test]
    fn access_window_endpoints_are_pinned_to_analysis_bounds() {
        let (data, start, end) = scenario_under_track();
        let satellite_id = data.satellites[0].id.clone();
        let station_id = data.ground_stations[0].id.clone();
        let report = compute_access(
            &data,
            &satellite_id,
            &station_id,
            start,
            end,
            60.0,
            &min_elevation_options(),
        )
        .expect("60 s 步长 Access");
        let longest = report
            .windows
            .iter()
            .max_by(|left, right| {
                left.duration_seconds
                    .partial_cmp(&right.duration_seconds)
                    .expect("窗口时长为有限值")
            })
            .expect("应存在过境窗口");
        assert!(
            longest.duration_seconds > 240.0,
            "最长窗口仅 {} s，不足以构造端点测试",
            longest.duration_seconds
        );

        // 把分析区间缩到窗口内部：两端都应可见，边界必须钉在 0 与 total_seconds。
        let inner_start = start
            + ChronoDuration::milliseconds(
                ((longest.start_seconds + 120.0) * 1000.0).round() as i64,
            );
        let inner_end = start
            + ChronoDuration::milliseconds(
                ((longest.end_seconds - 120.0) * 1000.0).round() as i64,
            );
        let total_seconds = (inner_end - inner_start).num_milliseconds() as f64 / 1000.0;
        let inner = compute_access(
            &data,
            &satellite_id,
            &station_id,
            inner_start,
            inner_end,
            60.0,
            &min_elevation_options(),
        )
        .expect("子区间 Access");

        assert_eq!(inner.window_count, 1, "子区间内应只有一个窗口");
        let window = &inner.windows[0];
        assert!(
            (window.start_seconds - 0.0).abs() < 1e-9,
            "分析起点已可见时窗口起点应为 0 s，实际 {} s",
            window.start_seconds
        );
        assert!(
            (window.end_seconds - total_seconds).abs() < 1e-9,
            "分析终点仍可见时窗口终点应为 {total_seconds} s，实际 {} s",
            window.end_seconds
        );
    }

    #[test]
    fn access_sensor_fov_drives_window_edges() {
        let (mut data, start, end) = scenario_under_track();
        let satellite_id = data.satellites[0].id.clone();
        let station_id = data.ground_stations[0].id.clone();
        let sensor = SensorObject {
            id: "sen-nadir".to_string(),
            name: "星下点窄视场".to_string(),
            enabled: true,
            color: String::new(),
            satellite_id: satellite_id.clone(),
            shape: "conical".to_string(),
            half_angle_deg: 20.0,
            horizontal_fov_deg: 20.0,
            vertical_fov_deg: 20.0,
            pointing_mode: "nadir".to_string(),
            body_boresight: [0.0, 0.0, 1.0],
            fixed_azimuth_deg: 0.0,
            fixed_off_nadir_deg: 0.0,
            target_station_id: None,
            max_range_km: 3000.0,
        };
        data.sensors.push(sensor);

        let plain = compute_access(
            &data,
            &satellite_id,
            &station_id,
            start,
            end,
            20.0,
            &min_elevation_options(),
        )
        .expect("无传感器 Access");
        let sensor_coarse = compute_access(
            &data,
            &satellite_id,
            &station_id,
            start,
            end,
            20.0,
            &AccessOptions {
                min_elevation_deg: Some(5.0),
                sensor_id: Some("sen-nadir".to_string()),
                ..Default::default()
            },
        )
        .expect("传感器约束 Access（20 s）");
        let sensor_fine = compute_access(
            &data,
            &satellite_id,
            &station_id,
            start,
            end,
            5.0,
            &AccessOptions {
                min_elevation_deg: Some(5.0),
                sensor_id: Some("sen-nadir".to_string()),
                ..Default::default()
            },
        )
        .expect("传感器约束 Access（5 s）");

        assert!(
            !sensor_coarse.windows.is_empty(),
            "星下点窄视场应产生窗口，实际 0 个"
        );
        assert_eq!(
            sensor_coarse.window_count, sensor_fine.window_count,
            "传感器约束下粗/细步长窗口数应一致"
        );
        for (coarse_window, fine_window) in
            sensor_coarse.windows.iter().zip(sensor_fine.windows.iter())
        {
            let rise_delta = (coarse_window.start_seconds - fine_window.start_seconds).abs();
            let set_delta = (coarse_window.end_seconds - fine_window.end_seconds).abs();
            assert!(
                rise_delta <= 0.05,
                "视场窗口 {} 升起边沿偏差 {rise_delta} s 超过 0.05 s",
                coarse_window.index
            );
            assert!(
                set_delta <= 0.05,
                "视场窗口 {} 落下边沿偏差 {set_delta} s 超过 0.05 s",
                coarse_window.index
            );
        }

        let plain_window = plain.windows.first().expect("无传感器时应存在过境窗口");
        let sensor_window = sensor_coarse
            .windows
            .first()
            .expect("传感器约束下应存在窗口");
        assert!(
            sensor_window.start_seconds - plain_window.start_seconds > 60.0,
            "视场窗口应比纯仰角窗口晚开始，实际差值 {} s",
            sensor_window.start_seconds - plain_window.start_seconds
        );
        assert!(
            plain_window.end_seconds - sensor_window.end_seconds > 60.0,
            "视场窗口应比纯仰角窗口早结束，实际差值 {} s",
            plain_window.end_seconds - sensor_window.end_seconds
        );

        // 视场边沿处仰角已明显高于 5° 最小仰角，说明触发翻转的是传感器视场。
        let satellite = &data.satellites[0];
        let station = &data.ground_stations[0];
        let (elements, constants) = prepare(satellite).expect("初始化 SGP4");
        let source = StateSource::Sgp4 {
            elements: &elements,
            constants: &constants,
        };
        let latitude = station.latitude_deg.to_radians();
        let longitude = station.longitude_deg.to_radians();
        let (sin_lat, cos_lat) = latitude.sin_cos();
        let (sin_lon, cos_lon) = longitude.sin_cos();
        let context = AccessContext {
            source,
            satellite,
            start,
            station_position: station_ecef(station),
            up: [cos_lat * cos_lon, cos_lat * sin_lon, sin_lat],
            east: [-sin_lon, cos_lon, 0.0],
            north: [-sin_lat * cos_lon, -sin_lat * sin_lon, cos_lat],
            min_elevation: 5.0,
            azimuth_range: None,
            sensor: None,
            sensor_target: None,
        };
        let at_edge = context
            .evaluate(sensor_window.start_seconds + 0.1)
            .expect("视场边沿内侧评估");
        assert!(at_edge.ok, "视场窗口内仰角约束理应满足");
        assert!(
            at_edge.elevation_deg > 20.0,
            "视场边沿仰角仅 {}°，不足以证明由视场而非仰角触发",
            at_edge.elevation_deg
        );
    }

    // ---- 阶段 3：可保存定义、星—星、传感器参与者、距离与太阳约束 ----

    fn participant(kind: &str, id: &str) -> AccessParticipant {
        AccessParticipant {
            kind: kind.to_string(),
            id: id.to_string(),
        }
    }

    fn paired_scenario(total: u32) -> (ScenarioData, DateTime<Utc>, DateTime<Utc>) {
        let request = ConstellationRequest {
            name: "阶段3星间测试".to_string(),
            constellation_type: "walker_delta".to_string(),
            altitude_km: 550.0,
            inclination_deg: 53.0,
            total_satellites: total,
            planes: 1,
            phasing: 0,
            color_by_plane: false,
            epoch_utc: Some(FIXED_EPOCH.to_string()),
            satellites_per_plane: None,
        };
        let satellites = constellation::generate(&request)
            .expect("生成阶段 3 测试星座")
            .satellites;
        let start = start_time();
        let end = start + ChronoDuration::seconds(1200);
        let data = ScenarioData {
            satellites,
            ground_stations: Vec::new(),
            sensors: Vec::new(),
            constellations: Vec::new(),
            access_definitions: Vec::new(),
            coverage_definitions: Vec::new(),
        };
        (data, start, end)
    }

    #[test]
    fn satellite_pair_uses_occlusion_for_far_and_near_geometry() {
        // 同面 180° 相隔的两颗卫星：连线穿过地球，椭球遮挡应让窗口为 0。
        let (far_data, start, end) = paired_scenario(2);
        let far = compute_access_general(
            &far_data,
            &participant("satellite", &far_data.satellites[0].id),
            &participant("satellite", &far_data.satellites[1].id),
            start,
            end,
            30.0,
            &AccessOptions::default(),
        )
        .expect("星—星 Access");
        assert_eq!(
            far.window_count, 0,
            "穿过地球的星间视线不应产生窗口，实际 {}",
            far.window_count
        );

        // 同面 30° 相隔：连线不穿地球，应产生窗口。
        let (near_data, start, end) = paired_scenario(12);
        let near = compute_access_general(
            &near_data,
            &participant("satellite", &near_data.satellites[0].id),
            &participant("satellite", &near_data.satellites[1].id),
            start,
            end,
            30.0,
            &AccessOptions::default(),
        )
        .expect("相邻星—星 Access");
        assert!(
            near.window_count >= 1,
            "相邻同面卫星应存在可见窗口，实际 {}",
            near.window_count
        );
        assert_eq!(near.from_type, "satellite");
        assert_eq!(near.to_type, "satellite");
        assert!(near.min_elevation_deg.abs() < 1e-9);
        for window in &near.windows {
            assert!(
                window.min_range_km > 0.0 && window.max_range_km >= window.min_range_km,
                "星间窗口应给出有效斜距范围"
            );
        }
    }

    #[test]
    fn invalid_participant_pairs_are_rejected() {
        let (mut data, start, end) = scenario_under_track();
        let station = data.ground_stations[0].clone();
        data.ground_stations.push(GroundStationObject {
            id: "gs-second".to_string(),
            name: "第二地面站".to_string(),
            ..station
        });
        let error = compute_access_general(
            &data,
            &participant("ground_station", "gs-under-track"),
            &participant("ground_station", "gs-second"),
            start,
            end,
            30.0,
            &AccessOptions::default(),
        )
        .expect_err("地面站–地面站应被拒绝");
        assert!(error.contains("地面站"), "错误信息应说明不支持该组合：{error}");

        let error = compute_access_general(
            &data,
            &participant("satellite", &data.satellites[0].id),
            &participant("satellite", &data.satellites[0].id),
            start,
            end,
            30.0,
            &AccessOptions::default(),
        )
        .expect_err("相同对象应被拒绝");
        assert!(error.contains("相同"), "错误信息应说明起止对象相同：{error}");
    }

    #[test]
    fn sensor_participant_narrows_ground_access() {
        let (mut data, start, end) = scenario_under_track();
        let satellite_id = data.satellites[0].id.clone();
        let station_id = data.ground_stations[0].id.clone();
        data.sensors.push(SensorObject {
            id: "sen-participant".to_string(),
            name: "参与者窄视场".to_string(),
            enabled: true,
            color: String::new(),
            satellite_id: satellite_id.clone(),
            shape: "conical".to_string(),
            half_angle_deg: 20.0,
            horizontal_fov_deg: 20.0,
            vertical_fov_deg: 20.0,
            pointing_mode: "nadir".to_string(),
            body_boresight: [0.0, 0.0, 1.0],
            fixed_azimuth_deg: 0.0,
            fixed_off_nadir_deg: 0.0,
            target_station_id: None,
            max_range_km: 3000.0,
        });

        let plain = compute_access(
            &data,
            &satellite_id,
            &station_id,
            start,
            end,
            20.0,
            &min_elevation_options(),
        )
        .expect("星地 Access");
        let sensor = compute_access_general(
            &data,
            &participant("sensor", "sen-participant"),
            &participant("ground_station", &station_id),
            start,
            end,
            20.0,
            &min_elevation_options(),
        )
        .expect("传感器–地面站 Access");

        assert_eq!(sensor.from_type, "sensor");
        assert_eq!(sensor.to_type, "ground_station");
        assert!(!sensor.windows.is_empty(), "传感器参与者应产生窗口");
        let plain_window = plain.windows.first().expect("纯仰角窗口");
        let sensor_window = sensor.windows.first().expect("传感器窗口");
        assert!(
            sensor_window.start_seconds - plain_window.start_seconds > 60.0,
            "传感器参与者窗口应明显晚于纯仰角窗口"
        );
        assert!(
            plain_window.end_seconds - sensor_window.end_seconds > 60.0,
            "传感器参与者窗口应明显早于纯仰角窗口结束"
        );
    }

    #[test]
    fn distance_constraint_shrinks_windows() {
        let (data, start, end) = scenario_under_track();
        let satellite_id = data.satellites[0].id.clone();
        let station_id = data.ground_stations[0].id.clone();
        let plain = compute_access(
            &data,
            &satellite_id,
            &station_id,
            start,
            end,
            20.0,
            &min_elevation_options(),
        )
        .expect("星地 Access");
        let limited = compute_access(
            &data,
            &satellite_id,
            &station_id,
            start,
            end,
            20.0,
            &AccessOptions {
                min_elevation_deg: Some(5.0),
                min_range_km: Some(200.0),
                max_range_km: Some(1200.0),
                ..Default::default()
            },
        )
        .expect("距离约束 Access");

        let plain_window = plain.windows.first().expect("纯仰角窗口");
        let limited_window = limited.windows.first().expect("距离约束窗口");
        assert!(
            limited_window.min_range_km >= 200.0 - 1e-3,
            "窗口最小斜距应不低于 200 km，实际 {}",
            limited_window.min_range_km
        );
        assert!(
            limited_window.max_range_km <= 1200.0 + 1e-3,
            "窗口最大斜距应不高于 1200 km，实际 {}",
            limited_window.max_range_km
        );
        assert!(
            limited_window.start_seconds > plain_window.start_seconds
                && limited_window.end_seconds < plain_window.end_seconds,
            "距离约束应让窗口缩短"
        );
        assert!(
            limited.samples.iter().any(|sample| sample.ok),
            "距离约束下仍应存在满足条件的采样"
        );
    }

    #[test]
    fn sunlight_margin_signs_follow_earth_shadow_geometry() {
        let sun = [1.0, 0.0, 0.0];
        // 向阳侧卫星：r 与太阳方向相反（d<0），应为正余量。
        let sunlit = sunlight_margin([7000.0, 0.0, 0.0], sun);
        assert!(sunlit > 0.0, "向阳卫星应判为日照，实际余量 {sunlit} km");
        // 背日侧且靠近地影轴：应为本影（负余量）。
        let umbra = sunlight_margin([-7000.0, 0.0, 0.0], sun);
        assert!(umbra < 0.0, "地影轴上的卫星应判为本影，实际余量 {umbra} km");
        // 背日侧但远离地影轴：应为日照。
        let clear = sunlight_margin([-7000.0, 7000.0, 0.0], sun);
        assert!(clear > 0.0, "远离地影轴的卫星应判为日照，实际余量 {clear} km");
    }

    #[test]
    fn lighting_constraint_partitions_long_star_pair() {
        let (data, start, _) = paired_scenario(12);
        let end = start + ChronoDuration::hours(24);
        let from = participant("satellite", &data.satellites[0].id);
        let to = participant("satellite", &data.satellites[1].id);
        let sunlight = compute_access_general(
            &data,
            &from,
            &to,
            start,
            end,
            120.0,
            &AccessOptions {
                lighting: Some("sunlight".to_string()),
                ..Default::default()
            },
        )
        .expect("日照星间 Access");
        let umbra = compute_access_general(
            &data,
            &from,
            &to,
            start,
            end,
            120.0,
            &AccessOptions {
                lighting: Some("umbra".to_string()),
                ..Default::default()
            },
        )
        .expect("地影星间 Access");

        assert!(
            sunlight.window_count > 0,
            "24 小时星间分析应存在日照窗口"
        );
        assert!(umbra.window_count > 0, "24 小时星间分析应存在地影窗口");

        // 两类窗口不得重叠：在地影窗口中点，日照报告不应判为 ok。
        let umbra_window = umbra.windows.first().expect("地影窗口");
        let midpoint = (umbra_window.start_seconds + umbra_window.end_seconds) / 2.0;
        let sunlight_ok_at_midpoint = sunlight
            .samples
            .iter()
            .find(|sample| (sample.t_seconds - midpoint).abs() < 1.0)
            .map(|sample| sample.ok)
            .unwrap_or(false);
        assert!(
            !sunlight_ok_at_midpoint,
            "地影窗口内不应同时满足日照约束"
        );
        for sample in &sunlight.samples {
            if sample.ok {
                assert!(
                    sample.lighting_margin_km.unwrap_or(-1.0) > 0.0,
                    "日照窗口内采样余量应为正"
                );
            }
        }
    }

    // ---- 阶段 4：覆盖定义与三种基础 FOM ----

    fn coverage_region_around(
        latitude_deg: f64,
        longitude_deg: f64,
        half_deg: f64,
    ) -> CoverageRegion {
        let latitude = latitude_deg.clamp(-60.0, 60.0);
        let longitude = longitude_deg.clamp(-150.0, 150.0);
        CoverageRegion {
            min_latitude_deg: latitude - half_deg,
            max_latitude_deg: latitude + half_deg,
            min_longitude_deg: longitude - half_deg,
            max_longitude_deg: longitude + half_deg,
        }
    }

    fn satellite_assets(data: &ScenarioData) -> Vec<CoverageAsset> {
        data.satellites
            .iter()
            .map(|satellite| CoverageAsset {
                kind: "satellite".to_string(),
                id: satellite.id.clone(),
            })
            .collect()
    }

    fn coverage_request(
        region: CoverageRegion,
        grid_step_deg: f64,
        step_seconds: f64,
        assets: Vec<CoverageAsset>,
        n_fold: u32,
    ) -> CoverageRequest {
        CoverageRequest {
            definition_id: None,
            region,
            grid_step_deg,
            step_seconds,
            min_elevation_deg: 5.0,
            occlude_earth: true,
            min_range_km: None,
            max_range_km: None,
            lighting: "none".to_string(),
            n_fold,
            assets,
        }
    }

    #[test]
    fn simple_coverage_ratio_matches_independent_point_count() {
        let (data, start, end) = scenario_under_track();
        let station = &data.ground_stations[0];
        let region = coverage_region_around(station.latitude_deg, station.longitude_deg, 25.0);
        let request = coverage_request(region, 5.0, 60.0, satellite_assets(&data), 1);
        let report = compute_coverage_general(&data, start, end, &request).expect("简单覆盖计算");

        let independent_covered = report
            .points
            .iter()
            .filter(|point| point.visible_seconds > 0.0 && !point.intervals.is_empty())
            .count();
        assert_eq!(
            report.covered_points, independent_covered,
            "覆盖点数应与独立计数一致"
        );
        assert_eq!(
            report.total_points,
            report.points.len(),
            "总点数应与点列表长度一致"
        );
        assert_eq!(
            report.uncovered_points,
            report.total_points - report.covered_points,
            "未覆盖点数应为总数减覆盖数"
        );
        let expected_ratio = independent_covered as f64 / report.total_points as f64;
        assert!(
            (report.coverage_ratio - expected_ratio).abs() < 1e-12,
            "覆盖率应等于独立计数的点数比例"
        );
        assert!(
            report.covered_points > 0 && report.covered_points < report.total_points,
            "构造场景应只覆盖部分网格点，实际 {}/{}",
            report.covered_points,
            report.total_points
        );
        for point in &report.points {
            assert_eq!(
                point.covered,
                point.visible_seconds > 0.0,
                "covered 标志应与可见时长一致"
            );
        }

        // 极端：极区远离 53° 倾角轨道，全部点不可见。
        let mut blocked = request.clone();
        blocked.region = CoverageRegion {
            min_latitude_deg: 80.0,
            max_latitude_deg: 85.0,
            min_longitude_deg: 0.0,
            max_longitude_deg: 5.0,
        };
        let empty = compute_coverage_general(&data, start, end, &blocked).expect("全不可见计算");
        assert_eq!(empty.covered_points, 0, "极大仰角下应无覆盖点");
        assert!(
            empty.coverage_ratio.abs() < 1e-12,
            "全不可见时覆盖率应为 0"
        );
        assert_eq!(empty.uncovered_points, empty.total_points);
    }

    #[test]
    fn revisit_gaps_match_constructed_windows() {
        // 双窗口：内部间隙 300 s。
        assert_eq!(gap_statistics(&[(100.0, 200.0), (500.0, 600.0)], 1000.0), (300.0, 300.0));
        // 单窗口：平均 = 最大 = 总时长 − 窗口时长 = 800 s。
        assert_eq!(gap_statistics(&[(100.0, 300.0)], 1000.0), (800.0, 800.0));
        // 空窗口：等于总时长。
        assert_eq!(gap_statistics(&[], 1000.0), (1000.0, 1000.0));

        // 区域汇总应与从点表手工重算的结果一致。
        let (data, start, end) = scenario_under_track();
        let station = &data.ground_stations[0];
        let region = coverage_region_around(station.latitude_deg, station.longitude_deg, 2.0);
        let report = compute_coverage_general(
            &data,
            start,
            end,
            &coverage_request(region, 1.0, 60.0, satellite_assets(&data), 1),
        )
        .expect("重访覆盖计算");

        let multi: Vec<f64> = report
            .points
            .iter()
            .filter(|point| point.intervals.len() >= 2)
            .map(|point| point.mean_revisit_seconds)
            .collect();
        let single: Vec<f64> = report
            .points
            .iter()
            .filter(|point| point.intervals.len() == 1)
            .map(|point| point.mean_revisit_seconds)
            .collect();
        let expected_mean = if !multi.is_empty() {
            multi.iter().sum::<f64>() / multi.len() as f64
        } else if !single.is_empty() {
            single.iter().sum::<f64>() / single.len() as f64
        } else {
            report.analysis_total_seconds
        };
        assert!(
            (report.mean_revisit_seconds - expected_mean).abs() < 1e-6,
            "区域平均重访应等于按点表手工平均，实际 {} / 期望 {}",
            report.mean_revisit_seconds,
            expected_mean
        );
        let expected_max = report
            .points
            .iter()
            .map(|point| point.max_revisit_seconds)
            .fold(0.0_f64, f64::max);
        assert!(
            (report.max_revisit_seconds - expected_max).abs() < 1e-6,
            "区域最大重访应为所有点最大值"
        );
    }

    #[test]
    fn n_fold_requires_simultaneous_visibility() {
        // 完全错开的两段窗口：任一时刻只有一颗资产可见，N=2 时长为 0。
        let disjoint = vec![vec![(0.0, 100.0)], vec![(200.0, 300.0)]];
        let (max_fold, n_fold_seconds) = fold_statistics(&disjoint, 1000.0, 2);
        assert_eq!(max_fold, 1, "错开窗口的瞬时最大重数应为 1");
        assert!(n_fold_seconds.abs() < 1e-9, "错开窗口不应产生 N 重时长");

        // 部分重叠：100~200 s 同时可见，N 重时长为 100 s。
        let overlap = vec![vec![(0.0, 200.0)], vec![(100.0, 300.0)]];
        let (max_fold, n_fold_seconds) = fold_statistics(&overlap, 1000.0, 2);
        assert_eq!(max_fold, 2, "重叠窗口的瞬时最大重数应为 2");
        assert!(
            (n_fold_seconds - 100.0).abs() < 1e-9,
            "重叠区间时长应为 100 s，实际 {n_fold_seconds}"
        );

        // 引擎级：复制同一颗卫星，N=2 覆盖率应与简单覆盖率一致。
        let (mut data, start, end) = scenario_under_track();
        let mut copy = data.satellites[0].clone();
        copy.id = "sat-copy".to_string();
        copy.name = "复制星".to_string();
        data.satellites.push(copy);
        let station = &data.ground_stations[0];
        let region = coverage_region_around(station.latitude_deg, station.longitude_deg, 2.0);
        let report = compute_coverage_general(
            &data,
            start,
            end,
            &coverage_request(region, 1.0, 60.0, satellite_assets(&data), 2),
        )
        .expect("N 重覆盖计算");
        assert!(
            (report.n_fold_coverage_ratio - report.coverage_ratio).abs() < 1e-9,
            "两资产完全重叠时 N=2 覆盖率应等于简单覆盖率"
        );
        assert!(
            report.covered_points > 0,
            "复制星场景应有覆盖点以验证 N 重"
        );
    }

    #[test]
    fn coverage_curve_dedupes_simultaneous_assets() {
        let (mut data, start, end) = scenario_under_track();
        let station = &data.ground_stations[0];
        let region = coverage_region_around(station.latitude_deg, station.longitude_deg, 2.0);
        let single = compute_coverage_general(
            &data,
            start,
            end,
            &coverage_request(region, 1.0, 60.0, satellite_assets(&data), 1),
        )
        .expect("单资产覆盖计算");

        // 复制同一颗卫星：两资产在每个被覆盖时刻必然同时可见同一网格点。
        let mut copy = data.satellites[0].clone();
        copy.id = "sat-dedup-copy".to_string();
        copy.name = "去重复制星".to_string();
        data.satellites.push(copy);
        let dual = compute_coverage_general(
            &data,
            start,
            end,
            &coverage_request(region, 1.0, 60.0, satellite_assets(&data), 1),
        )
        .expect("双资产覆盖计算");

        assert_eq!(
            single.curve.len(),
            dual.curve.len(),
            "同一分析窗的曲线采样数应一致"
        );
        let mut positive = 0usize;
        for (one, two) in single.curve.iter().zip(dual.curve.iter()) {
            assert!((one.t_seconds - two.t_seconds).abs() < 1e-9);
            assert_eq!(
                two.covered_points, one.covered_points,
                "两资产完全重合时瞬时覆盖点数应为去重点数，而不是按资产累加"
            );
            assert!(
                two.covered_points <= two.total_points,
                "瞬时覆盖点数不应超过总点数"
            );
            assert!(
                two.coverage_ratio <= 1.0 + 1e-12,
                "瞬时覆盖率不应超过 1，实际 {}",
                two.coverage_ratio
            );
            if two.covered_points > 0 {
                positive += 1;
            }
        }
        assert!(positive > 0, "构造场景应存在被覆盖的采样时刻以验证去重");
        assert!(
            (dual.coverage_ratio - single.coverage_ratio).abs() < 1e-12,
            "官方简单覆盖率仍按至少覆盖一次的点数计算，不应受瞬时曲线去重影响"
        );
    }

    #[test]
    fn coverage_intervals_match_access_at_coincident_station() {
        let (data, start, end) = scenario_under_track();
        let station = &data.ground_stations[0];
        let latitude = station.latitude_deg;
        let longitude = station.longitude_deg;
        let (min_longitude_deg, max_longitude_deg) = if longitude <= 179.9 {
            (longitude, longitude + 0.1)
        } else {
            (longitude - 0.1, longitude)
        };
        let region = CoverageRegion {
            min_latitude_deg: latitude,
            max_latitude_deg: latitude + 0.1,
            min_longitude_deg,
            max_longitude_deg,
        };
        let report = compute_coverage_general(
            &data,
            start,
            end,
            &coverage_request(region, 0.1, 60.0, satellite_assets(&data), 1),
        )
        .expect("重合地面站覆盖计算");
        let point = report
            .points
            .iter()
            .find(|point| {
                (point.latitude_deg - latitude).abs() < 1e-9
                    && (point.longitude_deg - longitude).abs() < 1e-9
            })
            .expect("网格应包含与地面站重合的点");

        let access = compute_access_general(
            &data,
            &participant("ground_station", &station.id),
            &participant("satellite", &data.satellites[0].id),
            start,
            end,
            60.0,
            &AccessOptions {
                min_elevation_deg: Some(5.0),
                ..Default::default()
            },
        )
        .expect("重合地面站 Access");
        assert_eq!(
            point.intervals.len(),
            access.window_count as usize,
            "覆盖区间数应与 Access 窗口数一致"
        );
        for (coverage_window, access_window) in point.intervals.iter().zip(access.windows.iter()) {
            assert!(
                (coverage_window.start_seconds - access_window.start_seconds).abs() <= 2.0,
                "区间起点应与 Access 窗口一致：{} vs {}",
                coverage_window.start_seconds,
                access_window.start_seconds
            );
            assert!(
                (coverage_window.end_seconds - access_window.end_seconds).abs() <= 2.0,
                "区间终点应与 Access 窗口一致：{} vs {}",
                coverage_window.end_seconds,
                access_window.end_seconds
            );
        }
    }

    #[test]
    fn sensor_asset_is_tighter_than_host_satellite() {
        let (mut data, start, end) = scenario_under_track();
        let satellite_id = data.satellites[0].id.clone();
        data.sensors.push(SensorObject {
            id: "sensor-narrow".to_string(),
            name: "窄视场传感器".to_string(),
            enabled: true,
            color: String::new(),
            satellite_id: satellite_id.clone(),
            shape: "conical".to_string(),
            half_angle_deg: 2.0,
            horizontal_fov_deg: 4.0,
            vertical_fov_deg: 4.0,
            pointing_mode: "nadir".to_string(),
            body_boresight: [0.0, 0.0, 1.0],
            fixed_azimuth_deg: 0.0,
            fixed_off_nadir_deg: 0.0,
            target_station_id: None,
            max_range_km: 5_000.0,
        });
        let station = &data.ground_stations[0];
        let region = coverage_region_around(station.latitude_deg, station.longitude_deg, 2.0);

        let satellite_report = compute_coverage_general(
            &data,
            start,
            end,
            &coverage_request(
                region,
                1.0,
                60.0,
                vec![CoverageAsset {
                    kind: "satellite".to_string(),
                    id: satellite_id.clone(),
                }],
                1,
            ),
        )
        .expect("宿主卫星覆盖");
        let sensor_report = compute_coverage_general(
            &data,
            start,
            end,
            &coverage_request(
                region,
                1.0,
                60.0,
                vec![CoverageAsset {
                    kind: "sensor".to_string(),
                    id: "sensor-narrow".to_string(),
                }],
                1,
            ),
        )
        .expect("传感器覆盖");

        assert!(
            sensor_report.covered_points <= satellite_report.covered_points,
            "窄视场传感器覆盖点数不应超过宿主卫星"
        );
        assert!(
            sensor_report.total_visible_seconds < satellite_report.total_visible_seconds * 0.8,
            "窄视场传感器可见时长应明显小于宿主卫星：{} vs {}",
            sensor_report.total_visible_seconds,
            satellite_report.total_visible_seconds
        );
        assert!(
            sensor_report.constraints.iter().any(|item| item == CONSTRAINT_SENSOR),
            "传感器覆盖应记录传感器视场约束"
        );
    }

    #[test]
    fn coverage_grid_scale_is_within_time_budget() {
        // 默认量级：约 10³ 点、1 颗卫星、3 小时、60 s 步长。
        let (data, start, _) = scenario_under_track();
        let end = start + ChronoDuration::hours(3);
        let region = CoverageRegion {
            min_latitude_deg: -20.0,
            max_latitude_deg: 20.0,
            min_longitude_deg: 0.0,
            max_longitude_deg: 80.0,
        };
        let request = coverage_request(region, 2.0, 60.0, satellite_assets(&data), 1);
        let expected_points = coverage_point_count(&region, 2.0);
        let begin = std::time::Instant::now();
        let report = compute_coverage_general(&data, start, end, &request).expect("网格规模覆盖");
        let elapsed = begin.elapsed().as_secs_f64();
        assert_eq!(report.total_points, expected_points);
        assert_eq!(report.curve.len(), 181, "3 小时 / 60 s 应有 181 个采样点");
        assert!(
            elapsed < 30.0,
            "约 10³ 点、181 采样的覆盖计算耗时 {elapsed:.2} s，超出 30 s 预算"
        );
    }
}

