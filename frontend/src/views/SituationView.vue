<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  Aim,
  Delete,
  Download,
  Edit,
  Plus,
  Refresh,
  Upload,
  VideoPause,
  VideoPlay
} from '@element-plus/icons-vue'

import AiPanel from '@/components/AiPanel.vue'
import CollabPanel from '@/components/CollabPanel.vue'
import ConstellationPanel from '@/components/ConstellationPanel.vue'
import EnvironmentPanel from '@/components/EnvironmentPanel.vue'
import OrgPanel from '@/components/OrgPanel.vue'
import TaskPanel from '@/components/TaskPanel.vue'
import LangSwitch from '@/components/LangSwitch.vue'
import LinkPanel from '@/components/LinkPanel.vue'
import ObjectTree from '@/components/ObjectTree.vue'
import PropagationPanel from '@/components/PropagationPanel.vue'
import RadarPanel from '@/components/RadarPanel.vue'
import ReportPanel from '@/components/ReportPanel.vue'
import logoUrl from '@/assets/openspace-logo.png'
import { useCesiumViewer } from '@/composables/useCesiumViewer'
import { useAuthStore } from '@/stores/auth'
import { useScenarioStore } from '@/stores/scenario'
import { useI18n } from '@/i18n'
import {
  fetchSpaceTrackTle,
  type AccessDefinition,
  type AccessLighting,
  type AccessParticipant,
  type AccessParticipantKind,
  type AttitudeMode,
  type CoverageAsset,
  type CoverageAssetKind,
  type CoverageDefinition,
  type GroundStationObject,
  type PropagatorType,
  type SatelliteObject,
  type ScenarioData,
  type SensorObject,
  type SensorPointingMode,
  type SensorShape,
  type SpaceTrackTle
} from '@/api/scenarios'
import {
  downloadJobCsv,
  type AccessReport,
  type CoveragePoint,
  type CoverageRegion,
  type CoverageReport,
  type LinkBudgetReport,
  type RadarReport
} from '@/api/jobs'
import { formatBeijingDateTime } from '@/utils/time'

type ObjectType = 'satellite' | 'station' | 'sensor' | 'access' | 'coverage'
interface Selection {
  type: ObjectType
  id: string
}

const auth = useAuthStore()
const store = useScenarioStore()
const { t } = useI18n()

const viewerHost = ref<HTMLDivElement | null>(null)
const cesium = useCesiumViewer(viewerHost)

const scenario = computed(() => store.current)
const playback = computed(() => store.propagation)
const accessReport = computed(() => store.accessReport)
const accessJob = computed(() => store.accessJob)

const selection = ref<Selection | null>(null)
const activeTab = ref<
  | 'props'
  | 'access'
  | 'coverage'
  | 'propagation'
  | 'link'
  | 'constellation'
  | 'radar'
  | 'report'
  | 'environment'
  | 'ai'
  | 'tasks'
  | 'collab'
  | 'org'
>('props')
const importInput = ref<HTMLInputElement | null>(null)

const scenarioId = computed({
  get: () => store.current?.id ?? '',
  set: (value: string) => {
    if (value && value !== store.current?.id) {
      void selectScenario(value)
    }
  }
})

async function selectScenario(id: string) {
  try {
    await store.select(id)
  } catch (error) {
    ElMessage.error(errorText(error))
  }
}

/** 场景下拉选项：同名场景追加短 id 后缀，避免出现无法区分的重复项。 */
const scenarioOptions = computed(() => {
  const counts = new Map<string, number>()
  for (const item of store.scenarios) {
    counts.set(item.name, (counts.get(item.name) ?? 0) + 1)
  }
  return store.scenarios.map((item) => ({
    id: item.id,
    label:
      (counts.get(item.name) ?? 0) > 1 ? `${item.name} · ${item.id.slice(0, 6)}` : item.name
  }))
})

/* ------------------------------ 场景管理 ------------------------------ */

const scenarioDialog = reactive({
  visible: false,
  mode: 'create' as 'create' | 'edit',
  name: '',
  description: ''
})

function openScenarioDialog(mode: 'create' | 'edit') {
  if (mode === 'edit' && !scenario.value) return
  scenarioDialog.mode = mode
  scenarioDialog.name = mode === 'edit' ? scenario.value?.name ?? '' : ''
  scenarioDialog.description = mode === 'edit' ? scenario.value?.description ?? '' : ''
  scenarioDialog.visible = true
}

async function submitScenarioDialog() {
  const name = scenarioDialog.name.trim()
  if (!name) {
    ElMessage.warning(t('scenarioNameRequired'))
    return
  }
  try {
    if (scenarioDialog.mode === 'create') {
      await store.create(name, scenarioDialog.description.trim())
      ElMessage.success(t('scenarioSaved'))
    } else {
      await store.save({ name, description: scenarioDialog.description.trim() })
      ElMessage.success(t('scenarioSaved'))
    }
    scenarioDialog.visible = false
  } catch (error) {
    ElMessage.error(`${t('scenarioSaved')}: ${errorText(error)}`)
  }
}

async function onDemoScenario() {
  try {
    await store.createDemo()
  } catch (error) {
    ElMessage.error(errorText(error))
  }
}

async function onDeleteScenario() {
  if (!scenario.value) return
  try {
    await ElMessageBox.confirm(t('confirmDeleteScenario'), t('deleteScenario'), {
      type: 'warning'
    })
  } catch {
    return
  }
  try {
    await store.remove(scenario.value.id)
    ElMessage.success(t('scenarioDeleted'))
  } catch (error) {
    ElMessage.error(errorText(error))
  }
}

function triggerImport() {
  importInput.value?.click()
}

async function onImportChange(event: Event) {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  if (!file) return
  try {
    const text = await file.text()
    await store.importFromJson(JSON.parse(text))
    ElMessage.success(t('scenarioSaved'))
  } catch (error) {
    ElMessage.error(`${t('importFailed')}: ${errorText(error)}`)
  } finally {
    input.value = ''
  }
}

function exportScenario() {
  const current = scenario.value
  if (!current) return
  try {
    const payload = {
      name: current.name,
      description: current.description,
      data: current.data
    }
    const blob = new Blob([JSON.stringify(payload, null, 2)], {
      type: 'application/json'
    })
    const url = URL.createObjectURL(blob)
    const anchor = document.createElement('a')
    anchor.href = url
    anchor.download = `${current.name || 'scenario'}.json`
    anchor.click()
    URL.revokeObjectURL(url)
  } catch (error) {
    ElMessage.error(`${t('exportFailed')}: ${errorText(error)}`)
  }
}

/* ------------------------------ 对象操作 ------------------------------ */

const selectedSatellite = computed<SatelliteObject | null>(() => {
  if (selection.value?.type !== 'satellite') return null
  return (
    scenario.value?.data.satellites.find((item) => item.id === selection.value?.id) ??
    null
  )
})

const selectedStation = computed<GroundStationObject | null>(() => {
  if (selection.value?.type !== 'station') return null
  return (
    scenario.value?.data.ground_stations.find(
      (item) => item.id === selection.value?.id
    ) ?? null
  )
})

const selectedSensor = computed<SensorObject | null>(() => {
  if (selection.value?.type !== 'sensor') return null
  return (
    scenario.value?.data.sensors.find((item) => item.id === selection.value?.id) ?? null
  )
})

const selectionTypeLabel = computed(() => {
  switch (selection.value?.type) {
    case 'satellite':
      return t('satellites')
    case 'station':
      return t('groundStations')
    case 'sensor':
      return t('sensors')
    default:
      return ''
  }
})

const objectForm = reactive({
  name: '',
  color: '#4fc3f7',
  enabled: true,
  line1: '',
  line2: '',
  propagatorType: 'sgp4' as PropagatorType,
  attitudeMode: 'nadir' as AttitudeMode,
  attitudeRoll: 0,
  attitudePitch: 0,
  attitudeYaw: 0,
  massKg: 500,
  areaM2: 2,
  dragCoefficient: 2.2,
  integratorTolerance: 1e-9,
  enableJ2: true,
  enableDrag: true,
  latitude: 0,
  longitude: 0,
  altitude: 0,
  minElevation: 5,
  satelliteId: '',
  shape: 'conical' as SensorShape,
  halfAngle: 30,
  hfov: 20,
  vfov: 20,
  pointingMode: 'nadir' as SensorPointingMode,
  bodyBoresightX: 0,
  bodyBoresightY: 0,
  bodyBoresightZ: 1,
  fixedAzimuth: 0,
  offNadir: 0,
  targetStationId: '',
  maxRange: 3000
})

function syncObjectForm() {
  const satellite = selectedSatellite.value
  if (satellite) {
    objectForm.name = satellite.name
    objectForm.color = satellite.color || '#4fc3f7'
    objectForm.enabled = satellite.enabled
    objectForm.line1 = satellite.tle_line1
    objectForm.line2 = satellite.tle_line2
    objectForm.propagatorType = satellite.propagator_type ?? 'sgp4'
    objectForm.attitudeMode = satellite.attitude_mode ?? 'nadir'
    objectForm.attitudeRoll = satellite.attitude_roll_deg ?? 0
    objectForm.attitudePitch = satellite.attitude_pitch_deg ?? 0
    objectForm.attitudeYaw = satellite.attitude_yaw_deg ?? 0
    objectForm.massKg = satellite.mass_kg ?? 500
    objectForm.areaM2 = satellite.area_m2 ?? 2
    objectForm.dragCoefficient = satellite.drag_coefficient ?? 2.2
    objectForm.integratorTolerance = satellite.integrator_tolerance ?? 1e-9
    objectForm.enableJ2 = satellite.enable_j2 ?? true
    objectForm.enableDrag = satellite.enable_drag ?? true
    return
  }
  const station = selectedStation.value
  if (station) {
    objectForm.name = station.name
    objectForm.color = station.color || '#ffd54f'
    objectForm.enabled = station.enabled
    objectForm.latitude = station.latitude_deg
    objectForm.longitude = station.longitude_deg
    objectForm.altitude = station.altitude_km
    objectForm.minElevation = station.min_elevation_deg
    return
  }
  const sensor = selectedSensor.value
  if (sensor) {
    objectForm.name = sensor.name
    objectForm.color = sensor.color || '#b39ddb'
    objectForm.enabled = sensor.enabled
    objectForm.satelliteId = sensor.satellite_id
    objectForm.shape = sensor.shape
    objectForm.halfAngle = sensor.half_angle_deg
    objectForm.hfov = sensor.horizontal_fov_deg
    objectForm.vfov = sensor.vertical_fov_deg
    objectForm.pointingMode = sensor.pointing_mode
    const boresight = sensor.body_boresight ?? [0, 0, 1]
    objectForm.bodyBoresightX = boresight[0]
    objectForm.bodyBoresightY = boresight[1]
    objectForm.bodyBoresightZ = boresight[2]
    objectForm.fixedAzimuth = sensor.fixed_azimuth_deg
    objectForm.offNadir = sensor.fixed_off_nadir_deg
    objectForm.targetStationId = sensor.target_station_id ?? ''
    objectForm.maxRange = sensor.max_range_km
  }
}

watch([() => store.current, selection], syncObjectForm)

const selectedNorad = computed(() => selectedSatellite.value?.norad_id ?? '—')

function onSelectObject(payload: Selection) {
  selection.value = payload
  if (payload.type === 'access') {
    store.clearCoverageReport()
    loadAccessDefinition(payload.id)
    activeTab.value = 'access'
    return
  }
  if (payload.type === 'coverage') {
    store.clearAccessReport()
    loadCoverageDefinition(payload.id)
    activeTab.value = 'coverage'
    return
  }
  // 切到普通对象时，两组分析结果都按空态处理，避免残留上一对象的表 / 三维高亮。
  store.clearCoverageReport()
  activeTab.value = 'props'
}

function cloneData(): ScenarioData | null {
  if (!scenario.value) return null
  return JSON.parse(JSON.stringify(scenario.value.data)) as ScenarioData
}

async function onSaveObject() {
  const current = scenario.value
  if (!current || !selection.value) return
  const data = cloneData()
  if (!data) return

  if (selection.value.type === 'satellite') {
    const satellite = data.satellites.find((item) => item.id === selection.value?.id)
    if (!satellite) return
    satellite.name = objectForm.name.trim() || satellite.name
    satellite.color = objectForm.color
    satellite.enabled = objectForm.enabled
    satellite.tle_line1 = objectForm.line1.trim()
    satellite.tle_line2 = objectForm.line2.trim()
    satellite.propagator_type = objectForm.propagatorType
    satellite.attitude_mode = objectForm.attitudeMode
    satellite.attitude_roll_deg = objectForm.attitudeRoll
    satellite.attitude_pitch_deg = objectForm.attitudePitch
    satellite.attitude_yaw_deg = objectForm.attitudeYaw
    satellite.mass_kg = objectForm.massKg
    satellite.area_m2 = objectForm.areaM2
    satellite.drag_coefficient = objectForm.dragCoefficient
    satellite.integrator_tolerance = objectForm.integratorTolerance
    satellite.enable_j2 = objectForm.enableJ2
    satellite.enable_drag = objectForm.enableDrag
  } else if (selection.value.type === 'station') {
    const station = data.ground_stations.find((item) => item.id === selection.value?.id)
    if (!station) return
    station.name = objectForm.name.trim() || station.name
    station.color = objectForm.color
    station.enabled = objectForm.enabled
    station.latitude_deg = objectForm.latitude
    station.longitude_deg = objectForm.longitude
    station.altitude_km = objectForm.altitude
    station.min_elevation_deg = objectForm.minElevation
  } else {
    const sensor = data.sensors.find((item) => item.id === selection.value?.id)
    if (!sensor) return
    if (!objectForm.satelliteId) {
      ElMessage.warning(t('sensorNoSatellite'))
      return
    }
    if (objectForm.pointingMode === 'target' && !objectForm.targetStationId) {
      ElMessage.warning(t('sensorTargetRequired'))
      return
    }
    sensor.name = objectForm.name.trim() || sensor.name
    sensor.color = objectForm.color
    sensor.enabled = objectForm.enabled
    sensor.satellite_id = objectForm.satelliteId
    sensor.shape = objectForm.shape
    sensor.half_angle_deg = objectForm.halfAngle
    sensor.horizontal_fov_deg = objectForm.hfov
    sensor.vertical_fov_deg = objectForm.vfov
    sensor.pointing_mode = objectForm.pointingMode
    sensor.body_boresight = [
      objectForm.bodyBoresightX,
      objectForm.bodyBoresightY,
      objectForm.bodyBoresightZ
    ]
    sensor.fixed_azimuth_deg = objectForm.fixedAzimuth
    sensor.fixed_off_nadir_deg = objectForm.offNadir
    sensor.target_station_id =
      objectForm.pointingMode === 'target' ? objectForm.targetStationId || null : null
    sensor.max_range_km = objectForm.maxRange
  }

  try {
    await store.saveData(data)
    ElMessage.success(t('objectSaved'))
  } catch (error) {
    ElMessage.error(errorText(error))
  }
}

async function onToggleObject(payload: Selection & { enabled: boolean }) {
  if (payload.type === 'access') {
    await onToggleAccessDefinition(payload.id, payload.enabled)
    return
  }
  if (payload.type === 'coverage') {
    await onToggleCoverageDefinition(payload.id, payload.enabled)
    return
  }
  const data = scenario.value?.data
  if (!data) return
  const target =
    payload.type === 'satellite'
      ? data.satellites.find((item) => item.id === payload.id)
      : payload.type === 'station'
        ? data.ground_stations.find((item) => item.id === payload.id)
        : data.sensors.find((item) => item.id === payload.id)
  if (!target) return

  // 先本地生效，开关立即响应；只同步该对象的可见性，不重建整个场景。
  const previous = target.enabled
  target.enabled = payload.enabled
  cesium.applyEnabledStates(data)
  const snapshot = cloneData()
  if (!snapshot) {
    target.enabled = previous
    cesium.applyEnabledStates(data)
    return
  }

  try {
    await store.saveData(snapshot, { resetResults: false })
  } catch (error) {
    target.enabled = previous
    cesium.applyEnabledStates(data)
    ElMessage.error(errorText(error))
  }
}

async function onDeleteObject(payload: Selection) {
  if (payload.type === 'access') {
    await onDeleteAccessDefinition(payload.id)
    return
  }
  if (payload.type === 'coverage') {
    await onDeleteCoverageDefinition(payload.id)
    return
  }
  try {
    await ElMessageBox.confirm(t('confirmDeleteObject'), t('delete'), {
      type: 'warning'
    })
  } catch {
    return
  }
  const data = cloneData()
  if (!data) return
  // 记录被连带删除的对象，避免 Access 定义指向不存在的参与者。
  const removed = new Set<string>([payload.id])
  if (payload.type === 'satellite') {
    for (const sensor of data.sensors) {
      if (sensor.satellite_id === payload.id) removed.add(sensor.id)
    }
    data.satellites = data.satellites.filter((item) => item.id !== payload.id)
    data.sensors = data.sensors.filter((item) => item.satellite_id !== payload.id)
  } else if (payload.type === 'station') {
    data.ground_stations = data.ground_stations.filter((item) => item.id !== payload.id)
    for (const sensor of data.sensors) {
      if (sensor.target_station_id === payload.id) {
        sensor.target_station_id = null
        if (sensor.pointing_mode === 'target') sensor.pointing_mode = 'nadir'
      }
    }
  } else {
    data.sensors = data.sensors.filter((item) => item.id !== payload.id)
  }
  data.access_definitions = (data.access_definitions ?? []).filter(
    (definition) =>
      !removed.has(definition.from.id) && !removed.has(definition.to.id)
  )
  data.coverage_definitions = (data.coverage_definitions ?? []).filter(
    (definition) => !definition.assets.some((asset) => removed.has(asset.id))
  )
  if (selection.value?.type === payload.type && selection.value.id === payload.id) {
    selection.value = null
  }
  try {
    await store.saveData(data)
    ElMessage.success(t('objectDeleted'))
  } catch (error) {
    ElMessage.error(errorText(error))
  }
}

const objectDialog = reactive({
  visible: false,
  type: 'satellite' as ObjectType,
  name: '',
  color: '#4fc3f7',
  line1: '',
  line2: '',
  latitude: 39.9,
  longitude: 116.4,
  altitude: 0,
  minElevation: 5,
  satelliteId: '',
  shape: 'conical' as SensorShape,
  halfAngle: 30,
  hfov: 20,
  vfov: 20,
  pointingMode: 'nadir' as SensorPointingMode,
  bodyBoresightX: 0,
  bodyBoresightY: 0,
  bodyBoresightZ: 1,
  fixedAzimuth: 0,
  offNadir: 0,
  targetStationId: '',
  maxRange: 3000
})

