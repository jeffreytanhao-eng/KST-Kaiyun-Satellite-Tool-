import { request } from './http'
import type { CoverageRegion, LinkOptions, RadarOptions } from './jobs'

export type PropagatorType = 'sgp4' | 'numerical'
export type AttitudeMode = 'nadir' | 'sun' | 'fixed'

export interface SatelliteObject {
  id: string
  name: string
  enabled: boolean
  color: string
  tle_line1: string
  tle_line2: string
  norad_id?: number | null
  propagator_type?: PropagatorType
  attitude_mode?: AttitudeMode
  attitude_roll_deg?: number
  attitude_pitch_deg?: number
  attitude_yaw_deg?: number
  mass_kg?: number
  area_m2?: number
  drag_coefficient?: number
  integrator_tolerance?: number
  enable_j2?: boolean
  enable_drag?: boolean
  link_options?: LinkOptions | null
  radar_options?: RadarOptions | null
}

export interface GroundStationObject {
  id: string
  name: string
  enabled: boolean
  color: string
  latitude_deg: number
  longitude_deg: number
  altitude_km: number
  min_elevation_deg: number
}

export type SensorShape = 'conical' | 'rectangular'
export type SensorPointingMode = 'nadir' | 'fixed' | 'target' | 'body'

export interface SensorObject {
  id: string
  name: string
  enabled: boolean
  color: string
  satellite_id: string
  shape: SensorShape
  half_angle_deg: number
  horizontal_fov_deg: number
  vertical_fov_deg: number
  pointing_mode: SensorPointingMode
  body_boresight?: [number, number, number]
  fixed_azimuth_deg: number
  fixed_off_nadir_deg: number
  target_station_id?: string | null
  max_range_km: number
}

export type ConstellationType = 'walker_delta' | 'walker_star' | 'streets'

export interface ConstellationObject {
  id: string
  name: string
  enabled: boolean
  constellation_type: ConstellationType
  altitude_km: number
  inclination_deg: number
  total_satellites: number
  planes: number
  phasing: number
  color_by_plane: boolean
  epoch_utc?: string | null
  satellite_ids: string[]
}

export type AccessParticipantKind = 'satellite' | 'ground_station' | 'sensor'

export interface AccessParticipant {
  kind: AccessParticipantKind
  id: string
}

export type AccessLighting = 'none' | 'sunlight' | 'umbra'

export interface AccessDefinition {
  id: string
  name: string
  enabled: boolean
  color: string
  from: AccessParticipant
  to: AccessParticipant
  start: string
  end: string
  step_seconds: number
  min_elevation_deg?: number | null
  azimuth_min_deg?: number | null
  azimuth_max_deg?: number | null
  occlude_earth: boolean
  min_range_km?: number | null
  max_range_km?: number | null
  lighting: AccessLighting
  last_job_id?: string | null
}

export interface ScenarioData {
  satellites: SatelliteObject[]
  ground_stations: GroundStationObject[]
  sensors: SensorObject[]
  constellations: ConstellationObject[]
  access_definitions: AccessDefinition[]
  coverage_definitions: CoverageDefinition[]
}

export type CoverageAssetKind = 'satellite' | 'sensor'

export interface CoverageAsset {
  kind: CoverageAssetKind
  id: string
}

export interface CoverageDefinition {
  id: string
  name: string
  enabled: boolean
  color: string
  region: CoverageRegion
  grid_step_deg: number
  assets: CoverageAsset[]
  start: string
  end: string
  step_seconds: number
  min_elevation_deg: number
  occlude_earth: boolean
  min_range_km?: number | null
  max_range_km?: number | null
  lighting: AccessLighting
  n_fold: number
  last_job_id?: string | null
}

export interface Scenario {
  id: string
  name: string
  description: string
  data: ScenarioData
  created_at: string
  updated_at: string
  owner_id: string | null
  permission: ScenarioPermission
  can_edit: boolean
}

export type ScenarioPermission = 'owner' | 'admin' | 'write' | 'read'

export interface ScenarioSummary {
  id: string
  name: string
  description: string
  satellites: number
  ground_stations: number
  created_at: string
  updated_at: string
  owner_id: string | null
  permission: ScenarioPermission
  can_edit: boolean
}

export interface ScenarioPayload {
  name: string
  description?: string
  data?: ScenarioData
}

export function listScenarios() {
  return request<ScenarioSummary[]>('/scenarios')
}

export function getScenario(id: string) {
  return request<Scenario>(`/scenarios/${id}`)
}

export function createScenario(payload: ScenarioPayload) {
  return request<Scenario>('/scenarios', {
    method: 'POST',
    body: JSON.stringify(payload)
  })
}

export function updateScenario(id: string, payload: ScenarioPayload) {
  return request<Scenario>(`/scenarios/${id}`, {
    method: 'PUT',
    body: JSON.stringify(payload)
  })
}

export function deleteScenario(id: string) {
  return request<null>(`/scenarios/${id}`, { method: 'DELETE' })
}

export function importScenario(payload: ScenarioPayload) {
  return request<Scenario>('/scenarios/import', {
    method: 'POST',
    body: JSON.stringify(payload)
  })
}

export function emptyScenarioData(): ScenarioData {
  return {
    satellites: [],
    ground_stations: [],
    sensors: [],
    constellations: [],
    access_definitions: [],
    coverage_definitions: []
  }
}

export interface SpaceTrackTle {
  norad_id: number
  name: string
  tle_line1: string
  tle_line2: string
  epoch: string | null
}

export interface SpaceTrackResponse {
  count: number
  items: SpaceTrackTle[]
}

/** 从 Space-Track 拉取最新 TLE（后端使用配置的账号登录）。 */
export function fetchSpaceTrackTle(noradIds: number[]) {
  return request<SpaceTrackResponse>('/spacetrack/tle', {
    method: 'POST',
    body: JSON.stringify({ norad_ids: noradIds })
  })
}
