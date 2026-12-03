import { onBeforeUnmount, ref, shallowRef, type Ref } from 'vue'
import * as Cesium from 'cesium'

import type { ScenarioData, SatelliteObject } from '@/api/scenarios'
import type {
  AccessReport,
  AccessWindow,
  AttitudeSample,
  AttitudeTrack,
  CoverageReport,
  LinkBudgetReport,
  LinkWindow,
  PropagationCompareReport,
  PropagationReport,
  RadarReport,
  SatelliteTrack,
  SensorSample,
  SensorTrack,
  TrackSample
} from '@/api/jobs'

const ACCESS_COLOR = '#ffb74d'

interface SatelliteVisual {
  data: SatelliteObject
  track: SatelliteTrack | null
  entity: Cesium.Entity
}

interface SensorVisual {
  track: SensorTrack
  satelliteEnabled: boolean
  sensorEnabled: boolean
  entities: Cesium.Entity[]
  beam: SensorBeamState
}

/**
 * 传感器波束的逐帧几何缓存。
 * 通过 CallbackProperty 让 Cesium 在每帧渲染时读取最新值，
 * 避免每帧替换 ConstantProperty 触发异步几何重建，导致波束滞后于卫星。
 */
interface SensorBeamState {
  /** 波束中心线长度（米）。 */
  length: number
  /** 矩形视场的 4 条棱边。 */
  edges: Cesium.Cartesian3[][]
  /** 矩形视场的 4 个侧面三角形，构成半透明光束体。 */
  sides: Cesium.Cartesian3[][]
  /** 波束无法落地时的 4 条渐隐棱边射线。 */
  fadeEdges: Cesium.Cartesian3[][]
  /** 波束无法落地时的渐隐中轴射线。 */
  fadeAxis: Cesium.Cartesian3[]
  /** 圆锥底面轮廓。 */
  rim: Cesium.Cartesian3[]
  /** 圆锥中轴虚线。 */
  axis: Cesium.Cartesian3[]
  /** 贴地覆盖区轮廓（未命中地球时为 null）。 */
  footprint: Cesium.Cartesian3[] | null
  /** 贴地覆盖区闭合亮边。 */
  footprintEdge: Cesium.Cartesian3[]
}

interface StationPosition {
  longitude: number
  latitude: number
  altitudeKm: number
}

/**
 * Cesium 视口与多对象渲染：离线影像、卫星轨迹、地面站、回放位置与 Access 高亮。
 * 所有轨道数据均由后端计算，这里只做可视化。
 */