const addDialogTitle = computed(() => {
  if (objectDialog.type === 'satellite') return t('addSatelliteTitle')
  if (objectDialog.type === 'station') return t('addStationTitle')
  return t('addSensorTitle')
})

function openAddObject(type: ObjectType) {
  if (type === 'access') {
    newAccessDefinition()
    return
  }
  if (type === 'coverage') {
    newCoverageDefinition()
    return
  }
  if (type === 'sensor' && (scenario.value?.data.satellites.length ?? 0) === 0) {
    ElMessage.warning(t('sensorNoSatellite'))
    return
  }
  objectDialog.type = type
  objectDialog.name = ''
  objectDialog.color =
    type === 'satellite' ? '#4fc3f7' : type === 'station' ? '#ffd54f' : '#b39ddb'
  objectDialog.line1 = ''
  objectDialog.line2 = ''
  objectDialog.latitude = 39.9
  objectDialog.longitude = 116.4
  objectDialog.altitude = 0
  objectDialog.minElevation = 5
  objectDialog.satelliteId = scenario.value?.data.satellites[0]?.id ?? ''
  objectDialog.shape = 'conical'
  objectDialog.halfAngle = 30
  objectDialog.hfov = 20
  objectDialog.vfov = 20
  objectDialog.pointingMode = 'nadir'
  objectDialog.bodyBoresightX = 0
  objectDialog.bodyBoresightY = 0
  objectDialog.bodyBoresightZ = 1
  objectDialog.fixedAzimuth = 0
  objectDialog.offNadir = 0
  objectDialog.targetStationId = ''
  objectDialog.maxRange = 3000
  objectDialog.visible = true
}

async function submitAddObject() {
  const data = cloneData()
  if (!data) return
  const name = objectDialog.name.trim()
  if (!name) {
    ElMessage.warning(t('scenarioNameRequired'))
    return
  }

  if (objectDialog.type === 'satellite') {
    if (!objectDialog.line1.trim() || !objectDialog.line2.trim()) {
      ElMessage.warning(t('importFailed'))
      return
    }
    data.satellites.push({
      id: crypto.randomUUID(),
      name,
      enabled: true,
      color: objectDialog.color,
      tle_line1: objectDialog.line1.trim(),
      tle_line2: objectDialog.line2.trim()
    })
  } else if (objectDialog.type === 'station') {
    data.ground_stations.push({
      id: crypto.randomUUID(),
      name,
      enabled: true,
      color: objectDialog.color,
      latitude_deg: objectDialog.latitude,
      longitude_deg: objectDialog.longitude,
      altitude_km: objectDialog.altitude,
      min_elevation_deg: objectDialog.minElevation
    })
  } else {
    if (!objectDialog.satelliteId) {
      ElMessage.warning(t('sensorNoSatellite'))
      return
    }
    if (objectDialog.pointingMode === 'target' && !objectDialog.targetStationId) {
      ElMessage.warning(t('sensorTargetRequired'))
      return
    }
    data.sensors.push({
      id: crypto.randomUUID(),
      name,
      enabled: true,
      color: objectDialog.color,
      satellite_id: objectDialog.satelliteId,
      shape: objectDialog.shape,
      half_angle_deg: objectDialog.halfAngle,
      horizontal_fov_deg: objectDialog.hfov,
      vertical_fov_deg: objectDialog.vfov,
      pointing_mode: objectDialog.pointingMode,
      body_boresight: [
        objectDialog.bodyBoresightX,
        objectDialog.bodyBoresightY,
        objectDialog.bodyBoresightZ
      ],
      fixed_azimuth_deg: objectDialog.fixedAzimuth,
      fixed_off_nadir_deg: objectDialog.offNadir,
      target_station_id:
        objectDialog.pointingMode === 'target' ? objectDialog.targetStationId || null : null,
      max_range_km: objectDialog.maxRange
    })
  }

  try {
    await store.saveData(data)
    objectDialog.visible = false
    ElMessage.success(t('objectAdded'))
  } catch (error) {
    ElMessage.error(errorText(error))
  }
}

/* ------------------------------ Space-Track 导入 ------------------------------ */

const spaceTrackDialog = reactive({
  visible: false,
  noradInput: '',
  loading: false,
  items: [] as SpaceTrackTle[],
  selected: [] as number[]
})

function openSpaceTrackDialog() {
  spaceTrackDialog.noradInput = ''
  spaceTrackDialog.items = []
  spaceTrackDialog.selected = []
  spaceTrackDialog.visible = true
}

async function fetchSpaceTrack() {
  const ids = Array.from(
    new Set(
      spaceTrackDialog.noradInput
        .split(/[\s,，;；]+/)
        .map((item) => Number(item.trim()))
        .filter((item) => Number.isInteger(item) && item > 0)
    )
  ).slice(0, 50)
  if (ids.length === 0) {
    ElMessage.warning(t('spaceTrackNoradHint'))
    return
  }
  spaceTrackDialog.loading = true
  try {
    const response = await fetchSpaceTrackTle(ids)
    spaceTrackDialog.items = response.items
    spaceTrackDialog.selected = response.items.map((item) => item.norad_id)
    if (response.items.length === 0) {
      ElMessage.info(t('spaceTrackNoResult'))
    }
  } catch (error) {
    ElMessage.error(`${t('spaceTrackFailed')}: ${errorText(error)}`)
  } finally {
    spaceTrackDialog.loading = false
  }
}

async function importSpaceTrackItems() {
  const data = cloneData()
  if (!data) return
  const chosen = spaceTrackDialog.items.filter((item) =>
    spaceTrackDialog.selected.includes(item.norad_id)
  )
  if (chosen.length === 0) {
    ElMessage.warning(t('spaceTrackSelectHint'))
    return
  }
  let added = 0
  for (const item of chosen) {
    if (data.satellites.some((satellite) => satellite.norad_id === item.norad_id)) continue
    data.satellites.push({
      id: crypto.randomUUID(),
      name: item.name || `NORAD ${item.norad_id}`,
      enabled: true,
      color: paletteColor(data.satellites.length),
      tle_line1: item.tle_line1,
      tle_line2: item.tle_line2,
      norad_id: item.norad_id
    })
    added += 1
  }
  if (added === 0) {
    ElMessage.info(t('spaceTrackNoResult'))
    return
  }
  try {
    await store.saveData(data)
    spaceTrackDialog.visible = false
    ElMessage.success(t('spaceTrackAdded').replace('{count}', String(added)))
  } catch (error) {
    ElMessage.error(errorText(error))
  }
}

function paletteColor(index: number) {
  const palette = ['#4fc3f7', '#ffb74d', '#81c784', '#e57373', '#ba68c8', '#4db6ac']
  return palette[index % palette.length]
}

function onLocateObject() {
  const current = selection.value
  if (!current) return
  if (current.type === 'station') {
    const station = selectedStation.value
    if (station) {
      cesium.flyToLocation(station.longitude_deg, station.latitude_deg, 0)
    }
    return
  }
  const satelliteId =
    current.type === 'sensor' ? selectedSensor.value?.satellite_id : current.id
  if (!satelliteId) return
  const track = playback.value?.satellites.find(
    (item) => item.satellite_id === satelliteId
  )
  if (!track || track.samples.length === 0) return
  const step = track.samples[1]?.t_seconds - track.samples[0]?.t_seconds || 1
  const index = Math.min(
    Math.max(Math.floor(playhead.value / step), 0),
    track.samples.length - 1
  )
  const sample = track.samples[index]
  cesium.flyToLocation(sample.longitude_deg, sample.latitude_deg, sample.altitude_km)
}

/* ------------------------------ 时间线回放 ------------------------------ */

const playhead = ref(0)
const playing = ref(false)
const speed = ref(30)
let rafId = 0
let lastTimestamp = 0

const playbackDuration = computed(() => {
  if (!playback.value) return 0
  const start = new Date(playback.value.start).getTime()
  const end = new Date(playback.value.end).getTime()
  return Math.max((end - start) / 1000, 1)
})

const currentClock = computed(() => {
  if (!playback.value) return '—'
  const milliseconds = new Date(playback.value.start).getTime() + playhead.value * 1000
  return `${formatBeijingDateTime(milliseconds)}（UTC+08:00）`
})

/* ------------------------------ 主视图切换 ------------------------------ */

type ViewMode = '3d' | 'table' | 'track'

const viewMode = ref<ViewMode>('3d')
const tableSatelliteId = ref('')
const groundTracks = computed(() => playback.value?.satellites ?? [])
const activeTrack = computed(() => {
  const tracks = groundTracks.value
  return (
    tracks.find((track) => track.satellite_id === tableSatelliteId.value) ?? tracks[0] ?? null
  )
})

watch(
  () => playback.value?.satellites,
  (tracks) => {
    if (!tracks || tracks.length === 0) {
      tableSatelliteId.value = ''
      return
    }
    if (!tracks.some((track) => track.satellite_id === tableSatelliteId.value)) {
      tableSatelliteId.value = tracks[0].satellite_id
    }
  }
)

const frameLabel = computed(() => playback.value?.reference_frame ?? '—')
const timeNote = computed(() => playback.value?.time_context?.note ?? '')
const eopFallback = computed(() => {
  const context = playback.value?.time_context
  return Boolean(context && !context.eop_loaded)
})

/** 播放头对应的最近采样点。 */
function nearestSampleIndex(samples: Array<{ t_seconds: number }>, seconds: number) {
  if (samples.length === 0) return -1
  let best = 0
  let bestDistance = Math.abs(samples[0].t_seconds - seconds)
  for (let index = 1; index < samples.length; index += 1) {
    const distance = Math.abs(samples[index].t_seconds - seconds)
    if (distance < bestDistance) {
      best = index
      bestDistance = distance
    }
  }
  return best
}

const activeSample = computed(() => {
  const track = activeTrack.value
  if (!track) return null
  const index = nearestSampleIndex(track.samples, playhead.value)
  return index >= 0 ? track.samples[index] : null
})

const tableRowClass = ({ row }: { row: { t_seconds: number } }) => {
  const step = playback.value?.step_seconds ?? 30
  return Math.abs(row.t_seconds - playhead.value) <= step / 2 ? 'active-row' : ''
}

function sampleClock(seconds: number) {
  if (!playback.value) return '—'
  return formatBeijingDateTime(new Date(playback.value.start).getTime() + seconds * 1000)
}

/** 后端为轨迹连续性输出的经度可能超出 ±180°，这里归一化到地图范围。 */
function wrapLongitude(value: number) {
  return ((((value + 180) % 360) + 360) % 360) - 180
}

/**
 * 等距圆柱投影：经度 [-180,180] → x [0,360]，纬度 [90,-90] → y [0,180]。
 * 跨越 ±180° 经线时拆成多段，避免连线横穿整张地图。
 */
function groundTrackSegments(samples: Array<{ longitude_deg: number; latitude_deg: number }>) {
  const segments: string[] = []
  let current: string[] = []
  let previous: number | null = null
  for (const sample of samples) {
    const longitude = wrapLongitude(sample.longitude_deg)
    if (previous !== null && Math.abs(longitude - previous) > 180) {
      if (current.length > 1) segments.push(current.join(' '))
      current = []
    }
    current.push(`${(longitude + 180).toFixed(2)},${(90 - sample.latitude_deg).toFixed(2)}`)
    previous = longitude
  }
  if (current.length > 1) segments.push(current.join(' '))
  return segments
}

const groundTrackPolylines = computed(() =>
  groundTracks.value.map((track) => ({
    satellite_id: track.satellite_id,
    color: track.color,
    segments: groundTrackSegments(track.samples),
  }))
)

/**
 * 2D 底图：`public/tiles/earth` 的 TMS 1 级瓦片（4×2）。
 * TMS 的 y=0 为南半球（SVG y 90..180），y=1 为北半球（SVG y 0..90）；
 * 经度与等距圆柱轨迹投影共用同一 0..360 / 0..180 坐标系。
 */
const baseMapTiles = (() => {
  const base = import.meta.env.BASE_URL
  const tiles: Array<{ key: string; href: string; x: number; y: number }> = []
  for (let x = 0; x < 4; x += 1) {
    for (const tmsY of [0, 1]) {
      tiles.push({
        key: `tile-${x}-${tmsY}`,
        href: `${base}tiles/earth/1/${x}/${tmsY}.jpg`,
        x: x * 90,
        y: tmsY === 1 ? 0 : 90,
      })
    }
  }
  return tiles
})()

const groundGridLines = computed(() => {
  const lines: Array<{ x1: number; y1: number; x2: number; y2: number; major: boolean }> = []
  for (let longitude = -180; longitude <= 180; longitude += 30) {
    lines.push({ x1: longitude + 180, y1: 0, x2: longitude + 180, y2: 180, major: longitude === 0 })
  }
  for (let latitude = -60; latitude <= 60; latitude += 30) {
    lines.push({ x1: 0, y1: 90 - latitude, x2: 360, y2: 90 - latitude, major: latitude === 0 })
  }
  return lines
})

const markerPosition = computed(() => {
  const sample = activeSample.value
  if (!sample) return null
  return { x: wrapLongitude(sample.longitude_deg) + 180, y: 90 - sample.latitude_deg }
})

const coverage = computed(() => store.coverageReport)

watch(playhead, (value) => cesium.setPlayhead(value))

// 主视图在三维与结果视图间切换后，恢复 Cesium 画布尺寸。
watch(viewMode, (mode) => {
  if (mode === '3d') cesium.resize()
})

watch(
  () => store.propagation,
  (report) => {
    const current = scenario.value
    if (!current) return
    cesium.renderScenario(current.data, report)
    playhead.value = 0
    stopPlayback()
    const access = store.accessReport
    if (access) {
      cesium.highlightAccess(access, accessTimeOffset(access))
    } else {
      cesium.highlightAccess(null)
    }
  }
)

watch(
  () => store.accessReport,
  (report) => cesium.highlightAccess(report, accessTimeOffset(report))
)

watch(
  () => store.coverageReport,
  (report) => {
    selectedCoveragePoint.value = null
    cesium.showCoverage(report, coverageMetric.value)
  }
)

watch(
  () => store.compareReport,
  (report) => cesium.showComparison(report)
)

watch(
  () => store.linkReport,
  (report) => cesium.showLinkBudget(report, linkTimeOffset(report))
)

/** 链路结果与传播结果的起始时刻之差（秒）。 */
function linkTimeOffset(report: LinkBudgetReport | null) {
  if (!report || !playback.value) return 0
  return (
    (new Date(report.start).getTime() - new Date(playback.value.start).getTime()) / 1000
  )
}

function onShowRadar(report: RadarReport | null) {
  cesium.showRadar(report, report ? radarTimeOffset(report) : 0)
}

/** 雷达结果与传播结果的起始时刻之差（秒）。 */
function radarTimeOffset(report: RadarReport | null) {
  if (!report || !playback.value) return 0
  return (
    (new Date(report.start).getTime() - new Date(playback.value.start).getTime()) / 1000
  )
}

/** Access 结果与传播结果的起始时刻之差（秒）。 */
function accessTimeOffset(report: typeof accessReport.value) {
  if (!report || !playback.value) return 0
  return (
    (new Date(report.start).getTime() - new Date(playback.value.start).getTime()) / 1000
  )
}

function startPlayback() {
  if (!playback.value || playing.value) return
  playing.value = true
  lastTimestamp = 0
  rafId = requestAnimationFrame(tick)
}

function tick(timestamp: number) {
  if (!playing.value) return
  if (!lastTimestamp) lastTimestamp = timestamp
  const delta = (timestamp - lastTimestamp) / 1000
  lastTimestamp = timestamp
  let next = playhead.value + delta * speed.value
  if (next >= playbackDuration.value) {
    next -= playbackDuration.value
  }
  playhead.value = next
  rafId = requestAnimationFrame(tick)
}

function stopPlayback() {
  playing.value = false
  cancelAnimationFrame(rafId)
  lastTimestamp = 0
}

function togglePlayback() {
  if (playing.value) stopPlayback()
  else startPlayback()
}

async function triggerPropagation() {
  try {
    await store.runPropagation()
  } catch (error) {
    ElMessage.error(`${t('propagationFailed')}: ${errorText(error)}`)
  }
}

/* ------------------------------ Access 分析 ------------------------------ */

const accessDefinitions = computed<AccessDefinition[]>(
  () => scenario.value?.data.access_definitions ?? []
)

const accessForm = reactive({
  definitionId: '',
  name: '',
  fromKind: 'satellite' as AccessParticipantKind,
  fromId: '',
  toKind: 'ground_station' as AccessParticipantKind,
  toId: '',
  start: new Date(),
  end: new Date(Date.now() + 12 * 3600 * 1000),
  stepSeconds: 30,
  minElevation: 5,
  azimuthMin: '',
  azimuthMax: '',
  occludeEarth: true,
  minRange: '',
  maxRange: '',
  lighting: 'none' as AccessLighting
})

const accessKindOptions = computed(() => [
  { value: 'satellite', label: t('participantSatellite') },
  { value: 'ground_station', label: t('participantGroundStation') },
  { value: 'sensor', label: t('participantSensor') }
])

function accessCandidates(kind: AccessParticipantKind) {
  const data = scenario.value?.data
  if (!data) return [] as { id: string; name: string }[]
  if (kind === 'satellite') {
    return data.satellites.map((item) => ({ id: item.id, name: item.name }))
  }
  if (kind === 'ground_station') {
    return data.ground_stations.map((item) => ({ id: item.id, name: item.name }))
  }
  return data.sensors.map((item) => ({ id: item.id, name: item.name }))
}

const accessFromOptions = computed(() => accessCandidates(accessForm.fromKind))
const accessToOptions = computed(() => accessCandidates(accessForm.toKind))

watch(
  accessFromOptions,
  (options) => {
    if (!options.some((item) => item.id === accessForm.fromId)) {
      accessForm.fromId = options[0]?.id ?? ''
    }
  },
  { immediate: true }
)

watch(
  accessToOptions,
  (options) => {
    if (!options.some((item) => item.id === accessForm.toId)) {
      accessForm.toId = options[0]?.id ?? ''
    }
  },
  { immediate: true }
)

watch(
  () => accessForm.fromId,
  () => syncMinElevation()
)

watch(
  () => accessForm.toId,
  () => syncMinElevation()
)

