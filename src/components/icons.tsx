const base = {
  width: 18,
  height: 18,
  viewBox: "0 0 24 24",
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1.8,
  strokeLinecap: "round" as const,
  strokeLinejoin: "round" as const,
};

export const Headphones = (p: { size?: number }) => (
  <svg {...base} width={p.size ?? 18} height={p.size ?? 18}>
    <path d="M3 14v-2a9 9 0 0 1 18 0v2" />
    <rect x="2.5" y="13" width="5" height="8" rx="2" />
    <rect x="16.5" y="13" width="5" height="8" rx="2" />
  </svg>
);
export const Waves = () => (
  <svg {...base}>
    <path d="M2 12c2-4 4-4 6 0s4 4 6 0 4-4 6 0" />
    <path d="M2 18c2-2.5 4-2.5 6 0" opacity=".5" />
    <path d="M16 6c2-2.5 4-2.5 6 0" opacity=".5" />
  </svg>
);
export const Sliders = () => (
  <svg {...base}>
    <path d="M6 4v16M12 4v16M18 4v16" opacity=".35" />
    <circle cx="6" cy="14" r="2.2" fill="currentColor" />
    <circle cx="12" cy="8" r="2.2" fill="currentColor" />
    <circle cx="18" cy="12" r="2.2" fill="currentColor" />
  </svg>
);
export const Hand = () => (
  <svg {...base}>
    <path d="M8 13V5.5a1.5 1.5 0 0 1 3 0V11" />
    <path d="M11 10V4.5a1.5 1.5 0 0 1 3 0V11" />
    <path d="M14 10.5V6a1.5 1.5 0 0 1 3 0v7.5a6.5 6.5 0 0 1-6.5 6.5h-.6a6 6 0 0 1-4.6-2.2L3.6 15a1.6 1.6 0 0 1 2.4-2l2 2" />
  </svg>
);
export const Bolt = () => (
  <svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor">
    <path d="M13 2 4 14h7l-1 8 9-12h-7z" />
  </svg>
);
export const Sun = () => (
  <svg {...base} width={16} height={16}>
    <circle cx="12" cy="12" r="4" />
    <path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
  </svg>
);
export const Moon = () => (
  <svg {...base} width={16} height={16}>
    <path d="M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z" />
  </svg>
);
export const Auto = () => (
  <svg {...base} width={16} height={16}>
    <circle cx="12" cy="12" r="8.5" />
    <path d="M12 3.5v17a8.5 8.5 0 0 0 0-17z" fill="currentColor" />
  </svg>
);
export const Refresh = () => (
  <svg {...base} width={15} height={15}>
    <path d="M20 11a8 8 0 0 0-14.6-4.5L4 8" />
    <path d="M4 3v5h5" />
    <path d="M4 13a8 8 0 0 0 14.6 4.5L20 16" />
    <path d="M20 21v-5h-5" />
  </svg>
);
export const Bluetooth = () => (
  <svg {...base} width={14} height={14}>
    <path d="m7 7 10 10-5 5V2l5 5L7 17" />
  </svg>
);
export const Flask = () => (
  <svg {...base} width={14} height={14}>
    <path d="M9 3h6M10 3v6l-5.5 9.5A1.7 1.7 0 0 0 6 21h12a1.7 1.7 0 0 0 1.5-2.5L14 9V3" />
    <path d="M7.5 15h9" />
  </svg>
);
export const More = () => (
  <svg {...base}>
    <circle cx="5" cy="12" r="1.4" fill="currentColor" stroke="none" />
    <circle cx="12" cy="12" r="1.4" fill="currentColor" stroke="none" />
    <circle cx="19" cy="12" r="1.4" fill="currentColor" stroke="none" />
  </svg>
);
export const BluetoothBig = () => (
  <svg {...base} width={30} height={30} strokeWidth={1.6}>
    <path d="m7 7 10 10-5 5V2l5 5L7 17" />
  </svg>
);
export const Lock = () => (
  <svg {...base} width={30} height={30} strokeWidth={1.6}>
    <rect x="5" y="11" width="14" height="10" rx="2.5" />
    <path d="M8 11V8a4 4 0 0 1 8 0v3" />
  </svg>
);
export const Phone = () => (
  <svg {...base} width={30} height={30} strokeWidth={1.6}>
    <rect x="7" y="2.5" width="10" height="19" rx="2.5" />
    <path d="M11 18.5h2" />
  </svg>
);
export const Power = () => (
  <svg {...base} width={30} height={30} strokeWidth={1.6}>
    <path d="M12 3v8" />
    <path d="M6.3 6.8a8 8 0 1 0 11.4 0" />
  </svg>
);
export const Alert = () => (
  <svg {...base} width={30} height={30} strokeWidth={1.6}>
    <circle cx="12" cy="12" r="9" />
    <path d="M12 7.5v5.5M12 16.5v.01" />
  </svg>
);
export const Laptop = () => (
  <svg {...base} width={30} height={30} strokeWidth={1.6}>
    <rect x="4" y="5" width="16" height="11" rx="1.8" />
    <path d="M2 19h20" />
  </svg>
);
export const Pause = () => (
  <svg {...base}>
    <rect x="7" y="5" width="3.2" height="14" rx="1.2" fill="currentColor" stroke="none" />
    <rect x="13.8" y="5" width="3.2" height="14" rx="1.2" fill="currentColor" stroke="none" />
  </svg>
);
export const Person = () => (
  <svg {...base}>
    <circle cx="12" cy="8" r="3.6" />
    <path d="M5 20c.8-3.8 3.6-5.8 7-5.8s6.2 2 7 5.8" />
  </svg>
);
export const Call = () => (
  <svg {...base}>
    <path d="M6.5 3.5h3l1.5 4-2 1.3a10 10 0 0 0 6.2 6.2l1.3-2 4 1.5v3a2 2 0 0 1-2.2 2A16.5 16.5 0 0 1 4.5 5.7a2 2 0 0 1 2-2.2z" />
  </svg>
);
export const PowerSm = () => (
  <svg {...base}>
    <path d="M12 3.5v7.5" />
    <path d="M6.6 7a7.5 7.5 0 1 0 10.8 0" />
  </svg>
);
export const Sparkle = () => (
  <svg {...base}>
    <path d="M12 3.5l1.8 5.2 5.2 1.8-5.2 1.8L12 17.5l-1.8-5.2L5 10.5l5.2-1.8z" />
    <path d="M18.5 15.5l.7 1.8 1.8.7-1.8.7-.7 1.8-.7-1.8-1.8-.7 1.8-.7z" />
  </svg>
);
export const Speaker = () => (
  <svg {...base}>
    <path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z" />
    <path d="M15.5 9a4.2 4.2 0 0 1 0 6M18.2 6.5a8 8 0 0 1 0 11" />
  </svg>
);
export const Mic = () => (
  <svg {...base}>
    <rect x="9" y="3.5" width="6" height="10.5" rx="3" />
    <path d="M6 11.5a6 6 0 0 0 12 0M12 17.5v3" />
  </svg>
);
export const Shield = () => (
  <svg {...base} width={22} height={22}>
    <path d="M12 3l7 2.6v5.6c0 4.6-3 8.1-7 9.8-4-1.7-7-5.2-7-9.8V5.6z" />
    <path d="M8.5 12.2c1.2-1.6 2.3-1.6 3.5 0s2.3 1.6 3.5 0" />
  </svg>
);
export const Ear = () => (
  <svg {...base} width={22} height={22}>
    <path d="M7 9.5a5 5 0 0 1 10 0c0 3-2.5 3.6-3.3 5.8-.6 1.8-1.4 4.2-4 4.2A2.7 2.7 0 0 1 7 17" />
    <path d="M10 10a2 2 0 0 1 4 0c0 1-.7 1.5-1.3 2" />
    <path d="M2.5 9c.6-1.3 1.3-2.3 2.2-3M21.5 9c-.6-1.3-1.3-2.3-2.2-3" opacity=".5" />
  </svg>
);
export const Wind = () => (
  <svg {...base}>
    <path d="M3 9h11a2.5 2.5 0 1 0-2.5-2.5M3 13h15a2.5 2.5 0 1 1-2.5 2.5M3 17h7" />
  </svg>
);