export function useCesiumViewer(host: Ref<HTMLDivElement | null>) {
  const viewer = shallowRef<Cesium.Viewer | null>(null)
  const ready = ref(false)

  const satellites = new Map<string, SatelliteVisual>()
  const stations = new Map<string, StationPosition>()
  const stationEntities = new Map<string, Cesium.Entity>()
  const sensorVisuals: SensorVisual[] = []

  let accessWindows: AccessWindow[] = []
  /** 参与方端点：卫星（含传感器宿主）或地面站。 */
  interface AccessEndpoint {
    satelliteId: string | null
    stationId: string | null
  }
  let accessEndpoints: [AccessEndpoint, AccessEndpoint] | null = null
  let accessEntities: Cesium.Entity[] = []
  let linkEntity: Cesium.Entity | null = null
  let coveragePrimitive: Cesium.Primitive | null = null
  let playhead = 0
  let attitudeTracks = new Map<string, AttitudeTrack>()
  const attitudeEntities = new Map<string, Cesium.Entity[]>()
  let linkBudgetReport: LinkBudgetReport | null = null
  let linkTimeOffset = 0
  let linkBudgetEntities: Cesium.Entity[] = []
  let linkBudgetLine: Cesium.Entity | null = null
  let comparisonEntities: Cesium.Entity[] = []
  let radarReport: RadarReport | null = null
  let radarTimeOffset = 0
  let radarEntities: Cesium.Entity[] = []
  let radarLine: Cesium.Entity | null = null

  /** HTML 叠加标签：替代 Cesium label，缩放时不会被深度裁切，也不会被点图元遮挡。 */
  interface OverlayLabel {
    element: HTMLDivElement
    anchor: Cesium.Cartesian3
    enabled: boolean
  }
  const overlayLabels = new Map<string, OverlayLabel>()
  let overlayRoot: HTMLDivElement | null = null
  let detachLabelUpdater: (() => void) | null = null

  async function init() {
    if (!host.value) return

    const instance = new Cesium.Viewer(host.value, {
      baseLayer: false,
      animation: false,
      timeline: false,
      baseLayerPicker: false,
      fullscreenButton: false,
      geocoder: false,
      homeButton: false,
      infoBox: false,
      navigationHelpButton: false,
      sceneModePicker: false,
      selectionIndicator: false,
      creditContainer: document.createElement('div')
    })

    const scene = instance.scene
    scene.backgroundColor = Cesium.Color.fromCssColorString('#04060b')
    // 空场景或影像加载失败时，地球本体仍以可辨识的底色显示，避免整块黑屏。
    scene.globe.baseColor = Cesium.Color.fromCssColorString('#17324f')
    scene.globe.show = true
    scene.globe.enableLighting = false
    scene.globe.showGroundAtmosphere = true
    scene.globe.maximumScreenSpaceError = 2
    // 保留地球深度缓冲，使背面站点、卫星、轨道与传感器视场被地球正确遮挡；
    // 否则地球背面对象会透过球体显示，视场与地面交线也会随视角漂移。
    scene.globe.depthTestAgainstTerrain = true
    if (scene.skyAtmosphere) scene.skyAtmosphere.show = true
    scene.screenSpaceCameraController.enableCollisionDetection = true
    scene.screenSpaceCameraController.minimumZoomDistance = 500_000
    scene.screenSpaceCameraController.maximumZoomDistance = 400 * 6_378_137

    viewer.value = instance
    instance.camera.setView({
      destination: Cesium.Cartesian3.fromDegrees(110, 20, 20_000_000)
    })

    // 标签层独立于 WebGL 画布，每帧投影更新，避免 Cesium label 在缩放时被裁切。
    overlayRoot = document.createElement('div')
    overlayRoot.className = 'kst-map-label-layer'
    host.value.appendChild(overlayRoot)
    detachLabelUpdater = scene.postRender.addEventListener(updateOverlayLabels)

    await addOfflineImagery(instance)
    ready.value = true
  }

  /**
   * 每帧计算站点/卫星标签的屏幕位置并做地球遮挡判断。
   * 背面或被地球挡住的标签隐藏，正面的标签始终位于点图元之上。
   */
  function updateOverlayLabels() {
    const instance = viewer.value
    if (!instance || instance.isDestroyed() || !overlayRoot) return
    const scene = instance.scene
    const width = scene.canvas.clientWidth
    const height = scene.canvas.clientHeight
    if (width === 0 || height === 0) {
      for (const label of overlayLabels.values()) {
        label.element.classList.remove('is-visible')
      }
      return
    }

    // 相机移动后必须重建遮挡体，才能得到当前视角下的可见性。
    const occluder = new Cesium.EllipsoidalOccluder(
      Cesium.Ellipsoid.WGS84,
      scene.camera.positionWC
    )
    for (const label of overlayLabels.values()) {
      if (!label.enabled || !occluder.isPointVisible(label.anchor)) {
        label.element.classList.remove('is-visible')
        continue
      }
      const pixel = Cesium.SceneTransforms.worldToWindowCoordinates(scene, label.anchor)
      if (
        !pixel ||
        pixel.x < -100 ||
        pixel.x > width + 100 ||
        pixel.y < -50 ||
        pixel.y > height + 50
      ) {
        label.element.classList.remove('is-visible')
        continue
      }
      label.element.style.transform = `translate3d(${Math.round(pixel.x)}px, ${Math.round(
        pixel.y
      )}px, 0) translateY(-50%)`
      label.element.classList.add('is-visible')
    }
  }

  /**
   * 创建单个 HTML 标签：圆点 + 短引线 + 透明底描边文字。
   * 圆点也放在叠加层中，避免 Cesium 点图元贴地时被地球表面裁掉一半。
   */
  function createOverlayLabel(
    id: string,
    name: string,
    colorCss: string,
    enabled: boolean,
    kind: 'station' | 'satellite',
    anchor: Cesium.Cartesian3
  ) {
    if (!overlayRoot) return
    const element = document.createElement('div')
    element.className = `kst-map-label kst-map-label--${kind}`
    element.style.setProperty('--kst-label-accent', colorCss)
    const dot = document.createElement('span')
    dot.className = 'kst-map-label__dot'
    const leader = document.createElement('span')
    leader.className = 'kst-map-label__leader'
    const body = document.createElement('span')
    body.className = 'kst-map-label__body'
    body.textContent = name
    element.append(dot, leader, body)
    overlayRoot.appendChild(element)
    overlayLabels.set(id, { element, anchor, enabled })
  }

  function clearOverlayLabels() {
    for (const label of overlayLabels.values()) label.element.remove()
    overlayLabels.clear()
  }

  async function addOfflineImagery(instance: Cesium.Viewer) {
    const localTiles = `${import.meta.env.BASE_URL}tiles/earth`
    try {
      const provider = await Cesium.TileMapServiceImageryProvider.fromUrl(localTiles, {
        credit: ''
      })
      instance.imageryLayers.addImageryProvider(provider)
      return
    } catch (error) {
      console.warn('[kst] 本地离线影像加载失败，回退到 NaturalEarthII', error)
    }

    try {
      const provider = await Cesium.TileMapServiceImageryProvider.fromUrl(
        Cesium.buildModuleUrl('Assets/Textures/NaturalEarthII'),
        { credit: '' }
      )
      instance.imageryLayers.addImageryProvider(provider)
    } catch (error) {
      console.warn('[kst] 内置离线影像不可用', error)
    }
  }

  function clearScene() {
    const instance = viewer.value
    if (!instance) return
    instance.entities.removeAll()
    satellites.clear()
    stations.clear()
    stationEntities.clear()
    sensorVisuals.length = 0
    accessWindows = []
    accessEndpoints = null
    accessEntities = []
    linkEntity = null
    playhead = 0
    attitudeTracks = new Map()
    attitudeEntities.clear()
    linkBudgetReport = null
    linkBudgetEntities = []
    linkBudgetLine = null
    comparisonEntities = []
    radarReport = null
    radarEntities = []
    radarLine = null
    clearOverlayLabels()
  }

  /**
   * 仅同步对象的启用/禁用状态，不重建场景。
   * 用于对象树开关：避免 removeAll() 导致所有轨道瞬间消失再重绘。
   */
  function applyEnabledStates(data: ScenarioData) {
    for (const station of data.ground_stations) {
      const entity = stationEntities.get(station.id)
      if (entity) entity.show = station.enabled
      const label = overlayLabels.get(`gs-${station.id}`)
      if (label) label.enabled = station.enabled
    }

    for (const satellite of data.satellites) {
      const visual = satellites.get(satellite.id)
      if (!visual) continue
      visual.data.enabled = satellite.enabled
      visual.entity.show = satellite.enabled && Boolean(visual.track)
      const orbit = viewer.value?.entities.getById(`orbit-${satellite.id}`)
      if (orbit) orbit.show = satellite.enabled
      const label = overlayLabels.get(`sat-${satellite.id}`)
      if (label) label.enabled = satellite.enabled && Boolean(visual.track)
    }

    const sensorEnabled = new Map(
      data.sensors.map((sensor) => [sensor.id, sensor.enabled])
    )
    for (const visual of sensorVisuals) {
      const enabled = sensorEnabled.get(visual.track.sensor_id)
      if (enabled !== undefined) visual.sensorEnabled = enabled
      const satelliteEnabled = satellites.get(visual.track.satellite_id)?.data.enabled
      if (satelliteEnabled !== undefined) visual.satelliteEnabled = satelliteEnabled
    }

    setPlayhead(playhead)
  }

  function renderScenario(data: ScenarioData, report: PropagationReport | null) {
    const instance = viewer.value
    if (!instance) return

    clearScene()

    for (const station of data.ground_stations) {
      const position = Cesium.Cartesian3.fromDegrees(
        station.longitude_deg,
        station.latitude_deg,
        station.altitude_km * 1000
      )
      const entity = instance.entities.add({
        id: `gs-${station.id}`,
        position,
        show: station.enabled
      })
      stationEntities.set(station.id, entity)
      createOverlayLabel(
        `gs-${station.id}`,
        station.name,
        station.color || '#ffd54f',
        station.enabled,
        'station',
        position
      )
      stations.set(station.id, {
        longitude: station.longitude_deg,
        latitude: station.latitude_deg,
        altitudeKm: station.altitude_km
      })
    }

    const trackMap = new Map<string, SatelliteTrack>()
    for (const track of report?.satellites ?? []) {
      trackMap.set(track.satellite_id, track)
    }

    data.satellites.forEach((satellite, index) => {
      const track = trackMap.get(satellite.id) ?? null
      const color = Cesium.Color.fromCssColorString(satellite.color || fallbackColor(index))

      if (track && track.samples.length > 1) {
        instance.entities.add({
          id: `orbit-${satellite.id}`,
          show: satellite.enabled,
          polyline: {
            positions: Cesium.Cartesian3.fromDegreesArrayHeights(
              track.samples.flatMap((sample) => [
                sample.longitude_deg,
                sample.latitude_deg,
                sample.altitude_km * 1000
              ])
            ),
            width: 2.5,
            arcType: Cesium.ArcType.NONE,
            material: new Cesium.PolylineGlowMaterialProperty({
              glowPower: 0.15,
              taperPower: 1.0,
              color: color.withAlpha(0.85)
            })
          }
        })
      }

      const initial = track && track.samples.length > 0 ? track.samples[0] : null
      const position = initial
        ? Cesium.Cartesian3.fromDegrees(
            initial.longitude_deg,
            initial.latitude_deg,
            initial.altitude_km * 1000
          )
        : Cesium.Cartesian3.fromDegrees(0, 0, 0)

      const entity = instance.entities.add({
        id: `sat-${satellite.id}`,
        position,
        show: satellite.enabled && Boolean(track)
      })

      satellites.set(satellite.id, { data: satellite, track, entity })
      createOverlayLabel(
        `sat-${satellite.id}`,
        satellite.name,
        satellite.color || fallbackColor(index),
        satellite.enabled && Boolean(track),
        'satellite',
        position
      )
    })

    for (const track of report?.attitude_tracks ?? []) {
      if (!satellites.has(track.satellite_id) || track.samples.length === 0) continue
      attitudeTracks.set(track.satellite_id, track)
      const axes: Array<{ suffix: string; color: Cesium.Color }> = [
        { suffix: 'x', color: Cesium.Color.fromCssColorString('#ef5350') },
        { suffix: 'y', color: Cesium.Color.fromCssColorString('#66bb6a') },
        { suffix: 'z', color: Cesium.Color.fromCssColorString('#42a5f5') }
      ]
      attitudeEntities.set(
        track.satellite_id,
        axes.map((axis) =>
          instance.entities.add({
            id: `attitude-${track.satellite_id}-${axis.suffix}`,
            show: false,
            polyline: {
              positions: [] as Cesium.Cartesian3[],
              width: 3,
              arcType: Cesium.ArcType.NONE,
              material: new Cesium.PolylineGlowMaterialProperty({
                glowPower: 0.25,
                color: axis.color.withAlpha(0.95)
              })
            }
          })
        )
      )
    }

    const sensorMap = new Map(data.sensors.map((sensor) => [sensor.id, sensor]))
    for (const track of report?.sensor_tracks ?? []) {
      const sensor = sensorMap.get(track.sensor_id)
      const satellite = satellites.get(track.satellite_id)
      if (!sensor || !satellite) continue
      const color = Cesium.Color.fromCssColorString(track.color || fallbackColor(0))
      const entities: Cesium.Entity[] = []
      const beam: SensorBeamState = {
        length: track.max_range_km * 1000,
        edges: [[], [], [], []],
        sides: [[], [], [], []],
        fadeEdges: [[], [], [], []],
        fadeAxis: [],
        rim: [],
        axis: [],
        footprint: null,
        footprintEdge: []
      }

      if (track.shape === 'rectangular') {
        // 与圆锥波束保持一致的“光束”观感：半透明体 + 亮边 + 清晰的远端边界，而不是几条细线。
        const beamColor = color
        const rimColor = Cesium.Color.lerp(
          beamColor,
          Cesium.Color.WHITE,
          0.45,
          new Cesium.Color()
        )
        const fadeImage = createFadeImage(beamColor)
        const fadeMaterial = () =>
          new Cesium.ImageMaterialProperty({ image: fadeImage, transparent: true })

        for (let index = 0; index < 4; index += 1) {
          entities.push(
            instance.entities.add({
              id: `sensor-edge-${track.sensor_id}-${index}`,
              show: false,
              polyline: {
                positions: new Cesium.CallbackProperty(() => beam.edges[index], false),
                width: 1,
                arcType: Cesium.ArcType.NONE,
                material: rimColor.withAlpha(0.95)
              }
            })
          )
        }
        for (let index = 0; index < 4; index += 1) {
          entities.push(
            instance.entities.add({
              id: `sensor-side-${track.sensor_id}-${index}`,
              show: false,
              polygon: {
                hierarchy: new Cesium.CallbackProperty(
                  () => new Cesium.PolygonHierarchy(beam.sides[index]),
                  false
                ),
                perPositionHeight: true,
                arcType: Cesium.ArcType.NONE,
                material: beamColor.withAlpha(0.14)
              }
            })
          )
        }
        entities.push(
          instance.entities.add({
            id: `sensor-axis-${track.sensor_id}`,
            show: false,
            polyline: {
              positions: new Cesium.CallbackProperty(() => beam.axis, false),
              width: 1.2,
              arcType: Cesium.ArcType.NONE,
              material: new Cesium.PolylineDashMaterialProperty({
                color: rimColor.withAlpha(0.9),
                dashLength: 10
              })
            }
          })
        )
        entities.push(
          instance.entities.add({
            id: `sensor-footprint-${track.sensor_id}`,
            show: false,
            polygon: {
              hierarchy: new Cesium.CallbackProperty(
                () => new Cesium.PolygonHierarchy(beam.footprint ?? []),
                false
              ),
              material: beamColor.withAlpha(0.32),
              arcType: Cesium.ArcType.GEODESIC
            }
          })
        )
        entities.push(
          instance.entities.add({
            id: `sensor-footprint-edge-${track.sensor_id}`,
            show: false,
            polyline: {
              positions: new Cesium.CallbackProperty(() => beam.footprintEdge, false),
              width: 1.5,
              arcType: Cesium.ArcType.NONE,
              material: rimColor.withAlpha(0.98)
            }
          })
        )
        // 无法落地时：沿真实指向发射渐隐射线，逐步衰减至消失。
        for (let index = 0; index < 4; index += 1) {
          entities.push(
            instance.entities.add({
              id: `sensor-fade-edge-${track.sensor_id}-${index}`,
              show: false,
              polyline: {
                positions: new Cesium.CallbackProperty(
                  () => beam.fadeEdges[index],
                  false
                ),
                width: 1.5,
                arcType: Cesium.ArcType.NONE,
                material: fadeMaterial()
              }
            })
          )
        }
        entities.push(
          instance.entities.add({
            id: `sensor-fade-axis-${track.sensor_id}`,
            show: false,
            polyline: {
              positions: new Cesium.CallbackProperty(() => beam.fadeAxis, false),
              width: 1.2,
              arcType: Cesium.ArcType.NONE,
              material: fadeMaterial()
            }
          })
        )
      } else {
        // 波束使用高饱和亮蓝，参考 STK 波束显示：亮蓝半透明锥体 + 亮边 + 贴地覆盖区。
        const beamColor = Cesium.Color.fromCssColorString('#18b8ff')
        const halfAngle = Cesium.Math.toRadians(track.half_angle_deg)
        entities.push(
          instance.entities.add({
            id: `sensor-cone-${track.sensor_id}`,
            show: false,
            cylinder: {
              length: new Cesium.CallbackProperty(() => beam.length, false),
              topRadius: new Cesium.CallbackProperty(
                () => beam.length * Math.tan(halfAngle),
                false
              ),
              bottomRadius: 0,
              material: beamColor.withAlpha(0.32)
            }
          })
        )
        // 近景时半透明锥体容易与地球融为一体，额外绘制底面轮廓与轴线，保证可辨认。
        entities.push(
          instance.entities.add({
            id: `sensor-rim-${track.sensor_id}`,
            show: false,
            polyline: {
              positions: new Cesium.CallbackProperty(() => beam.rim, false),
              width: 1.2,
              arcType: Cesium.ArcType.NONE,
              material: beamColor.withAlpha(0.95)
            }
          })
        )
        entities.push(
          instance.entities.add({
            id: `sensor-axis-${track.sensor_id}`,
            show: false,
            polyline: {
              positions: new Cesium.CallbackProperty(() => beam.axis, false),
              width: 1.2,
              arcType: Cesium.ArcType.NONE,
              material: new Cesium.PolylineDashMaterialProperty({
                color: beamColor.withAlpha(0.9),
                dashLength: 10
              })
            }
          })
        )
        // 波束与 WGS84 的交线：贴地覆盖区面 + 亮边，直观显示对地覆盖范围。
        entities.push(
          instance.entities.add({
            id: `sensor-footprint-${track.sensor_id}`,
            show: false,
            polygon: {
              hierarchy: new Cesium.CallbackProperty(
                () => new Cesium.PolygonHierarchy(beam.footprint ?? []),
                false
              ),
              material: beamColor.withAlpha(0.32),
              arcType: Cesium.ArcType.GEODESIC
            }
          })
        )
        entities.push(
          instance.entities.add({
            id: `sensor-footprint-edge-${track.sensor_id}`,
            show: false,
            polyline: {
              positions: new Cesium.CallbackProperty(() => beam.footprintEdge, false),
              width: 1.5,
              arcType: Cesium.ArcType.NONE,
              material: Cesium.Color.fromCssColorString('#8ff0ff').withAlpha(0.98)
            }
          })
        )
      }

      sensorVisuals.push({
        track,
        satelliteEnabled: satellite.data.enabled,
        sensorEnabled: sensor.enabled,
        entities,
        beam
      })
    }

    playhead = 0
    setPlayhead(0)
  }

  function setPlayhead(tSeconds: number) {
    playhead = tSeconds
    const instance = viewer.value
    if (!instance) return

    for (const visual of satellites.values()) {
      if (!visual.track) continue
      const sample = sampleAt(visual.track.samples, tSeconds)
      if (!sample) continue
      const position = Cesium.Cartesian3.fromDegrees(
        sample.longitude_deg,
        sample.latitude_deg,
        sample.altitude_km * 1000
      )
      visual.entity.position = new Cesium.ConstantPositionProperty(position)
      // 同步标签锚点，保证标签始终跟随卫星当前位置。
      const label = overlayLabels.get(`sat-${visual.data.id}`)
      if (label) label.anchor = position
    }

    updateSensors(tSeconds)
    updateAttitude(tSeconds)
    updateAccessLink()
    updateLinkBudget()
    updateRadar()
  }

  /** 更新卫星本体坐标轴（长度约 120 km，按实时姿态方向）。 */
  function updateAttitude(tSeconds: number) {
    const axisLength = 120_000
    for (const [satelliteId, track] of attitudeTracks) {
      const entities = attitudeEntities.get(satelliteId)
      const visual = satellites.get(satelliteId)
      if (!entities || !visual?.track) continue
      const satelliteSample = sampleAt(visual.track.samples, tSeconds)
      const attitude = attitudeAt(track.samples, tSeconds)
      if (!satelliteSample || !attitude || !visual.data.enabled) {
        for (const entity of entities) entity.show = false
        continue
      }
      const origin = Cesium.Cartesian3.fromDegrees(
        satelliteSample.longitude_deg,
        satelliteSample.latitude_deg,
        satelliteSample.altitude_km * 1000
      )
      const axes = [attitude.x, attitude.y, attitude.z]
      entities.forEach((entity, index) => {
        const axis = axes[index]
        const tip = Cesium.Cartesian3.add(
          origin,
          Cesium.Cartesian3.multiplyByScalar(
            new Cesium.Cartesian3(axis[0], axis[1], axis[2]),
            axisLength,
            new Cesium.Cartesian3()
          ),
          new Cesium.Cartesian3()
        )
        if (entity.polyline) {
          entity.polyline.positions = new Cesium.ConstantProperty([origin, tip])
          entity.show = true
        }
      })
    }
  }

  function updateSensors(tSeconds: number) {
    for (const visual of sensorVisuals) {
      const satellite = satellites.get(visual.track.satellite_id)
      const satelliteSample = satellite?.track
        ? sampleAt(satellite.track.samples, tSeconds)
        : null
      const frame = sensorSampleAt(visual.track.samples, tSeconds)
      if (!visual.sensorEnabled || !visual.satelliteEnabled || !satelliteSample || !frame) {
        for (const entity of visual.entities) entity.show = false
        continue
      }

      const apex = Cesium.Cartesian3.fromDegrees(
        satelliteSample.longitude_deg,
        satelliteSample.latitude_deg,
        satelliteSample.altitude_km * 1000
      )
      const boresight = new Cesium.Cartesian3(...frame.boresight)
      const right = new Cesium.Cartesian3(...frame.right)
      const up = new Cesium.Cartesian3(...frame.up)
      const length = visual.track.max_range_km * 1000

      if (visual.track.shape === 'rectangular') {
        const tanHorizontal = Math.tan(
          Cesium.Math.toRadians(visual.track.horizontal_fov_deg / 2)
        )
        const tanVertical = Math.tan(
          Cesium.Math.toRadians(visual.track.vertical_fov_deg / 2)
        )
        const cornerSigns = [
          [1, 1],
          [-1, 1],
          [-1, -1],
          [1, -1]
        ]
        const cornerDirections = cornerSigns.map(([horizontal, vertical]) =>
          Cesium.Cartesian3.normalize(
            Cesium.Cartesian3.add(
              boresight,
              Cesium.Cartesian3.add(
                Cesium.Cartesian3.multiplyByScalar(
                  right,
                  horizontal * tanHorizontal,
                  new Cesium.Cartesian3()
                ),
                Cesium.Cartesian3.multiplyByScalar(
                  up,
                  vertical * tanVertical,
                  new Cesium.Cartesian3()
                ),
                new Cesium.Cartesian3()
              ),
              new Cesium.Cartesian3()
            ),
            new Cesium.Cartesian3()
          )
        )

        // 贴地覆盖区：矩形视场与 WGS84 的交线，边界用亮色描边保证清晰。
        const footprintPoints = traceRectGroundFootprint(
          apex,
          boresight,
          right,
          up,
          visual.track.horizontal_fov_deg,
          visual.track.vertical_fov_deg
        )
        const groundCorners = cornerDirections.map((direction) =>
          groundPointOfRay(apex, direction)
        )
        // 四个角都落到地面时，波束贴合地面覆盖区收口，不再保留悬空截面。
        const grounded =
          footprintPoints !== null && groundCorners.every((point) => point !== null)

        // 视轴与地面的交点，用于落地时的实体光束。
        let beamLength = length
        const boresightHit = Cesium.IntersectionTests.rayEllipsoid(
          new Cesium.Ray(apex, boresight),
          Cesium.Ellipsoid.WGS84
        )
        if (boresightHit) {
          const distance = boresightHit.start >= 0 ? boresightHit.start : boresightHit.stop
          if (distance > 0) beamLength = distance
        }
        const far = Cesium.Cartesian3.add(
          apex,
          Cesium.Cartesian3.multiplyByScalar(
            boresight,
            beamLength,
            new Cesium.Cartesian3()
          ),
          new Cesium.Cartesian3()
        )
        if (grounded) {
          const corners = groundCorners as Cesium.Cartesian3[]
          for (let index = 0; index < 4; index += 1) {
            visual.beam.edges[index] = [apex, corners[index]]
            // 相邻两角与卫星顶点组成侧面三角形，让矩形视场呈现为实心光束。
            visual.beam.sides[index] = [apex, corners[index], corners[(index + 1) % 4]]
          }
          visual.beam.axis = [apex, far]
        }

        // 无法落地时沿真实指向发射渐隐射线，逐步衰减至消失。
        const fadeLength =
          Cesium.Cartesian3.dot(apex, boresight) < 0
            ? -Cesium.Cartesian3.dot(apex, boresight)
            : length
        for (let index = 0; index < 4; index += 1) {
          visual.beam.fadeEdges[index] = [
            apex,
            Cesium.Cartesian3.add(
              apex,
              Cesium.Cartesian3.multiplyByScalar(
                cornerDirections[index],
                fadeLength,
                new Cesium.Cartesian3()
              ),
              new Cesium.Cartesian3()
            )
          ]
        }
        visual.beam.fadeAxis = [
          apex,
          Cesium.Cartesian3.add(
            apex,
            Cesium.Cartesian3.multiplyByScalar(
              boresight,
              fadeLength,
              new Cesium.Cartesian3()
            ),
            new Cesium.Cartesian3()
          )
        ]

        // 落地时显示实体光束与覆盖区，否则只显示渐隐射线。
        for (let index = 0; index < 4; index += 1) {
          const edge = visual.entities[index]
          if (edge.polyline) edge.show = grounded
        }
        for (let index = 4; index < 8; index += 1) {
          const side = visual.entities[index]
          if (side.polygon) side.show = grounded
        }
        const axis = visual.entities[8]
        if (axis?.polyline) axis.show = grounded

        visual.beam.footprint = footprintPoints
        visual.beam.footprintEdge = footprintPoints
          ? [...footprintPoints, footprintPoints[0]]
          : []
        const footprint = visual.entities[9]
        if (footprint) footprint.show = Boolean(footprintPoints)
        const footprintEdge = visual.entities[10]
        if (footprintEdge) footprintEdge.show = Boolean(footprintPoints)

        for (let index = 11; index < 15; index += 1) {
          const ray = visual.entities[index]
          if (ray?.polyline) ray.show = !grounded
        }
        const fadeAxis = visual.entities[15]
        if (fadeAxis?.polyline) fadeAxis.show = !grounded
      } else {
        const entity = visual.entities[0]
        // 忽略传感器最大作用距离，把锥体延伸到波束中心线与地面的交点。
        let beamLength = length
        const boresightHit = Cesium.IntersectionTests.rayEllipsoid(
          new Cesium.Ray(apex, boresight),
          Cesium.Ellipsoid.WGS84
        )
        if (boresightHit) {
          const distance = boresightHit.start >= 0 ? boresightHit.start : boresightHit.stop
          if (distance > 0) beamLength = distance
        }
        const center = Cesium.Cartesian3.add(
          apex,
          Cesium.Cartesian3.multiplyByScalar(
            boresight,
            beamLength / 2,
            new Cesium.Cartesian3()
          ),
          new Cesium.Cartesian3()
        )
        entity.position = new Cesium.ConstantPositionProperty(center)
        entity.orientation = new Cesium.ConstantProperty(
          quaternionFromFrame(frame)
        )
        // 长度与半径通过 CallbackProperty 每帧读取，避免异步重建几何造成波束滞后。
        visual.beam.length = beamLength
        entity.show = true

        // 锥底面轮廓与轴线：近距离观察时仍可辨认传感器视场。
        const farCenter = Cesium.Cartesian3.add(
          apex,
          Cesium.Cartesian3.multiplyByScalar(boresight, beamLength, new Cesium.Cartesian3()),
          new Cesium.Cartesian3()
        )
        const radius =
          beamLength * Math.tan(Cesium.Math.toRadians(visual.track.half_angle_deg))
        const segments = 48
        const rim: Cesium.Cartesian3[] = []
        for (let index = 0; index <= segments; index += 1) {
          const angle = (index / segments) * Cesium.Math.TWO_PI
          rim.push(
            Cesium.Cartesian3.add(
              farCenter,
              Cesium.Cartesian3.add(
                Cesium.Cartesian3.multiplyByScalar(
                  right,
                  Math.cos(angle) * radius,
                  new Cesium.Cartesian3()
                ),
                Cesium.Cartesian3.multiplyByScalar(
                  up,
                  Math.sin(angle) * radius,
                  new Cesium.Cartesian3()
                ),
                new Cesium.Cartesian3()
              ),
              new Cesium.Cartesian3()
            )
          )
        }
        const rimEntity = visual.entities[1]
        visual.beam.rim = rim
        if (rimEntity?.polyline) rimEntity.show = true
        const axisEntity = visual.entities[2]
        visual.beam.axis = [apex, farCenter]
        if (axisEntity?.polyline) axisEntity.show = true

        // 贴地覆盖区：波束与 WGS84 的交线形成的亮蓝覆盖轮廓。
        const footprint = visual.entities[3]
        const footprintEdge = visual.entities[4]
        const footprintPoints = traceGroundFootprint(
          apex,
          boresight,
          right,
          up,
          visual.track.half_angle_deg
        )
        visual.beam.footprint = footprintPoints
        visual.beam.footprintEdge = footprintPoints
          ? [...footprintPoints, footprintPoints[0]]
          : []
        if (footprint) footprint.show = Boolean(footprintPoints)
        if (footprintEdge) footprintEdge.show = Boolean(footprintPoints)
      }
    }
  }

  function showCoverage(
    report: CoverageReport | null,
    metric: 'visible' | 'revisit' | 'n_fold' = 'visible'
  ) {
    const instance = viewer.value
    if (!instance) return
    clearCoverage()
    if (!report || report.points.length === 0) return

    const valueOf = (point: CoverageReport['points'][number]) => {
      if (metric === 'revisit') return point.max_revisit_seconds
      if (metric === 'n_fold') return point.n_fold_seconds
      return point.visible_seconds
    }
    const maxValue = Math.max(
      report.points.reduce((maximum, point) => Math.max(maximum, valueOf(point)), 0),
      1
    )
    const half = report.grid_step_deg / 2
    const instances: Cesium.GeometryInstance[] = []
    for (const point of report.points) {
      if (!point.covered) continue
      const ratio = Math.min(1, valueOf(point) / maxValue)
      const color = Cesium.Color.fromHsl(
        0.55 - 0.55 * ratio,
        0.85,
        0.5,
        0.3 + 0.35 * ratio
      )
      const south = Math.max(point.latitude_deg - half, -89.9)
      const north = Math.min(point.latitude_deg + half, 89.9)
      const west = Math.max(point.longitude_deg - half, -179.9)
      const east = Math.min(point.longitude_deg + half, 179.9)
      instances.push(
        new Cesium.GeometryInstance({
          geometry: new Cesium.RectangleGeometry({
            rectangle: Cesium.Rectangle.fromDegrees(west, south, east, north),
            height: 1500,
            vertexFormat: Cesium.PerInstanceColorAppearance.VERTEX_FORMAT
          }),
          attributes: {
            color: Cesium.ColorGeometryInstanceAttribute.fromColor(color)
          }
        })
      )
    }
    if (instances.length === 0) return

    coveragePrimitive = instance.scene.primitives.add(
      new Cesium.Primitive({
        geometryInstances: instances,
        appearance: new Cesium.PerInstanceColorAppearance({
          translucent: true,
          closed: false
        }),
        asynchronous: false
      })
    )
  }

  function clearCoverage() {
    const instance = viewer.value
    if (instance && coveragePrimitive) {
      instance.scene.primitives.remove(coveragePrimitive)
    }
    coveragePrimitive = null
  }

  /** 结果端点 → 三维可解析对象。传感器使用其宿主卫星位置。 */
  function accessEndpointOf(report: AccessReport, side: 'from' | 'to'): AccessEndpoint {
    const type = side === 'from' ? report.from_type : report.to_type
    const id = side === 'from' ? report.from_id : report.to_id
    const bodyId = side === 'from' ? report.from_body_id : report.to_body_id
    if (type === 'ground_station') {
      return { satelliteId: null, stationId: id || null }
    }
    return { satelliteId: bodyId ?? id ?? null, stationId: null }
  }

  function endpointPosition(endpoint: AccessEndpoint): Cesium.Cartesian3 | null {
    if (endpoint.satelliteId) {
      const visual = satellites.get(endpoint.satelliteId)
      if (!visual?.track) return null
      const sample = sampleAt(visual.track.samples, playhead)
      if (!sample) return null
      return Cesium.Cartesian3.fromDegrees(
        sample.longitude_deg,
        sample.latitude_deg,
        sample.altitude_km * 1000
      )
    }
    if (endpoint.stationId) {
      const station = stations.get(endpoint.stationId)
      if (!station) return null
      return Cesium.Cartesian3.fromDegrees(
        station.longitude,
        station.latitude,
        station.altitudeKm * 1000
      )
    }
    return null
  }

  function updateAccessLink() {
    const instance = viewer.value
    if (!instance) return

    const within = accessWindows.find(
      (window) => playhead >= window.start_seconds && playhead <= window.end_seconds
    )
    if (!within || !accessEndpoints) {
      if (linkEntity) linkEntity.show = false
      return
    }

    const fromPosition = endpointPosition(accessEndpoints[0])
    const toPosition = endpointPosition(accessEndpoints[1])
    if (!fromPosition || !toPosition) {
      if (linkEntity) linkEntity.show = false
      return
    }

    const positions = [fromPosition, toPosition]

    if (linkEntity) {
      linkEntity.polyline!.positions = new Cesium.ConstantProperty(positions)
      linkEntity.show = true
    } else {
      linkEntity = instance.entities.add({
        id: 'access-link',
        polyline: {
          positions,
          width: 2,
          arcType: Cesium.ArcType.NONE,
          material: new Cesium.PolylineDashMaterialProperty({
            color: Cesium.Color.fromCssColorString(ACCESS_COLOR).withAlpha(0.9),
            dashLength: 12
          })
        }
      })
    }
  }

  function highlightAccess(report: AccessReport | null, timeOffsetSeconds = 0) {
    const instance = viewer.value
    if (!instance) return

    for (const entity of accessEntities) {
      instance.entities.remove(entity)
    }
    accessEntities = []
    accessWindows = (report?.windows ?? []).map((window) => ({
      ...window,
      start_seconds: window.start_seconds + timeOffsetSeconds,
      end_seconds: window.end_seconds + timeOffsetSeconds
    }))
    accessEndpoints = report
      ? [accessEndpointOf(report, 'from'), accessEndpointOf(report, 'to')]
      : null

    if (report && accessWindows.length > 0) {
      const bodyIds = Array.from(
        new Set(
          [report.from_body_id, report.to_body_id].filter(
            (value): value is string => Boolean(value)
          )
        )
      )
      const color = Cesium.Color.fromCssColorString(ACCESS_COLOR)
      for (const bodyId of bodyIds) {
        const visual = satellites.get(bodyId)
        if (!visual?.track) continue
        for (const window of accessWindows) {
          const points = visual.track.samples.filter(
            (sample) =>
              sample.t_seconds >= window.start_seconds &&
              sample.t_seconds <= window.end_seconds
          )
          if (points.length < 2) continue
          const arc = instance.entities.add({
            id: `access-arc-${bodyId}-${window.index}`,
            polyline: {
              positions: Cesium.Cartesian3.fromDegreesArrayHeights(
                points.flatMap((sample) => [
                  sample.longitude_deg,
                  sample.latitude_deg,
                  sample.altitude_km * 1000
                ])
              ),
              width: 5,
              arcType: Cesium.ArcType.NONE,
              material: new Cesium.PolylineGlowMaterialProperty({
                glowPower: 0.3,
                color: color.withAlpha(0.95)
              })
            }
          })
          accessEntities.push(arc)
        }
      }
    }

    updateAccessLink()
  }

  function marginColor(marginDb: number) {
    if (marginDb >= 3) return Cesium.Color.fromCssColorString('#66bb6a')
    if (marginDb >= 0) return Cesium.Color.fromCssColorString('#ffb74d')
    return Cesium.Color.fromCssColorString('#ef5350')
  }

  /** 显示链路预算：按余量着色的过境弧段 + 实时链路连线。 */
  function showLinkBudget(report: LinkBudgetReport | null, timeOffsetSeconds = 0) {
    const instance = viewer.value
    if (!instance) return
    clearLinkBudget()
    linkBudgetReport = report
    linkTimeOffset = timeOffsetSeconds
    if (!report) return

    const visual = satellites.get(report.satellite_id)
    if (!visual?.track) return
    const station = stations.get(report.ground_station_id)

    for (const window of report.windows) {
      const start = window.start_seconds + timeOffsetSeconds
      const end = window.end_seconds + timeOffsetSeconds
      const points = visual.track.samples.filter(
        (sample) => sample.t_seconds >= start && sample.t_seconds <= end
      )
      if (points.length < 2) continue
      const color = marginColor(window.min_margin_db)
      const width = window.min_margin_db >= 3 ? 3 : window.min_margin_db >= 0 ? 4.5 : 6
      linkBudgetEntities.push(
        instance.entities.add({
          id: `link-window-${window.index}`,
          polyline: {
            positions: Cesium.Cartesian3.fromDegreesArrayHeights(
              points.flatMap((sample) => [
                sample.longitude_deg,
                sample.latitude_deg,
                sample.altitude_km * 1000
              ])
            ),
            width,
            arcType: Cesium.ArcType.NONE,
            material: new Cesium.PolylineGlowMaterialProperty({
              glowPower: 0.28,
              color: color.withAlpha(0.9)
            })
          }
        })
      )
    }

    if (station) {
      linkBudgetLine = instance.entities.add({
        id: 'link-budget-live',
        show: false,
        polyline: {
          positions: [] as Cesium.Cartesian3[],
          width: 3,
          arcType: Cesium.ArcType.NONE,
          material: new Cesium.PolylineDashMaterialProperty({
            color: Cesium.Color.fromCssColorString('#66bb6a').withAlpha(0.95),
            dashLength: 10
          })
        }
      })
      updateLinkBudget()
    }
  }

  function updateLinkBudget() {
    if (!linkBudgetLine || !linkBudgetReport) return
    const visual = satellites.get(linkBudgetReport.satellite_id)
    const station = stations.get(linkBudgetReport.ground_station_id)
    if (!visual?.track || !station) {
      linkBudgetLine.show = false
      return
    }
    const shifted = linkBudgetReport.windows
      .map((window) => ({
        window,
        start: window.start_seconds + linkTimeOffset,
        end: window.end_seconds + linkTimeOffset
      }))
      .find((entry) => playhead >= entry.start && playhead <= entry.end)
    const satelliteSample = sampleAt(visual.track.samples, playhead)
    if (!shifted || !satelliteSample) {
      linkBudgetLine.show = false
      return
    }

    const localTime = playhead - linkTimeOffset
    const sample = linkSampleAt(shifted.window, localTime)
    const color = marginColor(sample?.margin_db ?? -99)
    const positions = [
      Cesium.Cartesian3.fromDegrees(
        station.longitude,
        station.latitude,
        station.altitudeKm * 1000
      ),
      Cesium.Cartesian3.fromDegrees(
        satelliteSample.longitude_deg,
        satelliteSample.latitude_deg,
        satelliteSample.altitude_km * 1000
      )
    ]
    if (linkBudgetLine.polyline) {
      linkBudgetLine.polyline.positions = new Cesium.ConstantProperty(positions)
      linkBudgetLine.polyline.material = new Cesium.PolylineDashMaterialProperty({
        color: color.withAlpha(0.95),
        dashLength: 10
      })
      linkBudgetLine.show = true
    }
  }

  function clearLinkBudget() {
    const instance = viewer.value
    if (!instance) return
    for (const entity of linkBudgetEntities) instance.entities.remove(entity)
    linkBudgetEntities = []
    if (linkBudgetLine) {
      instance.entities.remove(linkBudgetLine)
      linkBudgetLine = null
    }
    linkBudgetReport = null
  }

  /** 显示雷达探测范围与可探测弧段（绿色），并在窗口内绘制实时波束连线。 */
  function showRadar(report: RadarReport | null, timeOffsetSeconds = 0) {
    const instance = viewer.value
    if (!instance) return
    clearRadar()
    radarReport = report
    radarTimeOffset = timeOffsetSeconds
    if (!report) return

    const station = stations.get(report.ground_station_id)
    if (station) {
      const range = Math.max(report.max_detection_range_km * 1000, 1000)
      radarEntities.push(
        instance.entities.add({
          id: 'radar-coverage',
          position: Cesium.Cartesian3.fromDegrees(
            station.longitude,
            station.latitude,
            station.altitudeKm * 1000
          ),
          ellipsoid: {
            radii: new Cesium.Cartesian3(range, range, range),
            material: Cesium.Color.fromCssColorString('#66bb6a').withAlpha(0.12),
            outline: true,
            outlineColor: Cesium.Color.fromCssColorString('#66bb6a').withAlpha(0.55)
          }
        })
      )
    }

    const visual = satellites.get(report.satellite_id)
    if (visual?.track) {
      const color = Cesium.Color.fromCssColorString('#66bb6a')
      for (const window of report.windows) {
        if (window.max_snr_db < report.required_snr_db) continue
        const start = window.start_seconds + timeOffsetSeconds
        const end = window.end_seconds + timeOffsetSeconds
        const points = visual.track.samples.filter(
          (sample) => sample.t_seconds >= start && sample.t_seconds <= end
        )
        if (points.length < 2) continue
        radarEntities.push(
          instance.entities.add({
            id: `radar-arc-${window.index}`,
            polyline: {
              positions: Cesium.Cartesian3.fromDegreesArrayHeights(
                points.flatMap((sample) => [
                  sample.longitude_deg,
                  sample.latitude_deg,
                  sample.altitude_km * 1000
                ])
              ),
              width: 5,
              arcType: Cesium.ArcType.NONE,
              material: new Cesium.PolylineGlowMaterialProperty({
                glowPower: 0.3,
                color: color.withAlpha(0.95)
              })
            }
          })
        )
      }
    }

    if (station) {
      radarLine = instance.entities.add({
        id: 'radar-live',
        show: false,
        polyline: {
          positions: [] as Cesium.Cartesian3[],
          width: 2,
          arcType: Cesium.ArcType.NONE,
          material: new Cesium.PolylineDashMaterialProperty({
            color: Cesium.Color.fromCssColorString('#66bb6a').withAlpha(0.9),
            dashLength: 10
          })
        }
      })
      updateRadar()
    }
  }

  function updateRadar() {
    if (!radarLine || !radarReport) return
    const visual = satellites.get(radarReport.satellite_id)
    const station = stations.get(radarReport.ground_station_id)
    if (!visual?.track || !station) {
      radarLine.show = false
      return
    }
    const shifted = radarReport.windows
      .map((window) => ({
        window,
        start: window.start_seconds + radarTimeOffset,
        end: window.end_seconds + radarTimeOffset
      }))
      .find((entry) => playhead >= entry.start && playhead <= entry.end)
    const satelliteSample = sampleAt(visual.track.samples, playhead)
    if (!shifted || !satelliteSample) {
      radarLine.show = false
      return
    }
    const localTime = playhead - radarTimeOffset
    const sample = nearestRadarSample(shifted.window.samples, localTime)
    const detected = Boolean(sample?.detected)
    if (radarLine.polyline) {
      radarLine.polyline.positions = new Cesium.ConstantProperty([
        Cesium.Cartesian3.fromDegrees(
          station.longitude,
          station.latitude,
          station.altitudeKm * 1000
        ),
        Cesium.Cartesian3.fromDegrees(
          satelliteSample.longitude_deg,
          satelliteSample.latitude_deg,
          satelliteSample.altitude_km * 1000
        )
      ])
      radarLine.polyline.material = new Cesium.PolylineDashMaterialProperty({
        color: Cesium.Color.fromCssColorString(detected ? '#66bb6a' : '#ef5350').withAlpha(0.95),
        dashLength: 10
      })
      radarLine.show = true
    }
  }

  function clearRadar() {
    const instance = viewer.value
    if (!instance) return
    for (const entity of radarEntities) instance.entities.remove(entity)
    radarEntities = []
    if (radarLine) {
      instance.entities.remove(radarLine)
      radarLine = null
    }
    radarReport = null
  }

  /** 显示 SGP4 与数值积分对比轨迹（实线 vs 虚线），并隐藏原始轨道线避免重叠。 */
  function showComparison(report: PropagationCompareReport | null) {
    const instance = viewer.value
    if (!instance) return
    clearComparison()
    if (!report) return

    const existing = instance.entities.getById(`orbit-${report.satellite_id}`)
    if (existing) existing.show = false

    const tracks: Array<{ track: SatelliteTrack; dashed: boolean }> = [
      { track: report.sgp4_track, dashed: false },
      { track: report.numerical_track, dashed: true }
    ]
    for (const { track, dashed } of tracks) {
      if (track.samples.length < 2) continue
      const color = Cesium.Color.fromCssColorString(track.color)
      comparisonEntities.push(
        instance.entities.add({
          id: `compare-${track.satellite_id}`,
          polyline: {
            positions: Cesium.Cartesian3.fromDegreesArrayHeights(
              track.samples.flatMap((sample) => [
                sample.longitude_deg,
                sample.latitude_deg,
                sample.altitude_km * 1000
              ])
            ),
            width: 3,
            arcType: Cesium.ArcType.NONE,
            material: dashed
              ? new Cesium.PolylineDashMaterialProperty({
                  color: color.withAlpha(0.95),
                  dashLength: 14
                })
              : new Cesium.PolylineGlowMaterialProperty({
                  glowPower: 0.2,
                  color: color.withAlpha(0.9)
                })
          }
        })
      )
    }
  }

  function clearComparison() {
    const instance = viewer.value
    if (!instance) return
    for (const entity of comparisonEntities) instance.entities.remove(entity)
    comparisonEntities = []
  }

  function flyToScenario() {
    const instance = viewer.value
    if (!instance) return

    for (const visual of satellites.values()) {
      if (!visual.track || visual.track.samples.length === 0) continue
      const sample = visual.track.samples[0]
      instance.camera.flyTo({
        destination: Cesium.Cartesian3.fromDegrees(
          sample.longitude_deg,
          Math.max(-75, Math.min(75, sample.latitude_deg - 18)),
          17_000_000
        ),
        orientation: {
          heading: 0,
          pitch: Cesium.Math.toRadians(-72),
          roll: 0
        },
        duration: 1.2
      })
      return
    }

    const station = stations.values().next().value as StationPosition | undefined
    instance.camera.flyTo({
      destination: Cesium.Cartesian3.fromDegrees(
        station?.longitude ?? 110,
        station?.latitude ?? 20,
        17_000_000
      ),
      orientation: { heading: 0, pitch: Cesium.Math.toRadians(-72), roll: 0 },
      duration: 1.2
    })
  }

  /**
   * 飞向目标位置。
   *
   * 相机高度 = 目标高度 + 观察距离：地面站/传感器目标保留约 2500 km 的周边视野，
   * 卫星目标在轨高之外再留约 4000 km，避免直接贴地或钻进目标内部。
   */
  function flyToLocation(
    longitude: number,
    latitude: number,
    altitudeKm = 0,
    rangeKm?: number
  ) {
    const instance = viewer.value
    if (!instance) return
    const range = rangeKm ?? (altitudeKm > 100 ? 4_000 : 2_500)
    const height = altitudeKm * 1000 + range * 1000
    instance.camera.flyTo({
      destination: Cesium.Cartesian3.fromDegrees(longitude, latitude, height),
      orientation: { heading: 0, pitch: Cesium.Math.toRadians(-60), roll: 0 },
      duration: 1.0
    })
  }

  function resize() {
    const instance = viewer.value
    if (instance && !instance.isDestroyed()) instance.resize()
  }

  function destroy() {
    if (detachLabelUpdater) {
      detachLabelUpdater()
      detachLabelUpdater = null
    }
    clearOverlayLabels()
    if (overlayRoot) {
      overlayRoot.remove()
      overlayRoot = null
    }
    if (viewer.value && !viewer.value.isDestroyed()) {
      viewer.value.destroy()
    }
    viewer.value = null
    ready.value = false
  }

  onBeforeUnmount(destroy)

  return {
    viewer,
    ready,
    init,
    renderScenario,
    applyEnabledStates,
    setPlayhead,
    resize,
    highlightAccess,
    showCoverage,
    clearCoverage,
    showLinkBudget,
    clearLinkBudget,
    showRadar,
    clearRadar,
    showComparison,
    clearComparison,
    flyToScenario,
    flyToLocation,
    destroy
  }
}

