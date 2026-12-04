import { LogicalSize } from "@tauri-apps/api/dpi";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";
import {
  api,
  inTauri,
  EQ_BANDS,
  EQ_MAX,
  EQ_MIN,
  PRESETS,
  type Link,
  type Snapshot,
  type Status,
} from "./api";
import { Card, EqSlider, Row, Segmented, Slider, Toggle } from "./components/controls";
import * as I from "./components/icons";
import { useHeadset } from "./useHeadset";
import { FINISHES, HeadphonesArt, type Finish } from "./components/HeadphonesArt";
import "./styles.css";
import { AppMark } from "./components/AppMark";

type Theme = "system" | "light" | "dark";
type FinishChoice = "auto" | Finish;
type Tab = "noise" | "sound" | "controls";

/** Browser preview only: `?tab=sound&theme=dark` etc. override stored values
 *  (used for screenshots). Ignored inside the app. */
const previewParam = (key: string) =>
  inTauri ? null : new URLSearchParams(location.search).get(key);

// Screenshots: pin the page to the panel's real width, centred.
if (previewParam("frame")) {
  document.documentElement.style.width = "400px";
  document.documentElement.style.margin = "0 auto";
}

function useStored<T extends string>(key: string, initial: T) {
  const [v, setV] = useState<T>(() => {
    const forced = previewParam(key);
    if (forced) return forced as T;
    try {
      return (localStorage.getItem(key) as T) || initial;
    } catch {
      return initial;
    }
  });
  const set = (next: T) => {
    setV(next);
    try {
      localStorage.setItem(key, next);
    } catch {
      /* storage unavailable */
    }
  };
  return [v, set] as const;
}

/** Native vibrancy is configured for macOS only (tauri.conf windowEffects). */
const vibrant = inTauri && navigator.userAgent.includes("Mac");
type Run = ReturnType<typeof useHeadset>["run"];

function useTheme() {
  const [theme, setTheme] = useState<Theme>(() => {
    const forced = previewParam("theme");
    if (forced) return forced as Theme;
    try {
      return (localStorage.getItem("theme") as Theme) || "system";
    } catch {
      return "system";
    }
  });
  useEffect(() => {
    const root = document.documentElement;
    if (theme === "system") delete root.dataset.theme;
    else root.dataset.theme = theme;
    // Keep the native popover material in step with the chosen theme.
    if (inTauri)
      getCurrentWindow()
        .setTheme(theme === "system" ? null : theme)
        .catch(() => {});
    try {
      localStorage.setItem("theme", theme);
    } catch {
      /* storage unavailable */
    }
  }, [theme]);
  return [theme, setTheme] as const;
}

export default function App() {
  const h = useHeadset();
  const [theme, setTheme] = useTheme();
  const [finishChoice, setFinishChoice] = useStored<FinishChoice>("finish", "auto");
  const [tab, setTab] = useStored<Tab>("tab", "noise");
  const appRef = useRef<HTMLDivElement>(null);
  const mainRef = useRef<HTMLElement>(null);
  const innerRef = useRef<HTMLDivElement>(null);
  useFitWindow(appRef, mainRef, innerRef);
  const link = h.snap?.link ?? { phase: "searching" as const };

  return (
    <div ref={appRef} className={`app${vibrant ? " is-vibrant" : ""}`}>
      <header className="top">
        <div className="brand">
          <span className="brand-mark">
            <AppMark />
          </span>
          <span className="brand-name">Sen Control</span>
        </div>
        <Menu
          theme={theme}
          setTheme={setTheme}
          finish={finishChoice}
          setFinish={setFinishChoice}
          detected={h.status ? finishFor(h.status.model, "auto") : null}
          demo={h.demo}
          setDemo={h.setDemo}
          canRefresh={!!h.status}
          onRefresh={h.refresh}
        />
      </header>

      {h.demo && (
        <div className="demo-bar">
          <span>
            <b>Demo</b> · Not your real headphones
          </span>
          <button className="link-btn" onClick={() => h.setDemo(false)}>
            Exit demo
          </button>
        </div>
      )}

      <main className="content" ref={mainRef}>
        <div className="content-inner" ref={innerRef}>
        {h.status && h.snap ? (
          <>
            <Hero snap={h.snap} s={h.status} finish={finishFor(h.status.model, finishChoice)} />
            {h.error && (
              <div className="banner" role="alert">
                <span>{h.error}</span>
                <button onClick={h.dismissError} aria-label="Dismiss">
                  ×
                </button>
              </div>
            )}
            <Segmented<Tab>
              value={tab}
              onChange={setTab}
              options={[
                { value: "noise", label: <><I.Waves /> Noise</> },
                { value: "sound", label: <><I.Sliders /> Sound</> },
                { value: "controls", label: <><I.Hand /> Controls</> },
              ]}
            />
            <div className="tab-page" key={tab}>
              {tab === "noise" && <NoiseCard s={h.status} run={h.run} />}
              {tab === "sound" && <SoundCard s={h.status} run={h.run} />}
              {tab === "controls" && <ControlsCard s={h.status} run={h.run} />}
            </div>
          </>
        ) : (
          <StatusScreen
            link={h.snap ? link : null}
            demo={h.demo}
            busy={h.busy}
            onRetry={h.retry}
            onDemo={() => h.setDemo(true)}
          />
        )}
        </div>
      </main>
    </div>
  );
}

