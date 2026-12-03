import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  api,
  asCommandError,
  inTauri,
  type Mode,
  type Snapshot,
  type Status,
  SNAPSHOT_EVENT,
} from "./api";

/** Re-read every setting at most this often when the panel is opened, so
 *  changes made elsewhere (e.g. the phone app) show up. */
const REFRESH_ON_OPEN_MS = 10_000;

/** Plain-language text for a failed setting change. */
function friendly(kind: string): string {
  switch (kind) {
    case "unsupported":
      return "Your headphones don't support that setting.";
    case "notConnected":
    case "closed":
    case "timeout":
    case "io":
      return "Couldn't reach your headphones. They may have disconnected.";
    default:
      return "Something went wrong. Please try again.";
  }
}

export function useHeadset() {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const lastRefresh = useRef(0);
  /** Setting changes in flight; background re-reads are ignored meanwhile so
   *  they can't briefly undo what the user just did. */
  const pending = useRef(0);

  // The backend connects (and reconnects) by itself and pushes every change.
  useEffect(() => {
    api.snapshot().then(setSnap).catch(() => {});
    if (!inTauri) {
      // Browser preview: no events, so poll the stand-in.
      const t = setInterval(() => api.snapshot().then(setSnap), 400);
      return () => clearInterval(t);
    }
    const off = listen<Snapshot>(SNAPSHOT_EVENT, (e) => {
      if (pending.current === 0) setSnap(e.payload);
    });
    return () => {
      off.then((f) => f());
    };
  }, []);

  // Opening the panel re-reads all settings (throttled).
  useEffect(() => {
    if (!inTauri) return;
    const off = getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (!focused || Date.now() - lastRefresh.current < REFRESH_ON_OPEN_MS) return;
      lastRefresh.current = Date.now();
      api.refresh().then(setSnap).catch(() => {});
    });
    return () => {
      off.then((f) => f());
    };
  }, []);

  const call = useCallback(async (action: () => Promise<Snapshot>) => {
    setBusy(true);
    setError(null);
    try {
      setSnap(await action());
    } catch {
      api.snapshot().then(setSnap).catch(() => {});
    } finally {
      setBusy(false);
    }
  }, []);

  const retry = useCallback(() => call(api.reconnect), [call]);
  const refresh = useCallback(() => {
    lastRefresh.current = Date.now();
    return call(api.refresh);
  }, [call]);

  const setDemo = useCallback(
    (on: boolean) => {
      const mode: Mode = on ? "mock" : "live";
      setSnap((s) =>
        s ? { ...s, mode, link: { phase: "searching" }, connected: false, status: null } : s,
      );
      return call(() => api.setMode(mode));
    },
    [call],
  );

  /** Applies `patch` immediately, then runs the command; rolls back on error. */
  const run = useCallback(
    async (patch: Partial<Status> | null, action: () => Promise<Snapshot>) => {
      let before: Snapshot | null = null;
      if (patch)
        setSnap((s) => {
          before = s;
          return s?.status ? { ...s, status: { ...s.status, ...patch } } : s;
        });
      pending.current++;
      try {
        const next = await action();
        pending.current--;
        setSnap(next);
      } catch (e) {
        pending.current--;
        if (before) setSnap(before);
        setError(friendly(asCommandError(e).kind));
        api.snapshot().then(setSnap).catch(() => {});
      }
    },
    [],
  );

  return {
    snap,
    status: snap?.connected ? snap.status : null,
    demo: snap?.mode === "mock",
    busy,
    error,
    dismissError: () => setError(null),
    retry,
    refresh,
    setDemo,
    run,
  };
}