function fallbackColor(index: number) {
  const palette = ['#4fc3f7', '#ffb74d', '#81c784', '#e57373', '#ba68c8', '#4db6ac']
  return palette[index % palette.length]
}

/**
 * 生成沿射线方向由亮到透明的渐变纹理，
 * 用于波束无法落地时的“发射点→逐步衰减消失”效果。
 */
function createFadeImage(color: Cesium.Color): HTMLCanvasElement {
  const canvas = document.createElement('canvas')
  canvas.width = 256
  canvas.height = 1
  const context = canvas.getContext('2d')
  if (context) {
    const gradient = context.createLinearGradient(0, 0, canvas.width, 0)
    const red = Math.round(color.red * 255)
    const green = Math.round(color.green * 255)
    const blue = Math.round(color.blue * 255)
    gradient.addColorStop(0, `rgba(${red}, ${green}, ${blue}, 0.95)`)
    gradient.addColorStop(0.55, `rgba(${red}, ${green}, ${blue}, 0.4)`)
    gradient.addColorStop(1, `rgba(${red}, ${green}, ${blue}, 0)`)
    context.fillStyle = gradient
    context.fillRect(0, 0, canvas.width, canvas.height)
  }
  return canvas
}

/** 求射线与 WGS84 椭球的交点并抬离地表；未命中地球时返回 null。 */
function groundPointOfRay(
  apex: Cesium.Cartesian3,
  direction: Cesium.Cartesian3
): Cesium.Cartesian3 | null {
  const hit = Cesium.IntersectionTests.rayEllipsoid(
    new Cesium.Ray(apex, direction),
    Cesium.Ellipsoid.WGS84
  )
  if (!hit) return null
  const distance = hit.start >= 0 ? hit.start : hit.stop
  if (!(distance > 0)) return null
  const point = Cesium.Cartesian3.add(
    apex,
    Cesium.Cartesian3.multiplyByScalar(direction, distance, new Cesium.Cartesian3()),
    new Cesium.Cartesian3()
  )
  // 稍微抬离椭球面，避免与地球表面深度冲突。
  const cartographic = Cesium.Cartographic.fromCartesian(point)
  cartographic.height += 800
  return Cesium.Cartesian3.fromRadians(
    cartographic.longitude,
    cartographic.latitude,
    cartographic.height
  )
}

