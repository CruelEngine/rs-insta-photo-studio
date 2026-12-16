import { originalBlobRegistry, UploadedAssetInfo } from "./imageLoader";

const DB_NAME = "scrl-studio-db";
const DB_VERSION = 1;
const PROJECTS_STORE = "projects";
const BLOBS_STORE = "blobs";
const AUTOSAVE_KEY = "autosave";

export interface StoredAssetMeta {
  hash: string;
  name: string;
  naturalWidth: number;
  naturalHeight: number;
}

interface StoredProjectRecord {
  id: string;
  updatedAt: number;
  projectJson: string;
  assets: StoredAssetMeta[];
}

interface StoredBlobRecord {
  hash: string;
  blob: Blob;
}

export interface LoadedAutosaveProject {
  updatedAt: number;
  projectJson: string;
  assets: Array<{ meta: StoredAssetMeta; blob: Blob }>;
}

function openDatabase(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    if (typeof indexedDB === "undefined") {
      reject(new Error("IndexedDB is unavailable"));
      return;
    }
    const request = indexedDB.open(DB_NAME, DB_VERSION);
    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(PROJECTS_STORE)) {
        db.createObjectStore(PROJECTS_STORE, { keyPath: "id" });
      }
      if (!db.objectStoreNames.contains(BLOBS_STORE)) {
        db.createObjectStore(BLOBS_STORE, { keyPath: "hash" });
      }
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () =>
      reject(request.error ?? new Error("Failed to open IndexedDB"));
  });
}

function reqToPromise<T>(req: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error ?? new Error("IndexedDB request failed"));
  });
}

function txDone(tx: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onabort = () => reject(tx.error ?? new Error("IndexedDB transaction aborted"));
    tx.onerror = () => reject(tx.error ?? new Error("IndexedDB transaction failed"));
  });
}

/**
 * Persists the current scene snapshot and referenced original image blobs
 * to IndexedDB under the `"autosave"` project key.
 */
export async function saveAutosaveProject(
  projectJson: string,
  assets: UploadedAssetInfo[],
  referencedHashes: string[]
): Promise<number> {
  const db = await openDatabase();
  const updatedAt = Date.now();
  const refSet = new Set(referencedHashes);
  const relevantAssets = assets.filter((a) => refSet.has(a.hash));

  const tx = db.transaction([PROJECTS_STORE, BLOBS_STORE], "readwrite");
  const projects = tx.objectStore(PROJECTS_STORE);
  const blobs = tx.objectStore(BLOBS_STORE);

  const record: StoredProjectRecord = {
    id: AUTOSAVE_KEY,
    updatedAt,
    projectJson,
    assets: relevantAssets.map((a) => ({
      hash: a.hash,
      name: a.name,
      naturalWidth: a.naturalWidth,
      naturalHeight: a.naturalHeight,
    })),
  };
  projects.put(record);

  for (const asset of relevantAssets) {
    const blob = originalBlobRegistry.get(asset.hash);
    if (blob) {
      const blobRecord: StoredBlobRecord = { hash: asset.hash, blob };
      blobs.put(blobRecord);
    }
  }

  await txDone(tx);
  db.close();
  return updatedAt;
}

/**
 * Loads the most recent autosaved project and its image blobs from IndexedDB.
 */
export async function loadAutosaveProject(): Promise<LoadedAutosaveProject | null> {
  const db = await openDatabase();
  try {
    const tx = db.transaction([PROJECTS_STORE, BLOBS_STORE], "readonly");
    const projects = tx.objectStore(PROJECTS_STORE);
    const blobs = tx.objectStore(BLOBS_STORE);

    const record = (await reqToPromise(
      projects.get(AUTOSAVE_KEY)
    )) as StoredProjectRecord | undefined;
    if (!record) return null;

    const loadedAssets: Array<{ meta: StoredAssetMeta; blob: Blob }> = [];
    for (const meta of record.assets) {
      const blobRec = (await reqToPromise(
        blobs.get(meta.hash)
      )) as StoredBlobRecord | undefined;
      if (blobRec?.blob) {
        loadedAssets.push({ meta, blob: blobRec.blob });
      }
    }

    return {
      updatedAt: record.updatedAt,
      projectJson: record.projectJson,
      assets: loadedAssets,
    };
  } finally {
    db.close();
  }
}

export async function clearAutosaveProject(): Promise<void> {
  const db = await openDatabase();
  try {
    const tx = db.transaction([PROJECTS_STORE, BLOBS_STORE], "readwrite");
    tx.objectStore(PROJECTS_STORE).delete(AUTOSAVE_KEY);
    tx.objectStore(BLOBS_STORE).clear();
    await txDone(tx);
  } finally {
    db.close();
  }
}
