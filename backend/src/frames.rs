//! 地球参考系转换：SGP4 的 TEME 路径与 J2000 路径在此显式分道。
//!
//! - SGP4 路径：`TEME` →（GMST82，基于 UT1）→ `PEF`/`ITRF` 类地固系；
//!   速度按 `v_pef = R3(gmst)·v_teme - ω×r_pef` 扣除地球自转。
//! - 数值/开普勒路径：在 `J2000` 惯性系积分或解析传播，再交由 Geocalc
//!   的 `J2000 → IAU_EARTH` 公开能力转换到地固系。
//!
//! TEME → PEF 采用 Vallado《Fundamentals of Astrodynamics and Applications》
//! 的 GMST82 表达式，未调用 Geocalc 内部的私有 `teme` 模块，也未使用
//! `pxform("TEME", …)`。TEME → J2000 的岁差/章动实现按 IAU-76 / IAU-80
//! 公式独立移植，章动系数为公开的 IAU 1980 序列（与 `stkcraft-geocalc`
//! 的 MIT 源码一致），仅用于 J2000 路径的初值换算，不替代时间主路径。

/// J2000 惯性系名称。
#[allow(dead_code)]
pub const FRAME_J2000: &str = "J2000";
/// SGP4 输出所用地球固连系名称。
pub const FRAME_SGP4_EARTH: &str = "ITRF/PEF（TEME→GMST82 + 可选极移，基于 UT1）";
/// 初步数值传播器输出所用地球固连系名称。
pub const FRAME_NUMERICAL_EARTH: &str = "IAU_EARTH（J2000 积分）";
/// 同时包含 SGP4 与数值卫星时的混合参考系说明。
pub const FRAME_MIXED_EARTH: &str = "混合：SGP4=PEF，初步数值=IAU_EARTH";

/// 地球自转角速度（rad/s），Vallado 取值。
pub const EARTH_ROTATION_RAD_S: f64 = 7.292_115_146_706_98e-5;

/// 3×3 旋转矩阵。
pub type Mat3 = [[f64; 3]; 3];

/// GMST82：由 UT1 儒略日计算格林尼治平恒星时（弧度，0..2π）。
///
/// 采用 Vallado 的 IAU-1982 表达式，输入必须是 `JD_UT1`。
pub fn gmst82_radians(jd_ut1: f64) -> f64 {
    let t = (jd_ut1 - 2_451_545.0) / 36_525.0;
    let seconds = 67_310.548_41
        + (876_600.0 * 3600.0 + 8_640_184.812_866) * t
        + 0.093_104 * t * t
        - 6.2e-6 * t * t * t;
    let day_seconds = 86_400.0;
    let wrapped = seconds.rem_euclid(day_seconds);
    wrapped * std::f64::consts::TAU / day_seconds
}

/// TEME → PEF：绕 Z 轴旋转 GMST，并对速度扣除地球自转。
///
/// 输入 `position_teme`、`velocity_teme` 单位为 km、km/s。返回值中的速度
/// 已扣除地球自转牵连速度。`polar_motion_rad` 给出当前历元的 `(xp, yp)`
/// （弧度）时，再施加极移旋转到 ITRF 方向；为 `None` 时停留在 PEF。
pub fn teme_to_pef(
    position_teme: [f64; 3],
    velocity_teme: [f64; 3],
    gmst_rad: f64,
    polar_motion_rad: Option<(f64, f64)>,
) -> ([f64; 3], [f64; 3]) {
    let (sin, cos) = gmst_rad.sin_cos();
    let position = [
        cos * position_teme[0] + sin * position_teme[1],
        -sin * position_teme[0] + cos * position_teme[1],
        position_teme[2],
    ];
    let rotated_velocity = [
        cos * velocity_teme[0] + sin * velocity_teme[1],
        -sin * velocity_teme[0] + cos * velocity_teme[1],
        velocity_teme[2],
    ];
    // v_pef = R·v_teme - ω×r_pef，ω=(0,0,ωe)，ω×r=(-ω·y, ω·x, 0)。
    let velocity = [
        rotated_velocity[0] + EARTH_ROTATION_RAD_S * position[1],
        rotated_velocity[1] - EARTH_ROTATION_RAD_S * position[0],
        rotated_velocity[2],
    ];
    match polar_motion_rad {
        Some((xp, yp)) => {
            let matrix = polar_motion_matrix(xp, yp);
            (
                mat_vec(&matrix, &position),
                mat_vec(&matrix, &velocity),
            )
        }
        None => (position, velocity),
    }
}