/**
 * 计算圆锥波束与 WGS84 椭球的交线，得到贴地覆盖区轮廓。
 * 不使用传感器最大作用距离限制，波束一直延伸到地面。
 */
function traceGroundFootprint(
  apex: Cesium.Cartesian3,
  boresight: Cesium.Cartesian3,
  right: Cesium.Cartesian3,
  up: Cesium.Cartesian3,
  halfAngleDeg: number
): Cesium.Cartesian3[] | null {
  const halfAngle = Cesium.Math.toRadians(halfAngleDeg)
  const sinHalf = Math.sin(halfAngle)
  const cosHalf = Math.cos(halfAngle)
  const segments = 72
  const points: Cesium.Cartesian3[] = []
  for (let index = 0; index < segments; index += 1) {
    const angle = (index / segments) * Cesium.Math.TWO_PI
    const direction = Cesium.Cartesian3.normalize(
      Cesium.Cartesian3.add(
        Cesium.Cartesian3.multiplyByScalar(boresight, cosHalf, new Cesium.Cartesian3()),
        Cesium.Cartesian3.add(
          Cesium.Cartesian3.multiplyByScalar(
            right,
            Math.cos(angle) * sinHalf,
            new Cesium.Cartesian3()
          ),
          Cesium.Cartesian3.multiplyByScalar(
            up,
            Math.sin(angle) * sinHalf,
            new Cesium.Cartesian3()
          ),
          new Cesium.Cartesian3()
        ),
        new Cesium.Cartesian3()
      ),
      new Cesium.Cartesian3()
    )
    const point = groundPointOfRay(apex, direction)
    if (!point) return null
    points.push(point)
  }
  return points
}