/* ---------- panel height ---------- */

const PANEL_WIDTH = 400;
const PANEL_MIN = 320;
const PANEL_MAX = 640;

/** Sizes the popover window to its content, so each tab gets a panel that fits
 *  it with no empty space below (and scrolls only past PANEL_MAX). */
function useFitWindow(
  appRef: React.RefObject<HTMLDivElement | null>,
  mainRef: React.RefObject<HTMLElement | null>,
  innerRef: React.RefObject<HTMLDivElement | null>,
) {
  useEffect(() => {
    const app = appRef.current;
    const main = mainRef.current;
    const inner = innerRef.current;
    if (!app || !main || !inner) return;
    let last = 0;
    // No requestAnimationFrame here: it is paused while the popover is hidden.
    const fit = () => {
      const cs = getComputedStyle(main);
      const chrome = app.offsetHeight - main.clientHeight;
      const wanted =
        chrome + inner.offsetHeight + parseFloat(cs.paddingTop) + parseFloat(cs.paddingBottom);
      const h = Math.round(Math.min(PANEL_MAX, Math.max(PANEL_MIN, wanted)));
      if (h === last) return;
      last = h;
      document.documentElement.dataset.panelHeight = String(h);
      if (inTauri)
        getCurrentWindow()
          .setSize(new LogicalSize(PANEL_WIDTH, h))
          .catch(() => {});
    };
    const ro = new ResizeObserver(fit);
    ro.observe(inner);
    ro.observe(app);
    document.addEventListener("visibilitychange", fit);
    fit();
    return () => {
      ro.disconnect();
      document.removeEventListener("visibilitychange", fit);
    };
  }, [appRef, mainRef, innerRef]);
}

/* ---------- ⋯ menu ---------- */