/// 极移矩阵：PEF → ITRF，角度单位为弧度。
///
/// 采用 SOFA `pom00` 的小角度形式 `W = R2(-xp)·R1(-yp)`（`s'≈0`）：
/// `[[1, 0, xp], [0, 1, -yp], [-xp, yp, 1]]`。极移的时间导数对位置/速度的
/// 影响远小于米级，按常量矩阵旋转处理。
pub fn polar_motion_matrix(xp_rad: f64, yp_rad: f64) -> Mat3 {
    [
        [1.0, 0.0, xp_rad],
        [0.0, 1.0, -yp_rad],
        [-xp_rad, yp_rad, 1.0],
    ]
}

/// 旋转矩阵作用于向量。
pub fn mat_vec(matrix: &Mat3, vector: &[f64; 3]) -> [f64; 3] {
    [
        matrix[0][0] * vector[0] + matrix[0][1] * vector[1] + matrix[0][2] * vector[2],
        matrix[1][0] * vector[0] + matrix[1][1] * vector[1] + matrix[1][2] * vector[2],
        matrix[2][0] * vector[0] + matrix[2][1] * vector[1] + matrix[2][2] * vector[2],
    ]
}

/// 转置（正交矩阵的逆）。
pub fn transpose(matrix: &Mat3) -> Mat3 {
    [
        [matrix[0][0], matrix[1][0], matrix[2][0]],
        [matrix[0][1], matrix[1][1], matrix[2][1]],
        [matrix[0][2], matrix[1][2], matrix[2][2]],
    ]
}

/// 矩阵乘法。
#[allow(dead_code)]
pub fn mat_mul(a: &Mat3, b: &Mat3) -> Mat3 {
    let mut out = [[0.0; 3]; 3];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, value) in row.iter_mut().enumerate() {
            *value = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    out
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize(vector: [f64; 3]) -> [f64; 3] {
    let norm = (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt();
    if norm == 0.0 {
        return vector;
    }
    [vector[0] / norm, vector[1] / norm, vector[2] / norm]
}

fn column(matrix: &Mat3, index: usize) -> [f64; 3] {
    [
        matrix[0][index],
        matrix[1][index],
        matrix[2][index],
    ]
}

/// SPICE `[A]_1`。
fn rot1(angle: f64) -> Mat3 {
    let (sin, cos) = angle.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, cos, sin], [0.0, -sin, cos]]
}

/// SPICE `[A]_2`。
fn rot2(angle: f64) -> Mat3 {
    let (sin, cos) = angle.sin_cos();
    [[cos, 0.0, -sin], [0.0, 1.0, 0.0], [sin, 0.0, cos]]
}

/// SPICE `[A]_3`。
fn rot3(angle: f64) -> Mat3 {
    let (sin, cos) = angle.sin_cos();
    [[cos, sin, 0.0], [-sin, cos, 0.0], [0.0, 0.0, 1.0]]
}

/// 左乘轴角旋转：`out = R_axis(angle) · matrix`。
fn rotate_matrix(matrix: Mat3, angle: f64, axis: usize) -> Mat3 {
    let (sin, cos) = angle.sin_cos();
    let i2 = (axis + 1) % 3;
    let i3 = (axis + 2) % 3;
    let mut out = matrix;
    for column_index in 0..3 {
        out[i2][column_index] = cos * matrix[i2][column_index] + sin * matrix[i3][column_index];
        out[i3][column_index] = -sin * matrix[i2][column_index] + cos * matrix[i3][column_index];
    }
    out
}

/// 欧拉序列的旋转部分：`R_a(e0)·R_b(e1)·R_c(e2)`。
fn euler_rotation(e: [f64; 3], axes: [usize; 3]) -> Mat3 {
    let [a, b, c] = axes;
    let first = match c {
        0 => rot1(e[2]),
        1 => rot2(e[2]),
        _ => rot3(e[2]),
    };
    let second = rotate_matrix(first, e[1], b);
    rotate_matrix(second, e[0], a)
}

