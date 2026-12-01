import { request } from './http'

export interface OrbitElements {
  semi_major_axis_km: number
  eccentricity: number
  inclination_deg: number
  raan_deg: number
  arg_perigee_deg: number
  true_anomaly_deg: number
}

export interface StateVector {
  position_km: [number, number, number]
  velocity_km_s: [number, number, number]
}

export interface StateResult {
  epoch: string
  et_seconds: number
  /** J2000 惯性系状态。 */
  j2000: StateVector
  /** IAU_EARTH 地固系状态（含帧旋转率）。 */
  earth_fixed: StateVector
  reference_frames: {
    inertial: string
    earth_fixed: string
  }
  longitude_deg: number
  latitude_deg: number
  altitude_km: number
  orbit_track: [number, number, number][]
}

export function computeState(payload: {
  epoch: string
  orbit: OrbitElements
  samples?: number
}) {
  return request<StateResult>('/compute/state', {
    method: 'POST',
    body: JSON.stringify(payload)
  })
}
