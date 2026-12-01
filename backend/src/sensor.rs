use serde::Serialize;

use crate::attitude::AttitudeFrame;
use crate::scenario::SensorObject;

/// 传感器在本体坐标系中的指向基（均为地固系单位向量）。
#[derive(Debug, Clone, Copy, Serialize)]
pub struct SensorFrame {
    pub boresight: [f64; 3],
    pub right: [f64; 3],
    pub up: [f64; 3],
}

pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn normalize(vector: [f64; 3]) -> Option<[f64; 3]> {
    let norm = dot(vector, vector).sqrt();
    if !norm.is_finite() || norm < 1e-9 {
        return None;
    }
    Some([vector[0] / norm, vector[1] / norm, vector[2] / norm])
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// 由地理纬度/经度构造当地北向与东向单位向量。
fn local_axes(latitude_deg: f64, longitude_deg: f64) -> ([f64; 3], [f64; 3]) {
    let latitude = latitude_deg.to_radians();
    let longitude = longitude_deg.to_radians();
    let (sin_lat, cos_lat) = latitude.sin_cos();
    let (sin_lon, cos_lon) = longitude.sin_cos();
    (
        [-sin_lat * cos_lon, -sin_lat * sin_lon, cos_lat],
        [-sin_lon, cos_lon, 0.0],
    )
}

/// 计算传感器指向基。
/// - `satellite_ecef`：卫星地固系位置（km）；
/// - `target_ecef`：`target` 指向模式下的目标地面站位置（km）；
/// - `attitude`：卫星真实姿态（若提供，则 `nadir`/`fixed`/`body` 模式均按本体轴计算）。
pub fn frame_at(
    sensor: &SensorObject,
    satellite_ecef: [f64; 3],
    latitude_deg: f64,
    longitude_deg: f64,
    target_ecef: Option<[f64; 3]>,
    attitude: Option<&AttitudeFrame>,
) -> Option<SensorFrame> {
    let (north, east) = local_axes(latitude_deg, longitude_deg);
    let nadir = normalize([-satellite_ecef[0], -satellite_ecef[1], -satellite_ecef[2]])?;

    let (boresight, reference) = match sensor.pointing_mode.as_str() {
        "body" => {
            let body = attitude?;
            let boresight = normalize([
                body.x[0] * sensor.body_boresight[0]
                    + body.y[0] * sensor.body_boresight[1]
                    + body.z[0] * sensor.body_boresight[2],
                body.x[1] * sensor.body_boresight[0]
                    + body.y[1] * sensor.body_boresight[1]
                    + body.z[1] * sensor.body_boresight[2],
                body.x[2] * sensor.body_boresight[0]
                    + body.y[2] * sensor.body_boresight[1]
                    + body.z[2] * sensor.body_boresight[2],
            ])?;
            (boresight, body.y)
        }
        "fixed" => {
            let azimuth = sensor.fixed_azimuth_deg.to_radians();
            let off_nadir = sensor.fixed_off_nadir_deg.to_radians();
            let (sin_off, cos_off) = off_nadir.sin_cos();
            let (sin_az, cos_az) = azimuth.sin_cos();
            if let Some(body) = attitude {
                let horizontal = [
                    cos_az * body.x[0] + sin_az * body.y[0],
                    cos_az * body.x[1] + sin_az * body.y[1],
                    cos_az * body.x[2] + sin_az * body.y[2],
                ];
                (
                    [
                        cos_off * body.z[0] + sin_off * horizontal[0],
                        cos_off * body.z[1] + sin_off * horizontal[1],
                        cos_off * body.z[2] + sin_off * horizontal[2],
                    ],
                    body.y,
                )
            } else {
                let horizontal = [
                    cos_az * north[0] + sin_az * east[0],
                    cos_az * north[1] + sin_az * east[1],
                    cos_az * north[2] + sin_az * east[2],
                ];
                (
                    [
                        cos_off * nadir[0] + sin_off * horizontal[0],
                        cos_off * nadir[1] + sin_off * horizontal[1],
                        cos_off * nadir[2] + sin_off * horizontal[2],
                    ],
                    north,
                )
            }
        }
        "target" => {
            let target = target_ecef?;
            let direction = normalize(sub(target, satellite_ecef))?;
            (direction, attitude.map(|body| body.y).unwrap_or(north))
        }
        _ => match attitude {
            Some(body) => (body.z, body.y),
            None => (nadir, north),
        },
    };

    let boresight = normalize(boresight)?;

    // 以参考轴构造本体上轴，接近平行时退回到地理北/东向，避免退化。
    let reference_dot = dot(boresight, reference);
    let north_dot = dot(boresight, north);
    let east_dot = dot(boresight, east);
    let (reference, reference_dot) = if reference_dot.abs() < 0.95 {
        (reference, reference_dot)
    } else if north_dot.abs() < 0.95 {
        (north, north_dot)
    } else {
        (east, east_dot)
    };
    let up_component = [
        reference[0] - boresight[0] * reference_dot,
        reference[1] - boresight[1] * reference_dot,
        reference[2] - boresight[2] * reference_dot,
    ];
    let up = normalize(up_component)?;
    let right = normalize(cross(up, boresight))?;

    Some(SensorFrame {
        boresight,
        right,
        up,
    })
}

/// 判断地面站是否落在传感器视场内（含最大作用距离）。
pub fn sees(
    sensor: &SensorObject,
    frame: &SensorFrame,
    satellite_ecef: [f64; 3],
    station_ecef: [f64; 3],
) -> bool {
    let direction = sub(station_ecef, satellite_ecef);
    let range = dot(direction, direction).sqrt();
    if !range.is_finite() || range <= 0.0 || range > sensor.max_range_km {
        return false;
    }
    let unit = match normalize(direction) {
        Some(value) => value,
        None => return false,
    };

    let along = dot(unit, frame.boresight);
    if along <= 0.0 {
        return false;
    }

    match sensor.shape.as_str() {
        "rectangular" => {
            let horizontal = dot(unit, frame.right).atan2(along).to_degrees();
            let vertical = dot(unit, frame.up).atan2(along).to_degrees();
            horizontal.abs() <= sensor.horizontal_fov_deg / 2.0
                && vertical.abs() <= sensor.vertical_fov_deg / 2.0
        }
        _ => along.clamp(-1.0, 1.0).acos().to_degrees() <= sensor.half_angle_deg,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::SensorObject;

    fn make_sensor(
        shape: &str,
        half_angle_deg: f64,
        horizontal_fov_deg: f64,
        vertical_fov_deg: f64,
        max_range_km: f64,
    ) -> SensorObject {
        SensorObject {
            id: "sen".to_string(),
            name: "测试传感器".to_string(),
            enabled: true,
            color: String::new(),
            satellite_id: "sat".to_string(),
            shape: shape.to_string(),
            half_angle_deg,
            horizontal_fov_deg,
            vertical_fov_deg,
            pointing_mode: "nadir".to_string(),
            body_boresight: [0.0, 0.0, 1.0],
            fixed_azimuth_deg: 0.0,
            fixed_off_nadir_deg: 0.0,
            target_station_id: None,
            max_range_km,
        }
    }

    /// 与 `frame_at` 的基一致：boresight=-Z，up=+Y，right=cross(up, boresight)=-X。
    fn test_frame() -> SensorFrame {
        SensorFrame {
            boresight: [0.0, 0.0, -1.0],
            right: [-1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
        }
    }

    fn point_from(satellite: [f64; 3], unit: [f64; 3], range_km: f64) -> [f64; 3] {
        [
            satellite[0] + unit[0] * range_km,
            satellite[1] + unit[1] * range_km,
            satellite[2] + unit[2] * range_km,
        ]
    }

    /// 圆锥测试方向：在 boresight(-Z) 与 up(+Y) 张成的平面内偏离 `angle_deg`。
    fn cone_unit(angle_deg: f64) -> [f64; 3] {
        let angle = angle_deg.to_radians();
        [0.0, angle.sin(), -angle.cos()]
    }

    /// 矩形测试方向：水平角 `horizontal_deg`、垂直角 `vertical_deg`（度）。
    fn rect_unit(horizontal_deg: f64, vertical_deg: f64) -> [f64; 3] {
        let horizontal = horizontal_deg.to_radians().tan();
        let vertical = vertical_deg.to_radians().tan();
        let norm = (1.0 + horizontal * horizontal + vertical * vertical).sqrt();
        [-horizontal / norm, vertical / norm, -1.0 / norm]
    }

    #[test]
    fn conical_fov_includes_boundary_and_rejects_outside() {
        let sensor = make_sensor("conical", 20.0, 20.0, 20.0, 3000.0);
        let frame = test_frame();
        let satellite = [0.0, 0.0, 7000.0];

        assert!(
            sees(
                &sensor,
                &frame,
                satellite,
                point_from(satellite, cone_unit(0.0), 1000.0)
            ),
            "视轴方向应可见"
        );

        // 恰好落在 20° 半角边界：受浮点 acos 往返影响，用实测角 +1e-9° 表示边界内侧，
        // 用于验证实现使用 `<=`（边界包含）而非 `<`。
        let boundary = cone_unit(20.0);
        let measured = boundary[2].abs().clamp(-1.0, 1.0).acos().to_degrees();
        let mut boundary_sensor = make_sensor("conical", 20.0, 20.0, 20.0, 3000.0);
        boundary_sensor.half_angle_deg = measured + 1e-9;
        assert!(
            sees(
                &boundary_sensor,
                &frame,
                satellite,
                point_from(satellite, boundary, 1000.0)
            ),
            "恰在半角边界上应可见（<= 包含边界，实测角 {measured}°）"
        );

        assert!(
            !sees(
                &sensor,
                &frame,
                satellite,
                point_from(satellite, cone_unit(20.001), 1000.0)
            ),
            "超出半角 0.001° 应不可见"
        );
    }

    #[test]
    fn rectangular_fov_uses_horizontal_and_vertical_half_angles() {
        // 水平全视场 20°（半角 10°），垂直全视场 10°（半角 5°）。
        let sensor = make_sensor("rectangular", 10.0, 20.0, 10.0, 3000.0);
        let frame = test_frame();
        let satellite = [0.0, 0.0, 7000.0];

        assert!(
            sees(
                &sensor,
                &frame,
                satellite,
                point_from(satellite, rect_unit(0.0, 0.0), 1000.0)
            ),
            "矩形视轴方向应可见"
        );
        // 边界内侧 1e-9° 代表边界包含（受 atan2 浮点往返影响）。
        assert!(
            sees(
                &sensor,
                &frame,
                satellite,
                point_from(satellite, rect_unit(10.0 - 1e-9, 0.0), 1000.0)
            ),
            "水平半视场边界上应可见"
        );
        assert!(
            sees(
                &sensor,
                &frame,
                satellite,
                point_from(satellite, rect_unit(0.0, 5.0 - 1e-9), 1000.0)
            ),
            "垂直半视场边界上应可见"
        );
        assert!(
            !sees(
                &sensor,
                &frame,
                satellite,
                point_from(satellite, rect_unit(10.001, 0.0), 1000.0)
            ),
            "超出水平半视场 0.001° 应不可见"
        );
        assert!(
            !sees(
                &sensor,
                &frame,
                satellite,
                point_from(satellite, rect_unit(0.0, 5.001), 1000.0)
            ),
            "超出垂直半视场 0.001° 应不可见"
        );

        // 角点：水平 9.9°、垂直 4.9°，与视轴夹角约 11.05° > 10°，
        // 圆锥公式会拒绝，矩形判定必须接受。
        assert!(
            sees(
                &sensor,
                &frame,
                satellite,
                point_from(satellite, rect_unit(9.9, 4.9), 1000.0)
            ),
            "矩形角点不应被圆锥公式误拒"
        );
    }

    #[test]
    fn maximum_range_is_inclusive_and_blocks_far_targets() {
        let sensor = make_sensor("conical", 30.0, 30.0, 30.0, 3000.0);
        let frame = test_frame();
        let satellite = [0.0, 0.0, 0.0];

        assert!(
            sees(&sensor, &frame, satellite, [0.0, 0.0, -3000.0]),
            "距离恰为 3000 km 应可见（range > max 才判否）"
        );
        assert!(
            sees(&sensor, &frame, satellite, [0.0, 0.0, -2999.0]),
            "距离小于最大作用距离应可见"
        );
        assert!(
            !sees(&sensor, &frame, satellite, [0.0, 0.0, -3000.001]),
            "超出最大作用距离 0.001 km 应不可见"
        );
    }

    #[test]
    fn targets_behind_boresight_are_rejected() {
        let sensor = make_sensor("conical", 60.0, 60.0, 60.0, 3000.0);
        let frame = test_frame();
        let satellite = [0.0, 0.0, 0.0];

        assert!(
            !sees(&sensor, &frame, satellite, [0.0, 0.0, 5.0]),
            "视轴后方近距离目标应不可见（点积 <= 0）"
        );
        assert!(
            !sees(&sensor, &frame, satellite, [5.0, 0.0, 0.0]),
            "与视轴垂直（点积为 0）的目标应不可见"
        );
    }

    #[test]
    fn nadir_pointing_frame_marks_subpoint_visible() {
        // 生产指向：nadir 模式经 frame_at 生成视轴，卫星位于 7000 km 高度处。
        let sensor = make_sensor("conical", 30.0, 30.0, 30.0, 3000.0);
        let satellite = [0.0, 0.0, 7000.0];
        let frame = frame_at(&sensor, satellite, 0.0, 0.0, None, None)
            .expect("构造星下点指向基");

        assert!(
            sees(&sensor, &frame, satellite, [0.0, 0.0, 6378.1366]),
            "星下点应落在 30° 半角内且距离 621.86 km < 3000 km"
        );
        assert!(
            !sees(&sensor, &frame, satellite, [700.0, 0.0, 6300.0]),
            "与星下点夹角约 45° 应超出 30° 半角"
        );
    }
}
