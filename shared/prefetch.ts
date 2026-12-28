/** Only use spare bandwidth for navigation. Explicit user intent still works on slow links. */
export function canPrefetch() {
  if (typeof navigator === 'undefined' || navigator.onLine === false) return false
  const { connection } = navigator as Navigator & {
    connection?: { saveData?: boolean; effectiveType?: string }
  }
  return !connection?.saveData && connection?.effectiveType !== 'slow-2g' && connection?.effectiveType !== '2g'
}
