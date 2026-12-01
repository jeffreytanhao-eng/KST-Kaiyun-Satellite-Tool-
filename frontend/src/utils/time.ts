/**
 * 统一的时间显示工具。
 *
 * 产品时区固定为 Asia/Shanghai，时间格式固定为 `YYYY-MM-DD HH:mm:ss`，
 * 不依赖浏览器默认区域设置，避免出现 `12/1/2026, 11:11 AM` 这类美式写法。
 */
export const DISPLAY_TIME_ZONE = 'Asia/Shanghai'

const formatter = new Intl.DateTimeFormat('zh-CN', {
  timeZone: DISPLAY_TIME_ZONE,
  year: 'numeric',
  month: '2-digit',
  day: '2-digit',
  hour: '2-digit',
  minute: '2-digit',
  second: '2-digit',
  hourCycle: 'h23'
})

/** 以 Asia/Shanghai 时区显示日期时间。 */
export function formatBeijingDateTime(value: string | number | Date) {
  const date = value instanceof Date ? value : new Date(value)
  if (Number.isNaN(date.getTime())) return '—'
  const parts = formatter.formatToParts(date)
  const pick = (type: Intl.DateTimeFormatPartTypes) =>
    parts.find((part) => part.type === type)?.value ?? ''
  return `${pick('year')}-${pick('month')}-${pick('day')} ${pick('hour')}:${pick('minute')}:${pick('second')}`
}