/**
 * 计算矩形视场与 WGS84 椭球的交线，得到贴地覆盖区轮廓。
 * 沿远场矩形边框采样射线，不使用传感器最大作用距离限制。
 */
function traceRectGroundFootprint(
  apex: Cesium.Cartesian3,
  boresight: Cesium.Cartesian3,
  right: Cesium.Cartesian3,
  up: Cesium.Cartesian3,
  horizontalFovDeg: number,
  verticalFovDeg: number
): Cesium.Cartesian3[] | null {
  const halfHorizontal = Math.tan(Cesium.Math.toRadians(horizontalFovDeg / 2))
  const halfVertical = Math.tan(Cesium.Math.toRadians(verticalFovDeg / 2))
  const segmentsPerEdge = 18
  const offsets: Array<[number, number]> = []
  for (let index = 0; index < segmentsPerEdge; index += 1) {
    const t = index / segmentsPerEdge
    // 上边（左→右）、右边（上→下）、下边（右→左）、左边（下→上）。
    offsets.push([-halfHorizontal + 2 * halfHorizontal * t, halfVertical])
    offsets.push([halfHorizontal, halfVertical - 2 * halfVertical * t])
    offsets.push([halfHorizontal - 2 * halfHorizontal * t, -halfVertical])
    offsets.push([-halfHorizontal, -halfVertical + 2 * halfVertical * t])
  }

  const points: Cesium.Cartesian3[] = []
  for (const [horizontal, vertical] of offsets) {
    const direction = Cesium.Cartesian3.normalize(
      Cesium.Cartesian3.add(
        boresight,
        Cesium.Cartesian3.add(
          Cesium.Cartesian3.multiplyByScalar(right, horizontal, new Cesium.Cartesian3()),
          Cesium.Cartesian3.multiplyByScalar(up, vertical, new Cesium.Cartesian3()),
          new Cesium.Cartesian3()
        ),
        new Cesium.Cartesian3()
      ),
      new Cesium.Cartesian3()
    )
    const point = groundPointOfRay(apex, direction)
    if (!point) return null
    points.push(point)
  }
  return points
}

