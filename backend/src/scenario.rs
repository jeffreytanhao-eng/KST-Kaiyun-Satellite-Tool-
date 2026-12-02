use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::error::AppError;

/// 场景内容：卫星、地面站、传感器与星座配置，整体以 JSONB 存储。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScenarioData {
    #[serde(default)]
    pub satellites: Vec<SatelliteObject>,
    #[serde(default)]
    pub ground_stations: Vec<GroundStationObject>,
    #[serde(default)]
    pub sensors: Vec<SensorObject>,
    /// 星座生成记录：保存构型参数与生成出的卫星 id，便于复现与报告。
    #[serde(default)]
    pub constellations: Vec<ConstellationObject>,
    /// 可保存的 Access 定义：参与者、约束与时间窗随场景一并持久化。
    #[serde(default)]
    pub access_definitions: Vec<AccessDefinition>,
    /// 可保存的覆盖定义：区域、资产、时间窗、网格与品质指标参数随场景持久化。
    #[serde(default)]
    pub coverage_definitions: Vec<CoverageDefinition>,
}

/// Access 参与者类型：卫星、地面站或传感器。
pub const PARTICIPANT_SATELLITE: &str = "satellite";
pub const PARTICIPANT_GROUND_STATION: &str = "ground_station";
pub const PARTICIPANT_SENSOR: &str = "sensor";

/// Access 参与方：`kind` + 场景对象 `id`。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccessParticipant {
    /// `satellite`、`ground_station` 或 `sensor`。
    pub kind: String,
    pub id: String,
}

/// 可保存的 Access 定义。
///
/// 参与者、约束与时间窗全部随场景 JSONB 持久化；实际窗口计算仍由 Rust 后端完成。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessDefinition {
    pub id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub color: String,
    pub from: AccessParticipant,
    pub to: AccessParticipant,
    pub start: String,
    pub end: String,
    #[serde(default = "default_access_step")]
    pub step_seconds: f64,
    #[serde(default)]
    pub min_elevation_deg: Option<f64>,
    #[serde(default)]
    pub azimuth_min_deg: Option<f64>,
    #[serde(default)]
    pub azimuth_max_deg: Option<f64>,
    #[serde(default = "default_true")]
    pub occlude_earth: bool,
    #[serde(default)]
    pub min_range_km: Option<f64>,
    #[serde(default)]
    pub max_range_km: Option<f64>,
    /// 太阳约束：`none`、`sunlight`（两侧卫星均处于日照）或 `umbra`（均处于地影）。
    #[serde(default = "default_lighting")]
    pub lighting: String,
    /// 最近一次计算任务 id，便于从对象树定位结果。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_job_id: Option<String>,
}

fn default_access_step() -> f64 {
    60.0
}

fn default_lighting() -> String {
    "none".to_string()
}

/// 覆盖资产类型：卫星整星或卫星上的传感器。
pub const ASSET_SATELLITE: &str = "satellite";
pub const ASSET_SENSOR: &str = "sensor";

/// 覆盖资产：`kind` + 场景对象 `id`。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CoverageAsset {
    /// `satellite` 或 `sensor`。
    pub kind: String,
    pub id: String,
}

/// 可保存的覆盖定义。
///
/// 区域、资产、时间窗、网格分辨率与 FOM 参数随场景 JSONB 持久化；覆盖网格与
/// 品质指标全部由 Rust 后端计算，前端只负责展示。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoverageDefinition {
    pub id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub color: String,
    pub region: crate::orbit::CoverageRegion,
    #[serde(default = "default_coverage_grid_step")]
    pub grid_step_deg: f64,
    /// 参与覆盖计算的资产；至少一项。
    #[serde(default)]
    pub assets: Vec<CoverageAsset>,
    pub start: String,
    pub end: String,
    #[serde(default = "default_access_step")]
    pub step_seconds: f64,
    #[serde(default = "default_coverage_min_elevation")]
    pub min_elevation_deg: f64,
    #[serde(default = "default_true")]
    pub occlude_earth: bool,
    #[serde(default)]
    pub min_range_km: Option<f64>,
    #[serde(default)]
    pub max_range_km: Option<f64>,
    /// 太阳约束：`none`、`sunlight` 或 `umbra`。
    #[serde(default = "default_lighting")]
    pub lighting: String,
    /// N 重覆盖的 N；默认 2，计算时要求 N 不超过参与的启用资产数。
    #[serde(default = "default_n_fold")]
    pub n_fold: u32,
    /// 最近一次计算任务 id，便于从对象树定位结果。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_job_id: Option<String>,
}

fn default_coverage_grid_step() -> f64 {
    5.0
}

fn default_coverage_min_elevation() -> f64 {
    5.0
}

fn default_n_fold() -> u32 {
    2
}

/// 卫星对象：使用 TLE 描述，可选择 SGP4 或数值积分传播。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SatelliteObject {
    pub id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub color: String,
    pub tle_line1: String,
    pub tle_line2: String,
    #[serde(default)]
    pub norad_id: Option<u64>,
    /// 传播器类型：`sgp4`（默认）或 `numerical`（Dormand-Prince 自适应积分）。
    #[serde(default = "default_propagator_type")]
    pub propagator_type: String,
    /// 姿态模式：`nadir`（对地）、`sun`（对日）或 `fixed`（轨道系固定偏置）。
    #[serde(default = "default_attitude_mode")]
    pub attitude_mode: String,
    /// `fixed` 姿态模式下相对 LVLH 的滚转角（度）。
    #[serde(default)]
    pub attitude_roll_deg: f64,
    /// `fixed` 姿态模式下相对 LVLH 的俯仰角（度）。
    #[serde(default)]
    pub attitude_pitch_deg: f64,
    /// `fixed` 姿态模式下相对 LVLH 的偏航角（度）。
    #[serde(default)]
    pub attitude_yaw_deg: f64,
    /// 质量（kg），用于大气阻力。
    #[serde(default = "default_mass")]
    pub mass_kg: f64,
    /// 迎风面积（m²），用于大气阻力。
    #[serde(default = "default_area")]
    pub area_m2: f64,
    /// 阻力系数。
    #[serde(default = "default_drag_coefficient")]
    pub drag_coefficient: f64,
    /// 数值积分相对容差（1e-12 ~ 1e-3）。
    #[serde(default = "default_integrator_tolerance")]
    pub integrator_tolerance: f64,
    /// 是否启用 J2 摄动（仅数值积分）。
    #[serde(default = "default_true")]
    pub enable_j2: bool,
    /// 是否启用大气阻力（仅数值积分）。
    #[serde(default = "default_true")]
    pub enable_drag: bool,
    /// 该卫星的默认链路参数（可选，供前端预填与自动化调用）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_options: Option<crate::link::LinkOptions>,
    /// 该卫星的默认雷达参数（可选）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radar_options: Option<crate::radar::RadarOptions>,
}