function syncAccessDefaults() {
  const data = scenario.value?.data
  accessForm.fromKind = 'satellite'
  accessForm.fromId =
    data?.satellites.find((item) => item.enabled)?.id ?? data?.satellites[0]?.id ?? ''
  accessForm.toKind = 'ground_station'
  accessForm.toId = data?.ground_stations[0]?.id ?? ''
  accessForm.start = new Date()
  accessForm.end = new Date(accessForm.start.getTime() + 12 * 3600 * 1000)
  accessForm.stepSeconds = 30
  accessForm.azimuthMin = ''
  accessForm.azimuthMax = ''
  accessForm.occludeEarth = true
  accessForm.minRange = ''
  accessForm.maxRange = ''
  accessForm.lighting = 'none'
  syncMinElevation()
}

function syncMinElevation() {
  const data = scenario.value?.data
  if (!data) return
  const stationId =
    accessForm.fromKind === 'ground_station'
      ? accessForm.fromId
      : accessForm.toKind === 'ground_station'
        ? accessForm.toId
        : ''
  const station = data.ground_stations.find((item) => item.id === stationId)
  if (station) accessForm.minElevation = station.min_elevation_deg
}

function loadAccessDefinition(id: string) {
  const definition = accessDefinitions.value.find((item) => item.id === id)
  if (!definition) {
    store.clearAccessReport()
    return
  }
  accessForm.definitionId = definition.id
  accessForm.name = definition.name
  accessForm.fromKind = definition.from.kind
  accessForm.fromId = definition.from.id
  accessForm.toKind = definition.to.kind
  accessForm.toId = definition.to.id
  accessForm.start = new Date(definition.start)
  accessForm.end = new Date(definition.end)
  accessForm.stepSeconds = definition.step_seconds
  accessForm.minElevation = definition.min_elevation_deg ?? 5
  accessForm.azimuthMin =
    definition.azimuth_min_deg != null ? String(definition.azimuth_min_deg) : ''
  accessForm.azimuthMax =
    definition.azimuth_max_deg != null ? String(definition.azimuth_max_deg) : ''
  accessForm.occludeEarth = definition.occlude_earth
  accessForm.minRange =
    definition.min_range_km != null ? String(definition.min_range_km) : ''
  accessForm.maxRange =
    definition.max_range_km != null ? String(definition.max_range_km) : ''
  accessForm.lighting = definition.lighting ?? 'none'
  // 选中定义后只呈现该定义自己那一次成功结果；没有可恢复结果时保持空态。
  if (definition.last_job_id) {
    void store.restoreAccessReport(definition.last_job_id)
  } else {
    store.clearAccessReport()
  }
}

function onPickAccessDefinition(id: string) {
  if (!id) {
    accessForm.definitionId = ''
    store.clearAccessReport()
    return
  }
  loadAccessDefinition(id)
  selection.value = { type: 'access', id }
}

function newAccessDefinition() {
  accessForm.definitionId = ''
  accessForm.name = `${t('accessDefinitionDefaultName')} ${accessDefinitions.value.length + 1}`
  syncAccessDefaults()
  store.clearAccessReport()
  activeTab.value = 'access'
  selection.value = null
}

/** 解析可选的方位角输入：空为 null，非法为 undefined。 */
function parseOptionalAngle(value: string): number | null | undefined {
  const trimmed = value.trim()
  if (!trimmed) return null
  const parsed = Number(trimmed)
  if (!Number.isFinite(parsed) || parsed < 0 || parsed > 360) return undefined
  return parsed
}

/** 解析可选的非负数值（斜距 km）。 */
function parseOptionalNumber(value: string): number | null | undefined {
  const trimmed = value.trim()
  if (!trimmed) return null
  const parsed = Number(trimmed)
  if (!Number.isFinite(parsed) || parsed < 0) return undefined
  return parsed
}

function buildAccessParticipant(kind: AccessParticipantKind, id: string): AccessParticipant {
  return { kind, id }
}

function buildAccessDefinition(): AccessDefinition | null {
  if (!accessForm.name.trim()) {
    ElMessage.warning(t('accessNameRequired'))
    return null
  }
  if (!accessForm.fromId || !accessForm.toId) {
    ElMessage.warning(t('accessParticipantRequired'))
    return null
  }
  const azimuthMin = parseOptionalAngle(accessForm.azimuthMin)
  const azimuthMax = parseOptionalAngle(accessForm.azimuthMax)
  if (azimuthMin === undefined || azimuthMax === undefined) {
    ElMessage.warning(t('accessAzimuthInvalid'))
    return null
  }
  if ((azimuthMin == null) !== (azimuthMax == null)) {
    ElMessage.warning(t('accessAzimuthIncomplete'))
    return null
  }
  const minRange = parseOptionalNumber(accessForm.minRange)
  const maxRange = parseOptionalNumber(accessForm.maxRange)
  if (minRange === undefined || maxRange === undefined) {
    ElMessage.warning(t('accessRangeInvalid'))
    return null
  }
  if (minRange != null && maxRange != null && minRange >= maxRange) {
    ElMessage.warning(t('accessRangeOrder'))
    return null
  }
  if (accessForm.end.getTime() <= accessForm.start.getTime()) {
    ElMessage.warning(t('accessWindowInvalid'))
    return null
  }
  return {
    id: accessForm.definitionId || createId('access'),
    name: accessForm.name.trim(),
    enabled: true,
    color: '#66bb6a',
    from: buildAccessParticipant(accessForm.fromKind, accessForm.fromId),
    to: buildAccessParticipant(accessForm.toKind, accessForm.toId),
    start: accessForm.start.toISOString(),
    end: accessForm.end.toISOString(),
    step_seconds: accessForm.stepSeconds,
    min_elevation_deg: accessForm.minElevation,
    azimuth_min_deg: azimuthMin,
    azimuth_max_deg: azimuthMax,
    occlude_earth: accessForm.occludeEarth,
    min_range_km: minRange,
    max_range_km: maxRange,
    lighting: accessForm.lighting,
    last_job_id: accessForm.definitionId
      ? accessDefinitions.value.find((item) => item.id === accessForm.definitionId)
          ?.last_job_id ?? null
      : null
  }
}

function createId(prefix: string) {
  const uuid = globalThis.crypto?.randomUUID?.()
  if (uuid) return `${prefix}-${uuid}`
  return `${prefix}-${Date.now()}-${Math.random().toString(16).slice(2, 8)}`
}

async function onSaveAccessDefinition() {
  const definition = buildAccessDefinition()
  if (!definition) return
  try {
    await store.saveAccessDefinition(definition)
    accessForm.definitionId = definition.id
    selection.value = { type: 'access', id: definition.id }
    ElMessage.success(t('objectSaved'))
  } catch (error) {
    ElMessage.error(errorText(error))
  }
}

async function onDeleteAccessDefinition(id: string) {
  try {
    await ElMessageBox.confirm(t('confirmDeleteObject'), t('delete'), { type: 'warning' })
  } catch {
    return
  }
  try {
    await store.deleteAccessDefinition(id)
    if (accessForm.definitionId === id) {
      accessForm.definitionId = ''
      accessForm.name = ''
      store.clearAccessReport()
    }
    if (selection.value?.type === 'access' && selection.value.id === id) {
      selection.value = null
    }
    ElMessage.success(t('objectDeleted'))
  } catch (error) {
    ElMessage.error(errorText(error))
  }
}

async function onToggleAccessDefinition(id: string, enabled: boolean) {
  const definition = accessDefinitions.value.find((item) => item.id === id)
  if (!definition) return
  try {
    await store.saveAccessDefinition({ ...definition, enabled })
  } catch (error) {
    ElMessage.error(errorText(error))
  }
}

async function onComputeAccess() {
  if (!scenario.value) return
  if (!accessForm.fromId || !accessForm.toId) {
    ElMessage.warning(t('accessParticipantRequired'))
    return
  }
  if (accessForm.fromKind === accessForm.toKind && accessForm.fromId === accessForm.toId) {
    ElMessage.warning(t('accessSameObject'))
    return
  }
  const azimuthMin = parseOptionalAngle(accessForm.azimuthMin)
  const azimuthMax = parseOptionalAngle(accessForm.azimuthMax)
  if (azimuthMin === undefined || azimuthMax === undefined) {
    ElMessage.warning(t('accessAzimuthInvalid'))
    return
  }
  if ((azimuthMin == null) !== (azimuthMax == null)) {
    ElMessage.warning(t('accessAzimuthIncomplete'))
    return
  }
  const minRange = parseOptionalNumber(accessForm.minRange)
  const maxRange = parseOptionalNumber(accessForm.maxRange)
  if (minRange === undefined || maxRange === undefined) {
    ElMessage.warning(t('accessRangeInvalid'))
    return
  }
  if (minRange != null && maxRange != null && minRange >= maxRange) {
    ElMessage.warning(t('accessRangeOrder'))
    return
  }
  const hasStation =
    accessForm.fromKind === 'ground_station' || accessForm.toKind === 'ground_station'
  try {
    const report = await store.runAccess({
      from: buildAccessParticipant(accessForm.fromKind, accessForm.fromId),
      to: buildAccessParticipant(accessForm.toKind, accessForm.toId),
      start: accessForm.start,
      end: accessForm.end,
      stepSeconds: accessForm.stepSeconds,
      minElevationDeg: hasStation ? accessForm.minElevation : null,
      azimuthMinDeg: hasStation ? azimuthMin : null,
      azimuthMaxDeg: hasStation ? azimuthMax : null,
      minRangeKm: minRange,
      maxRangeKm: maxRange,
      lighting: accessForm.lighting,
      occludeEarth: accessForm.occludeEarth
    })
    if (report) {
      ElMessage.success(`${t('accessResult')}: ${report.window_count}`)
      if (accessForm.definitionId) {
        const definition = accessDefinitions.value.find(
          (item) => item.id === accessForm.definitionId
        )
        if (definition) {
          await store.saveAccessDefinition({
            ...definition,
            last_job_id: accessJob.value?.id ?? null
          })
        }
      }
    }
  } catch (error) {
    ElMessage.error(`${t('accessFailed')}: ${errorText(error)}`)
  }
}

function constraintLabel(constraint: string) {
  switch (constraint) {
    case 'min_elevation':
      return t('constraintElevation')
    case 'azimuth_range':
      return t('constraintAzimuth')
    case 'earth_occlusion':
      return t('constraintOcclusion')
    case 'sensor_fov':
      return t('constraintSensor')
    case 'range_limit':
      return t('constraintRange')
    case 'sun_lighting':
      return t('constraintLighting')
    default:
      return constraint
  }
}

/** 结果曲线：斜距与仰角，均由后端采样提供。 */
const accessCurve = computed(() => {
  const report = accessReport.value
  if (!report || !report.samples || report.samples.length < 2) return null
  const samples = report.samples
  // 采样点 t_seconds 相对整个分析区间；横轴必须用分析跨度，不能用窗口时长之和。
  const span = Math.max(
    (new Date(report.end).getTime() - new Date(report.start).getTime()) / 1000,
    1
  )
  let rangeMin = Number.POSITIVE_INFINITY
  let rangeMax = Number.NEGATIVE_INFINITY
  let elevationMin = Number.POSITIVE_INFINITY
  let elevationMax = Number.NEGATIVE_INFINITY
  const hasElevation = samples.some((sample) => sample.elevation_deg != null)
  for (const sample of samples) {
    rangeMin = Math.min(rangeMin, sample.range_km)
    rangeMax = Math.max(rangeMax, sample.range_km)
    if (sample.elevation_deg != null) {
      elevationMin = Math.min(elevationMin, sample.elevation_deg)
      elevationMax = Math.max(elevationMax, sample.elevation_deg)
    }
  }
  const rangeSpan = Math.max(rangeMax - rangeMin, 1e-6)
  const elevationSpan = Math.max(elevationMax - elevationMin, 1e-6)
  const point = (x: number, y: number) => `${x.toFixed(2)},${y.toFixed(2)}`
  const rangePath: string[] = []
  const elevationPath: string[] = []
  for (const sample of samples) {
    const x = Math.min(Math.max(sample.t_seconds / span, 0), 1) * 100
    rangePath.push(point(x, (1 - (sample.range_km - rangeMin) / rangeSpan) * 100))
    if (hasElevation && sample.elevation_deg != null) {
      elevationPath.push(
        point(x, (1 - (sample.elevation_deg - elevationMin) / elevationSpan) * 100)
      )
    }
  }
  return {
    rangePath: rangePath.join(' '),
    elevationPath: elevationPath.join(' '),
    hasElevation,
    rangeMin,
    rangeMax
  }
})

/** 时间线窗口色块：映射到传播回放的起止时间。 */
const accessWindowBands = computed(() => {
  const report = accessReport.value
  const current = playback.value
  if (!report || !current || !report.windows.length) return []
  const playbackStart = new Date(current.start).getTime()
  const duration = playbackDuration.value
  if (duration <= 0) return []
  const accessStart = new Date(report.start).getTime()
  return report.windows
    .map((window) => {
      const start = (accessStart + window.start_seconds * 1000 - playbackStart) / 1000
      const end = start + window.duration_seconds
      const left = Math.max(0, (start / duration) * 100)
      const right = Math.min(100, (end / duration) * 100)
      if (right <= left) return null
      const startMs = accessStart + window.start_seconds * 1000
      return {
        index: window.index,
        left,
        right,
        startSeconds: Math.max(start, 0),
        active: playhead.value >= start && playhead.value <= end,
        title: `${t('timelineAccessBand')} #${window.index} ${formatBeijingDateTime(startMs)} - ${formatBeijingDateTime(startMs + window.duration_seconds * 1000)}（UTC+08:00）`
      }
    })
    .filter((item): item is NonNullable<typeof item> => item != null)
})

/** 把分析报告的窗口映射为回放时间线色块（时间坐标同为北京时间展示）。 */
function reportWindowBands(
  windows: { index: number; start_seconds: number; duration_seconds: number }[],
  reportStart: string,
  label: string
) {
  const current = playback.value
  if (!current || windows.length === 0) return []
  const duration = playbackDuration.value
  if (duration <= 0) return []
  const playbackStart = new Date(current.start).getTime()
  const analysisStart = new Date(reportStart).getTime()
  return windows
    .map((window) => {
      const start = (analysisStart + window.start_seconds * 1000 - playbackStart) / 1000
      const end = start + window.duration_seconds
      const left = Math.max(0, (start / duration) * 100)
      const right = Math.min(100, (end / duration) * 100)
      if (right <= left) return null
      const startMs = analysisStart + window.start_seconds * 1000
      return {
        index: window.index,
        left,
        right,
        startSeconds: Math.max(start, 0),
        active: playhead.value >= start && playhead.value <= end,
        title: `${label} #${window.index} ${formatBeijingDateTime(startMs)} - ${formatBeijingDateTime(startMs + window.duration_seconds * 1000)}（UTC+08:00） · ${t('timelineSourceNote')}`
      }
    })
    .filter((item): item is NonNullable<typeof item> => item != null)
}

// 链路 / 雷达窗口只在各自页签出现，切到 Access、覆盖或其他对象时自动消失，
// 避免误认为它们属于 Access / 覆盖结果。
const linkWindowBands = computed(() => {
  const report = store.linkReport
  if (!report || activeTab.value !== 'link') return []
  return reportWindowBands(report.windows, report.start, t('timelineLinkBand'))
})

const radarWindowBands = computed(() => {
  const report = store.radarReport
  if (!report || activeTab.value !== 'radar') return []
  return reportWindowBands(report.windows, report.start, t('timelineRadarBand'))
})

const bandLegend = computed(() => {
  const parts: string[] = []
  if (accessWindowBands.value.length) parts.push(t('timelineAccessBand'))
  if (linkWindowBands.value.length) parts.push(t('timelineLinkBand'))
  if (radarWindowBands.value.length) parts.push(t('timelineRadarBand'))
  return parts.join(' · ')
})

function seekAccessWindow(startSeconds: number) {
  playhead.value = Math.min(Math.max(startSeconds, 0), playbackDuration.value)
}

function accessParticipantLabel(report: AccessReport) {
  return `${report.from_name} → ${report.to_name}`
}

function onShowCoverage(report: CoverageReport | null) {
  cesium.showCoverage(report, coverageMetric.value)
}

async function onExportCsv() {
  const job = accessJob.value
  if (!job) return
  try {
    await downloadJobCsv(job.id, `access-${job.id.slice(0, 8)}.csv`)
  } catch (error) {
    ElMessage.error(errorText(error))
  }
}

/* ------------------------------ 覆盖分析 ------------------------------ */

const MAX_COVERAGE_POINTS = 5000
const COVERAGE_ASSET_SATELLITE: CoverageAssetKind = 'satellite'
const COVERAGE_ASSET_SENSOR: CoverageAssetKind = 'sensor'

const coverageDefinitions = computed<CoverageDefinition[]>(
  () => scenario.value?.data.coverage_definitions ?? []
)
const coverageJob = computed(() => store.coverageJob)

type CoverageMetric = 'visible' | 'revisit' | 'n_fold'

const coverageMetric = ref<CoverageMetric>('visible')
const selectedCoveragePoint = ref<CoveragePoint | null>(null)

// 切换指标只重着色，不重新计算；图例与三维共用同一归一化上限。
watch(coverageMetric, (metric) => {
  cesium.showCoverage(coverage.value, metric)
})

const coverageForm = reactive({
  definitionId: '',
  name: '',
  enabled: true,
  color: '#4dd0e1',
  minLatitude: -30,
  maxLatitude: 30,
  minLongitude: -40,
  maxLongitude: 40,
  gridStep: 5,
  assetKeys: [] as string[],
  start: new Date(),
  end: new Date(Date.now() + 6 * 3600 * 1000),
  stepSeconds: 60,
  minElevation: 5,
  occludeEarth: true,
  minRange: '',
  maxRange: '',
  lighting: 'none' as AccessLighting,
  nFold: 2
})

function coverageAssetKey(asset: CoverageAsset) {
  return `${asset.kind}:${asset.id}`
}

function parseCoverageAssetKey(key: string): CoverageAsset {
  const index = key.indexOf(':')
  return {
    kind: key.slice(0, index) as CoverageAssetKind,
    id: key.slice(index + 1)
  }
}