/** 按时间线性插值轨迹采样点。 */
function sampleAt(samples: TrackSample[], tSeconds: number): TrackSample | null {
  if (samples.length === 0) return null
  const first = samples[0]
  const last = samples[samples.length - 1]
  if (tSeconds <= first.t_seconds) return first
  if (tSeconds >= last.t_seconds) return last

  const step = samples.length > 1 ? samples[1].t_seconds - first.t_seconds : 1
  const index = Math.min(
    Math.max(Math.floor((tSeconds - first.t_seconds) / (step || 1)), 0),
    samples.length - 2
  )
  const a = samples[index]
  const b = samples[index + 1]
  const span = b.t_seconds - a.t_seconds || 1
  const fraction = (tSeconds - a.t_seconds) / span

  return {
    t_seconds: tSeconds,
    longitude_deg: a.longitude_deg + (b.longitude_deg - a.longitude_deg) * fraction,
    latitude_deg: a.latitude_deg + (b.latitude_deg - a.latitude_deg) * fraction,
    altitude_km: a.altitude_km + (b.altitude_km - a.altitude_km) * fraction
  }
}

/** 插值传感器指向基，并重新归一化各轴。 */
function sensorSampleAt(
  samples: SensorSample[],
  tSeconds: number
): SensorSample | null {
  if (samples.length === 0) return null
  const first = samples[0]
  const last = samples[samples.length - 1]
  if (tSeconds <= first.t_seconds) return first
  if (tSeconds >= last.t_seconds) return last

  const step = samples.length > 1 ? samples[1].t_seconds - first.t_seconds : 1
  const index = Math.min(
    Math.max(Math.floor((tSeconds - first.t_seconds) / (step || 1)), 0),
    samples.length - 2
  )
  const a = samples[index]
  const b = samples[index + 1]
  const span = b.t_seconds - a.t_seconds || 1
  const fraction = (tSeconds - a.t_seconds) / span

  const lerp = (from: [number, number, number], to: [number, number, number]) =>
    normalizeVector([
      from[0] + (to[0] - from[0]) * fraction,
      from[1] + (to[1] - from[1]) * fraction,
      from[2] + (to[2] - from[2]) * fraction
    ])

  return {
    t_seconds: tSeconds,
    boresight: lerp(a.boresight, b.boresight),
    right: lerp(a.right, b.right),
    up: lerp(a.up, b.up)
  }
}