function Menu(p: {
  theme: Theme;
  setTheme: (t: Theme) => void;
  finish: FinishChoice;
  setFinish: (f: FinishChoice) => void;
  detected: Finish | null;
  demo: boolean;
  setDemo: (on: boolean) => void;
  canRefresh: boolean;
  onRefresh: () => void;
}) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: Event) => {
      if (e instanceof KeyboardEvent ? e.key === "Escape" : !ref.current?.contains(e.target as Node))
        setOpen(false);
    };
    document.addEventListener("pointerdown", close);
    document.addEventListener("keydown", close);
    window.addEventListener("blur", () => setOpen(false), { once: true });
    return () => {
      document.removeEventListener("pointerdown", close);
      document.removeEventListener("keydown", close);
    };
  }, [open]);
  const pick = (f: () => void) => () => {
    setOpen(false);
    f();
  };

  return (
    <div className="menu-wrap" ref={ref}>
      <button
        className={`icon-btn${open ? " is-on" : ""}`}
        aria-label="More options"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
      >
        <I.More />
      </button>
      {open && (
        <div className="menu" role="menu">
          <div className="menu-section">
            <span className="menu-label">Appearance</span>
            <Segmented<Theme>
              size="sm"
              value={p.theme}
              onChange={p.setTheme}
              options={[
                { value: "system", label: "Auto" },
                { value: "light", label: "Light" },
                { value: "dark", label: "Dark" },
              ]}
            />
          </div>
          <div className="menu-section">
            <span className="menu-label">Headphone colour</span>
            <div className="swatches" role="radiogroup" aria-label="Headphone colour">
              <button
                type="button"
                role="radio"
                aria-checked={p.finish === "auto"}
                className="swatch swatch-auto"
                title={p.detected ? `Automatic (${FINISHES.find((f) => f.id === p.detected)?.label})` : "Automatic"}
                onClick={() => p.setFinish("auto")}
              >
                Auto
              </button>
              {FINISHES.map((f) => (
                <button
                  key={f.id}
                  type="button"
                  role="radio"
                  aria-checked={p.finish === f.id}
                  aria-label={f.label}
                  title={f.label}
                  className="swatch"
                  style={{ "--swatch": f.swatch } as React.CSSProperties}
                  onClick={() => p.setFinish(f.id)}
                />
              ))}
            </div>
          </div>
          <div className="menu-sep" />
          <label className="menu-item menu-toggle">
            <span>
              Demo mode
              <small>Try the app without headphones</small>
            </span>
            <Toggle label="Demo mode" checked={p.demo} onChange={(on) => { setOpen(false); p.setDemo(on); }} />
          </label>
          {p.canRefresh && (
            <button className="menu-item" role="menuitem" onClick={pick(p.onRefresh)}>
              Reload settings from headphones
            </button>
          )}
          <div className="menu-sep" />
          <button className="menu-item" role="menuitem" onClick={pick(() => api.quit())}>
            Quit Sen Control
          </button>
        </div>
      )}
    </div>
  );
}

/* ---------- connected header ---------- */

function BatteryPill({ level, charging }: { level: number; charging: boolean | null }) {
  const tone = charging ? "charging" : level <= 20 ? "low" : "ok";
  return (
    <span
      className={`battery battery-${tone}`}
      aria-label={`Battery ${level}%${charging ? ", charging" : ""}`}
    >
      <span className="battery-glyph" aria-hidden>
        <span className="battery-fill" style={{ width: `${Math.max(6, level)}%` }} />
        {charging && (
          <span className="battery-bolt">
            <I.Bolt />
          </span>
        )}
      </span>
      <span className="battery-text">{level}%</span>
    </span>
  );
}

/** Picks the illustration colour from the model id (e.g. "M4AEBT Denim"). */
function finishFor(model: string | null, choice: FinishChoice): Finish {
  if (choice !== "auto") return choice;
  const m = (model ?? "").toLowerCase();
  if (m.includes("white")) return "white";
  if (m.includes("denim")) return "denim";
  if (m.includes("copper")) return "copper";
  return "black";
}

/** MOMENTUM 4 is rated for about 60 h with noise cancelling on. */
const RATED_HOURS = 60;

function Hero({ snap, s, finish }: { snap: Snapshot; s: Status; finish: Finish }) {
  const name = (snap.device?.name ?? "MOMENTUM 4").replace(/ \(Mock\)$/, "");
  const hours = Math.max(1, Math.round((s.battery / 100) * RATED_HOURS));
  return (
    <section className={`hero${s.anc ? " is-anc" : ""} finish-${finish}`}>
      <div className="hero-stage" aria-hidden>
        <div className="hero-glow" />
        <div className="hero-rings">
          <span />
          <span />
          <span />
        </div>
        <HeadphonesArt finish={finish} size={78} />
      </div>
      <div className="hero-info">
        <h1 className="hero-name">{name}</h1>
        <div className="hero-meta">
          <span className="hero-status">
            <span className="dot dot-connected" />
            {s.charging ? "Charging" : "Connected"}
          </span>
          <span className="hero-sep" />
          <BatteryPill level={s.battery} charging={s.charging} />
        </div>
        <div className="hero-sub">
          {s.charging ? "Battery charging" : `About ${hours} h of listening left`}
        </div>
      </div>
    </section>
  );
}

/* ---------- not connected: one clear message, one clear action ---------- */

type Screen = {
  art: React.ReactNode;
  title: string;
  body: React.ReactNode;
  action?: { label: string; run: "retry" | "bluetooth" | "privacy" | "demo" };
  /** The app keeps trying on its own; say so. */
  auto?: boolean;
  /** Art is the headphones illustration (no tile behind it). */
  bare?: boolean;
};

