import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { mockInvoke } from "./devMock";

export const inTauri =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const invoke = <T>(cmd: string, args?: Record<string, unknown>) =>
  inTauri ? tauriInvoke<T>(cmd, args) : mockInvoke<T>(cmd, args);

export type Mode = "mock" | "live";
export type SoundMode = "eq" | "speech";
export type AntiWind = "off" | "max" | "auto";
export type SwitchName =
  | "bass-boost"
  | "smart-pause"
  | "on-head-detection"
  | "auto-answer"
  | "comfort-call";

export interface Status {
  battery: number;
  charging: boolean | null;
  anc: boolean;
  adaptive: boolean | null;
  transparency: number | null;
  antiWind: AntiWind | null;
  bassBoost: boolean | null;
  soundMode: SoundMode | null;
  eq: number[] | null;
  eqPreset: string | null;
  smartPause: boolean | null;
  onHeadDetection: boolean | null;
  autoAnswer: boolean | null;
  comfortCall: boolean | null;
  touchControls: boolean | null;
  autoPowerOff: number | null;
  firmware: string | null;
  model: string | null;
}

export interface DeviceInfo {
  name: string;
  address: string;
  channel: number | null;
}

export type ProblemKind =
  | "bluetoothOff"
  | "permissionPending"
  | "permissionDenied"
  | "notPaired"
  | "headsetOff"
  | "channelBusy"
  | "noControlChannel"
  | "platform"
  | "error";

export type Link =
  | { phase: "searching" }
  | { phase: "connected" }
  | { phase: "problem"; kind: ProblemKind; device: string | null; detail: string };

export interface Snapshot {
  mode: Mode;
  link: Link;
  connected: boolean;
  device: DeviceInfo | null;
  status: Status | null;
}

export interface CommandError {
  kind: string;
  message: string;
}

export const SNAPSHOT_EVENT = "headset://snapshot";

export const EQ_BANDS = ["63", "250", "1k", "4k", "8k"] as const;
export const EQ_MIN = -6;
export const EQ_MAX = 6;
export const PRESETS = [
  "Neutral",
  "Rock",
  "Pop",
  "Dance",
  "Hip-hop",
  "Classical",
  "Movie",
  "Jazz",
] as const;

export const api = {
  snapshot: () => invoke<Snapshot>("get_snapshot"),
  setMode: (mode: Mode) => invoke<Snapshot>("set_mode", { mode }),
  reconnect: () => invoke<Snapshot>("reconnect"),
  openSettings: (pane: "bluetooth" | "privacy") => invoke<void>("open_settings", { pane }),
  disconnect: () => invoke<Snapshot>("disconnect"),
  quit: () => invoke<void>("quit"),
  refresh: () => invoke<Snapshot>("refresh"),
  setAnc: (on: boolean) => invoke<Snapshot>("set_anc", { on }),
  setAdaptive: (on: boolean) => invoke<Snapshot>("set_adaptive", { on }),
  setTransparency: (level: number) =>
    invoke<Snapshot>("set_transparency", { level }),
  setEqBand: (band: number, gain: number) =>
    invoke<Snapshot>("set_eq_band", { band, gain }),
  setEq: (gains: number[]) => invoke<Snapshot>("set_eq", { gains }),
  applyPreset: (name: string) => invoke<Snapshot>("apply_preset", { name }),
  setSwitch: (name: SwitchName, on: boolean) =>
    invoke<Snapshot>("set_switch", { name, on }),
  setTouchControls: (on: boolean) =>
    invoke<Snapshot>("set_touch_controls", { on }),
  setSoundMode: (mode: SoundMode) =>
    invoke<Snapshot>("set_sound_mode", { mode }),
  setAutoPowerOff: (minutes: number) =>
    invoke<Snapshot>("set_auto_power_off", { minutes }),
};

export function asCommandError(e: unknown): CommandError {
  if (e && typeof e === "object" && "message" in e)
    return e as CommandError;
  return { kind: "internal", message: String(e) };
}