/** 插值卫星姿态采样，并重新归一化三轴。 */
function attitudeAt(samples: AttitudeSample[], tSeconds: number): AttitudeSample | null {
  if (samples.length === 0) return null
  const first = samples[0]
  const last = samples[samples.length - 1]
  if (tSeconds <= first.t_seconds) return first
  if (tSeconds >= last.t_seconds) return last

  const step = samples.length > 1 ? samples[1].t_seconds - first.t_seconds : 1
  const index = Math.min(
    Math.max(Math.floor((tSeconds - first.t_seconds) / (step || 1)), 0),
    samples.length - 2
  )
  const a = samples[index]
  const b = samples[index + 1]
  const span = b.t_seconds - a.t_seconds || 1
  const fraction = (tSeconds - a.t_seconds) / span
  const lerp = (from: [number, number, number], to: [number, number, number]) =>
    normalizeVector([
      from[0] + (to[0] - from[0]) * fraction,
      from[1] + (to[1] - from[1]) * fraction,
      from[2] + (to[2] - from[2]) * fraction
    ])

  return {
    t_seconds: tSeconds,
    x: lerp(a.x, b.x),
    y: lerp(a.y, b.y),
    z: lerp(a.z, b.z),
    quaternion: a.quaternion
  }
}

/** 在 Access 窗口内按时间线性插值链路余量。 */
function linkSampleAt(window: LinkWindow, tSeconds: number) {
  if (window.samples.length === 0) return null
  const first = window.samples[0]
  const last = window.samples[window.samples.length - 1]
  if (tSeconds <= first.t_seconds) return first
  if (tSeconds >= last.t_seconds) return last
  const index = window.samples.findIndex(
    (sample, position) =>
      position < window.samples.length - 1 &&
      tSeconds >= sample.t_seconds &&
      tSeconds <= window.samples[position + 1].t_seconds
  )
  if (index < 0) return last
  const a = window.samples[index]
  const b = window.samples[index + 1]
  const span = b.t_seconds - a.t_seconds || 1
  const fraction = (tSeconds - a.t_seconds) / span
  return {
    ...a,
    t_seconds: tSeconds,
    margin_db: a.margin_db + (b.margin_db - a.margin_db) * fraction,
    elevation_deg: a.elevation_deg + (b.elevation_deg - a.elevation_deg) * fraction
  }
}

/** 在雷达采样序列中查找时间最接近的样本。 */
function nearestRadarSample(samples: RadarReport['samples'], tSeconds: number) {
  if (samples.length === 0) return null
  let nearest = samples[0]
  let best = Math.abs(nearest.t_seconds - tSeconds)
  for (const sample of samples) {
    const distance = Math.abs(sample.t_seconds - tSeconds)
    if (distance < best) {
      best = distance
      nearest = sample
    }
  }
  return nearest
}

function normalizeVector(
  vector: [number, number, number]
): [number, number, number] {
  const norm = Math.hypot(vector[0], vector[1], vector[2]) || 1
  return [vector[0] / norm, vector[1] / norm, vector[2] / norm]
}

/** 由右/上/前向轴构造旋转四元数（局部 +Z 对齐传感器视轴）。 */
function quaternionFromFrame(frame: SensorSample): Cesium.Quaternion {
  const [rx, ry, rz] = frame.right
  const [ux, uy, uz] = frame.up
  const [bx, by, bz] = frame.boresight
  const matrix = new Cesium.Matrix3(rx, ux, bx, ry, uy, by, rz, uz, bz)
  return Cesium.Quaternion.fromRotationMatrix(matrix)
}
