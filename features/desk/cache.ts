// Only a verified session may activate an account. Check the marker in the
// same transaction as every read/write, including late replies after logout.
let opening: Promise<IDBDatabase> | undefined

function database() {
  if (!opening) {
    opening = new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open('zhiyu-desk', 1)
      request.onupgradeneeded = () => request.result.createObjectStore('snapshots')
      request.onerror = request.onblocked = () => reject(Error('缓存不可用'))
      request.onsuccess = () => {
        const db = request.result
        db.onversionchange = () => { db.close(); opening = undefined }
        resolve(db)
      }
    })
  }
  return opening
}

async function transaction<T>(mode: IDBTransactionMode,
  run: (store: IDBObjectStore, done: (result: T) => void) => void): Promise<T | undefined> {
  try {
    if (typeof indexedDB === 'undefined') return
    const db = await database()
    return await new Promise<T | undefined>((resolve, reject) => {
      const tx = db.transaction('snapshots', mode)
      let result: T | undefined
      tx.oncomplete = () => resolve(result)
      tx.onabort = () => reject(tx.error)
      run(tx.objectStore('snapshots'), value => { result = value })
    })
  } catch { return undefined } // Private browsing, full disk or a disabled database.
}

export function activateDesk(owner: number | null) {
  return transaction('readwrite', store => {
    const marker = store.get('active')
    marker.onsuccess = () => {
      if (marker.result === owner || (!owner && !marker.result)) return
      store.clear()
      if (owner) store.put(owner, 'active')
    }
  })
}

export async function cached<T>(owner: number, key: string) {
  const read = transaction<T>('readonly', (store, done) => {
    const marker = store.get('active')
    const item = store.get([owner, key])
    item.onsuccess = () => {
      if (marker.result === owner && item.result?.expires > Date.now()) done(item.result.data)
    }
  })
  // A stalled storage backend must not hold up the network read.
  return Promise.race([read, new Promise<undefined>(resolve => setTimeout(resolve, 150))])
}

export function remember(owner: number, key: string, data: unknown) {
  return transaction('readwrite', store => {
    const marker = store.get('active')
    marker.onsuccess = () => {
      if (marker.result === owner) store.put({ data, expires: Date.now() + 7 * 86400000 }, [owner, key])
    }
  })
}
