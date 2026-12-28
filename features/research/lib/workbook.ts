// Shared wire format; keep Univer's browser runtime out of server bundles.
import type { IWorkbookData } from '@univerjs/presets'

export interface SavedWorkbook {
  snapshot: IWorkbookData
  revision: number
  updated_at: string
}

// Keep cell data in the original snapshot, outside the validation envelope.
export function workbookStructure(value: unknown) {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return null
  const { id, name, sheetOrder, sheets } = value as Record<string, unknown>
  if (!sheets || typeof sheets !== 'object' || Array.isArray(sheets)) return null
  const dimensions = Object.entries(sheets).map(([key, sheet]) => {
    if (!sheet || typeof sheet !== 'object' || Array.isArray(sheet)) return [key, null]
    const { id, rowCount, columnCount } = sheet
    return [key, { id, rowCount, columnCount }]
  })
  return { id, name, sheetOrder, sheets: Object.fromEntries(dimensions) }
}
