// Browser-only stand-in for the Rust commands, so `npm run dev` renders the
// UI in a normal browser (handy for design work). Inside Tauri the real
// commands, including the Rust MockTransport, are always used.
import type { Snapshot, Status } from "./api";

const PRESETS: Record<string, number[]> = {
  Neutral: [0, 0, 0, 0, 0],
  Rock: [0, 2, 2.5, 1.5, -2],
  Pop: [0, -2.5, 0, 2.5, 0],
  Dance: [3.5, 2, -1.5, 1.5, 3],
  "Hip-hop": [3, 1.5, -1.5, 0, -1.5],
  Classical: [-2, -1.5, 0, 3.5, 4],
  Movie: [0, 0, 2, 2, -2],
  Jazz: [-3.2, 0, 2.2, 2.2, 0],
};

const matchPreset = (eq: number[]) =>
  Object.keys(PRESETS).find((k) => PRESETS[k].every((g, i) => Math.abs(g - eq[i]) < 0.05)) ??
  null;

const status: Status = {
  battery: 78,
  charging: false,
  anc: true,
  adaptive: false,
  transparency: 35,
  antiWind: "auto",
  bassBoost: false,
  soundMode: "eq",
  eq: [0, 0, 0, 0, 0],
  eqPreset: "Neutral",
  smartPause: true,
  onHeadDetection: true,
  autoAnswer: false,
  comfortCall: true,
  touchControls: true,
  autoPowerOff: 30,
  firmware: "2.12.24",
  model: new URLSearchParams(location.search).get("model") ?? "M4AEBT Black",
};

// Preview with an EQ preset applied, e.g. ?preset=Dance.
const startPreset = new URLSearchParams(location.search).get("preset");
if (startPreset && PRESETS[startPreset]) {
  status.eq = PRESETS[startPreset].slice();
  status.eqPreset = startPreset;
}

// Preview any connection screen with ?state=headsetOff (etc.); default connects.
const forced = new URLSearchParams(location.search).get("state");

const snap: Snapshot = {
  mode: "live",
  link: { phase: "searching" },
  connected: false,
  device: null,
  status: null,
};

function connectNow() {
  if (forced && snap.mode === "live") {
    snap.link = forced === "searching"
      ? { phase: "searching" }
      : { phase: "problem", kind: forced as any, device: "MOMENTUM 4", detail: forced };
    return;
  }
  Object.assign(snap, {
    link: { phase: "connected" },
    connected: true,
    device: { name: "MOMENTUM 4", address: "00:1B:66:00:00:00", channel: 15 },
    status: status,
  });
}
setTimeout(connectNow, 900);

const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));
const out = () => structuredClone(snap) as Snapshot;

export async function mockInvoke<T>(cmd: string, a: Record<string, any> = {}): Promise<T> {
  await delay(cmd === "connect" ? 500 : 40);
  const s = status;
  const set = (patch: Partial<Status>) => Object.assign(s, patch);
  switch (cmd) {
    case "get_snapshot":
      break;
    case "set_mode":
      Object.assign(snap, { mode: a.mode, link: { phase: "searching" }, connected: false, device: null, status: null });
      setTimeout(connectNow, 600);
      break;
    case "reconnect":
      await delay(600);
      connectNow();
      break;
    case "quit":
    case "open_settings":
      return undefined as T;
    case "disconnect":
      Object.assign(snap, { link: { phase: "searching" }, connected: false, device: null, status: null });
      break;
    case "refresh":
      break;
    case "set_anc":
      set({ anc: a.on });
      break;
    case "set_adaptive":
      set({ adaptive: a.on });
      break;
    case "set_transparency":
      set({ transparency: a.level });
      break;
    case "set_eq_band": {
      const eq = s.eq!.slice();
      eq[a.band] = a.gain;
      set({ eq, eqPreset: matchPreset(eq) });
      break;
    }
    case "set_eq":
      set({ eq: a.gains, eqPreset: matchPreset(a.gains) });
      break;
    case "apply_preset":
      set({ eq: PRESETS[a.name].slice(), eqPreset: a.name });
      break;
    case "set_switch": {
      const key = (
        {
          "bass-boost": "bassBoost",
          "smart-pause": "smartPause",
          "on-head-detection": "onHeadDetection",
          "auto-answer": "autoAnswer",
          "comfort-call": "comfortCall",
        } as const
      )[a.name as "bass-boost"];
      set({ [key]: a.on });
      break;
    }
    case "set_touch_controls":
      set({ touchControls: a.on });
      break;
    case "set_sound_mode":
      set({ soundMode: a.mode });
      break;
    case "set_auto_power_off":
      set({ autoPowerOff: a.minutes });
      break;
    default:
      throw { kind: "internal", message: `unknown command ${cmd}` };
  }
  if (snap.connected) snap.status = s;
  return out() as T;
}