function screenFor(link: Link, demo: boolean): Screen {
  if (link.phase !== "problem")
    return {
      art: demo ? <span className="spinner" /> : <HeadphonesArt size={84} />,
      bare: !demo,
      title: demo ? "Starting demo…" : "Looking for your headphones",
      body: demo ? "" : "Make sure your MOMENTUM 4 is turned on and connected to this Mac.",
    };
  const name = link.device ?? "Your MOMENTUM 4";
  switch (link.kind) {
    case "bluetoothOff":
      return {
        art: <I.BluetoothBig />,
        title: "Bluetooth is off",
        body: "Turn on Bluetooth to connect to your headphones.",
        action: { label: "Open Bluetooth Settings", run: "bluetooth" },
        auto: true,
      };
    case "permissionPending":
      return {
        art: <I.Lock />,
        title: "Allow Bluetooth access",
        body: (
          <>
            Click <b>Allow</b> in the message from macOS so Sen Control can talk to your
            headphones.
          </>
        ),
        auto: true,
      };
    case "permissionDenied":
      return {
        art: <I.Lock />,
        title: "Bluetooth access is off",
        body: (
          <>
            Sen Control needs Bluetooth to reach your headphones. Turn on <b>Sen Control</b> in
            Privacy &amp; Security › Bluetooth.
          </>
        ),
        action: { label: "Open Privacy Settings", run: "privacy" },
        auto: true,
      };
    case "notPaired":
      return {
        art: <I.Headphones size={30} />,
        title: "Connect your headphones",
        body: "Put your MOMENTUM 4 in pairing mode, then choose it in Bluetooth Settings.",
        action: { label: "Open Bluetooth Settings", run: "bluetooth" },
        auto: true,
      };
    case "headsetOff":
      return {
        art: <HeadphonesArt size={84} />,
        bare: true,
        title: "Turn on your headphones",
        body: `${name} isn't connected to this Mac. Turn it on, or connect it in Bluetooth Settings.`,
        action: { label: "Open Bluetooth Settings", run: "bluetooth" },
        auto: true,
      };
    case "channelBusy":
      return {
        art: <I.Phone />,
        title: "Headphones are busy",
        body:
          "Another app is using the headphone controls, such as Smart Control on your phone. Close it, then try again.",
        action: { label: "Try Again", run: "retry" },
        auto: true,
      };
    case "platform":
      return {
        art: <I.Laptop />,
        title: "Not available on this computer yet",
        body: "Controlling headphones works on macOS for now. You can still look around in demo mode.",
        action: { label: "Try the Demo", run: "demo" },
      };
    case "noControlChannel":
    case "error":
    default:
      return {
        art: <I.Alert />,
        title: "Can't reach the controls",
        body: "Turn your headphones off and on again, then try again.",
        action: { label: "Try Again", run: "retry" },
        auto: true,
      };
  }
}

function StatusScreen(p: {
  link: Link | null;
  demo: boolean;
  busy: boolean;
  onRetry: () => void;
  onDemo: () => void;
}) {
  if (!p.link) return <div className="status-screen" />;
  const sc = screenFor(p.link, p.demo);
  const act = sc.action;
  const doAction = () => {
    if (!act) return;
    if (act.run === "retry") p.onRetry();
    else if (act.run === "demo") p.onDemo();
    else api.openSettings(act.run).catch(() => {});
  };
  const showDemoLink = !p.demo && act?.run !== "demo";
  return (
    <div className="status-screen" aria-live="polite">
      <div className={sc.bare ? "status-hp" : "status-art"}>{sc.art}</div>
      <h1 className="status-title">{sc.title}</h1>
      {sc.body && <p className="status-body">{sc.body}</p>}
      {act && (
        <button className="btn btn-primary btn-lg" onClick={doAction} disabled={p.busy}>
          {p.busy && act.run === "retry" ? "Connecting…" : act.label}
        </button>
      )}
      {sc.auto && !p.busy && (
        <p className="status-auto">
          <span className="pulse" /> Connects automatically when ready
        </p>
      )}
      {showDemoLink && (
        <button className="link-btn status-demo" onClick={p.onDemo}>
          Just looking around? Try the demo
        </button>
      )}
    </div>
  );
}