/** 资产候选：卫星本体与卫星上的传感器；未启用项置灰但保留展示。 */
const coverageAssetOptions = computed(() => {
  const data = scenario.value?.data
  if (!data) return [] as Array<{ key: string; label: string; disabled: boolean }>
  const options: Array<{ key: string; label: string; disabled: boolean }> = []
  for (const satellite of data.satellites) {
    options.push({
      key: `${COVERAGE_ASSET_SATELLITE}:${satellite.id}`,
      label: satellite.name,
      disabled: !satellite.enabled
    })
  }
  for (const sensor of data.sensors) {
    const host = data.satellites.find((item) => item.id === sensor.satellite_id)
    options.push({
      key: `${COVERAGE_ASSET_SENSOR}:${sensor.id}`,
      label: `${sensor.name} · ${host?.name ?? '—'}`,
      disabled: !sensor.enabled || !host?.enabled
    })
  }
  return options
})

/** 后端网格上限的前端预估：仅用于提前提示，最终以后端校验为准。 */const coveragePointEstimate = computed(() => {
  const latSpan = coverageForm.maxLatitude - coverageForm.minLatitude
  const lonSpan = coverageForm.maxLongitude - coverageForm.minLongitude
  if (
    !Number.isFinite(latSpan) ||
    !Number.isFinite(lonSpan) ||
    latSpan < 0 ||
    lonSpan < 0 ||
    coverageForm.gridStep <= 0
  ) {
    return 0
  }
  return (
    (Math.ceil(latSpan / coverageForm.gridStep) + 1) *
    (Math.ceil(lonSpan / coverageForm.gridStep) + 1)
  )
})

// 资产数量减少时把 N 拉回合法范围，避免保存/计算时才发现参数冲突。
watch(
  () => coverageForm.assetKeys.length,
  (count) => {
    if (count > 0 && coverageForm.nFold > count) coverageForm.nFold = count
  }
)

function syncCoverageDefaults() {
  const data = scenario.value?.data
  const start = new Date()
  coverageForm.definitionId = ''
  coverageForm.name = `${t('coverageDefinitionDefaultName')} ${coverageDefinitions.value.length + 1}`
  coverageForm.enabled = true
  coverageForm.color = '#4dd0e1'
  coverageForm.minLatitude = -30
  coverageForm.maxLatitude = 30
  coverageForm.minLongitude = -40
  coverageForm.maxLongitude = 40
  coverageForm.gridStep = 5
  coverageForm.assetKeys = (data?.satellites ?? [])
    .filter((satellite) => satellite.enabled)
    .map((satellite) => `${COVERAGE_ASSET_SATELLITE}:${satellite.id}`)
  coverageForm.start = start
  coverageForm.end = new Date(start.getTime() + 6 * 3600 * 1000)
  coverageForm.stepSeconds = 60
  coverageForm.minElevation = 5
  coverageForm.occludeEarth = true
  coverageForm.minRange = ''
  coverageForm.maxRange = ''
  coverageForm.lighting = 'none'
  coverageForm.nFold = coverageForm.assetKeys.length >= 2 ? 2 : 1
  selectedCoveragePoint.value = null
}

function loadCoverageDefinition(id: string) {
  const definition = coverageDefinitions.value.find((item) => item.id === id)
  if (!definition) {
    store.clearCoverageReport()
    return
  }
  coverageForm.definitionId = definition.id
  coverageForm.name = definition.name
  coverageForm.enabled = definition.enabled
  coverageForm.color = definition.color || '#4dd0e1'
  coverageForm.minLatitude = definition.region.min_latitude_deg
  coverageForm.maxLatitude = definition.region.max_latitude_deg
  coverageForm.minLongitude = definition.region.min_longitude_deg
  coverageForm.maxLongitude = definition.region.max_longitude_deg
  coverageForm.gridStep = definition.grid_step_deg
  coverageForm.assetKeys = definition.assets.map(coverageAssetKey)
  coverageForm.start = new Date(definition.start)
  coverageForm.end = new Date(definition.end)
  coverageForm.stepSeconds = definition.step_seconds
  coverageForm.minElevation = definition.min_elevation_deg ?? 5
  coverageForm.occludeEarth = definition.occlude_earth
  coverageForm.minRange =
    definition.min_range_km != null ? String(definition.min_range_km) : ''
  coverageForm.maxRange =
    definition.max_range_km != null ? String(definition.max_range_km) : ''
  coverageForm.lighting = definition.lighting ?? 'none'
  coverageForm.nFold = definition.n_fold
  selectedCoveragePoint.value = null
  // 与 Access 一致：有历史任务则恢复该定义自己的结果，否则回到空态。
  if (definition.last_job_id) {
    void store.restoreCoverageReport(definition.last_job_id)
  } else {
    store.clearCoverageReport()
  }
}

function onPickCoverageDefinition(id: string) {
  if (!id) {
    coverageForm.definitionId = ''
    store.clearCoverageReport()
    return
  }
  loadCoverageDefinition(id)
  selection.value = { type: 'coverage', id }
}

function newCoverageDefinition() {
  coverageForm.definitionId = ''
  syncCoverageDefaults()
  coverageForm.name = `${t('coverageDefinitionDefaultName')} ${coverageDefinitions.value.length + 1}`
  store.clearCoverageReport()
  activeTab.value = 'coverage'
  selection.value = null
}

function buildCoverageDefinition(): CoverageDefinition | null {
  if (!coverageForm.name.trim()) {
    ElMessage.warning(t('coverageNameRequired'))
    return null
  }
  const { minLatitude, maxLatitude, minLongitude, maxLongitude } = coverageForm
  if (
    !Number.isFinite(minLatitude) ||
    !Number.isFinite(maxLatitude) ||
    !Number.isFinite(minLongitude) ||
    !Number.isFinite(maxLongitude) ||
    minLatitude < -90 ||
    maxLatitude > 90 ||
    minLongitude < -180 ||
    maxLongitude > 180 ||
    minLatitude >= maxLatitude ||
    minLongitude >= maxLongitude
  ) {
    ElMessage.warning(t('coverageRegionInvalid'))
    return null
  }
  if (coverageForm.end.getTime() <= coverageForm.start.getTime()) {
    ElMessage.warning(t('accessWindowInvalid'))
    return null
  }
  const assets = coverageForm.assetKeys.map(parseCoverageAssetKey)
  if (assets.length === 0) {
    ElMessage.warning(t('coverageAssetsRequired'))
    return null
  }
  if (coverageForm.nFold < 1 || coverageForm.nFold > assets.length) {
    ElMessage.warning(t('coverageFoldInvalid'))
    return null
  }
  const minRange = parseOptionalNumber(coverageForm.minRange)
  const maxRange = parseOptionalNumber(coverageForm.maxRange)
  if (minRange === undefined || maxRange === undefined) {
    ElMessage.warning(t('accessRangeInvalid'))
    return null
  }
  if (minRange != null && maxRange != null && minRange >= maxRange) {
    ElMessage.warning(t('accessRangeOrder'))
    return null
  }
  if (coveragePointEstimate.value > MAX_COVERAGE_POINTS) {
    ElMessage.warning(
      t('coveragePointLimit')
        .replace('{count}', String(coveragePointEstimate.value))
        .replace('{limit}', String(MAX_COVERAGE_POINTS))
    )
    return null
  }
  return {
    id: coverageForm.definitionId || createId('coverage'),
    name: coverageForm.name.trim(),
    enabled: coverageForm.enabled,
    color: coverageForm.color,
    region: {
      min_latitude_deg: minLatitude,
      max_latitude_deg: maxLatitude,
      min_longitude_deg: minLongitude,
      max_longitude_deg: maxLongitude
    },
    grid_step_deg: coverageForm.gridStep,
    assets,
    start: coverageForm.start.toISOString(),
    end: coverageForm.end.toISOString(),
    step_seconds: coverageForm.stepSeconds,
    min_elevation_deg: coverageForm.minElevation,
    occlude_earth: coverageForm.occludeEarth,
    min_range_km: minRange,
    max_range_km: maxRange,
    lighting: coverageForm.lighting,
    n_fold: coverageForm.nFold,
    last_job_id:
      coverageDefinitions.value.find((item) => item.id === coverageForm.definitionId)
        ?.last_job_id ?? null
  }
}

async function onSaveCoverageDefinition() {
  const definition = buildCoverageDefinition()
  if (!definition) return
  try {
    await store.saveCoverageDefinition(definition)
    coverageForm.definitionId = definition.id
    selection.value = { type: 'coverage', id: definition.id }
    ElMessage.success(t('objectSaved'))
  } catch (error) {
    ElMessage.error(errorText(error))
  }
}

async function onDeleteCoverageDefinition(id: string) {
  try {
    await ElMessageBox.confirm(t('confirmDeleteObject'), t('delete'), { type: 'warning' })
  } catch {
    return
  }
  try {
    await store.deleteCoverageDefinition(id)
    if (coverageForm.definitionId === id) {
      coverageForm.definitionId = ''
      coverageForm.name = ''
      store.clearCoverageReport()
    }
    if (selection.value?.type === 'coverage' && selection.value.id === id) {
      selection.value = null
    }
    ElMessage.success(t('objectDeleted'))
  } catch (error) {
    ElMessage.error(errorText(error))
  }
}

async function onToggleCoverageDefinition(id: string, enabled: boolean) {
  const definition = coverageDefinitions.value.find((item) => item.id === id)
  if (!definition) return
  try {
    await store.saveCoverageDefinition({ ...definition, enabled })
  } catch (error) {
    ElMessage.error(errorText(error))
  }
}

async function onComputeCoverage() {
  if (!scenario.value) return
  const definition = buildCoverageDefinition()
  if (!definition) return
  try {
    // 先保存定义，任务结果才能按 last_job_id 恢复；未命名的新定义也会自动落盘。
    await store.saveCoverageDefinition(definition)
    coverageForm.definitionId = definition.id
    selection.value = { type: 'coverage', id: definition.id }
    const report = await store.runCoverage({ coverageDefinitionId: definition.id })
    if (report) {
      ElMessage.success(
        `${t('coverageResult')}: ${(report.coverage_ratio * 100).toFixed(1)}%`
      )
      const saved = coverageDefinitions.value.find((item) => item.id === definition.id)
      if (saved) {
        await store.saveCoverageDefinition({
          ...saved,
          last_job_id: store.coverageJob?.id ?? null
        })
      }
    }
  } catch (error) {
    ElMessage.error(`${t('coverageFailed')}: ${errorText(error)}`)
  }
}

async function onExportCoverageCsv() {
  const job = coverageJob.value
  if (!job) return
  try {
    await downloadJobCsv(job.id, `coverage-${job.id.slice(0, 8)}.csv`)
  } catch (error) {
    ElMessage.error(errorText(error))
  }
}

function coverageMetricValue(point: CoveragePoint) {
  if (coverageMetric.value === 'revisit') return point.max_revisit_seconds
  if (coverageMetric.value === 'n_fold') return point.n_fold_seconds
  return point.visible_seconds
}

/** 结果表按当前指标降序，最多展示 200 行，避免整网格渲染拖慢面板。 */
const coverageTablePoints = computed(() => {
  const report = coverage.value
  if (!report) return []
  return [...report.points]
    .filter((point) => point.covered || point.n_fold_covered)
    .sort((left, right) => coverageMetricValue(right) - coverageMetricValue(left))
    .slice(0, 200)
})

/** 三维图例：与 Cesium 着色共用同一指标与归一化上限。 */
const coverageLegend = computed(() => {
  const report = coverage.value
  if (!report) return null
  let maximum = 0
  for (const point of report.points) {
    if (!point.covered) continue
    maximum = Math.max(maximum, coverageMetricValue(point))
  }
  const label =
    coverageMetric.value === 'revisit'
      ? t('coverageMetricRevisit')
      : coverageMetric.value === 'n_fold'
        ? t('coverageMetricNFold')
        : t('coverageMetricVisible')
  return { label, max: formatDuration(maximum) }
})

const coverageCurve = computed(() => {
  const report = coverage.value
  if (!report || report.curve.length < 2) return null
  const span = Math.max(
    (new Date(report.end).getTime() - new Date(report.start).getTime()) / 1000,
    1
  )
  const points = report.curve.map((sample) => {
    const x = Math.min(Math.max(sample.t_seconds / span, 0), 1) * 100
    const y = (1 - Math.min(Math.max(sample.coverage_ratio, 0), 1)) * 100
    return `${x.toFixed(2)},${y.toFixed(2)}`
  })
  return {
    line: points.join(' '),
    area: `0,100 ${points.join(' ')} 100,100`
  }
})

function onSelectCoveragePoint(row: CoveragePoint) {
  selectedCoveragePoint.value = row
}

function coverageRowClass({ row }: { row: CoveragePoint }) {
  return selectedCoveragePoint.value === row ? 'active-row' : ''
}

/** 选中网格点的可见区间映射到回放时间线。 */
const coverageIntervalBands = computed(() => {
  const point = selectedCoveragePoint.value
  const report = coverage.value
  const current = playback.value
  if (!point || !report || !current || point.intervals.length === 0) return []
  const playbackStart = new Date(current.start).getTime()
  const duration = playbackDuration.value
  if (duration <= 0) return []
  const analysisStart = new Date(report.start).getTime()
  return point.intervals
    .map((interval, index) => {
      const start =
        (analysisStart + interval.start_seconds * 1000 - playbackStart) / 1000
      const end = (analysisStart + interval.end_seconds * 1000 - playbackStart) / 1000
      const left = Math.max(0, (start / duration) * 100)
      const right = Math.min(100, (end / duration) * 100)
      if (right <= left) return null
      return { index, left, right, startSeconds: Math.max(start, 0) }
    })
    .filter((item): item is NonNullable<typeof item> => item != null)
})

/** 覆盖分析窗在回放时间线上的位置。 */
const coverageAnalysisBand = computed(() => {
  const report = coverage.value
  const current = playback.value
  if (!report || !current) return null
  const duration = playbackDuration.value
  if (duration <= 0) return null
  const playbackStart = new Date(current.start).getTime()
  const start = (new Date(report.start).getTime() - playbackStart) / 1000
  const end = (new Date(report.end).getTime() - playbackStart) / 1000
  const left = Math.max(0, (start / duration) * 100)
  const right = Math.min(100, (end / duration) * 100)
  if (right <= left) return null
  return { left, right }
})

function seekCoverageInterval(startSeconds: number) {
  playhead.value = Math.min(Math.max(startSeconds, 0), playbackDuration.value)
}

const coverageConstraintLabels = computed(() => {
  const report = coverage.value
  if (!report) return [] as string[]
  return report.constraints.map((constraint) => constraintLabel(constraint))
})

/* ------------------------------ 生命周期 ------------------------------ */

let lastScenarioId = ''
let lastPropagationSignature = ''
let lastStructureSignature = ''

/**
 * 场景结构签名：忽略 enabled 字段。
 * 结构未变、只有启用状态变化时，只同步实体可见性，不重建场景。
 */
function structureSignature(data: ScenarioData) {
  return JSON.stringify(data, (key, value) => (key === 'enabled' ? undefined : value))
}

/**
 * 轨道输入签名：忽略对象自身的 enabled 字段。
 * 仅切换启用状态不会改变轨道计算输入，无需重新传播。
 */
function propagationSignature(data: ScenarioData) {
  return JSON.stringify(
    { satellites: data.satellites, sensors: data.sensors },
    (key, value) => (key === 'enabled' ? undefined : value)
  )
}

watch(
  () => store.current,
  async (current) => {
    if (!current) {
      lastScenarioId = ''
      lastPropagationSignature = ''
      lastStructureSignature = ''
      selection.value = null
      cesium.clearCoverage()
      cesium.clearRadar()
      cesium.renderScenario(
        {
          satellites: [],
          ground_stations: [],
          sensors: [],
          access_definitions: [],
          coverage_definitions: [],
          constellations: []
        },
        null
      )
      return
    }

    const changed = current.id !== lastScenarioId
    if (changed) {
      lastScenarioId = current.id
      selection.value = null
      cesium.clearCoverage()
      cesium.clearRadar()
      syncAccessDefaults()
      syncCoverageDefaults()
    }

    const signature = propagationSignature(current.data)
    const inputsChanged = signature !== lastPropagationSignature
    lastPropagationSignature = signature

    const structure = structureSignature(current.data)
    const structureChanged = structure !== lastStructureSignature
    lastStructureSignature = structure

    if (changed || structureChanged) {
      cesium.renderScenario(current.data, store.propagation)
      if (changed) {
        cesium.flyToScenario()
      }
    } else {
      // 仅启用状态变化：原地切换实体可见性，避免所有轨道消失后整体重绘。
      cesium.applyEnabledStates(current.data)
    }
    syncObjectForm()

    if (!current.data.satellites.some((item) => item.enabled)) return

    // 只有轨道输入变化、切换场景，或新启用的卫星还没有轨迹时才重新传播。
    // 单纯的启用/禁用切换直接复用现有轨迹渲染，避免数秒等待与目标整体消失。
    const trackIds = new Set(
      (store.propagation?.satellites ?? []).map((track) => track.satellite_id)
    )
    const missingTrack = current.data.satellites.some(
      (item) => item.enabled && !trackIds.has(item.id)
    )
    if (changed || inputsChanged || missingTrack) {
      await triggerPropagation()
    }
  }
)

onMounted(async () => {
  await cesium.init()
  try {
    await store.loadList()
    if (store.scenarios.length === 0) {
      await store.createDemo()
    } else {
      await store.select(store.scenarios[0].id)
    }
  } catch (error) {
    ElMessage.error(errorText(error))
  }
})

onBeforeUnmount(() => {
  stopPlayback()
})

/* ------------------------------ 工具函数 ------------------------------ */
function errorText(error: unknown) {
  return error instanceof Error ? error.message : String(error)
}

/** Space-Track 的 EPOCH 为 UTC 但不带时区，按 UTC 解析后统一显示为北京时间。 */
function formatSpaceTrackEpoch(value: string) {
  const hasZone = /(?:Z|[+-]\d{2}:?\d{2})$/.test(value)
  const normalized = hasZone ? value : `${value.replace(' ', 'T')}Z`
  return formatBeijingDateTime(normalized)
}

function formatDuration(seconds: number) {
  const total = Math.max(0, Math.round(seconds))
  const hours = Math.floor(total / 3600)
  const minutes = Math.floor((total % 3600) / 60)
  const rest = total % 60
  if (hours > 0) return `${hours}h ${minutes}m`
  if (minutes > 0) return `${minutes}m ${rest}s`
  return `${rest}s`
}
</script>

