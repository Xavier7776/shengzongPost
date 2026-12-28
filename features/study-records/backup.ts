import { planner } from '@/shared/rust/planner'
import { isObject, parseIdentifiedEntry, webBackupFormat, type EntryWithId } from './model'
import { studyPilotTitles } from './study-pilot-titles'

export function parseAndroidRecord(row: unknown): EntryWithId | null {
  if (!isObject(row) || typeof row.unitId !== 'string') return null
  const [kind, number, stage] = row.unitId.split('-')
  const base = kind === 'java' && stage ? 'java-' + number : row.unitId
  const name = Object.hasOwn(studyPilotTitles, base) ? studyPilotTitles[base] : undefined
  try { return planner<EntryWithId | null>('study.android', { row, name }) }
  catch { return null }
}

export function decodeBackup(text: string): EntryWithId[] {
  let data: unknown
  try { data = JSON.parse(text) } catch { throw new Error('无法读取 JSON 文件，请重新选择学习记录备份。') }
  if (!isObject(data) || (data.format !== 'studypilot-backup' && data.format !== webBackupFormat)) {
    throw new Error('请选择 StudyPilot 或网页版学习记录导出的备份。')
  }
  if (data.version !== 1) throw new Error('这个备份版本暂不支持。')
  if (!Array.isArray(data.records)) throw new Error('备份缺少学习记录。')
  const parse = data.format === 'studypilot-backup' ? parseAndroidRecord : parseIdentifiedEntry
  return data.records.map((value, index) => {
    const entry = parse(value)
    if (!entry) throw new Error('备份中的第 ' + (index + 1) + ' 条学习记录格式有误。')
    return entry
  })
}

export function encodeBackup(records: EntryWithId[]) {
  return JSON.stringify({
    format: webBackupFormat, version: 1, exportedAt: new Date().toISOString(),
    records: records.map(({ id, title, track, date, minutes, outcome, note, review, recordedAt }) =>
      ({ id, title, track, date, minutes, outcome, note, review, recordedAt })),
  }, null, 2)
}