function ModeTile(p: {
  on: boolean;
  icon: React.ReactNode;
  title: string;
  sub: string;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={p.on}
      className={`mode${p.on ? " is-on" : ""}`}
      onClick={() => !p.on && p.onClick()}
    >
      <span className="mode-icon">{p.icon}</span>
      <span className="mode-title">{p.title}</span>
      <span className="mode-sub">{p.sub}</span>
    </button>
  );
}

function NoiseCard({ s, run }: { s: Status; run: Run }) {
  const adaptive = s.adaptive === true;
  return (
    <Card>
      <div className="modes" role="radiogroup" aria-label="Noise cancelling">
        <ModeTile
          on={s.anc}
          icon={<I.Shield />}
          title="Noise Cancelling"
          sub="Block out the world"
          onClick={() => run({ anc: true }, () => api.setAnc(true))}
        />
        <ModeTile
          on={!s.anc}
          icon={<I.Ear />}
          title="Off"
          sub="No noise cancelling"
          onClick={() => run({ anc: false }, () => api.setAnc(false))}
        />
      </div>
      {s.adaptive !== null && (
        <Row
          label="Adaptive"
          hint="Adjusts to your surroundings"
          icon={<I.Sparkle />}
          tint="purple"
        >
          <Toggle
            label="Adaptive"
            checked={adaptive}
            onChange={(on) => run({ adaptive: on }, () => api.setAdaptive(on))}
          />
        </Row>
      )}
      {s.transparency !== null && (
        <div className={`field${adaptive ? " is-disabled" : ""}`}>
          <div className="field-head">
            <span className="row-label">Transparency</span>
            <span className="row-hint">
              {adaptive ? "Set by Adaptive" : "How much of the outside you hear"}
            </span>
          </div>
          <Slider
            label="Transparency level"
            value={s.transparency}
            disabled={adaptive}
            format={(v) => `${v}%`}
            onCommit={(v) => run({ transparency: v }, () => api.setTransparency(v))}
          />
        </div>
      )}
    </Card>
  );
}

/** Smooth curve through the band gains (Catmull-Rom → Bézier). */
function EqCurve({ gains }: { gains: number[] }) {
  const W = 500;
  const H = 140;
  const y = (g: number) => (1 - (g - EQ_MIN) / (EQ_MAX - EQ_MIN)) * H;
  const pts = gains.map((g, i) => [((i + 0.5) * W) / gains.length, y(g)]);
  const all = [[0, pts[0][1]], ...pts, [W, pts[pts.length - 1][1]]];
  let d = `M${all[0][0]} ${all[0][1]}`;
  for (let i = 0; i < all.length - 1; i++) {
    const p0 = all[i - 1] ?? all[i];
    const [p1, p2] = [all[i], all[i + 1]];
    const p3 = all[i + 2] ?? p2;
    const c1 = [p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6];
    const c2 = [p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6];
    d += ` C${c1[0]} ${c1[1]} ${c2[0]} ${c2[1]} ${p2[0]} ${p2[1]}`;
  }
  return (
    <svg className="eq-curve" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" aria-hidden>
      <defs>
        <linearGradient id="eq-fill" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="var(--accent)" stopOpacity="0.32" />
          <stop offset="1" stopColor="var(--accent)" stopOpacity="0" />
        </linearGradient>
      </defs>
      <line x1="0" x2={W} y1={y(0)} y2={y(0)} className="eq-zero-line" vectorEffect="non-scaling-stroke" />
      <path d={`${d} L${W} ${H} L0 ${H} Z`} fill="url(#eq-fill)" />
      <path d={d} className="eq-line" vectorEffect="non-scaling-stroke" />
    </svg>
  );
}