/// 星座构型生成记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConstellationObject {
    pub id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// `walker_delta`、`walker_star` 或 `streets`。
    pub constellation_type: String,
    pub altitude_km: f64,
    pub inclination_deg: f64,
    pub total_satellites: u32,
    pub planes: u32,
    #[serde(default)]
    pub phasing: u32,
    #[serde(default)]
    pub color_by_plane: bool,
    #[serde(default)]
    pub epoch_utc: Option<String>,
    /// 该星座生成出的卫星 id 列表。
    #[serde(default)]
    pub satellite_ids: Vec<String>,
}

/// 地面站对象：大地坐标与最小仰角约束。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroundStationObject {
    pub id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub color: String,
    pub latitude_deg: f64,
    pub longitude_deg: f64,
    #[serde(default)]
    pub altitude_km: f64,
    #[serde(default = "default_min_elevation")]
    pub min_elevation_deg: f64,
}

fn default_true() -> bool {
    true
}

fn default_min_elevation() -> f64 {
    5.0
}

fn default_propagator_type() -> String {
    "sgp4".to_string()
}

fn default_attitude_mode() -> String {
    "nadir".to_string()
}

fn default_mass() -> f64 {
    500.0
}

fn default_area() -> f64 {
    2.0
}

fn default_drag_coefficient() -> f64 {
    2.2
}

fn default_integrator_tolerance() -> f64 {
    1e-9
}

fn default_body_boresight() -> [f64; 3] {
    [0.0, 0.0, 1.0]
}

fn default_sensor_shape() -> String {
    "conical".to_string()
}

fn default_pointing_mode() -> String {
    "nadir".to_string()
}

fn default_half_angle() -> f64 {
    30.0
}

fn default_rect_fov() -> f64 {
    20.0
}

fn default_sensor_range() -> f64 {
    3000.0
}

/// 卫星传感器：圆锥或矩形视场，可绑定到卫星并参与 Access 约束。
///
/// 指向模式：
/// - `nadir`：始终指向星下点（有姿态时使用本体 +Z 轴）；
/// - `fixed`：以星下点为基准，按方位角与离轴角固定指向；
/// - `target`：指向场景内指定地面站；
/// - `body`：按卫星真实姿态旋转本体视轴 `body_boresight`。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorObject {
    pub id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub color: String,
    pub satellite_id: String,
    #[serde(default = "default_sensor_shape")]
    pub shape: String,
    #[serde(default = "default_half_angle")]
    pub half_angle_deg: f64,
    #[serde(default = "default_rect_fov")]
    pub horizontal_fov_deg: f64,
    #[serde(default = "default_rect_fov")]
    pub vertical_fov_deg: f64,
    #[serde(default = "default_pointing_mode")]
    pub pointing_mode: String,
    /// `body` 指向模式下传感器在本体坐标系中的视轴方向。
    #[serde(default = "default_body_boresight")]
    pub body_boresight: [f64; 3],
    #[serde(default)]
    pub fixed_azimuth_deg: f64,
    #[serde(default)]
    pub fixed_off_nadir_deg: f64,
    #[serde(default)]
    pub target_station_id: Option<String>,
    #[serde(default = "default_sensor_range")]
    pub max_range_km: f64,
}