<template>
  <div class="shell">
    <header class="header">
      <div class="brand">
        <img class="brand-logo" :src="logoUrl" alt="OSKT" />
        <span class="product">{{ t('appTitle') }}</span>
        <span class="brand-sub">{{ t('brandSubtitle') }}</span>
      </div>
      <span v-if="store.propagationBusy" class="busy">{{ t('propagating') }}</span>
      <span class="spacer" />
      <LangSwitch />
      <span class="user">{{ auth.user?.username ?? t('unknownUser') }}</span>
      <!-- 测试阶段跳过登录页，退出登录入口暂时隐藏 -->
    </header>

    <main class="workbench">
      <aside class="panel panel-left">
        <div class="panel-title">{{ t('scenarioTitle') }}</div>
        <el-select
          v-model="scenarioId"
          size="small"
          class="scenario-select"
          :placeholder="t('noScenario')"
        >
          <el-option
            v-for="item in scenarioOptions"
            :key="item.id"
            :label="item.label"
            :value="item.id"
          />
        </el-select>

        <div class="button-grid">
          <el-button size="small" :icon="Plus" @click="openScenarioDialog('create')">
            {{ t('newScenario') }}
          </el-button>
          <el-button size="small" @click="onDemoScenario">{{ t('demoScenario') }}</el-button>
          <el-button size="small" :icon="Upload" @click="triggerImport">
            {{ t('importScenario') }}
          </el-button>
          <el-button
            size="small"
            :icon="Download"
            :disabled="!scenario"
            @click="exportScenario"
          >
            {{ t('exportScenario') }}
          </el-button>
          <el-button
            size="small"
            :icon="Edit"
            :disabled="!scenario"
            @click="openScenarioDialog('edit')"
          >
            {{ t('scenarioSettings') }}
          </el-button>
          <el-button
            size="small"
            type="danger"
            plain
            :icon="Delete"
            :disabled="!scenario"
            @click="onDeleteScenario"
          >
            {{ t('deleteScenario') }}
          </el-button>
        </div>
        <el-button
          size="small"
          class="full"
          :icon="Upload"
          :disabled="!scenario"
          @click="openSpaceTrackDialog"
        >
          {{ t('spaceTrackImport') }}
        </el-button>
        <input
          ref="importInput"
          type="file"
          accept="application/json,.json"
          class="file-input"
          @change="onImportChange"
        />

        <div class="panel-title objects-title">{{ t('objectsTitle') }}</div>
        <ObjectTree
          :satellites="scenario?.data.satellites ?? []"
          :stations="scenario?.data.ground_stations ?? []"
          :sensors="scenario?.data.sensors ?? []"
          :access-definitions="scenario?.data.access_definitions ?? []"
          :coverage-definitions="scenario?.data.coverage_definitions ?? []"
          :selected="selection"
          @select="onSelectObject"
          @add="openAddObject"
          @delete="onDeleteObject"
          @toggle="onToggleObject"
        />
      </aside>

      <section class="stage">
        <div class="stage-toolbar">
          <el-radio-group v-model="viewMode" size="small" class="view-switch">
            <el-radio-button value="3d">{{ t('view3d') }}</el-radio-button>
            <el-radio-button value="table">{{ t('viewTable') }}</el-radio-button>
            <el-radio-button value="track">{{ t('viewGroundTrack') }}</el-radio-button>
          </el-radio-group>
          <span class="frame-badge" :title="t('frameNote')">
            {{ t('referenceFrame') }}：{{ frameLabel }}
          </span>
          <span v-if="eopFallback" class="eop-badge" :title="timeNote || t('eopFallbackHint')">
            {{ t('eopFallback') }}
          </span>
          <span class="spacer" />
          <el-button
            size="small"
            :icon="Refresh"
            :loading="store.propagationBusy"
            @click="triggerPropagation"
          >
            {{ t('propagate') }}
          </el-button>
        </div>

        <div class="stage-body">
          <!-- 三维视图常驻挂载，切换时仅显示/隐藏，避免重建 Cesium Viewer。 -->
          <div v-show="viewMode === '3d'" ref="viewerHost" class="cesium-host" />
          <div v-if="viewMode === '3d'" class="viewport-tip">{{ t('viewportTip') }}</div>
          <div v-if="viewMode === '3d' && coverageLegend" class="coverage-legend">
            <div class="legend-title">{{ t('coverageLegend') }} · {{ coverageLegend.label }}</div>
            <div class="legend-bar" />
            <div class="legend-scale">
              <span>0</span>
              <span>{{ coverageLegend.max }}</span>
            </div>
            <div class="legend-note">{{ t('coverageLegendNote') }}</div>
          </div>

          <div v-if="viewMode === 'table'" class="result-view">
            <div class="result-head">
              <span class="result-title">{{ t('resultTableTitle') }}</span>
              <el-select v-model="tableSatelliteId" size="small" class="sat-select">
                <el-option
                  v-for="track in groundTracks"
                  :key="track.satellite_id"
                  :label="track.name"
                  :value="track.satellite_id"
                />
              </el-select>
            </div>
            <div v-if="activeTrack && activeTrack.samples.length > 0" class="result-table">
              <el-table
                :data="activeTrack.samples"
                size="small"
                height="100%"
                class="table"
                :row-class-name="tableRowClass"
              >
                <el-table-column :label="t('sampleTime')" min-width="168">
                  <template #default="{ row }">
                    {{ sampleClock(row.t_seconds) }}
                  </template>
                </el-table-column>
                <el-table-column :label="`${t('longitude')}（°）`" min-width="100">
                  <template #default="{ row }">
                    {{ row.longitude_deg.toFixed(3) }}
                  </template>
                </el-table-column>
                <el-table-column :label="`${t('latitude')}（°）`" min-width="100">
                  <template #default="{ row }">
                    {{ row.latitude_deg.toFixed(3) }}
                  </template>
                </el-table-column>
                <el-table-column :label="`${t('altitude')}（km）`" min-width="110">
                  <template #default="{ row }">
                    {{ row.altitude_km.toFixed(2) }}
                  </template>
                </el-table-column>
              </el-table>
            </div>
            <el-empty v-else :description="t('noTrack')" :image-size="64" />
            <div class="result-note">{{ t('frameNote') }}：{{ frameLabel }}</div>
          </div>

          <div v-if="viewMode === 'track'" class="track-view">
            <div class="track-canvas-wrap">
              <svg class="track-canvas" viewBox="0 0 360 180" preserveAspectRatio="xMidYMid meet">
                <rect x="0" y="0" width="360" height="180" class="track-bg" />
                <image
                  v-for="tile in baseMapTiles"
                  :key="tile.key"
                  :href="tile.href"
                  :x="tile.x"
                  :y="tile.y"
                  width="90"
                  height="90"
                  preserveAspectRatio="none"
                  class="track-tile"
                />
                <!-- 压暗底图，让轨道与标记保持高对比；不改变底图几何。 -->
                <rect x="0" y="0" width="360" height="180" class="track-dim" />
                <line
                  v-for="(line, index) in groundGridLines"
                  :key="`grid-${index}`"
                  :x1="line.x1"
                  :y1="line.y1"
                  :x2="line.x2"
                  :y2="line.y2"
                  :class="line.major ? 'grid-major' : 'grid-line'"
                />
                <template v-for="track in groundTrackPolylines" :key="track.satellite_id">
                  <polyline
                    v-for="(points, index) in track.segments"
                    :key="`${track.satellite_id}-${index}`"
                    :points="points"
                    :stroke="track.color"
                    class="track-path"
                  />
                </template>
                <template v-if="markerPosition">
                  <circle
                    :cx="markerPosition.x"
                    :cy="markerPosition.y"
                    r="6"
                    class="track-marker-halo"
                  />
                  <circle
                    :cx="markerPosition.x"
                    :cy="markerPosition.y"
                    r="2.6"
                    class="track-marker"
                  />
                </template>
              </svg>
              <div class="track-legend">
                <span v-for="track in groundTracks" :key="`legend-${track.satellite_id}`">
                  <i :style="{ background: track.color }" />{{ track.name }}
                </span>
                <span v-if="groundTracks.length === 0" class="empty">{{ t('noTrack') }}</span>
              </div>
            </div>

            <div class="track-coverage">
              <div class="section-title">{{ t('coverageSummary') }}</div>
              <template v-if="coverage">
                <div class="stats">
                  <div class="stat">
                    <span>{{ t('coverageRatio') }}</span>
                    <b>{{ (coverage.coverage_ratio * 100).toFixed(1) }}%</b>
                  </div>
                  <div class="stat">
                    <span>{{ t('coveredPoints') }}</span>
                    <b>{{ coverage.covered_points }} / {{ coverage.total_points }}</b>
                  </div>
                  <div class="stat">
                    <span>{{ t('coverageMeanRevisit') }}</span>
                    <b>{{ formatDuration(coverage.mean_revisit_seconds) }}</b>
                  </div>
                  <div class="stat">
                    <span>{{ t('coverageMaxRevisit') }}</span>
                    <b>{{ formatDuration(coverage.max_revisit_seconds) }}</b>
                  </div>
                  <div class="stat">
                    <span>{{ t('coverageNFoldRatio').replace('{n}', String(coverage.n_fold)) }}</span>
                    <b>{{ (coverage.n_fold_coverage_ratio * 100).toFixed(1) }}%</b>
                  </div>
                </div>
                <div class="coverage-meta">
                  <div class="hint-line">{{ t('coverageCaliberNote') }}</div>
                  <div class="hint-line">{{ t('frameNote') }}：{{ coverage.reference_frame || frameLabel }}</div>
                  <div class="hint-line">{{ t('viewportTip') }}</div>
                </div>
              </template>
              <div v-else class="coverage-empty">
                <b>{{ t('noCoverageResult') }}</b>
                <span>{{ t('coverageEmptyHint') }}</span>
              </div>
            </div>
          </div>
        </div>
      </section>

      <aside class="panel panel-right">
        <el-tabs v-model="activeTab" class="tabs">
          <el-tab-pane :label="t('tabProps')" name="props">
            <template v-if="selection && (selectedSatellite || selectedStation || selectedSensor)">
              <div class="prop-head">
                <span class="prop-name">{{ objectForm.name }}</span>
                <el-tag size="small" effect="plain">{{ selectionTypeLabel }}</el-tag>
              </div>

              <el-form label-position="top" size="small" class="form">
                <el-form-item :label="t('name')">
                  <el-input v-model="objectForm.name" />
                </el-form-item>
                <el-form-item :label="t('color')">
                  <el-color-picker v-model="objectForm.color" />
                </el-form-item>
                <el-form-item :label="t('enabled')">
                  <el-switch v-model="objectForm.enabled" />
                </el-form-item>

                <template v-if="selection.type === 'satellite'">
                  <el-form-item :label="t('tleLine1')">
                    <el-input v-model="objectForm.line1" type="textarea" :rows="2" class="mono" />
                  </el-form-item>
                  <el-form-item :label="t('tleLine2')">
                    <el-input v-model="objectForm.line2" type="textarea" :rows="2" class="mono" />
                  </el-form-item>
                  <div class="row">
                    <span>{{ t('noradId') }}</span>
                    <b>{{ selectedNorad }}</b>
                  </div>

                  <div class="section-title">{{ t('propagatorType') }}</div>
                  <el-form-item :label="t('propagatorType')">
                    <el-select v-model="objectForm.propagatorType" style="width: 100%">
                      <el-option :label="t('propagatorSgp4')" value="sgp4" />
                      <el-option :label="t('propagatorNumerical')" value="numerical" />
                    </el-select>
                  </el-form-item>
                  <div class="hint-line">{{ t('propagatorHint') }}</div>
                  <div class="grid2">
                    <el-form-item :label="t('massKg')">
                      <el-input-number
                        v-model="objectForm.massKg"
                        :min="0.01"
                        :max="100000"
                        :step="10"
                        controls-position="right"
                        style="width: 100%"
                      />
                    </el-form-item>
                    <el-form-item :label="t('areaM2')">
                      <el-input-number
                        v-model="objectForm.areaM2"
                        :min="0.001"
                        :max="1000"
                        :step="0.5"
                        controls-position="right"
                        style="width: 100%"
                      />
                    </el-form-item>
                    <el-form-item :label="t('dragCoefficient')">
                      <el-input-number
                        v-model="objectForm.dragCoefficient"
                        :min="0.5"
                        :max="10"
                        :step="0.1"
                        :precision="2"
                        controls-position="right"
                        style="width: 100%"
                      />
                    </el-form-item>
                    <el-form-item :label="t('integratorTolerance')">
                      <el-input-number
                        v-model="objectForm.integratorTolerance"
                        :min="1e-12"
                        :max="1e-3"
                        :step="1e-9"
                        :precision="12"
                        controls-position="right"
                        style="width: 100%"
                      />
                    </el-form-item>
                  </div>
                  <div class="switch-row">
                    <span>{{ t('enableJ2') }}</span>
                    <el-switch v-model="objectForm.enableJ2" />
                  </div>
                  <div class="switch-row">
                    <span>{{ t('enableDrag') }}</span>
                    <el-switch v-model="objectForm.enableDrag" />
                  </div>

                  <div class="section-title">{{ t('attitudeMode') }}</div>
                  <el-form-item :label="t('attitudeMode')">
                    <el-select v-model="objectForm.attitudeMode" style="width: 100%">
                      <el-option :label="t('attitudeNadir')" value="nadir" />
                      <el-option :label="t('attitudeSun')" value="sun" />
                      <el-option :label="t('attitudeFixed')" value="fixed" />
                    </el-select>
                  </el-form-item>
                  <div v-if="objectForm.attitudeMode === 'fixed'" class="grid3">
                    <el-form-item :label="t('attitudeRoll')">
                      <el-input-number
                        v-model="objectForm.attitudeRoll"
                        :min="-180"
                        :max="180"
                        :step="1"
                        :precision="2"
                        controls-position="right"
                        style="width: 100%"
                      />
                    </el-form-item>
                    <el-form-item :label="t('attitudePitch')">
                      <el-input-number
                        v-model="objectForm.attitudePitch"
                        :min="-180"
                        :max="180"
                        :step="1"
                        :precision="2"
                        controls-position="right"
                        style="width: 100%"
                      />
                    </el-form-item>
                    <el-form-item :label="t('attitudeYaw')">
                      <el-input-number
                        v-model="objectForm.attitudeYaw"
                        :min="-180"
                        :max="180"
                        :step="1"
                        :precision="2"
                        controls-position="right"
                        style="width: 100%"
                      />
                    </el-form-item>
                  </div>
                </template>

                <template v-else-if="selection.type === 'station'">
                  <el-form-item :label="t('latitude')">
                    <el-input-number
                      v-model="objectForm.latitude"
                      :min="-90"
                      :max="90"
                      :precision="4"
                      :step="0.1"
                      controls-position="right"
                      style="width: 100%"
                    />
                  </el-form-item>
                  <el-form-item :label="t('longitude')">
                    <el-input-number
                      v-model="objectForm.longitude"
                      :min="-180"
                      :max="180"
                      :precision="4"
                      :step="0.1"
                      controls-position="right"
                      style="width: 100%"
                    />
                  </el-form-item>
                  <el-form-item :label="t('altitudeKm')">
                    <el-input-number
                      v-model="objectForm.altitude"
                      :min="-1"
                      :max="10000"
                      :precision="3"
                      :step="0.1"
                      controls-position="right"
                      style="width: 100%"
                    />
                  </el-form-item>
                  <el-form-item :label="t('minElevation')">
                    <el-input-number
                      v-model="objectForm.minElevation"
                      :min="0"
                      :max="90"
                      :precision="2"
                      :step="0.5"
                      controls-position="right"
                      style="width: 100%"
                    />
                  </el-form-item>
                </template>

                <template v-else>
                  <el-form-item :label="t('sensorSatellite')">
                    <el-select v-model="objectForm.satelliteId" style="width: 100%">
                      <el-option
                        v-for="satellite in scenario?.data.satellites ?? []"
                        :key="satellite.id"
                        :label="satellite.name"
                        :value="satellite.id"
                      />
                    </el-select>
                  </el-form-item>
                  <el-form-item :label="t('sensorShape')">
                    <el-select v-model="objectForm.shape" style="width: 100%">
                      <el-option :label="t('sensorConical')" value="conical" />
                      <el-option :label="t('sensorRectangular')" value="rectangular" />
                    </el-select>
                  </el-form-item>
                  <el-form-item
                    v-if="objectForm.shape === 'conical'"
                    :label="t('sensorHalfAngle')"
                  >
                    <el-input-number
                      v-model="objectForm.halfAngle"
                      :min="0.1"
                      :max="90"
                      :precision="1"
                      :step="1"
                      controls-position="right"
                      style="width: 100%"
                    />
                  </el-form-item>
                  <template v-else>
                    <el-form-item :label="t('sensorHFov')">
                      <el-input-number
                        v-model="objectForm.hfov"
                        :min="0.1"
                        :max="180"
                        :precision="1"
                        :step="1"
                        controls-position="right"
                        style="width: 100%"
                      />
                    </el-form-item>
                    <el-form-item :label="t('sensorVFov')">
                      <el-input-number
                        v-model="objectForm.vfov"
                        :min="0.1"
                        :max="180"
                        :precision="1"
                        :step="1"
                        controls-position="right"
                        style="width: 100%"
                      />
                    </el-form-item>
                  </template>
                  <el-form-item :label="t('sensorPointing')">
                    <el-select v-model="objectForm.pointingMode" style="width: 100%">
                      <el-option :label="t('sensorNadir')" value="nadir" />
                      <el-option :label="t('sensorFixed')" value="fixed" />
                      <el-option :label="t('sensorTarget')" value="target" />
                      <el-option :label="t('sensorBody')" value="body" />
                    </el-select>
                  </el-form-item>
                  <template v-if="objectForm.pointingMode === 'fixed'">
                    <el-form-item :label="t('sensorFixedAzimuth')">
                      <el-input-number
                        v-model="objectForm.fixedAzimuth"
                        :min="0"
                        :max="360"
                        :precision="1"
                        :step="1"
                        controls-position="right"
                        style="width: 100%"
                      />
                    </el-form-item>
                    <el-form-item :label="t('sensorOffNadir')">
                      <el-input-number
                        v-model="objectForm.offNadir"
                        :min="0"
                        :max="180"
                        :precision="1"
                        :step="1"
                        controls-position="right"
                        style="width: 100%"
                      />
                    </el-form-item>
                  </template>
                  <el-form-item
                    v-else-if="objectForm.pointingMode === 'target'"
                    :label="t('sensorTargetStation')"
                  >
                    <el-select v-model="objectForm.targetStationId" style="width: 100%">
                      <el-option
                        v-for="station in scenario?.data.ground_stations ?? []"
                        :key="station.id"
                        :label="station.name"
                        :value="station.id"
                      />
                    </el-select>
                  </el-form-item>
                  <template v-if="objectForm.pointingMode === 'body'">
                    <el-form-item :label="t('sensorBodyBoresight')">
                      <div class="grid3">
                        <el-input-number
                          v-model="objectForm.bodyBoresightX"
                          :step="0.1"
                          :precision="3"
                          controls-position="right"
                          style="width: 100%"
                        />
                        <el-input-number
                          v-model="objectForm.bodyBoresightY"
                          :step="0.1"
                          :precision="3"
                          controls-position="right"
                          style="width: 100%"
                        />
                        <el-input-number
                          v-model="objectForm.bodyBoresightZ"
                          :step="0.1"
                          :precision="3"
                          controls-position="right"
                          style="width: 100%"
                        />
                      </div>
                    </el-form-item>
                    <div class="hint-line">{{ t('sensorBodyHint') }}</div>
                  </template>
                  <el-form-item :label="t('sensorMaxRange')">
                    <el-input-number
                      v-model="objectForm.maxRange"
                      :min="1"
                      :max="100000"
                      :step="100"
                      controls-position="right"
                      style="width: 100%"
                    />
                  </el-form-item>
                </template>
              </el-form>

              <div class="prop-actions">
                <el-button
                  type="primary"
                  size="small"
                  :loading="store.saving"
                  @click="onSaveObject"
                >
                  {{ t('save') }}
                </el-button>
                <el-button size="small" :icon="Aim" @click="onLocateObject">
                  {{ t('locate') }}
                </el-button>
                <el-button
                  size="small"
                  type="danger"
                  plain
                  :icon="Delete"
                  @click="onDeleteObject(selection)"
                >
                  {{ t('delete') }}
                </el-button>
              </div>
            </template>
            <el-empty v-else :description="t('selectObjectHint')" :image-size="64" />
          </el-tab-pane>

          <el-tab-pane :label="t('tabAccess')" name="access">
            <div class="section-title">{{ t('accessAnalysis') }}</div>
            <div class="access-def-bar">
              <el-select
                v-model="accessForm.definitionId"
                clearable
                :placeholder="t('accessDefinitionPlaceholder')"
                size="small"
                class="access-def-select"
                @change="onPickAccessDefinition"
              >
                <el-option
                  v-for="definition in accessDefinitions"
                  :key="definition.id"
                  :label="definition.name"
                  :value="definition.id"
                />
              </el-select>
              <el-button size="small" :icon="Plus" @click="newAccessDefinition">
                {{ t('new') }}
              </el-button>
            </div>
            <el-form label-position="top" size="small" class="form">
              <el-form-item :label="t('accessName')">
                <el-input v-model="accessForm.name" :placeholder="t('accessNamePlaceholder')" />
              </el-form-item>
              <div class="grid2">
                <el-form-item :label="t('accessFrom')">
                  <el-select v-model="accessForm.fromKind" style="width: 100%">
                    <el-option
                      v-for="option in accessKindOptions"
                      :key="option.value"
                      :label="option.label"
                      :value="option.value"
                    />
                  </el-select>
                </el-form-item>
                <el-form-item :label="t('accessParticipant')">
                  <el-select v-model="accessForm.fromId" style="width: 100%">
                    <el-option
                      v-for="item in accessFromOptions"
                      :key="item.id"
                      :label="item.name"
                      :value="item.id"
                    />
                  </el-select>
                </el-form-item>
              </div>
              <div class="grid2">
                <el-form-item :label="t('accessTo')">
                  <el-select v-model="accessForm.toKind" style="width: 100%">
                    <el-option
                      v-for="option in accessKindOptions"
                      :key="option.value"
                      :label="option.label"
                      :value="option.value"
                    />
                  </el-select>
                </el-form-item>
                <el-form-item :label="t('accessParticipant')">
                  <el-select v-model="accessForm.toId" style="width: 100%">
                    <el-option
                      v-for="item in accessToOptions"
                      :key="item.id"
                      :label="item.name"
                      :value="item.id"
                    />
                  </el-select>
                </el-form-item>
              </div>
              <el-form-item :label="t('accessStart')">
                <el-date-picker
                  v-model="accessForm.start"
                  type="datetime"
                  :clearable="false"
                  style="width: 100%"
                />
              </el-form-item>
              <el-form-item :label="t('accessEnd')">
                <el-date-picker
                  v-model="accessForm.end"
                  type="datetime"
                  :clearable="false"
                  style="width: 100%"
                />
              </el-form-item>
              <el-form-item :label="t('accessStep')">
                <el-input-number
                  v-model="accessForm.stepSeconds"
                  :min="1"
                  :max="600"
                  :step="5"
                  controls-position="right"
                  style="width: 100%"
                />
              </el-form-item>
              <el-form-item :label="t('accessMinElevation')">
                <el-input-number
                  v-model="accessForm.minElevation"
                  :min="0"
                  :max="90"
                  :precision="2"
                  :step="0.5"
                  :disabled="
                    accessForm.fromKind !== 'ground_station' &&
                    accessForm.toKind !== 'ground_station'
                  "
                  controls-position="right"
                  style="width: 100%"
                />
              </el-form-item>
              <div class="grid2">
                <el-form-item :label="t('accessAzimuthMin')">
                  <el-input v-model="accessForm.azimuthMin" placeholder="—" />
                </el-form-item>
                <el-form-item :label="t('accessAzimuthMax')">
                  <el-input v-model="accessForm.azimuthMax" placeholder="—" />
                </el-form-item>
              </div>
              <div class="hint-line">{{ t('accessAzimuthHint') }}</div>
              <div class="grid2">
                <el-form-item :label="t('accessMinRange')">
                  <el-input v-model="accessForm.minRange" placeholder="—" />
                </el-form-item>
                <el-form-item :label="t('accessMaxRange')">
                  <el-input v-model="accessForm.maxRange" placeholder="—" />
                </el-form-item>
              </div>
              <el-form-item :label="t('accessLighting')">
                <el-select v-model="accessForm.lighting" style="width: 100%">
                  <el-option :label="t('lightingNone')" value="none" />
                  <el-option :label="t('lightingSunlight')" value="sunlight" />
                  <el-option :label="t('lightingUmbra')" value="umbra" />
                </el-select>
              </el-form-item>
              <el-form-item :label="t('accessOcclusion')">
                <el-switch v-model="accessForm.occludeEarth" />
                <span class="hint-inline">{{ t('accessOcclusionHint') }}</span>
              </el-form-item>
            </el-form>
            <div class="access-actions">
              <el-button
                type="primary"
                size="small"
                :loading="store.accessBusy"
                @click="onComputeAccess"
              >
                {{ store.accessBusy ? t('computingAccess') : t('computeAccess') }}
              </el-button>
              <el-button size="small" :loading="store.saving" @click="onSaveAccessDefinition">
                {{ t('save') }}
              </el-button>
              <el-button
                size="small"
                type="danger"
                plain
                :disabled="!accessForm.definitionId"
                @click="onDeleteAccessDefinition(accessForm.definitionId)"
              >
                {{ t('delete') }}
              </el-button>
            </div>

            <el-alert
              v-if="accessJob?.status === 'failed'"
              type="error"
              :closable="false"
              class="job-error"
              :title="accessJob.error ?? t('accessFailed')"
            />

            <template v-if="accessReport">
              <div class="section-title">{{ t('accessResult') }}</div>
              <div class="access-participants">{{ accessParticipantLabel(accessReport) }}</div>
              <div class="stats">
                <div class="stat">
                  <span>{{ t('windowCount') }}</span>
                  <b>{{ accessReport.window_count }}</b>
                </div>
                <div class="stat">
                  <span>{{ t('totalDuration') }}</span>
                  <b>{{ formatDuration(accessReport.total_duration_seconds) }}</b>
                </div>
                <div class="stat">
                  <span>{{ t('longestWindow') }}</span>
                  <b>{{ formatDuration(accessReport.longest_window_seconds) }}</b>
                </div>
              </div>

              <div v-if="accessReport.constraints.length > 0" class="constraint-row">
                <span class="constraint-label">{{ t('accessConstraints') }}</span>
                <el-tag
                  v-for="constraint in accessReport.constraints"
                  :key="constraint"
                  size="small"
                  effect="plain"
                >
                  {{ constraintLabel(constraint) }}
                </el-tag>
              </div>

              <div v-if="accessCurve" class="access-curve">
                <svg viewBox="0 0 100 100" preserveAspectRatio="none">
                  <polyline class="curve-range" :points="accessCurve.rangePath" />
                  <polyline
                    v-if="accessCurve.hasElevation"
                    class="curve-elevation"
                    :points="accessCurve.elevationPath"
                  />
                </svg>
                <div class="curve-legend">
                  <span class="legend-range">{{ t('accessCurveRange') }}</span>
                  <span v-if="accessCurve.hasElevation" class="legend-elevation">
                    {{ t('accessCurveElevation') }}
                  </span>
                </div>
              </div>

              <el-table
                :data="accessReport.windows"
                size="small"
                height="230"
                class="table"
              >
                <el-table-column prop="index" :label="t('windowIndex')" width="48" />
                <el-table-column :label="t('windowStart')" min-width="150">
                  <template #default="{ row }">
                    {{ formatBeijingDateTime(row.start_utc) }}
                  </template>
                </el-table-column>
                <el-table-column :label="t('windowEnd')" min-width="150">
                  <template #default="{ row }">
                    {{ formatBeijingDateTime(row.end_utc) }}
                  </template>
                </el-table-column>
                <el-table-column :label="t('windowDuration')" width="86">
                  <template #default="{ row }">
                    {{ formatDuration(row.duration_seconds) }}
                  </template>
                </el-table-column>
                <el-table-column :label="t('windowMaxElevation')" width="86">
                  <template #default="{ row }">
                    {{ row.max_elevation_deg.toFixed(1) }}°
                  </template>
                </el-table-column>
                <el-table-column :label="t('windowRange')" width="110">
                  <template #default="{ row }">
                    {{ row.min_range_km.toFixed(0) }}–{{ row.max_range_km.toFixed(0) }} km
                  </template>
                </el-table-column>
              </el-table>

              <el-button size="small" :icon="Download" class="full" @click="onExportCsv">
                {{ t('exportCsv') }}
              </el-button>
            </template>
            <el-empty v-else :description="t('noAccessResult')" :image-size="56" />
          </el-tab-pane>

          <el-tab-pane :label="t('tabCoverage')" name="coverage">
            <div class="section-title">{{ t('coverageAnalysis') }}</div>
            <div class="access-def-bar">
              <el-select
                v-model="coverageForm.definitionId"
                clearable
                :placeholder="t('coverageDefinitionPlaceholder')"
                size="small"
                class="access-def-select"
                @change="onPickCoverageDefinition"
              >
                <el-option
                  v-for="definition in coverageDefinitions"
                  :key="definition.id"
                  :label="definition.name"
                  :value="definition.id"
                />
              </el-select>
              <el-button size="small" :icon="Plus" @click="newCoverageDefinition">
                {{ t('new') }}
              </el-button>
            </div>
            <el-form label-position="top" size="small" class="form">
              <el-form-item :label="t('coverageName')">
                <el-input
                  v-model="coverageForm.name"
                  :placeholder="t('coverageNamePlaceholder')"
                />
              </el-form-item>
              <el-form-item :label="t('coverageAssets')">
                <el-select
                  v-model="coverageForm.assetKeys"
                  multiple
                  collapse-tags
                  collapse-tags-tooltip
                  :placeholder="t('coverageAssetsPlaceholder')"
                  style="width: 100%"
                >
                  <el-option
                    v-for="option in coverageAssetOptions"
                    :key="option.key"
                    :label="option.label"
                    :value="option.key"
                    :disabled="option.disabled"
                  />
                </el-select>
              </el-form-item>
              <div class="hint-line">{{ t('coverageAssetHint') }}</div>
              <div class="grid2">
                <el-form-item :label="t('coverageMinLat')">
                  <el-input-number
                    v-model="coverageForm.minLatitude"
                    :min="-90"
                    :max="90"
                    :precision="2"
                    controls-position="right"
                    style="width: 100%"
                  />
                </el-form-item>
                <el-form-item :label="t('coverageMaxLat')">
                  <el-input-number
                    v-model="coverageForm.maxLatitude"
                    :min="-90"
                    :max="90"
                    :precision="2"
                    controls-position="right"
                    style="width: 100%"
                  />
                </el-form-item>
                <el-form-item :label="t('coverageMinLon')">
                  <el-input-number
                    v-model="coverageForm.minLongitude"
                    :min="-180"
                    :max="180"
                    :precision="2"
                    controls-position="right"
                    style="width: 100%"
                  />
                </el-form-item>
                <el-form-item :label="t('coverageMaxLon')">
                  <el-input-number
                    v-model="coverageForm.maxLongitude"
                    :min="-180"
                    :max="180"
                    :precision="2"
                    controls-position="right"
                    style="width: 100%"
                  />
                </el-form-item>
              </div>
              <div class="grid2">
                <el-form-item :label="t('coverageGridStep')">
                  <el-input-number
                    v-model="coverageForm.gridStep"
                    :min="0.1"
                    :max="30"
                    :step="1"
                    :precision="1"
                    controls-position="right"
                    style="width: 100%"
                  />
                </el-form-item>
                <el-form-item :label="t('coveragePointCount')">
                  <el-input
                    :model-value="`${coveragePointEstimate} / ${MAX_COVERAGE_POINTS}`"
                    readonly
                  />
                </el-form-item>
              </div>
              <div
                class="hint-line"
                :class="{ 'over-limit': coveragePointEstimate > MAX_COVERAGE_POINTS }"
              >
                {{ t('coveragePointHint') }}
              </div>
              <el-form-item :label="t('accessStart')">
                <el-date-picker
                  v-model="coverageForm.start"
                  type="datetime"
                  :clearable="false"
                  style="width: 100%"
                />
              </el-form-item>
              <el-form-item :label="t('accessEnd')">
                <el-date-picker
                  v-model="coverageForm.end"
                  type="datetime"
                  :clearable="false"
                  style="width: 100%"
                />
              </el-form-item>
              <div class="hint-line">{{ t('coverageTimeHint') }}</div>
              <div class="grid2">
                <el-form-item :label="t('coverageStep')">
                  <el-input-number
                    v-model="coverageForm.stepSeconds"
                    :min="1"
                    :max="3600"
                    :step="10"
                    controls-position="right"
                    style="width: 100%"
                  />
                </el-form-item>
                <el-form-item :label="t('coverageMinElevation')">
                  <el-input-number
                    v-model="coverageForm.minElevation"
                    :min="0"
                    :max="90"
                    :precision="2"
                    :step="0.5"
                    controls-position="right"
                    style="width: 100%"
                  />
                </el-form-item>
              </div>
              <div class="grid2">
                <el-form-item :label="t('coverageNFold')">
                  <el-input-number
                    v-model="coverageForm.nFold"
                    :min="1"
                    :max="Math.max(1, coverageForm.assetKeys.length)"
                    controls-position="right"
                    style="width: 100%"
                  />
                </el-form-item>
                <el-form-item :label="t('accessLighting')">
                  <el-select v-model="coverageForm.lighting" style="width: 100%">
                    <el-option :label="t('lightingNone')" value="none" />
                    <el-option :label="t('lightingSunlight')" value="sunlight" />
                    <el-option :label="t('lightingUmbra')" value="umbra" />
                  </el-select>
                </el-form-item>
              </div>
              <div class="grid2">
                <el-form-item :label="t('accessMinRange')">
                  <el-input v-model="coverageForm.minRange" placeholder="—" />
                </el-form-item>
                <el-form-item :label="t('accessMaxRange')">
                  <el-input v-model="coverageForm.maxRange" placeholder="—" />
                </el-form-item>
              </div>
              <el-form-item :label="t('accessOcclusion')">
                <el-switch v-model="coverageForm.occludeEarth" />
                <span class="hint-inline">{{ t('accessOcclusionHint') }}</span>
              </el-form-item>
            </el-form>
            <div class="access-actions">
              <el-button
                type="primary"
                size="small"
                :loading="store.coverageBusy"
                @click="onComputeCoverage"
              >
                {{ store.coverageBusy ? t('computingCoverage') : t('computeCoverage') }}
              </el-button>
              <el-button size="small" :loading="store.saving" @click="onSaveCoverageDefinition">
                {{ t('save') }}
              </el-button>
              <el-button
                size="small"
                type="danger"
                plain
                :disabled="!coverageForm.definitionId"
                @click="onDeleteCoverageDefinition(coverageForm.definitionId)"
              >
                {{ t('delete') }}
              </el-button>
            </div>

            <el-alert
              v-if="coverageJob?.status === 'failed'"
              type="error"
              :closable="false"
              class="job-error"
              :title="coverageJob.error ?? t('coverageFailed')"
            />

            <template v-if="coverage">
              <div class="section-title">{{ t('coverageResult') }}</div>
              <div class="access-participants">
                {{ coverage.asset_names.join('、') || coverage.satellite_names.join('、') }}
              </div>
              <div class="stats">
                <div class="stat">
                  <span>{{ t('coverageRatio') }}</span>
                  <b>{{ (coverage.coverage_ratio * 100).toFixed(1) }}%</b>
                </div>
                <div class="stat">
                  <span>{{ t('coveredPoints') }}</span>
                  <b>{{ coverage.covered_points }} / {{ coverage.total_points }}</b>
                </div>
              </div>
              <div class="stats">
                <div class="stat">
                  <span>{{ t('coverageMeanRevisit') }}</span>
                  <b>{{ formatDuration(coverage.mean_revisit_seconds) }}</b>
                </div>
                <div class="stat">
                  <span>{{ t('coverageMaxRevisit') }}</span>
                  <b>{{ formatDuration(coverage.max_revisit_seconds) }}</b>
                </div>
              </div>
              <div class="stats">
                <div class="stat">
                  <span>{{ t('coverageNFoldRatio').replace('{n}', String(coverage.n_fold)) }}</span>
                  <b>{{ (coverage.n_fold_coverage_ratio * 100).toFixed(1) }}%</b>
                </div>
                <div class="stat">
                  <span>{{ t('coverageNFoldTimeRatio') }}</span>
                  <b>{{ (coverage.n_fold_time_ratio * 100).toFixed(1) }}%</b>
                </div>
              </div>
              <div class="hint-line">{{ t('coverageCaliberNote') }}</div>

              <div v-if="coverageConstraintLabels.length" class="constraint-row">
                <span class="constraint-label">{{ t('accessConstraints') }}</span>
                <el-tag
                  v-for="(label, index) in coverageConstraintLabels"
                  :key="`${coverage.constraints[index]}-${index}`"
                  size="small"
                  effect="plain"
                >
                  {{ label }}
                </el-tag>
              </div>

              <div class="coverage-metric-bar">
                <span class="constraint-label">{{ t('coverageMetric') }}</span>
                <el-radio-group v-model="coverageMetric" size="small">
                  <el-radio-button value="visible">{{ t('coverageMetricVisible') }}</el-radio-button>
                  <el-radio-button value="revisit">{{ t('coverageMetricRevisit') }}</el-radio-button>
                  <el-radio-button value="n_fold">{{ t('coverageMetricNFold') }}</el-radio-button>
                </el-radio-group>
              </div>
              <div v-if="coverageLegend" class="coverage-legend-inline">
                <span class="legend-gradient" />
                <span>0</span>
                <span>{{ coverageLegend.max }}</span>
                <span class="legend-label">{{ coverageLegend.label }}</span>
                <span class="legend-note">{{ t('coverageLegendNote') }}</span>
              </div>

              <div v-if="coverageCurve" class="access-curve coverage-curve">
                <svg viewBox="0 0 100 100" preserveAspectRatio="none">
                  <polygon class="coverage-area" :points="coverageCurve.area" />
                  <polyline class="coverage-line" :points="coverageCurve.line" />
                </svg>
                <div class="curve-legend">
                  <span class="legend-coverage">{{ t('coverageCurveLabel') }}</span>
                </div>
              </div>

              <el-table
                :data="coverageTablePoints"
                size="small"
                height="230"
                class="table"
                highlight-current-row
                :row-class-name="coverageRowClass"
                @row-click="onSelectCoveragePoint"
              >
                <el-table-column :label="`${t('latitude')}（°）`" width="86">
                  <template #default="{ row }">
                    {{ row.latitude_deg.toFixed(2) }}
                  </template>
                </el-table-column>
                <el-table-column :label="`${t('longitude')}（°）`" width="90">
                  <template #default="{ row }">
                    {{ row.longitude_deg.toFixed(2) }}
                  </template>
                </el-table-column>
                <el-table-column :label="t('coverageCovered')" width="70">
                  <template #default="{ row }">
                    <el-tag size="small" :type="row.covered ? 'success' : 'info'">
                      {{ row.covered ? t('coverageCoveredYes') : t('coverageCoveredNo') }}
                    </el-tag>
                  </template>
                </el-table-column>
                <el-table-column prop="max_fold" :label="t('coverageMaxFold')" width="80" />
                <el-table-column :label="t('coverageVisibleSeconds')" width="86">
                  <template #default="{ row }">
                    {{ formatDuration(row.visible_seconds) }}
                  </template>
                </el-table-column>
                <el-table-column :label="t('coverageMaxRevisit')" width="92">
                  <template #default="{ row }">
                    {{ formatDuration(row.max_revisit_seconds) }}
                  </template>
                </el-table-column>
                <el-table-column :label="t('coverageMetricNFold')" width="92">
                  <template #default="{ row }">
                    {{ formatDuration(row.n_fold_seconds) }}
                  </template>
                </el-table-column>
                <el-table-column prop="access_count" :label="t('coverageAccessCount')" width="72" />
              </el-table>
              <div class="hint-line">
                {{ t('coverageTableHint') }}
                <template v-if="selectedCoveragePoint">
                  · {{ t('coverageSelectedPoint') }}
                  {{ selectedCoveragePoint.latitude_deg.toFixed(2) }},
                  {{ selectedCoveragePoint.longitude_deg.toFixed(2) }}
                  · {{ selectedCoveragePoint.intervals.length }} {{ t('coverageIntervals') }}
                </template>
              </div>

              <el-button
                size="small"
                :icon="Download"
                class="full"
                @click="onExportCoverageCsv"
              >
                {{ t('exportCsv') }}
              </el-button>
            </template>
            <el-empty v-else :description="t('noCoverageResult')" :image-size="56" />
          </el-tab-pane>

          <el-tab-pane :label="t('tabPropagation')" name="propagation">
            <PropagationPanel />
          </el-tab-pane>

          <el-tab-pane :label="t('tabLink')" name="link">
            <LinkPanel />
          </el-tab-pane>

          <el-tab-pane :label="t('tabConstellation')" name="constellation">
            <ConstellationPanel @show-coverage="onShowCoverage" />
          </el-tab-pane>

          <el-tab-pane :label="t('tabRadar')" name="radar">
            <RadarPanel @show-radar="onShowRadar" />
          </el-tab-pane>

          <el-tab-pane :label="t('tabReport')" name="report">
            <ReportPanel />
          </el-tab-pane>

          <el-tab-pane :label="t('tabEnvironment')" name="environment">
            <EnvironmentPanel />
          </el-tab-pane>

          <el-tab-pane :label="t('tabAi')" name="ai">
            <AiPanel :active="activeTab === 'ai'" />
          </el-tab-pane>

          <el-tab-pane :label="t('tabTasks')" name="tasks">
            <TaskPanel :active="activeTab === 'tasks'" />
          </el-tab-pane>

          <el-tab-pane :label="t('tabCollab')" name="collab">
            <CollabPanel :active="activeTab === 'collab'" />
          </el-tab-pane>

          <el-tab-pane :label="t('tabOrg')" name="org">
            <OrgPanel :active="activeTab === 'org'" />
          </el-tab-pane>
        </el-tabs>
      </aside>

      <footer class="timeline-bar">
        <template v-if="playback">
          <el-button
            circle
            size="small"
            :icon="playing ? VideoPause : VideoPlay"
            @click="togglePlayback"
          />
          <span class="clock">{{ currentClock }}</span>
          <div class="timeline-track">
            <el-slider
              v-model="playhead"
              class="slider"
              :min="0"
              :max="playbackDuration"
              :step="1"
              :show-tooltip="false"
            />
            <div v-if="accessWindowBands.length" class="access-bands">
              <span
                v-for="band in accessWindowBands"
                :key="band.index"
                class="access-band"
                :class="{ active: band.active }"
                :style="{ left: `${band.left}%`, width: `${band.right - band.left}%` }"
                :title="band.title"
                @click="seekAccessWindow(band.startSeconds)"
              />
            </div>
            <div v-if="linkWindowBands.length" class="access-bands link-bands">
              <span
                v-for="band in linkWindowBands"
                :key="`link-${band.index}`"
                class="access-band link-band"
                :class="{ active: band.active }"
                :style="{ left: `${band.left}%`, width: `${band.right - band.left}%` }"
                :title="band.title"
                @click="seekAccessWindow(band.startSeconds)"
              />
            </div>
            <div v-if="radarWindowBands.length" class="access-bands radar-bands">
              <span
                v-for="band in radarWindowBands"
                :key="`radar-${band.index}`"
                class="access-band radar-band"
                :class="{ active: band.active }"
                :style="{ left: `${band.left}%`, width: `${band.right - band.left}%` }"
                :title="band.title"
                @click="seekAccessWindow(band.startSeconds)"
              />
            </div>
            <div v-if="coverageAnalysisBand" class="coverage-bands">
              <span
                class="coverage-window-band"
                :style="{
                  left: `${coverageAnalysisBand.left}%`,
                  width: `${coverageAnalysisBand.right - coverageAnalysisBand.left}%`
                }"
                :title="t('coverageAnalysisWindow')"
              />
            </div>
            <div v-if="coverageIntervalBands.length" class="coverage-bands">
              <span
                v-for="band in coverageIntervalBands"
                :key="band.index"
                class="coverage-interval-band"
                :style="{ left: `${band.left}%`, width: `${band.right - band.left}%` }"
                :title="`#${band.index + 1}`"
                @click="seekCoverageInterval(band.startSeconds)"
              />
            </div>
          </div>
          <span
            v-if="linkWindowBands.length || radarWindowBands.length"
            class="band-legend"
            :title="`${bandLegend}（${t('timelineSourceNote')}）`"
          >
            {{ bandLegend }}（{{ t('timelineSourceNote') }}）
          </span>
          <span class="duration">{{ formatDuration(playhead) }} / {{ formatDuration(playbackDuration) }}</span>
          <el-select v-model="speed" size="small" class="speed">
            <el-option label="1×" :value="1" />
            <el-option label="10×" :value="10" />
            <el-option label="60×" :value="60" />
            <el-option label="300×" :value="300" />
          </el-select>
        </template>
        <div v-else class="timeline-empty">
          <span>{{ scenario ? t('noTrack') : t('noScenario') }}</span>
          <el-button
            size="small"
            :icon="Refresh"
            :loading="store.propagationBusy"
            :disabled="!scenario"
            @click="triggerPropagation"
          >
            {{ t('propagate') }}
          </el-button>
        </div>
      </footer>
    </main>

    <el-dialog
      v-model="scenarioDialog.visible"
      :title="scenarioDialog.mode === 'create' ? t('newScenario') : t('scenarioSettings')"
      width="460px"
    >
      <el-form label-position="top" size="small" class="form">
        <el-form-item :label="t('scenarioName')">
          <el-input v-model="scenarioDialog.name" />
        </el-form-item>
        <el-form-item :label="t('scenarioDescription')">
          <el-input v-model="scenarioDialog.description" type="textarea" :rows="3" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button size="small" @click="scenarioDialog.visible = false">
          {{ t('cancel') }}
        </el-button>
        <el-button size="small" type="primary" @click="submitScenarioDialog">
          {{ t('save') }}
        </el-button>
      </template>
    </el-dialog>

    <el-dialog v-model="objectDialog.visible" :title="addDialogTitle" width="520px">
      <el-form label-position="top" size="small" class="form">
        <el-form-item :label="t('name')">
          <el-input v-model="objectDialog.name" />
        </el-form-item>
        <el-form-item :label="t('color')">
          <el-color-picker v-model="objectDialog.color" />
        </el-form-item>

        <template v-if="objectDialog.type === 'satellite'">
          <el-form-item :label="t('tleLine1')">
            <el-input v-model="objectDialog.line1" type="textarea" :rows="2" class="mono" />
          </el-form-item>
          <el-form-item :label="t('tleLine2')">
            <el-input v-model="objectDialog.line2" type="textarea" :rows="2" class="mono" />
          </el-form-item>
        </template>

        <template v-else-if="objectDialog.type === 'station'">
          <el-form-item :label="t('latitude')">
            <el-input-number
              v-model="objectDialog.latitude"
              :min="-90"
              :max="90"
              :precision="4"
              :step="0.1"
              controls-position="right"
              style="width: 100%"
            />
          </el-form-item>
          <el-form-item :label="t('longitude')">
            <el-input-number
              v-model="objectDialog.longitude"
              :min="-180"
              :max="180"
              :precision="4"
              :step="0.1"
              controls-position="right"
              style="width: 100%"
            />
          </el-form-item>
          <el-form-item :label="t('altitudeKm')">
            <el-input-number
              v-model="objectDialog.altitude"
              :min="-1"
              :max="10000"
              :precision="3"
              :step="0.1"
              controls-position="right"
              style="width: 100%"
            />
          </el-form-item>
          <el-form-item :label="t('minElevation')">
            <el-input-number
              v-model="objectDialog.minElevation"
              :min="0"
              :max="90"
              :precision="2"
              :step="0.5"
              controls-position="right"
              style="width: 100%"
            />
          </el-form-item>
        </template>

        <template v-else>
          <el-form-item :label="t('sensorSatellite')">
            <el-select v-model="objectDialog.satelliteId" style="width: 100%">
              <el-option
                v-for="satellite in scenario?.data.satellites ?? []"
                :key="satellite.id"
                :label="satellite.name"
                :value="satellite.id"
              />
            </el-select>
          </el-form-item>
          <el-form-item :label="t('sensorShape')">
            <el-select v-model="objectDialog.shape" style="width: 100%">
              <el-option :label="t('sensorConical')" value="conical" />
              <el-option :label="t('sensorRectangular')" value="rectangular" />
            </el-select>
          </el-form-item>
          <el-form-item v-if="objectDialog.shape === 'conical'" :label="t('sensorHalfAngle')">
            <el-input-number
              v-model="objectDialog.halfAngle"
              :min="0.1"
              :max="90"
              :precision="1"
              :step="1"
              controls-position="right"
              style="width: 100%"
            />
          </el-form-item>
          <template v-else>
            <el-form-item :label="t('sensorHFov')">
              <el-input-number
                v-model="objectDialog.hfov"
                :min="0.1"
                :max="180"
                :precision="1"
                :step="1"
                controls-position="right"
                style="width: 100%"
              />
            </el-form-item>
            <el-form-item :label="t('sensorVFov')">
              <el-input-number
                v-model="objectDialog.vfov"
                :min="0.1"
                :max="180"
                :precision="1"
                :step="1"
                controls-position="right"
                style="width: 100%"
              />
            </el-form-item>
          </template>
          <el-form-item :label="t('sensorPointing')">
            <el-select v-model="objectDialog.pointingMode" style="width: 100%">
              <el-option :label="t('sensorNadir')" value="nadir" />
              <el-option :label="t('sensorFixed')" value="fixed" />
              <el-option :label="t('sensorTarget')" value="target" />
              <el-option :label="t('sensorBody')" value="body" />
            </el-select>
          </el-form-item>
          <template v-if="objectDialog.pointingMode === 'fixed'">
            <el-form-item :label="t('sensorFixedAzimuth')">
              <el-input-number
                v-model="objectDialog.fixedAzimuth"
                :min="0"
                :max="360"
                :precision="1"
                :step="1"
                controls-position="right"
                style="width: 100%"
              />
            </el-form-item>
            <el-form-item :label="t('sensorOffNadir')">
              <el-input-number
                v-model="objectDialog.offNadir"
                :min="0"
                :max="180"
                :precision="1"
                :step="1"
                controls-position="right"
                style="width: 100%"
              />
            </el-form-item>
          </template>
          <el-form-item
            v-else-if="objectDialog.pointingMode === 'target'"
            :label="t('sensorTargetStation')"
          >
            <el-select v-model="objectDialog.targetStationId" style="width: 100%">
              <el-option
                v-for="station in scenario?.data.ground_stations ?? []"
                :key="station.id"
                :label="station.name"
                :value="station.id"
              />
            </el-select>
          </el-form-item>
          <template v-if="objectDialog.pointingMode === 'body'">
            <el-form-item :label="t('sensorBodyBoresight')">
              <div class="grid3">
                <el-input-number
                  v-model="objectDialog.bodyBoresightX"
                  :step="0.1"
                  :precision="3"
                  controls-position="right"
                  style="width: 100%"
                />
                <el-input-number
                  v-model="objectDialog.bodyBoresightY"
                  :step="0.1"
                  :precision="3"
                  controls-position="right"
                  style="width: 100%"
                />
                <el-input-number
                  v-model="objectDialog.bodyBoresightZ"
                  :step="0.1"
                  :precision="3"
                  controls-position="right"
                  style="width: 100%"
                />
              </div>
            </el-form-item>
            <div class="hint-line">{{ t('sensorBodyHint') }}</div>
          </template>
          <el-form-item :label="t('sensorMaxRange')">
            <el-input-number
              v-model="objectDialog.maxRange"
              :min="1"
              :max="100000"
              :step="100"
              controls-position="right"
              style="width: 100%"
            />
          </el-form-item>
        </template>
      </el-form>
      <template #footer>
        <el-button size="small" @click="objectDialog.visible = false">
          {{ t('cancel') }}
        </el-button>
        <el-button
          size="small"
          type="primary"
          :loading="store.saving"
          @click="submitAddObject"
        >
          {{ t('save') }}
        </el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="spaceTrackDialog.visible"
      :title="t('spaceTrackTitle')"
      width="620px"
    >
      <el-form label-position="top" size="small" class="form">
        <el-form-item :label="t('noradId')">
          <el-input
            v-model="spaceTrackDialog.noradInput"
            :placeholder="t('spaceTrackNoradHint')"
          />
        </el-form-item>
        <div class="hint-line">{{ t('spaceTrackNoradHint') }}</div>
      </el-form>
      <el-button
        size="small"
        type="primary"
        :loading="spaceTrackDialog.loading"
        @click="fetchSpaceTrack"
      >
        {{ t('spaceTrackFetch') }}
      </el-button>

      <el-table
        v-if="spaceTrackDialog.items.length > 0"
        :data="spaceTrackDialog.items"
        size="small"
        height="260"
        class="table space-track-table"
      >
        <el-table-column width="48">
          <template #default="{ row }">
            <el-checkbox v-model="spaceTrackDialog.selected" :value="row.norad_id" />
          </template>
        </el-table-column>
        <el-table-column prop="norad_id" :label="t('noradId')" width="92" />
        <el-table-column
          prop="name"
          :label="t('name')"
          min-width="160"
          show-overflow-tooltip
        />
        <el-table-column :label="t('spaceTrackEpoch')" min-width="170">
          <template #default="{ row }">
            {{ row.epoch ? formatSpaceTrackEpoch(row.epoch) : '—' }}
          </template>
        </el-table-column>
      </el-table>
      <el-empty v-else :description="t('spaceTrackNoResult')" :image-size="48" />

      <template #footer>
        <el-button size="small" @click="spaceTrackDialog.visible = false">
          {{ t('cancel') }}
        </el-button>
        <el-button
          size="small"
          type="primary"
          :loading="store.saving"
          :disabled="spaceTrackDialog.selected.length === 0"
          @click="importSpaceTrackItems"
        >
          {{ t('spaceTrackImportSelected') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped lang="scss">
.shell {
  display: flex;
  flex-direction: column;
  height: 100%;
}

.header {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 0 16px 0 14px;
  height: 56px;
  flex: none;
  background: var(--kst-panel);
  border-bottom: 1px solid var(--kst-border);
}

.brand {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.brand-logo {
  width: 39px;
  height: 39px;
  object-fit: contain;
  flex: 0 0 auto;
  opacity: 0.92;
}

.product {
  font-size: 18px;
  font-weight: 650;
  letter-spacing: 0.03em;
  line-height: 1.15;
  white-space: nowrap;
}

.brand-sub {
  max-width: 320px;
  padding-left: 10px;
  margin-left: 2px;
  border-left: 1px solid var(--kst-border);
  font-size: 12px;
  color: var(--kst-text-dim);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.busy {
  font-size: 11px;
  color: var(--kst-accent-strong);
}

.spacer {
  flex: 1;
}

.user {
  color: var(--kst-text-dim);
  font-size: 13px;
}

.workbench {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 300px minmax(0, 1fr) 380px;
  grid-template-rows: minmax(0, 1fr) auto;
}

.panel {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
  padding: 14px;
  background: var(--kst-panel);
  overflow-y: auto;
}

.panel-left {
  grid-column: 1;
  grid-row: 1;
  border-right: 1px solid var(--kst-border);
}

.panel-right {
  grid-column: 3;
  grid-row: 1;
  border-left: 1px solid var(--kst-border);
}

.panel-title {
  font-size: 13px;
  font-weight: 600;
  letter-spacing: 0.06em;
  color: var(--kst-text);
  margin-bottom: 10px;
}

.objects-title {
  margin-top: 16px;
}

.scenario-select {
  width: 100%;
}

.button-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 6px;
  margin-top: 8px;

  :deep(.el-button) {
    margin-left: 0;
    width: 100%;
  }
}

.file-input {
  display: none;
}

.stage {
  grid-column: 2;
  grid-row: 1;
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  background: #04060b;
}

.stage-toolbar {
  display: flex;
  align-items: center;
  gap: 10px;
  flex: none;
  height: 42px;
  padding: 0 12px;
  background: var(--kst-panel);
  border-bottom: 1px solid var(--kst-border);
  overflow: hidden;
}

.view-switch {
  flex: none;
}

.frame-badge {
  max-width: 40%;
  padding: 2px 8px;
  border: 1px solid var(--kst-border);
  border-radius: 10px;
  font-size: 10.5px;
  color: var(--kst-text-dim);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.eop-badge {
  flex: none;
  padding: 2px 8px;
  border: 1px solid rgba(255, 183, 77, 0.5);
  border-radius: 10px;
  font-size: 10.5px;
  color: #ffb74d;
  white-space: nowrap;
  cursor: help;
}

.stage-body {
  position: relative;
  flex: 1;
  min-height: 0;
  min-width: 0;
}

.cesium-host {
  position: absolute;
  inset: 0;
}

.viewport-tip {
  position: absolute;
  left: 12px;
  bottom: 14px;
  padding: 4px 8px;
  border: 1px solid var(--kst-border);
  border-radius: 4px;
  background: rgba(9, 13, 18, 0.82);
  font-size: 11px;
  color: var(--kst-text-dim);
  pointer-events: none;
}

/* ------------------------------ 结果表 / 地面轨迹 ------------------------------ */

.result-view,
.track-view {
  position: absolute;
  inset: 0;
  display: flex;
  min-width: 0;
  min-height: 0;
  background: #070b12;
}

.result-view {
  flex-direction: column;
}

.result-head {
  display: flex;
  align-items: center;
  gap: 10px;
  flex: none;
  padding: 8px 12px;
  border-bottom: 1px solid var(--kst-border);
}

.result-title {
  font-size: 12px;
  letter-spacing: 0.05em;
  color: var(--kst-accent-strong);
}

.sat-select {
  width: 220px;
  margin-left: auto;
}

.result-table {
  flex: 1;
  min-height: 0;
  padding: 6px 10px 0;
}

.result-note {
  flex: none;
  padding: 6px 12px;
  border-top: 1px solid var(--kst-border);
  font-size: 10.5px;
  color: var(--kst-text-dim);
}

.track-view {
  flex-direction: column;
}

.track-canvas-wrap {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  padding: 12px 12px 0;
}

/* 底图、经纬网与轨迹共用同一拉伸投影：铺满中区且保持经纬度对齐。 */
.track-canvas {
  flex: 1;
  display: block;
  min-height: 0;
  width: 100%;
  border: 1px solid var(--kst-border);
  background: #08111d;
}

.track-bg {
  fill: #08111d;
}

.track-tile {
  opacity: 0.95;
}

/* 压暗底图（不改变几何），突出轨道层。 */
.track-dim {
  fill: #02060c;
  opacity: 0.42;
  pointer-events: none;
}

.grid-line {
  stroke: rgba(79, 195, 247, 0.12);
  stroke-width: 0.3;
}

.grid-major {
  stroke: rgba(79, 195, 247, 0.3);
  stroke-width: 0.5;
}

.track-path {
  fill: none;
  stroke-width: 1.7;
  opacity: 1;
  vector-effect: non-scaling-stroke;
  /* 深色描边光晕，保证轨道压在地图上仍清晰。 */
  filter: drop-shadow(0 0 1.5px rgba(0, 0, 0, 0.95));
}

.track-marker-halo {
  fill: rgba(255, 255, 255, 0.16);
  stroke: rgba(255, 255, 255, 0.55);
  stroke-width: 0.4;
}

.track-marker {
  fill: #ffffff;
  stroke: var(--kst-accent-strong);
  stroke-width: 0.7;
}

.track-legend {
  flex: none;
  display: flex;
  flex-wrap: wrap;
  gap: 6px 16px;
  padding: 7px 2px;
  font-size: 11px;
  color: var(--kst-text-dim);

  span {
    display: inline-flex;
    align-items: center;
    white-space: nowrap;
  }

  i {
    display: inline-block;
    width: 12px;
    height: 3px;
    margin-right: 5px;
    vertical-align: middle;
  }
}

/* 覆盖摘要固定在地图正下方，横向占满中区宽度。 */
.track-coverage {
  flex: none;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 18px;
  row-gap: 4px;
  min-height: 64px;
  padding: 8px 14px;
  border-top: 1px solid var(--kst-border);
  background: #0a1018;

  .section-title {
    flex: none;
    margin: 0;
  }

  .stats {
    flex: 1 1 auto;
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: 0;
    min-width: 0;
  }

  .stat {
    flex: 1 1 90px;
    max-width: 220px;
  }
}

.coverage-meta {
  flex: 1 1 100%;
  display: flex;
  flex-direction: row;
  flex-wrap: wrap;
  gap: 2px 16px;
  min-width: 0;

  .hint-line {
    margin: 0;
  }
}

.coverage-empty {
  display: flex;
  flex-direction: column;
  gap: 3px;
  font-size: 11px;
  color: var(--kst-text-dim);

  b {
    font-size: 12px;
    font-weight: 500;
    color: var(--kst-text);
  }
}

/* ------------------------------ 底部时间线 ------------------------------ */

.timeline-bar {
  grid-column: 1 / -1;
  grid-row: 2;
  display: flex;
  align-items: center;
  gap: 10px;
  flex: none;
  height: 54px;
  padding: 0 14px;
  background: var(--kst-panel);
  border-top: 1px solid var(--kst-border);
}

.clock {
  font-family: 'JetBrains Mono', Consolas, 'Cascadia Mono', monospace;
  font-size: 11px;
  color: var(--kst-text);
  white-space: nowrap;
  min-width: 232px;
}

.slider {
  flex: 1;
  margin: 0 6px;
}

.duration {
  font-size: 11px;
  color: var(--kst-text-dim);
  white-space: nowrap;
  min-width: 118px;
  text-align: right;
  font-variant-numeric: tabular-nums;
}

.speed {
  width: 82px;
  flex: none;
}

.timeline-empty {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  font-size: 11px;
  color: var(--kst-text-dim);
}

.tabs {
  :deep(.el-tabs__header) {
    margin-bottom: 10px;
  }

  :deep(.el-tabs__nav-wrap::after) {
    background-color: var(--kst-border);
  }

  // 标签较多时改为两行换行排列，避免“报告”等标签被横向滚动裁切。
  :deep(.el-tabs__nav-scroll) {
    overflow: visible;
    padding: 0 !important;
  }

  :deep(.el-tabs__nav) {
    display: flex;
    flex-wrap: wrap;
    width: 100%;
    white-space: normal;
    transform: none !important;
    gap: 2px;
  }

  :deep(.el-tabs__nav-prev),
  :deep(.el-tabs__nav-next) {
    display: none;
  }

  :deep(.el-tabs__active-bar) {
    display: none;
  }

  :deep(.el-tabs__item) {
    height: 26px;
    line-height: 26px;
    font-size: 11px;
    padding: 0 7px;
  }

  :deep(.el-tabs__item.is-active) {
    color: var(--kst-accent-strong);
    background: rgba(79, 195, 247, 0.12);
    border-radius: 4px;
  }
}

.grid2 {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 0 8px;
}

.grid3 {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 0 6px;
  width: 100%;
}

.switch-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 2px 0 8px;
  font-size: 12px;
  color: var(--kst-text-dim);
}

.space-track-table {
  margin-top: 10px;
}

.hint-line {
  margin: -2px 0 8px;
  font-size: 10px;
  line-height: 1.5;
  color: var(--kst-text-dim);
}

.constraint-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px;
  margin-bottom: 8px;
}

.constraint-label {
  font-size: 10.5px;
  color: var(--kst-text-dim);
  margin-right: 2px;
}

.form {
  :deep(.el-form-item) {
    margin-bottom: 9px;
  }

  :deep(.el-form-item__label) {
    padding-bottom: 2px;
    font-size: 12px;
    color: var(--kst-text-dim);
  }
}

.mono {
  :deep(textarea) {
    font-family: 'JetBrains Mono', Consolas, 'Cascadia Mono', monospace;
    font-size: 11px;
    line-height: 1.5;
  }
}

.prop-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 10px;
  padding-bottom: 8px;
  border-bottom: 1px solid var(--kst-border);
}

.prop-name {
  font-size: 13px;
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.row {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  font-size: 12px;
  color: var(--kst-text-dim);
  padding: 3px 0 8px;

  b {
    color: var(--kst-text);
    font-weight: 500;
  }
}

.prop-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 4px;

  :deep(.el-button) {
    margin-left: 0;
  }
}

.section-title {
  margin: 14px 0 8px;
  font-size: 11px;
  letter-spacing: 0.06em;
  color: var(--kst-accent-strong);
}

.full {
  width: 100%;
  margin-top: 4px;
}

.job-error {
  margin-top: 8px;
}

.stats {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 6px;
  margin-bottom: 10px;
}

.stat {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 7px 8px;
  border: 1px solid var(--kst-border);
  border-radius: 6px;
  background: rgba(79, 195, 247, 0.05);

  span {
    font-size: 10px;
    color: var(--kst-text-dim);
  }

  b {
    font-size: 13px;
    font-weight: 600;
    color: var(--kst-text);
    font-variant-numeric: tabular-nums;
  }
}

.table {
  margin-bottom: 8px;
  --el-table-border-color: var(--kst-border);
  --el-table-bg-color: transparent;
  --el-table-tr-bg-color: transparent;
  --el-table-header-bg-color: rgba(79, 195, 247, 0.06);
  --el-table-text-color: var(--kst-text);
  --el-table-header-text-color: var(--kst-text-dim);
  font-size: 11px;

  :deep(.el-table__row.active-row) {
    background: rgba(79, 195, 247, 0.16) !important;
  }
}
.access-def-bar {
  display: flex;
  gap: 6px;
  margin-bottom: 8px;

  .access-def-select {
    flex: 1;
    min-width: 0;
  }
}

.access-actions {
  display: flex;
  gap: 6px;
  margin: 4px 0 10px;

  .el-button {
    flex: 1;
    margin: 0;
  }
}

.hint-inline {
  margin-left: 8px;
  font-size: 11px;
  color: var(--kst-text-dim);
}

.access-participants {
  margin-bottom: 8px;
  font-size: 12px;
  color: var(--kst-accent-strong);
}

.access-curve {
  position: relative;
  height: 84px;
  margin-bottom: 8px;
  padding: 6px;
  border: 1px solid var(--kst-border);
  border-radius: 6px;
  background: rgba(79, 195, 247, 0.04);

  svg {
    width: 100%;
    height: 64px;
    display: block;
  }

  polyline {
    fill: none;
    vector-effect: non-scaling-stroke;
  }

  .curve-range {
    stroke: #4fc3f7;
    stroke-width: 1.4;
  }

  .curve-elevation {
    stroke: #ffd54f;
    stroke-width: 1.2;
    stroke-dasharray: 4 3;
  }
}

.curve-legend {
  display: flex;
  gap: 12px;
  font-size: 10px;
  color: var(--kst-text-dim);

  .legend-range::before,
  .legend-elevation::before {
    content: '';
    display: inline-block;
    width: 12px;
    height: 2px;
    margin-right: 4px;
    vertical-align: middle;
  }

  .legend-range::before {
    background: #4fc3f7;
  }

  .legend-elevation::before {
    background: #ffd54f;
  }
}

.timeline-track {
  position: relative;
  flex: 1;
  min-width: 0;

  .slider {
    margin: 0 6px;
  }
}

.access-bands {
  position: absolute;
  left: 12px;
  right: 12px;
  bottom: 1px;
  height: 4px;
  pointer-events: none;
}

.access-band {
  position: absolute;
  top: 0;
  height: 4px;
  border-radius: 2px;
  background: rgba(102, 187, 106, 0.75);
  cursor: pointer;
  pointer-events: auto;

  &.active {
    background: #a5d6a7;
    box-shadow: 0 0 6px rgba(165, 214, 167, 0.8);
  }

  &.link-band {
    background: rgba(66, 165, 245, 0.8);

    &.active {
      background: #90caf9;
      box-shadow: 0 0 6px rgba(144, 202, 249, 0.8);
    }
  }

  &.radar-band {
    background: rgba(255, 167, 38, 0.8);

    &.active {
      background: #ffcc80;
      box-shadow: 0 0 6px rgba(255, 204, 128, 0.8);
    }
  }
}

.access-bands.link-bands {
  bottom: 11px;
}

.access-bands.radar-bands {
  bottom: 16px;
}

.band-legend {
  font-size: 9px;
  color: var(--kst-text-dim);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 360px;
}

/* ------------------------------ 覆盖结果 ------------------------------ */

.over-limit {
  color: #ff8a65;
}

.coverage-metric-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 6px 0;
  flex-wrap: wrap;
}