function SoundCard({ s, run }: { s: Status; run: Run }) {
  const podcast = s.soundMode === "speech";
  const gains = s.eq ?? [0, 0, 0, 0, 0];
  const [drag, setDrag] = useState<{ band: number; gain: number } | null>(null);
  const shown = gains.map((g, i) => (drag?.band === i ? drag.gain : g));
  const setBand = (band: number, gain: number) => {
    const next = gains.slice();
    next[band] = gain;
    run({ eq: next, eqPreset: null }, () => api.setEqBand(band, gain));
  };
  return (
    <Card>
      {s.eq && (
        <div className={`eq${podcast ? " is-disabled" : ""}`}>
          <div className="eq-grid">
            <div className="eq-scale" aria-hidden>
              <span>+6</span>
              <span>+3</span>
              <span>0</span>
              <span>−3</span>
              <span>−6</span>
            </div>
            <EqCurve gains={shown} />
            {EQ_BANDS.map((label, i) => (
              <EqSlider
                key={label}
                label={label}
                value={gains[i]}
                min={EQ_MIN}
                max={EQ_MAX}
                step={0.5}
                disabled={podcast}
                onPreview={(v) => setDrag(v === null ? null : { band: i, gain: v })}
                onCommit={(v) => setBand(i, v)}
              />
            ))}
          </div>
          <div className="presets" role="list">
            {PRESETS.map((p) => (
              <button
                key={p}
                role="listitem"
                className={`chip${s.eqPreset === p ? " is-on" : ""}`}
                disabled={podcast}
                onClick={() => run({ eqPreset: p }, () => api.applyPreset(p))}
              >
                {p}
              </button>
            ))}
          </div>
        </div>
      )}
      {s.bassBoost !== null && (
        <Row
          label="Bass Boost"
          hint={podcast ? "Off in Podcast Mode" : "Extra low-end punch"}
          disabled={podcast}
          icon={<I.Speaker />}
          tint="orange"
        >
          <Toggle
            label="Bass Boost"
            checked={s.bassBoost}
            disabled={podcast}
            onChange={(on) => run({ bassBoost: on }, () => api.setSwitch("bass-boost", on))}
          />
        </Row>
      )}
      {s.soundMode !== null && (
        <Row label="Podcast Mode" hint="Clearer voices for talk and podcasts" icon={<I.Mic />} tint="pink">
          <Toggle
            label="Podcast Mode"
            checked={podcast}
            onChange={(on) => {
              const mode = on ? "speech" : "eq";
              run({ soundMode: mode }, () => api.setSoundMode(mode));
            }}
          />
        </Row>
      )}
    </Card>
  );
}

function ControlsCard({ s, run }: { s: Status; run: Run }) {
  const items = [
    s.smartPause !== null && (
      <Row key="sp" label="Smart Pause" hint="Pause when you take them off" icon={<I.Pause />} tint="orange">
        <Toggle
          label="Smart Pause"
          checked={s.smartPause}
          onChange={(on) => run({ smartPause: on }, () => api.setSwitch("smart-pause", on))}
        />
      </Row>
    ),
    s.touchControls !== null && (
      <Row key="tc" label="Touch Controls" hint="Swipe and tap the right ear cup" icon={<I.Hand />} tint="blue">
        <Toggle
          label="Touch Controls"
          checked={s.touchControls}
          onChange={(on) => run({ touchControls: on }, () => api.setTouchControls(on))}
        />
      </Row>
    ),
    s.onHeadDetection !== null && (
      <Row key="oh" label="On-head Detection" hint="Know when you're wearing them" icon={<I.Person />} tint="green">
        <Toggle
          label="On-head Detection"
          checked={s.onHeadDetection}
          onChange={(on) =>
            run({ onHeadDetection: on }, () => api.setSwitch("on-head-detection", on))
          }
        />
      </Row>
    ),
    s.comfortCall !== null && (
      <Row key="cc" label="Comfort Call" hint="Hear your own voice on calls" icon={<I.Call />} tint="teal">
        <Toggle
          label="Comfort Call"
          checked={s.comfortCall}
          onChange={(on) => run({ comfortCall: on }, () => api.setSwitch("comfort-call", on))}
        />
      </Row>
    ),
    s.autoPowerOff !== null && (
      <Row key="apo" label="Auto Power Off" hint="When idle and not worn" icon={<I.PowerSm />} tint="gray">
        <select
          className="select"
          value={s.autoPowerOff}
          onChange={(e) => {
            const m = Number(e.target.value);
            run({ autoPowerOff: m }, () => api.setAutoPowerOff(m));
          }}
        >
          <option value={15}>15 min</option>
          <option value={30}>30 min</option>
          <option value={60}>1 hour</option>
          <option value={0}>Never</option>
        </select>
      </Row>
    ),
  ].filter(Boolean);
  if (!items.length) return null;
  return (
    <Card>
      {items}
    </Card>
  );
}
