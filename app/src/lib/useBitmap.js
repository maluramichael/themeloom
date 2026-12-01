import { useEffect, useState } from "react";
import { call } from "./api";

// Decoded bitmaps per document revision. Old revisions are dropped as soon
// as a newer one is requested, so memory stays bounded.
const cache = new Map();
let cacheRevision = -1;

export function loadBitmap(name, revision, transparent) {
  if (revision !== cacheRevision) {
    cache.clear();
    cacheRevision = revision;
  }
  const key = `${name}|${transparent || ""}`;
  if (!cache.has(key)) {
    const p = call("bitmap", { name, transparent: transparent || null }).catch((e) => {
      cache.delete(key);
      throw e;
    });
    cache.set(key, p);
  }
  return cache.get(key);
}

/** `{ data, error }` for one bitmap; `enabled` allows lazy loading. */
export function useBitmap(name, revision, { transparent = null, enabled = true } = {}) {
  const [state, setState] = useState({ data: null, error: null });
  useEffect(() => {
    if (!name || !enabled) return;
    let alive = true;
    loadBitmap(name, revision, transparent).then(
      (data) => alive && setState({ data, error: null }),
      (error) => alive && setState({ data: null, error: String(error?.message || error) }),
    );
    return () => {
      alive = false;
    };
  }, [name, revision, transparent, enabled]);
  return state;
}