impl ScenarioData {
    /// 校验对象数量、标识唯一性、TLE 可解析性与地面站坐标范围。
    pub fn validate(&self) -> Result<(), AppError> {
        if self.satellites.len() > 100 {
            return Err(AppError::BadRequest("卫星数量不能超过 100 颗".into()));
        }
        if self.ground_stations.len() > 100 {
            return Err(AppError::BadRequest("地面站数量不能超过 100 个".into()));
        }

        let mut satellite_ids = HashSet::new();
        for satellite in &self.satellites {
            if satellite.id.trim().is_empty() {
                return Err(AppError::BadRequest("卫星缺少 id".into()));
            }
            if !satellite_ids.insert(satellite.id.as_str()) {
                return Err(AppError::BadRequest(format!(
                    "卫星 id 重复：{}",
                    satellite.id
                )));
            }
            if satellite.name.trim().is_empty() {
                return Err(AppError::BadRequest("卫星名称不能为空".into()));
            }

            let line1 = satellite.tle_line1.trim();
            let line2 = satellite.tle_line2.trim();
            if line1.len() < 69 || line2.len() < 69 {
                return Err(AppError::BadRequest(format!(
                    "卫星 {} 的 TLE 行长度不足 69 字符",
                    satellite.name
                )));
            }
            sgp4::Elements::from_tle(None, line1.as_bytes(), line2.as_bytes()).map_err(|err| {
                AppError::BadRequest(format!("卫星 {} 的 TLE 解析失败：{err}", satellite.name))
            })?;

            match satellite.propagator_type.as_str() {
                "sgp4" | "numerical" => {}
                other => {
                    return Err(AppError::BadRequest(format!(
                        "卫星 {} 的传播器类型无效：{other}",
                        satellite.name
                    )));
                }
            }
            match satellite.attitude_mode.as_str() {
                "nadir" | "sun" | "fixed" => {}
                other => {
                    return Err(AppError::BadRequest(format!(
                        "卫星 {} 的姿态模式无效：{other}",
                        satellite.name
                    )));
                }
            }
            for (value, label) in [
                (satellite.attitude_roll_deg, "滚转角"),
                (satellite.attitude_pitch_deg, "俯仰角"),
                (satellite.attitude_yaw_deg, "偏航角"),
            ] {
                if !value.is_finite() || !(-180.0..=180.0).contains(&value) {
                    return Err(AppError::BadRequest(format!(
                        "卫星 {} 的{label}需在 [-180, 180] 度内",
                        satellite.name
                    )));
                }
            }
            if !satellite.mass_kg.is_finite() || !(0.001..=1_000_000.0).contains(&satellite.mass_kg) {
                return Err(AppError::BadRequest(format!(
                    "卫星 {} 的质量需为正数且不超过 1e6 kg",
                    satellite.name
                )));
            }
            if !satellite.area_m2.is_finite() || !(0.0001..=100_000.0).contains(&satellite.area_m2) {
                return Err(AppError::BadRequest(format!(
                    "卫星 {} 的迎风面积需为正数且不超过 1e5 m²",
                    satellite.name
                )));
            }
            if !satellite.drag_coefficient.is_finite()
                || !(0.01..=10.0).contains(&satellite.drag_coefficient)
            {
                return Err(AppError::BadRequest(format!(
                    "卫星 {} 的阻力系数需在 [0.01, 10] 内",
                    satellite.name
                )));
            }
            if !satellite.integrator_tolerance.is_finite()
                || !(1e-12..=1e-3).contains(&satellite.integrator_tolerance)
            {
                return Err(AppError::BadRequest(format!(
                    "卫星 {} 的积分容差需在 [1e-12, 1e-3] 内",
                    satellite.name
                )));
            }
        }

        let mut station_ids = HashSet::new();
        for station in &self.ground_stations {
            if station.id.trim().is_empty() {
                return Err(AppError::BadRequest("地面站缺少 id".into()));
            }
            if !station_ids.insert(station.id.as_str()) {
                return Err(AppError::BadRequest(format!(
                    "地面站 id 重复：{}",
                    station.id
                )));
            }
            if station.name.trim().is_empty() {
                return Err(AppError::BadRequest("地面站名称不能为空".into()));
            }
            if !station.latitude_deg.is_finite() || !(-90.0..=90.0).contains(&station.latitude_deg)
            {
                return Err(AppError::BadRequest(format!(
                    "地面站 {} 的纬度需在 [-90, 90] 度内",
                    station.name
                )));
            }
            if !station.longitude_deg.is_finite()
                || !(-180.0..=180.0).contains(&station.longitude_deg)
            {
                return Err(AppError::BadRequest(format!(
                    "地面站 {} 的经度需在 [-180, 180] 度内",
                    station.name
                )));
            }
            if !station.altitude_km.is_finite() || !(-1.0..=10_000.0).contains(&station.altitude_km)
            {
                return Err(AppError::BadRequest(format!(
                    "地面站 {} 的海拔超出合理范围",
                    station.name
                )));
            }
            if !station.min_elevation_deg.is_finite()
                || !(0.0..=90.0).contains(&station.min_elevation_deg)
            {
                return Err(AppError::BadRequest(format!(
                    "地面站 {} 的最小仰角需在 [0, 90] 度内",
                    station.name
                )));
            }
        }

        if self.sensors.len() > 200 {
            return Err(AppError::BadRequest("传感器数量不能超过 200 个".into()));
        }

        let mut sensor_ids = HashSet::new();
        for sensor in &self.sensors {
            if sensor.id.trim().is_empty() {
                return Err(AppError::BadRequest("传感器缺少 id".into()));
            }
            if !sensor_ids.insert(sensor.id.as_str()) {
                return Err(AppError::BadRequest(format!(
                    "传感器 id 重复：{}",
                    sensor.id
                )));
            }
            if sensor.name.trim().is_empty() {
                return Err(AppError::BadRequest("传感器名称不能为空".into()));
            }
            if !satellite_ids.contains(sensor.satellite_id.as_str()) {
                return Err(AppError::BadRequest(format!(
                    "传感器 {} 绑定的卫星不存在：{}",
                    sensor.name, sensor.satellite_id
                )));
            }

            match sensor.shape.as_str() {
                "conical" => {
                    if !sensor.half_angle_deg.is_finite()
                        || !(0.1..=90.0).contains(&sensor.half_angle_deg)
                    {
                        return Err(AppError::BadRequest(format!(
                            "传感器 {} 的圆锥半角需在 (0, 90] 度内",
                            sensor.name
                        )));
                    }
                }
                "rectangular" => {
                    for (value, label) in [
                        (sensor.horizontal_fov_deg, "水平视场"),
                        (sensor.vertical_fov_deg, "垂直视场"),
                    ] {
                        if !value.is_finite() || !(0.1..=180.0).contains(&value) {
                            return Err(AppError::BadRequest(format!(
                                "传感器 {} 的{label}需在 (0, 180] 度内",
                                sensor.name
                            )));
                        }
                    }
                }
                other => {
                    return Err(AppError::BadRequest(format!(
                        "传感器 {} 的视场类型无效：{other}",
                        sensor.name
                    )));
                }
            }

            match sensor.pointing_mode.as_str() {
                "nadir" => {}
                "body" => {
                    let norm = (sensor.body_boresight[0] * sensor.body_boresight[0]
                        + sensor.body_boresight[1] * sensor.body_boresight[1]
                        + sensor.body_boresight[2] * sensor.body_boresight[2])
                        .sqrt();
                    if !norm.is_finite() || norm < 1e-6 {
                        return Err(AppError::BadRequest(format!(
                            "传感器 {} 的本体视轴不能为零向量",
                            sensor.name
                        )));
                    }
                }
                "fixed" => {
                    if !sensor.fixed_azimuth_deg.is_finite()
                        || !(0.0..=360.0).contains(&sensor.fixed_azimuth_deg)
                    {
                        return Err(AppError::BadRequest(format!(
                            "传感器 {} 的固定方位角需在 [0, 360] 度内",
                            sensor.name
                        )));
                    }
                    if !sensor.fixed_off_nadir_deg.is_finite()
                        || !(0.0..=180.0).contains(&sensor.fixed_off_nadir_deg)
                    {
                        return Err(AppError::BadRequest(format!(
                            "传感器 {} 的离轴角需在 [0, 180] 度内",
                            sensor.name
                        )));
                    }
                }
                "target" => {
                    let target = sensor
                        .target_station_id
                        .as_deref()
                        .ok_or_else(|| {
                            AppError::BadRequest(format!(
                                "传感器 {} 的指向模式为对目标，但未选择地面站",
                                sensor.name
                            ))
                        })?;
                    if !station_ids.contains(target) {
                        return Err(AppError::BadRequest(format!(
                            "传感器 {} 的目标地面站不存在：{}",
                            sensor.name, target
                        )));
                    }
                }
                other => {
                    return Err(AppError::BadRequest(format!(
                        "传感器 {} 的指向模式无效：{other}",
                        sensor.name
                    )));
                }
            }

            if !sensor.max_range_km.is_finite() || !(1.0..=100_000.0).contains(&sensor.max_range_km) {
                return Err(AppError::BadRequest(format!(
                    "传感器 {} 的最大作用距离需在 [1, 100000] km 内",
                    sensor.name
                )));
            }
        }

        if self.constellations.len() > 20 {
            return Err(AppError::BadRequest("星座配置数量不能超过 20 个".into()));
        }
        let mut constellation_ids = HashSet::new();
        for constellation in &self.constellations {
            if constellation.id.trim().is_empty() {
                return Err(AppError::BadRequest("星座配置缺少 id".into()));
            }
            if !constellation_ids.insert(constellation.id.as_str()) {
                return Err(AppError::BadRequest(format!(
                    "星座配置 id 重复：{}",
                    constellation.id
                )));
            }
            if constellation.name.trim().is_empty() {
                return Err(AppError::BadRequest("星座名称不能为空".into()));
            }
            match constellation.constellation_type.as_str() {
                "walker_delta" | "walker_star" | "streets" => {}
                other => {
                    return Err(AppError::BadRequest(format!(
                        "星座 {} 的构型类型无效：{other}",
                        constellation.name
                    )));
                }
            }
            if !constellation.altitude_km.is_finite()
                || !(160.0..=50_000.0).contains(&constellation.altitude_km)
            {
                return Err(AppError::BadRequest(format!(
                    "星座 {} 的轨道高度需在 [160, 50000] km 内",
                    constellation.name
                )));
            }
            if !constellation.inclination_deg.is_finite()
                || !(0.0..=180.0).contains(&constellation.inclination_deg)
            {
                return Err(AppError::BadRequest(format!(
                    "星座 {} 的倾角需在 [0, 180] 度内",
                    constellation.name
                )));
            }
            if !(2..=100).contains(&constellation.total_satellites) {
                return Err(AppError::BadRequest(format!(
                    "星座 {} 的卫星总数需在 [2, 100] 内",
                    constellation.name
                )));
            }
            if constellation.planes == 0 || constellation.planes > constellation.total_satellites {
                return Err(AppError::BadRequest(format!(
                    "星座 {} 的轨道面数需在 [1, 卫星总数] 内",
                    constellation.name
                )));
            }
            if constellation.phasing >= constellation.planes {
                return Err(AppError::BadRequest(format!(
                    "星座 {} 的相位因子需小于轨道面数",
                    constellation.name
                )));
            }
            for satellite_id in &constellation.satellite_ids {
                if !satellite_ids.contains(satellite_id.as_str()) {
                    return Err(AppError::BadRequest(format!(
                        "星座 {} 引用了不存在的卫星：{}",
                        constellation.name, satellite_id
                    )));
                }
            }
        }

        if self.access_definitions.len() > 100 {
            return Err(AppError::BadRequest("Access 定义数量不能超过 100 个".into()));
        }
        let mut access_ids = HashSet::new();
        for definition in &self.access_definitions {
            if definition.id.trim().is_empty() {
                return Err(AppError::BadRequest("Access 定义缺少 id".into()));
            }
            if !access_ids.insert(definition.id.as_str()) {
                return Err(AppError::BadRequest(format!(
                    "Access 定义 id 重复：{}",
                    definition.id
                )));
            }
            if definition.name.trim().is_empty() {
                return Err(AppError::BadRequest("Access 定义名称不能为空".into()));
            }

            let mut sensor_participants = 0_u32;
            let mut station_participants = 0_u32;
            for participant in [&definition.from, &definition.to] {
                match participant.kind.as_str() {
                    PARTICIPANT_SATELLITE => {
                        if !satellite_ids.contains(participant.id.as_str()) {
                            return Err(AppError::BadRequest(format!(
                                "Access 定义 {} 引用了不存在的卫星：{}",
                                definition.name, participant.id
                            )));
                        }
                    }
                    PARTICIPANT_GROUND_STATION => {
                        station_participants += 1;
                        if !station_ids.contains(participant.id.as_str()) {
                            return Err(AppError::BadRequest(format!(
                                "Access 定义 {} 引用了不存在的地面站：{}",
                                definition.name, participant.id
                            )));
                        }
                    }
                    PARTICIPANT_SENSOR => {
                        sensor_participants += 1;
                        if !sensor_ids.contains(participant.id.as_str()) {
                            return Err(AppError::BadRequest(format!(
                                "Access 定义 {} 引用了不存在的传感器：{}",
                                definition.name, participant.id
                            )));
                        }
                    }
                    other => {
                        return Err(AppError::BadRequest(format!(
                            "Access 定义 {} 的参与者类型无效：{other}",
                            definition.name
                        )));
                    }
                }
            }
            if definition.from.kind == definition.to.kind && definition.from.id == definition.to.id {
                return Err(AppError::BadRequest(format!(
                    "Access 定义 {} 的起止对象不能相同",
                    definition.name
                )));
            }
            if station_participants == 2 {
                return Err(AppError::BadRequest(format!(
                    "Access 定义 {} 不支持地面站–地面站",
                    definition.name
                )));
            }
            if sensor_participants == 2 {
                return Err(AppError::BadRequest(format!(
                    "Access 定义 {} 不支持传感器–传感器",
                    definition.name
                )));
            }

            let start = chrono::DateTime::parse_from_rfc3339(definition.start.trim()).map_err(|_| {
                AppError::BadRequest(format!("Access 定义 {} 的开始时间格式无效", definition.name))
            })?;
            let end = chrono::DateTime::parse_from_rfc3339(definition.end.trim()).map_err(|_| {
                AppError::BadRequest(format!("Access 定义 {} 的结束时间格式无效", definition.name))
            })?;
            if end <= start {
                return Err(AppError::BadRequest(format!(
                    "Access 定义 {} 的结束时间必须晚于开始时间",
                    definition.name
                )));
            }
            if !definition.step_seconds.is_finite()
                || !(1.0..=3600.0).contains(&definition.step_seconds)
            {
                return Err(AppError::BadRequest(format!(
                    "Access 定义 {} 的步长需在 [1, 3600] 秒内",
                    definition.name
                )));
            }
            if let Some(minimum) = definition.min_elevation_deg {
                if !minimum.is_finite() || !(0.0..=90.0).contains(&minimum) {
                    return Err(AppError::BadRequest(format!(
                        "Access 定义 {} 的最小仰角需在 [0, 90] 度内",
                        definition.name
                    )));
                }
            }
            match (definition.azimuth_min_deg, definition.azimuth_max_deg) {
                (Some(minimum), Some(maximum)) => {
                    if !minimum.is_finite()
                        || !maximum.is_finite()
                        || !(0.0..=360.0).contains(&minimum)
                        || !(0.0..=360.0).contains(&maximum)
                        || (minimum - maximum).abs() < 1e-9
                    {
                        return Err(AppError::BadRequest(format!(
                            "Access 定义 {} 的方位角范围需为 [0, 360] 度内的两个不同值",
                            definition.name
                        )));
                    }
                }
                (None, None) => {}
                _ => {
                    return Err(AppError::BadRequest(format!(
                        "Access 定义 {} 的方位角范围需同时填写上下限",
                        definition.name
                    )))
                }
            }
            for (value, label) in [
                (definition.min_range_km, "最小斜距"),
                (definition.max_range_km, "最大斜距"),
            ] {
                if let Some(value) = value {
                    if !value.is_finite() || !(0.0..=1.0e9).contains(&value) {
                        return Err(AppError::BadRequest(format!(
                            "Access 定义 {} 的{label}需为非负有限值",
                            definition.name
                        )));
                    }
                }
            }
            if let (Some(minimum), Some(maximum)) =
                (definition.min_range_km, definition.max_range_km)
            {
                if minimum >= maximum {
                    return Err(AppError::BadRequest(format!(
                        "Access 定义 {} 的最小斜距必须小于最大斜距",
                        definition.name
                    )));
                }
            }
            match definition.lighting.as_str() {
                "none" | "sunlight" | "umbra" => {}
                other => {
                    return Err(AppError::BadRequest(format!(
                        "Access 定义 {} 的太阳约束无效：{other}",
                        definition.name
                    )));
                }
            }
        }

        if self.coverage_definitions.len() > 100 {
            return Err(AppError::BadRequest("覆盖定义数量不能超过 100 个".into()));
        }
        let mut coverage_ids = HashSet::new();
        for definition in &self.coverage_definitions {
            if definition.id.trim().is_empty() {
                return Err(AppError::BadRequest("覆盖定义缺少 id".into()));
            }
            if !coverage_ids.insert(definition.id.as_str()) {
                return Err(AppError::BadRequest(format!(
                    "覆盖定义 id 重复：{}",
                    definition.id
                )));
            }
            if definition.name.trim().is_empty() {
                return Err(AppError::BadRequest("覆盖定义名称不能为空".into()));
            }

            let region = &definition.region;
            if ![
                region.min_latitude_deg,
                region.max_latitude_deg,
                region.min_longitude_deg,
                region.max_longitude_deg,
            ]
            .iter()
            .all(|value| value.is_finite())
                || region.min_latitude_deg < -90.0
                || region.max_latitude_deg > 90.0
                || region.min_longitude_deg < -180.0
                || region.max_longitude_deg > 180.0
                || region.min_latitude_deg >= region.max_latitude_deg
                || region.min_longitude_deg >= region.max_longitude_deg
            {
                return Err(AppError::BadRequest(format!(
                    "覆盖定义 {} 的区域范围无效：经纬度需在合法范围内且最小值小于最大值",
                    definition.name
                )));
            }
            if !definition.grid_step_deg.is_finite()
                || !(0.1..=30.0).contains(&definition.grid_step_deg)
            {
                return Err(AppError::BadRequest(format!(
                    "覆盖定义 {} 的网格步长需在 [0.1, 30] 度内",
                    definition.name
                )));
            }
            let point_count =
                crate::orbit::coverage_point_count(region, definition.grid_step_deg);
            if point_count > crate::orbit::MAX_COVERAGE_POINTS {
                return Err(AppError::BadRequest(format!(
                    "覆盖定义 {} 的网格点数 {point_count} 超过上限 {}，请增大网格步长或缩小区域",
                    definition.name,
                    crate::orbit::MAX_COVERAGE_POINTS
                )));
            }
            if definition.assets.is_empty() {
                return Err(AppError::BadRequest(format!(
                    "覆盖定义 {} 至少需要一个资产",
                    definition.name
                )));
            }
            let mut asset_keys = HashSet::new();
            for asset in &definition.assets {
                match asset.kind.as_str() {
                    ASSET_SATELLITE => {
                        if !satellite_ids.contains(asset.id.as_str()) {
                            return Err(AppError::BadRequest(format!(
                                "覆盖定义 {} 引用了不存在的卫星：{}",
                                definition.name, asset.id
                            )));
                        }
                    }
                    ASSET_SENSOR => {
                        if !sensor_ids.contains(asset.id.as_str()) {
                            return Err(AppError::BadRequest(format!(
                                "覆盖定义 {} 引用了不存在的传感器：{}",
                                definition.name, asset.id
                            )));
                        }
                    }
                    other => {
                        return Err(AppError::BadRequest(format!(
                            "覆盖定义 {} 的资产类型无效：{other}",
                            definition.name
                        )));
                    }
                }
                if !asset_keys.insert((asset.kind.as_str(), asset.id.as_str())) {
                    return Err(AppError::BadRequest(format!(
                        "覆盖定义 {} 的资产重复：{}",
                        definition.name, asset.id
                    )));
                }
            }

            let start = chrono::DateTime::parse_from_rfc3339(definition.start.trim()).map_err(|_| {
                AppError::BadRequest(format!("覆盖定义 {} 的开始时间格式无效", definition.name))
            })?;
            let end = chrono::DateTime::parse_from_rfc3339(definition.end.trim()).map_err(|_| {
                AppError::BadRequest(format!("覆盖定义 {} 的结束时间格式无效", definition.name))
            })?;
            if end <= start {
                return Err(AppError::BadRequest(format!(
                    "覆盖定义 {} 的结束时间必须晚于开始时间",
                    definition.name
                )));
            }
            if !definition.step_seconds.is_finite()
                || !(1.0..=3600.0).contains(&definition.step_seconds)
            {
                return Err(AppError::BadRequest(format!(
                    "覆盖定义 {} 的步长需在 [1, 3600] 秒内",
                    definition.name
                )));
            }
            if !definition.min_elevation_deg.is_finite()
                || !(0.0..=90.0).contains(&definition.min_elevation_deg)
            {
                return Err(AppError::BadRequest(format!(
                    "覆盖定义 {} 的最小仰角需在 [0, 90] 度内",
                    definition.name
                )));
            }
            for (value, label) in [
                (definition.min_range_km, "最小斜距"),
                (definition.max_range_km, "最大斜距"),
            ] {
                if let Some(value) = value {
                    if !value.is_finite() || !(0.0..=1.0e9).contains(&value) {
                        return Err(AppError::BadRequest(format!(
                            "覆盖定义 {} 的{label}需为非负有限值",
                            definition.name
                        )));
                    }
                }
            }
            if let (Some(minimum), Some(maximum)) =
                (definition.min_range_km, definition.max_range_km)
            {
                if minimum >= maximum {
                    return Err(AppError::BadRequest(format!(
                        "覆盖定义 {} 的最小斜距必须小于最大斜距",
                        definition.name
                    )));
                }
            }
            match definition.lighting.as_str() {
                "none" | "sunlight" | "umbra" => {}
                other => {
                    return Err(AppError::BadRequest(format!(
                        "覆盖定义 {} 的太阳约束无效：{other}",
                        definition.name
                    )));
                }
            }
            if definition.n_fold < 1
                || definition.n_fold as usize > definition.assets.len()
            {
                return Err(AppError::BadRequest(format!(
                    "覆盖定义 {} 的 N 重覆盖参数需在 [1, 资产数 {}] 内",
                    definition.name,
                    definition.assets.len()
                )));
            }
        }

        Ok(())
    }