/// IAU-76 岁差矩阵（J2000 → 平赤道/平春分点 of date）。
fn precession_rotation(et: f64) -> Mat3 {
    let century = 31_557_600.0 * 100.0;
    let t = et / century;
    let scale = (std::f64::consts::PI / 180.0) / 3600.0;
    let zeta = t * (t * (t * 0.017_998 + 0.301_88) + 2_306.218_1) * scale;
    let z = t * (t * (t * 0.018_203 + 1.094_68) + 2_306.218_1) * scale;
    let theta = t * (t * (t * -0.041_833 - 0.426_65) + 2_004.310_9) * scale;
    euler_rotation([-z, theta, -zeta], [2, 1, 2])
}

/// IAU-80 章动矩阵（平赤道/平春分点 → 真赤道/真春分点）。
fn nutation_rotation(et: f64) -> Mat3 {
    let d = nutation_arguments(et);
    let t = et / 31_557_600.0 / 100.0;
    let rad = std::f64::consts::PI / 180.0;
    let mean = rad / 3600.0 * (t * (t * (t * 0.001_813 - 5.9e-4) - 46.815) + 84_381.448);
    euler_rotation([-mean - d[1], -d[0], mean], [0, 2, 0])
}

/// IAU-80 章动的黄经/交角修正 `[Δψ, Δε]`（弧度）。
fn nutation_arguments(et: f64) -> [f64; 2] {
    let radians = 180.0 / std::f64::consts::PI;
    let factor = (radians * 3600.0) * 1e4;
    // 五个基本参数：月球平近点角、太阳平近点角、月球平黄经、月球升交点黄经、
    // 月球平距角；系数为 IAU-80 标准多项式。
    let coefficients = [
        [134.962_981_388_888_86, 13.064_992_947_243_136, 6.519_287_257_213_94e-4, 3.648_436_563_133_25e-7],
        [357.527_723_333_333_31, 0.985_600_283_093_771_5, -1.201_414_483_363_923e-5, -6.840_818_555_874_85e-8],
        [93.271_910_277_777_78, 13.229_350_240_603_848, -2.760_338_267_929_902e-4, 6.270_750_342_885_277e-8],
        [297.850_363_055_555_6, 12.190_749_116_495_549, -1.434_826_205_348_491_2e-4, 1.083_129_604_680_184_5e-7],
        [125.044_522_222_222_23, -0.052_953_764_841_432_813, 1.552_260_827_292_555_8e-4, 4.560_545_703_916_566e-8],
    ];
    let dj = et / 86_400.0;
    let dd = dj / 1e4;
    let dd2 = dd * dd;
    let t = dj / 365_250.0;
    let mut angles = [0.0; 5];
    for (index, c) in coefficients.iter().enumerate() {
        angles[index] =
            (c[0] + dj * c[1] + (c[2] + dd * c[3]) * dd2).rem_euclid(360.0) / radians;
    }

    let mut result = [0.0; 2];
    for term in NUTATION_TABLE {
        let mut argument = 0.0;
        for (index, multiplier) in term[..5].iter().enumerate() {
            if *multiplier != 0 {
                argument += f64::from(*multiplier) * angles[index];
            }
        }
        let mut longitude = f64::from(term[5]);
        if term[6] != 0 {
            longitude += f64::from(term[6]) * t;
        }
        let mut obliquity = f64::from(term[7]);
        if term[8] != 0 {
            obliquity += f64::from(term[8]) * t;
        }
        result[0] += longitude * argument.sin() / factor;
        result[1] += obliquity * argument.cos() / factor;
    }
    result
}

/// TEME → J2000 旋转（仅旋转，未含帧旋转率）。
///
/// 用于把 SGP4 的 TEME 初值换算到 J2000，供初步数值传播器在 J2000 中积分。
/// 岁差/章动率对速度的影响在 1e-12 rad/s 量级，本阶段忽略并在文档中说明。
pub fn teme_to_j2000_rotation(et: f64) -> Mat3 {
    let precession = transpose(&precession_rotation(et));
    let nutation = transpose(&nutation_rotation(et));
    let x = column(&precession, 0);
    let z_in = column(&nutation, 2);
    let z = mat_vec(&precession, &z_in);
    let col3 = normalize(z);
    let col2 = normalize(cross(z, x));
    let col1 = normalize(cross(col2, z));
    let columns = [col1, col2, col3];
    std::array::from_fn(|i| std::array::from_fn(|j| columns[j][i]))
}

