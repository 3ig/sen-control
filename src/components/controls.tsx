import {
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from "react";

export function Card({
  title,
  icon,
  aside,
  children,
}: {
  title?: string;
  icon?: ReactNode;
  aside?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="card">
      {title && (
        <header className="card-head">
          <h2>
            {icon && <span className="card-icon">{icon}</span>}
            {title}
          </h2>
          {aside}
        </header>
      )}
      {children}
    </section>
  );
}

export function Toggle({
  checked,
  onChange,
  disabled,
  label,
}: {
  checked: boolean;
  onChange: (on: boolean) => void;
  disabled?: boolean;
  label: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      className="toggle"
      disabled={disabled}
      onClick={() => onChange(!checked)}
    >
      <span className="toggle-thumb" />
    </button>
  );
}

export type Tint = "blue" | "purple" | "orange" | "green" | "teal" | "pink" | "gray" | "indigo";

export function Row({
  label,
  hint,
  children,
  disabled,
  icon,
  tint = "blue",
}: {
  label: string;
  hint?: string;
  children: ReactNode;
  disabled?: boolean;
  icon?: ReactNode;
  tint?: Tint;
}) {
  return (
    <div className={`row${disabled ? " is-disabled" : ""}`}>
      {icon && <span className={`row-icon tint-${tint}`}>{icon}</span>}
      <div className="row-text">
        <span className="row-label">{label}</span>
        {hint && <span className="row-hint">{hint}</span>}
      </div>
      {children}
    </div>
  );
}

export function Segmented<T extends string>({
  value,
  options,
  onChange,
  disabled,
  size = "md",
}: {
  value: T;
  options: { value: T; label: ReactNode }[];
  onChange: (v: T) => void;
  disabled?: boolean;
  size?: "sm" | "md";
}) {
  const index = Math.max(
    0,
    options.findIndex((o) => o.value === value),
  );
  return (
    <div
      className={`segmented segmented-${size}`}
      role="radiogroup"
      style={
        {
          "--count": options.length,
          "--index": index,
        } as React.CSSProperties
      }
    >
      <span className="segmented-pill" aria-hidden />
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={o.value === value}
          disabled={disabled}
          onClick={() => o.value !== value && onChange(o.value)}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

/** Horizontal range that previews while dragging and commits on release. */
export function Slider({
  value,
  min = 0,
  max = 100,
  step = 1,
  disabled,
  onCommit,
  format = (v) => `${v}`,
  label,
}: {
  value: number;
  min?: number;
  max?: number;
  step?: number;
  disabled?: boolean;
  onCommit: (v: number) => void;
  format?: (v: number) => string;
  label: string;
}) {
  const [local, setLocal] = useState(value);
  const dragging = useRef(false);
  useEffect(() => {
    if (!dragging.current) setLocal(value);
  }, [value]);
  const pct = ((local - min) / (max - min)) * 100;
  const commit = () => {
    dragging.current = false;
    if (local !== value) onCommit(local);
  };
  return (
    <div className="slider">
      <input
        type="range"
        aria-label={label}
        min={min}
        max={max}
        step={step}
        value={local}
        disabled={disabled}
        style={{ "--pct": `${pct}%` } as React.CSSProperties}
        onPointerDown={() => (dragging.current = true)}
        onChange={(e) => setLocal(Number(e.target.value))}
        onPointerUp={commit}
        onKeyUp={commit}
      />
      <span className="slider-value">{format(local)}</span>
    </div>
  );
}

/** Vertical bipolar slider for an EQ band; commits on release. */
export function EqSlider({
  value,
  min,
  max,
  step,
  label,
  disabled,
  onCommit,
  onPreview,
}: {
  value: number;
  min: number;
  max: number;
  step: number;
  label: string;
  disabled?: boolean;
  onCommit: (v: number) => void;
  /** Called with the value while dragging (and with `null` when done). */
  onPreview?: (v: number | null) => void;
}) {
  const track = useRef<HTMLDivElement>(null);
  const [local, setLocal] = useState(value);
  const [active, setActive] = useState(false);
  useEffect(() => {
    if (!active) setLocal(Math.min(max, Math.max(min, value)));
  }, [value, active, min, max]);

  const fromPointer = (clientY: number) => {
    const r = track.current!.getBoundingClientRect();
    const t = 1 - (clientY - r.top) / r.height;
    const raw = min + Math.min(1, Math.max(0, t)) * (max - min);
    return Math.round(raw / step) * step;
  };
  const down = (e: PointerEvent) => {
    if (disabled) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    setActive(true);
    const v = fromPointer(e.clientY);
    setLocal(v);
    onPreview?.(v);
  };
  const move = (e: PointerEvent) => {
    if (!active) return;
    const v = fromPointer(e.clientY);
    setLocal(v);
    onPreview?.(v);
  };
  const up = () => {
    if (!active) return;
    setActive(false);
    onPreview?.(null);
    if (local !== value) onCommit(local);
  };
  const key = (e: KeyboardEvent) => {
    if (disabled) return;
    const delta =
      e.key === "ArrowUp" || e.key === "ArrowRight"
        ? step
        : e.key === "ArrowDown" || e.key === "ArrowLeft"
          ? -step
          : 0;
    if (e.key === "Home" || e.key === "0") {
      e.preventDefault();
      setLocal(0);
      if (value !== 0) onCommit(0);
      return;
    }
    if (!delta) return;
    e.preventDefault();
    const next = Math.min(max, Math.max(min, local + delta));
    setLocal(next);
    onCommit(next);
  };

  const pos = (v: number) => ((v - min) / (max - min)) * 100;
  const zero = pos(0);
  const at = pos(local);
  const fmt = `${local > 0 ? "+" : ""}${local.toFixed(1)}`;

  return (
    <div className={`eq-band${active ? " is-active" : ""}`}>
      <span className="eq-value">{fmt}</span>
      <div
        ref={track}
        className="eq-track"
        role="slider"
        tabIndex={disabled ? -1 : 0}
        aria-label={`${label} Hz`}
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuenow={local}
        aria-valuetext={`${fmt} dB`}
        aria-disabled={disabled}
        onPointerDown={down}
        onPointerMove={move}
        onPointerUp={up}
        onPointerCancel={up}
        onDoubleClick={() => !disabled && value !== 0 && onCommit(0)}
        onKeyDown={key}
      >
        <span className="eq-zero" style={{ bottom: `${zero}%` }} />
        <span
          className="eq-fill"
          style={{
            bottom: `${Math.min(zero, at)}%`,
            height: `${Math.abs(at - zero)}%`,
          }}
        />
        <span className="eq-thumb" style={{ bottom: `${at}%` }} />
      </div>
      <span className="eq-label">{label}</span>
    </div>
  );
}