.coverage-legend-inline {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 8px;
  font-size: 10px;
  color: var(--kst-text-dim);
  font-variant-numeric: tabular-nums;

  .legend-gradient {
    flex: 1;
    height: 6px;
    min-width: 80px;
    border-radius: 3px;
    background: linear-gradient(90deg, #1e88e5, #7cb342, #fdd835, #fb8c00, #e53935);
  }

  .legend-label {
    color: var(--kst-text);
  }

  .legend-note {
    color: var(--kst-text-dim);
    font-size: 9px;
    white-space: nowrap;
  }
}

.coverage-curve {
  .coverage-area {
    fill: rgba(77, 208, 225, 0.16);
    stroke: none;
  }

  .coverage-line {
    fill: none;
    stroke: #4dd0e1;
    stroke-width: 1.4;
    vector-effect: non-scaling-stroke;
  }

  .legend-coverage {
    color: #4dd0e1;
  }
}

.coverage-legend {
  position: absolute;
  right: 12px;
  bottom: 14px;
  width: 168px;
  padding: 8px 10px;
  border: 1px solid var(--kst-border);
  border-radius: 6px;
  background: rgba(9, 13, 18, 0.85);
  pointer-events: none;

  .legend-title {
    margin-bottom: 6px;
    font-size: 11px;
    color: var(--kst-text);
  }

  .legend-bar {
    height: 8px;
    border-radius: 4px;
    background: linear-gradient(90deg, #1e88e5, #7cb342, #fdd835, #fb8c00, #e53935);
  }

  .legend-scale {
    display: flex;
    justify-content: space-between;
    margin-top: 4px;
    font-size: 10px;
    color: var(--kst-text-dim);
    font-variant-numeric: tabular-nums;
  }

  .legend-note {
    margin-top: 3px;
    font-size: 9px;
    color: var(--kst-text-dim);
  }
}

.coverage-bands {
  position: absolute;
  left: 12px;
  right: 12px;
  bottom: 6px;
  height: 4px;
  pointer-events: none;
}

.coverage-window-band {
  position: absolute;
  top: 0;
  height: 4px;
  border-radius: 2px;
  background: rgba(77, 208, 225, 0.28);
}

.coverage-interval-band {
  position: absolute;
  top: 0;
  height: 4px;
  border-radius: 2px;
  background: rgba(77, 208, 225, 0.85);
  cursor: pointer;
  pointer-events: auto;

  &:hover {
    background: #80deea;
    box-shadow: 0 0 6px rgba(128, 222, 234, 0.8);
  }
}
</style>

<!-- 三维地球 HTML 标签层：由 useCesiumViewer 动态创建，不能用 scoped 样式 -->
<style lang="scss">
.kst-map-label-layer {
  position: absolute;
  inset: 0;
  z-index: 4;
  overflow: hidden;
  pointer-events: none;
}

.kst-map-label {
  position: absolute;
  left: 0;
  top: 0;
  display: flex;
  align-items: center;
  opacity: 0;
  visibility: hidden;
  pointer-events: none;
  will-change: transform;

  &.is-visible {
    opacity: 1;
    visibility: visible;
  }
}

.kst-map-label__dot {
  position: absolute;
  left: 0;
  top: 50%;
  width: 10px;
  height: 10px;
  transform: translate(-50%, -50%);
  border-radius: 50%;
  background: var(--kst-label-accent, #7fd8ff);
  border: 2px solid rgba(4, 6, 11, 0.92);
  box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.4);
}

.kst-map-label--satellite .kst-map-label__dot {
  border-color: rgba(255, 255, 255, 0.9);
  box-shadow: 0 0 0 1px rgba(4, 6, 11, 0.65);
}

.kst-map-label__leader {
  flex: none;
  width: 14px;
  height: 1px;
  margin-left: 8px;
  background: var(--kst-label-accent, #7fd8ff);
  opacity: 0.7;
}

.kst-map-label__body {
  flex: none;
  padding: 2px 7px;
  /* 外框统一深蓝色，左侧圆点/引线仍沿用对象自身颜色。 */
  border: 1px solid #1e4f9c;
  border-radius: 3px;
  background: transparent;
  color: #ffffff;
  font: 12px/1.4 "Microsoft YaHei", "Segoe UI", sans-serif;
  white-space: nowrap;
  /* 透明底时用深色描边保证亮色地表上的可读性 */
  text-shadow:
    -1px -1px 0 rgba(0, 0, 0, 0.95),
    1px -1px 0 rgba(0, 0, 0, 0.95),
    -1px 1px 0 rgba(0, 0, 0, 0.95),
    1px 1px 0 rgba(0, 0, 0, 0.95),
    0 0 4px rgba(0, 0, 0, 0.8);
}

.kst-map-label--satellite .kst-map-label__body {
  font-size: 12.5px;
  font-weight: 600;
}
</style>