/// IAU-80 章动序列表（公开 IAU 1980 系数，与 `stkcraft-geocalc` MIT 源码一致）。
#[allow(clippy::excessive_precision)]
const NUTATION_TABLE: [[i32; 9]; 106] = [
    [0, 0, 0, 0, 1, -171996, -1742, 92025, 89],
    [0, 0, 0, 0, 2, 2062, 2, -895, 5],
    [-2, 0, 2, 0, 1, 46, 0, -24, 0],
    [2, 0, -2, 0, 0, 11, 0, 0, 0],
    [-2, 0, 2, 0, 2, -3, 0, 1, 0],
    [1, -1, 0, -1, 0, -3, 0, 0, 0],
    [0, -2, 2, -2, 1, -2, 0, 1, 0],
    [2, 0, -2, 0, 1, 1, 0, 0, 0],
    [0, 0, 2, -2, 2, -13187, -16, 5736, -31],
    [0, 1, 0, 0, 0, 1426, -34, 54, -1],
    [0, 1, 2, -2, 2, -517, 12, 224, -6],
    [0, -1, 2, -2, 2, 217, -5, -95, 3],
    [0, 0, 2, -2, 1, 129, 1, -70, 0],
    [2, 0, 0, -2, 0, 48, 0, 1, 0],
    [0, 0, 2, -2, 0, -22, 0, 0, 0],
    [0, 2, 0, 0, 0, 17, -1, 0, 0],
    [0, 1, 0, 0, 1, -15, 0, 9, 0],
    [0, 2, 2, -2, 2, -16, 1, 7, 0],
    [0, -1, 0, 0, 1, -12, 0, 6, 0],
    [-2, 0, 0, 2, 1, -6, 0, 3, 0],
    [0, -1, 2, -2, 1, -5, 0, 3, 0],
    [2, 0, 0, -2, 1, 4, 0, -2, 0],
    [0, 1, 2, -2, 1, 4, 0, -2, 0],
    [1, 0, 0, -1, 0, -4, 0, 0, 0],
    [2, 1, 0, -2, 0, 1, 0, 0, 0],
    [0, 0, -2, 2, 1, 1, 0, 0, 0],
    [0, 1, -2, 2, 0, -1, 0, 0, 0],
    [0, 1, 0, 0, 2, 1, 0, 0, 0],
    [-1, 0, 0, 1, 1, 1, 0, 0, 0],
    [0, 1, 2, -2, 0, -1, 0, 0, 0],
    [0, 0, 2, 0, 2, -2274, -2, 977, -5],
    [1, 0, 0, 0, 0, 712, 1, -7, 0],
    [0, 0, 2, 0, 1, -386, -4, 200, 0],
    [1, 0, 2, 0, 2, -301, 0, 129, -1],
    [1, 0, 0, -2, 0, -158, 0, -1, 0],
    [-1, 0, 2, 0, 2, 123, 0, -53, 0],
    [0, 0, 0, 2, 0, 63, 0, -2, 0],
    [1, 0, 0, 0, 1, 63, 1, -33, 0],
    [-1, 0, 0, 0, 1, -58, -1, 32, 0],
    [-1, 0, 2, 2, 2, -59, 0, 26, 0],
    [1, 0, 2, 0, 1, -51, 0, 27, 0],
    [0, 0, 2, 2, 2, -38, 0, 16, 0],
    [2, 0, 0, 0, 0, 29, 0, -1, 0],
    [1, 0, 2, -2, 2, 29, 0, -12, 0],
    [2, 0, 2, 0, 2, -31, 0, 13, 0],
    [0, 0, 2, 0, 0, 26, 0, -1, 0],
    [-1, 0, 2, 0, 1, 21, 0, -10, 0],
    [-1, 0, 0, 2, 1, 16, 0, -8, 0],
    [1, 0, 0, -2, 1, -13, 0, 7, 0],
    [-1, 0, 2, 2, 1, -10, 0, 5, 0],
    [1, 1, 0, -2, 0, -7, 0, 0, 0],
    [0, 1, 2, 0, 2, 7, 0, -3, 0],
    [0, -1, 2, 0, 2, -7, 0, 3, 0],
    [1, 0, 2, 2, 2, -8, 0, 3, 0],
    [1, 0, 0, 2, 0, 6, 0, 0, 0],
    [2, 0, 2, -2, 2, 6, 0, -3, 0],
    [0, 0, 0, 2, 1, -6, 0, 3, 0],
    [0, 0, 2, 2, 1, -7, 0, 3, 0],
    [1, 0, 2, -2, 1, 6, 0, -3, 0],
    [0, 0, 0, -2, 1, -5, 0, 3, 0],
    [1, -1, 0, 0, 0, 5, 0, 0, 0],
    [2, 0, 2, 0, 1, -5, 0, 3, 0],
    [0, 1, 0, -2, 0, -4, 0, 0, 0],
    [1, 0, -2, 0, 0, 4, 0, 0, 0],
    [0, 0, 0, 1, 0, -4, 0, 0, 0],
    [1, 1, 0, 0, 0, -3, 0, 0, 0],
    [1, 0, 2, 0, 0, 3, 0, 0, 0],
    [1, -1, 2, 0, 2, -3, 0, 1, 0],
    [-1, -1, 2, 2, 2, -3, 0, 1, 0],
    [-2, 0, 0, 0, 1, -2, 0, 1, 0],
    [3, 0, 2, 0, 2, -3, 0, 1, 0],
    [0, -1, 2, 2, 2, -3, 0, 1, 0],
    [1, 1, 2, 0, 2, 2, 0, -1, 0],
    [-1, 0, 2, -2, 1, -2, 0, 1, 0],
    [2, 0, 0, 0, 1, 2, 0, -1, 0],
    [1, 0, 0, 0, 2, -2, 0, 1, 0],
    [3, 0, 0, 0, 0, 2, 0, 0, 0],
    [0, 0, 2, 1, 2, 2, 0, -1, 0],
    [-1, 0, 0, 0, 2, 1, 0, -1, 0],
    [1, 0, 0, -4, 0, -1, 0, 0, 0],
    [-2, 0, 2, 2, 2, 1, 0, -1, 0],
    [-1, 0, 2, 4, 2, -2, 0, 1, 0],
    [2, 0, 0, -4, 0, -1, 0, 0, 0],
    [1, 1, 2, -2, 2, 1, 0, -1, 0],
    [1, 0, 2, 2, 1, -1, 0, 1, 0],
    [-2, 0, 2, 4, 2, -1, 0, 1, 0],
    [-1, 0, 4, 0, 2, 1, 0, 0, 0],
    [1, -1, 0, -2, 0, 1, 0, 0, 0],
    [2, 0, 2, -2, 1, 1, 0, -1, 0],
    [2, 0, 2, 2, 2, -1, 0, 0, 0],
    [1, 0, 0, 2, 1, -1, 0, 0, 0],
    [0, 0, 4, -2, 2, 1, 0, 0, 0],
    [3, 0, 2, -2, 2, 1, 0, 0, 0],
    [1, 0, 2, -2, 0, -1, 0, 0, 0],
    [0, 1, 2, 0, 1, 1, 0, 0, 0],
    [-1, -1, 0, 2, 1, 1, 0, 0, 0],
    [0, 0, -2, 0, 1, -1, 0, 0, 0],
    [0, 0, 2, -1, 2, -1, 0, 0, 0],
    [0, 1, 0, 2, 0, -1, 0, 0, 0],
    [1, 0, -2, -2, 0, -1, 0, 0, 0],
    [0, -1, 2, 0, 1, -1, 0, 0, 0],
    [1, 1, 0, -2, 1, -1, 0, 0, 0],
    [1, 0, -2, 2, 0, -1, 0, 0, 0],
    [2, 0, 0, 2, 0, 1, 0, 0, 0],
    [0, 0, 2, 4, 2, -1, 0, 0, 0],
    [0, 1, 0, 1, 0, 1, 0, 0, 0],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gmst_at_j2000_noon_matches_reference() {
        // 2000-01-01T12:00:00 UTC（无 EOP 时 UTC≈UT1）的 GMST 约为 280.4606°。
        let gmst = gmst82_radians(2_451_545.0);
        assert!((gmst.to_degrees() - 280.460_618_37).abs() < 1e-4);
    }

    #[test]
    fn gmst82_matches_erfa_reference() {
        // ERFA `t_erfa_c.c`：eraGmst82(2400000.5, 53736.0) = 1.754174981860675096，
        // 即 JD_UT1 = 2453736.5（BSD-3-Clause）。Vallado 与 ERFA 的常数截断
        // 差异约 1.5e-12 rad（约 3e-7″），故容差取 5e-12。
        let gmst = gmst82_radians(2_453_736.5);
        assert!(
            (gmst - 1.754_174_981_860_675).abs() < 5e-12,
            "GMST82 与 ERFA 参考不符：{gmst}"
        );
    }

    #[test]
    fn polar_motion_matrix_matches_erfa_reference() {
        // ERFA `t_erfa_c.c`：eraPom00(xp=2.55060238e-7, yp=1.860359247e-6,
        // sp=-0.1367174580728891460e-10) 的期望矩阵（BSD-3-Clause）。
        // 本项目采用 s'≈0 的小角度形式，故仅比较倾斜/对角项，省略 s' 交叉项
        // （约 1e-11 量级）。
        let xp = 2.550_602_38e-7;
        let yp = 1.860_359_247e-6;
        let expected = [
            [0.999_999_999_999_967_5, -1.367_174_580_728_847e-11, 2.550_602_379_999_972e-7],
            [1.414_624_947_957_03e-11, 0.999_999_999_998_269_5, -1.860_359_246_998_866e-6],
            [-2.550_602_379_741_215e-7, 1.860_359_247_002_414e-6, 0.999_999_999_998_237],
        ];
        let actual = polar_motion_matrix(xp, yp);
        for i in 0..3 {
            for j in 0..3 {
                let tolerance = if i == j { 1e-11 } else { 2e-11 };
                assert!(
                    (actual[i][j] - expected[i][j]).abs() < tolerance,
                    "极移矩阵与 ERFA 参考不符（[{i}][{j}]）：{} vs {}",
                    actual[i][j],
                    expected[i][j]
                );
            }
        }
    }

    #[test]
    fn teme_rotation_is_orthonormal() {
        let et = (2026.0 - 2000.0) * 31_557_600.0;
        let rotation = teme_to_j2000_rotation(et);
        let identity = mat_mul(&rotation, &transpose(&rotation));
        for (i, row) in identity.iter().enumerate() {
            for (j, value) in row.iter().enumerate() {
                let expected = if i == j { 1.0 } else { 0.0 };
                assert!((value - expected).abs() < 1e-12);
            }
        }
        // 2026 年岁差约 0.36°，加上章动，TEME 与 J2000 夹角应落在合理范围。
        let angle = rotation[0][0].clamp(-1.0, 1.0).acos().to_degrees();
        assert!((0.1..0.8).contains(&angle), "unexpected teme angle {angle}");
    }

    #[test]
    fn teme_to_pef_subtracts_earth_rotation() {
        let gmst = 1.0_f64;
        let (position, velocity) = teme_to_pef([7000.0, 0.0, 0.0], [0.0, 7.5, 0.0], gmst, None);
        let (sin, cos) = gmst.sin_cos();
        assert!((position[0] - 7000.0 * cos).abs() < 1e-9);
        assert!((position[1] + 7000.0 * sin).abs() < 1e-9);
        // 速度应比纯旋转多出 ω×r 的牵连修正。
        let expected_x = 7.5 * sin + EARTH_ROTATION_RAD_S * position[1];
        let expected_y = 7.5 * cos - EARTH_ROTATION_RAD_S * position[0];
        assert!((velocity[0] - expected_x).abs() < 1e-9);
        assert!((velocity[1] - expected_y).abs() < 1e-9);
    }

    #[test]
    fn polar_motion_tilts_pef_position() {
        let arcsec = std::f64::consts::PI / (180.0 * 3600.0);
        // xp=0.3″、yp=0.2″ 时，7000 km 处的极移位移约为 ±10 m。
        let (position, _) = teme_to_pef(
            [7000.0, 0.0, 0.0],
            [0.0; 3],
            0.0,
            Some((0.3 * arcsec, 0.2 * arcsec)),
        );
        assert!((position[0] - 7000.0).abs() < 1e-9);
        assert!((position[2] + 7000.0 * 0.3 * arcsec).abs() < 1e-12);
        // y 方向位置为零，仅 z 分量体现 xp 倾斜。
        assert!(position[1].abs() < 1e-9);

        // 零极移等价于不施加极移。
        let (plain, _) = teme_to_pef([7000.0, 0.0, 0.0], [0.0; 3], 0.0, None);
        let (zero, _) = teme_to_pef([7000.0, 0.0, 0.0], [0.0; 3], 0.0, Some((0.0, 0.0)));
        for index in 0..3 {
            assert!((plain[index] - zero[index]).abs() < 1e-12);
        }
    }
}