    pub fn satellite(&self, id: &str) -> Option<&SatelliteObject> {
        self.satellites.iter().find(|item| item.id == id)
    }

    pub fn ground_station(&self, id: &str) -> Option<&GroundStationObject> {
        self.ground_stations.iter().find(|item| item.id == id)
    }

    pub fn sensor(&self, id: &str) -> Option<&SensorObject> {
        self.sensors.iter().find(|item| item.id == id)
    }

    pub fn access_definition(&self, id: &str) -> Option<&AccessDefinition> {
        self.access_definitions.iter().find(|item| item.id == id)
    }

    pub fn coverage_definition(&self, id: &str) -> Option<&CoverageDefinition> {
        self.coverage_definitions.iter().find(|item| item.id == id)
    }

    /// 绑定到指定卫星且启用的传感器。
    pub fn sensors_of<'a>(
        &'a self,
        satellite_id: &'a str,
    ) -> impl Iterator<Item = &'a SensorObject> + 'a {
        self.sensors
            .iter()
            .filter(move |sensor| sensor.enabled && sensor.satellite_id == satellite_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constellation::{self, ConstellationRequest};

    fn base_data() -> ScenarioData {
        let request = ConstellationRequest {
            name: "阶段3场景测试".to_string(),
            constellation_type: "walker_delta".to_string(),
            altitude_km: 550.0,
            inclination_deg: 53.0,
            total_satellites: 2,
            planes: 1,
            phasing: 0,
            color_by_plane: false,
            epoch_utc: Some("2026-01-01T00:00:00Z".to_string()),
            satellites_per_plane: None,
        };
        let satellites = constellation::generate(&request)
            .expect("生成测试星座")
            .satellites;
        ScenarioData {
            satellites,
            ground_stations: vec![GroundStationObject {
                id: "gs-1".to_string(),
                name: "测试站".to_string(),
                enabled: true,
                color: String::new(),
                latitude_deg: 30.0,
                longitude_deg: 120.0,
                altitude_km: 0.0,
                min_elevation_deg: 5.0,
            }],
            sensors: Vec::new(),
            constellations: Vec::new(),
            access_definitions: Vec::new(),
            coverage_definitions: Vec::new(),
        }
    }

    fn definition_json(id: &str) -> serde_json::Value {
        serde_json::json!({
            "id": id,
            "name": "星地测试",
            "from": {"kind": "satellite", "id": "sat-0"},
            "to": {"kind": "ground_station", "id": "gs-1"},
            "start": "2026-01-01T00:00:00Z",
            "end": "2026-01-01T00:20:00Z",
            "min_elevation_deg": 5.0
        })
    }

    #[test]
    fn access_definitions_default_to_empty_for_old_scenarios() {
        let data: ScenarioData = serde_json::from_str("{}").expect("旧场景缺省反序列化");
        assert!(
            data.access_definitions.is_empty(),
            "旧场景缺少 access_definitions 时应默认为空"
        );
        data.validate().expect("空场景应合法");
    }

    #[test]
    fn access_definition_roundtrips_with_defaults() {
        let mut data = base_data();
        let satellite_id = data.satellites[0].id.clone();
        let mut value = definition_json("access-1");
        value["from"]["id"] = serde_json::Value::String(satellite_id.clone());
        data.access_definitions.push(
            serde_json::from_value(value).expect("Access 定义反序列化"),
        );
        data.validate().expect("合法 Access 定义应通过校验");

        let definition = &data.access_definitions[0];
        assert!(definition.enabled, "缺省 enabled 应为 true");
        assert_eq!(definition.step_seconds, 60.0, "缺省步长应为 60 s");
        assert!(definition.occlude_earth, "缺省应启用椭球遮挡");
        assert_eq!(definition.lighting, "none", "缺省不启用太阳约束");

        let encoded = serde_json::to_value(&data).expect("场景序列化");
        let decoded: ScenarioData = serde_json::from_value(encoded).expect("场景反序列化");
        decoded.validate().expect("往返后的场景应仍合法");
        let restored = &decoded.access_definitions[0];
        assert_eq!(restored.id, "access-1");
        assert_eq!(restored.from.id, satellite_id);
        assert_eq!(restored.to.kind, "ground_station");
        assert_eq!(restored.min_elevation_deg, Some(5.0));
    }

    #[test]
    fn invalid_access_definitions_are_rejected() {
        let mut data = base_data();
        let satellite_id = data.satellites[0].id.clone();

        let mut missing_participant = definition_json("access-1");
        missing_participant["from"]["id"] = serde_json::Value::String(satellite_id.clone());
        missing_participant["to"]["id"] = serde_json::Value::String("gs-missing".to_string());
        data.access_definitions.push(
            serde_json::from_value(missing_participant).expect("缺参与者定义反序列化"),
        );
        let error = data.validate().expect_err("引用不存在的地面站应失败");
        assert!(error.to_string().contains("地面站"), "错误信息：{error}");
        data.access_definitions.clear();

        let mut bad_lighting = definition_json("access-1");
        bad_lighting["from"]["id"] = serde_json::Value::String(satellite_id.clone());
        bad_lighting["lighting"] = serde_json::Value::String("half-shadow".to_string());
        data.access_definitions.push(
            serde_json::from_value(bad_lighting).expect("非法太阳约束定义反序列化"),
        );
        let error = data.validate().expect_err("未知太阳约束应失败");
        assert!(error.to_string().contains("太阳约束"), "错误信息：{error}");
        data.access_definitions.clear();

        let mut bad_range = definition_json("access-1");
        bad_range["from"]["id"] = serde_json::Value::String(satellite_id.clone());
        bad_range["min_range_km"] = serde_json::json!(2000.0);
        bad_range["max_range_km"] = serde_json::json!(1000.0);
        data.access_definitions.push(
            serde_json::from_value(bad_range).expect("非法距离定义反序列化"),
        );
        let error = data.validate().expect_err("最小斜距大于最大斜距应失败");
        assert!(error.to_string().contains("斜距"), "错误信息：{error}");
        data.access_definitions.clear();

        let mut same_id_twice = definition_json("access-1");
        same_id_twice["from"]["id"] = serde_json::Value::String(satellite_id.clone());
        data.access_definitions.push(
            serde_json::from_value(same_id_twice.clone()).expect("定义反序列化"),
        );
        data.access_definitions.push(
            serde_json::from_value(same_id_twice).expect("重复定义反序列化"),
        );
        let error = data.validate().expect_err("重复 Access id 应失败");
        assert!(error.to_string().contains("重复"), "错误信息：{error}");
    }

    fn coverage_json(id: &str, satellite_id: &str) -> serde_json::Value {
        serde_json::json!({
            "id": id,
            "name": "区域覆盖测试",
            "region": {
                "min_latitude_deg": 10.0,
                "max_latitude_deg": 20.0,
                "min_longitude_deg": 100.0,
                "max_longitude_deg": 110.0
            },
            "grid_step_deg": 5.0,
            "assets": [{"kind": "satellite", "id": satellite_id}],
            "start": "2026-01-01T00:00:00Z",
            "end": "2026-01-01T00:30:00Z",
            "n_fold": 1
        })
    }

    #[test]
    fn coverage_definitions_default_to_empty_for_old_scenarios() {
        let data: ScenarioData = serde_json::from_str("{}").expect("旧场景缺省反序列化");
        assert!(
            data.coverage_definitions.is_empty(),
            "旧场景缺少 coverage_definitions 时应默认为空"
        );
        data.validate().expect("空场景应合法");
    }

    #[test]
    fn coverage_definition_roundtrips_with_sensor_asset() {
        let mut data = base_data();
        let satellite_id = data.satellites[0].id.clone();
        data.sensors.push(SensorObject {
            id: "sensor-1".to_string(),
            name: "测试传感器".to_string(),
            enabled: true,
            color: String::new(),
            satellite_id: satellite_id.clone(),
            shape: "conical".to_string(),
            half_angle_deg: 20.0,
            horizontal_fov_deg: 30.0,
            vertical_fov_deg: 20.0,
            pointing_mode: "nadir".to_string(),
            body_boresight: [0.0, 0.0, 1.0],
            fixed_azimuth_deg: 0.0,
            fixed_off_nadir_deg: 0.0,
            target_station_id: None,
            max_range_km: 3_000.0,
        });
        let mut value = coverage_json("coverage-1", &satellite_id);
        value["assets"] = serde_json::json!([
            {"kind": "satellite", "id": satellite_id},
            {"kind": "sensor", "id": "sensor-1"}
        ]);
        value["n_fold"] = serde_json::json!(2);
        value["lighting"] = serde_json::json!("sunlight");
        data.coverage_definitions.push(
            serde_json::from_value(value).expect("覆盖定义反序列化"),
        );
        data.validate().expect("合法覆盖定义应通过校验");

        let definition = &data.coverage_definitions[0];
        assert_eq!(definition.n_fold, 2);
        assert!(definition.occlude_earth, "缺省应启用椭球遮挡");
        assert_eq!(definition.assets.len(), 2);

        let encoded = serde_json::to_value(&data).expect("场景序列化");
        let decoded: ScenarioData = serde_json::from_value(encoded).expect("场景反序列化");
        decoded.validate().expect("往返后的场景应仍合法");
        let restored = &decoded.coverage_definitions[0];
        assert_eq!(restored.id, "coverage-1");
        assert_eq!(restored.assets[1].kind, "sensor");
        assert_eq!(restored.lighting, "sunlight");
    }

    #[test]
    fn invalid_coverage_definitions_are_rejected() {
        let mut data = base_data();
        let satellite_id = data.satellites[0].id.clone();

        let mut empty_assets = coverage_json("coverage-1", &satellite_id);
        empty_assets["assets"] = serde_json::json!([]);
        data.coverage_definitions.push(
            serde_json::from_value(empty_assets).expect("空资产定义反序列化"),
        );
        let error = data.validate().expect_err("空资产应失败");
        assert!(error.to_string().contains("资产"), "错误信息：{error}");
        data.coverage_definitions.clear();

        let mut missing_asset = coverage_json("coverage-1", &satellite_id);
        missing_asset["assets"] = serde_json::json!([{"kind": "sensor", "id": "sensor-missing"}]);
        data.coverage_definitions.push(
            serde_json::from_value(missing_asset).expect("缺资产定义反序列化"),
        );
        let error = data.validate().expect_err("引用不存在的传感器应失败");
        assert!(error.to_string().contains("传感器"), "错误信息：{error}");
        data.coverage_definitions.clear();

        let mut bad_region = coverage_json("coverage-1", &satellite_id);
        bad_region["region"]["min_latitude_deg"] = serde_json::json!(30.0);
        bad_region["region"]["max_latitude_deg"] = serde_json::json!(20.0);
        data.coverage_definitions.push(
            serde_json::from_value(bad_region).expect("非法区域定义反序列化"),
        );
        let error = data.validate().expect_err("最小值大于最大值应失败");
        assert!(error.to_string().contains("区域"), "错误信息：{error}");
        data.coverage_definitions.clear();

        let mut bad_n_fold = coverage_json("coverage-1", &satellite_id);
        bad_n_fold["n_fold"] = serde_json::json!(3);
        data.coverage_definitions.push(
            serde_json::from_value(bad_n_fold).expect("非法 N 重定义反序列化"),
        );
        let error = data.validate().expect_err("N 大于资产数应失败");
        assert!(error.to_string().contains("N 重"), "错误信息：{error}");
        data.coverage_definitions.clear();

        let mut zero_n_fold = coverage_json("coverage-1", &satellite_id);
        zero_n_fold["n_fold"] = serde_json::json!(0);
        data.coverage_definitions.push(
            serde_json::from_value(zero_n_fold).expect("零 N 重定义反序列化"),
        );
        let error = data.validate().expect_err("N 为 0 应失败");
        assert!(error.to_string().contains("N 重"), "错误信息：{error}");
        data.coverage_definitions.clear();

        let mut bad_lighting = coverage_json("coverage-1", &satellite_id);
        bad_lighting["lighting"] = serde_json::json!("half-shadow");
        data.coverage_definitions.push(
            serde_json::from_value(bad_lighting).expect("非法太阳约束定义反序列化"),
        );
        let error = data.validate().expect_err("未知太阳约束应失败");
        assert!(error.to_string().contains("太阳约束"), "错误信息：{error}");
    }

    #[test]
    fn coverage_grid_limit_is_enforced() {
        let mut data = base_data();
        let satellite_id = data.satellites[0].id.clone();
        let mut too_fine = coverage_json("coverage-1", &satellite_id);
        too_fine["grid_step_deg"] = serde_json::json!(0.1);
        data.coverage_definitions.push(
            serde_json::from_value(too_fine).expect("细网格定义反序列化"),
        );
        let error = data.validate().expect_err("超上限网格应失败");
        let message = error.to_string();
        assert!(message.contains("上限"), "错误信息：{message}");
        assert!(
            message.contains(&crate::orbit::MAX_COVERAGE_POINTS.to_string()),
            "错误信息应包含点数上限：{message}"
        );
    }
}
