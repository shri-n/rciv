import { api, events, type SyncInfo, type SyncOutcome } from "./api";

class SyncStore {
  /** Bumped whenever rows from another device are merged; used to reload screens. */
  version = $state(0);
  info = $state<SyncInfo | null>(null);
  lastOutcome = $state<SyncOutcome | null>(null);
}

export const syncStore = new SyncStore();

export async function refreshSyncInfo(): Promise<void> {
  try {
    syncStore.info = await api.syncInfo();
  } catch {
    // Sync info is best-effort in the shell (keychain unavailable, etc.).
  }
}

export function startSyncEvents(): () => void {
  let disposed = false;
  let unlisten: (() => void) | undefined;
  void events.syncMerged.listen(() => {
    syncStore.version += 1;
    void refreshSyncInfo();
  }).then((fn) => {
    if (disposed) fn();
    else unlisten = fn;
  });
  return () => {
    disposed = true;
    unlisten?.();
  };
}
