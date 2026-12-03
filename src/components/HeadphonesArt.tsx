// Original vector illustration of over-ear headphones in the MOMENTUM style
// (no product photography or logos), with finishes matching common colours.

export type Finish = "black" | "white" | "denim" | "copper";

export const FINISHES: { id: Finish; label: string; swatch: string }[] = [
  { id: "black", label: "Black", swatch: "#1c1c20" },
  { id: "white", label: "White", swatch: "#ece9e3" },
  { id: "denim", label: "Denim", swatch: "#3f5375" },
  { id: "copper", label: "Graphite Copper", swatch: "#b97a52" },
];

type Palette = {
  shell: [string, string];
  pad: [string, string];
  hole: string;
  band: [string, string];
  metal: [string, string];
  rim: string;
  shine: number;
};

const PALETTES: Record<Finish, Palette> = {
  black: {
    shell: ["#45454c", "#131316"],
    pad: ["#2c2c31", "#0d0d0f"],
    hole: "#050506",
    band: ["#3b3b42", "#101013"],
    metal: ["#d4d4da", "#64646c"],
    rim: "rgba(255,255,255,0.10)",
    shine: 0.22,
  },
  white: {
    shell: ["#ffffff", "#d3cfc7"],
    pad: ["#ebe8e1", "#c4bfb5"],
    hole: "#aaa499",
    band: ["#fbfaf7", "#cfcbc2"],
    metal: ["#eeeef2", "#9a9aa3"],
    rim: "rgba(0,0,0,0.10)",
    shine: 0.6,
  },
  denim: {
    shell: ["#6a80a4", "#25334c"],
    pad: ["#3d4c68", "#1a2336"],
    hole: "#111826",
    band: ["#5a6f93", "#202c43"],
    metal: ["#dde0e7", "#7a8191"],
    rim: "rgba(255,255,255,0.12)",
    shine: 0.25,
  },
  copper: {
    shell: ["#4c4c51", "#1b1b1e"],
    pad: ["#303035", "#111113"],
    hole: "#08080a",
    band: ["#45454b", "#151518"],
    metal: ["#f0bf96", "#94573a"],
    rim: "rgba(255,255,255,0.10)",
    shine: 0.2,
  },
};

export function HeadphonesArt({ finish = "black", size = 150 }: { finish?: Finish; size?: number }) {
  const p = PALETTES[finish];
  const id = `hp-${finish}`;
  return (
    <svg
      width={size * 1.2}
      height={size}
      viewBox="0 0 240 200"
      role="img"
      aria-label="Headphones"
      className="hp-art"
    >
      <defs>
        <linearGradient id={`${id}-shell`} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor={p.shell[0]} />
          <stop offset="1" stopColor={p.shell[1]} />
        </linearGradient>
        <linearGradient id={`${id}-pad`} x1="1" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor={p.pad[0]} />
          <stop offset="1" stopColor={p.pad[1]} />
        </linearGradient>
        <linearGradient id={`${id}-band`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor={p.band[0]} />
          <stop offset="1" stopColor={p.band[1]} />
        </linearGradient>
        <linearGradient id={`${id}-metal`} x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" stopColor={p.metal[1]} />
          <stop offset="0.45" stopColor={p.metal[0]} />
          <stop offset="1" stopColor={p.metal[1]} />
        </linearGradient>
        <radialGradient id={`${id}-hole`} cx="0.6" cy="0.5" r="0.6">
          <stop offset="0" stopColor={p.hole} />
          <stop offset="1" stopColor={p.pad[1]} />
        </radialGradient>
        <filter id={`${id}-soft`} x="-50%" y="-50%" width="200%" height="200%">
          <feGaussianBlur stdDeviation="4" />
        </filter>
        <filter id={`${id}-shadow`} x="-20%" y="-200%" width="140%" height="500%">
          <feGaussianBlur stdDeviation="5" />
        </filter>
        <g id={`${id}-cup`}>
          {/* slider arm from the headband into the cup */}
          <rect x="45" y="92" width="8" height="40" rx="3.5" fill={`url(#${id}-metal)`} />
          {/* yoke hugging the top of the cup */}
          <path
            d="M37 122 Q49 106 64 120"
            fill="none"
            stroke={`url(#${id}-metal)`}
            strokeWidth="4.5"
            strokeLinecap="round"
          />
          {/* outer shell */}
          <ellipse cx="48" cy="150" rx="30" ry="42" fill={`url(#${id}-shell)`} stroke={p.rim} />
          {/* soft specular highlight */}
          <ellipse
            cx="39"
            cy="132"
            rx="10"
            ry="17"
            fill="#fff"
            opacity={p.shine}
            filter={`url(#${id}-soft)`}
          />
          {/* cushion seen from the front, facing inward */}
          <ellipse cx="66" cy="151" rx="17" ry="39" fill={`url(#${id}-pad)`} stroke={p.rim} />
          <ellipse cx="70" cy="151" rx="8.5" ry="27" fill={`url(#${id}-hole)`} />
          {/* stitch line on the pad */}
          <ellipse
            cx="66"
            cy="151"
            rx="13.5"
            ry="35"
            fill="none"
            stroke={p.rim}
            strokeDasharray="1.5 2.5"
          />
        </g>
      </defs>

      {/* contact shadow */}
      <ellipse
        cx="120"
        cy="194"
        rx="86"
        ry="4.5"
        fill="#000"
        opacity="0.28"
        filter={`url(#${id}-shadow)`}
      />

      {/* headband */}
      <path
        d="M49 104 C47 18, 193 18, 191 104"
        fill="none"
        stroke={`url(#${id}-band)`}
        strokeWidth="15"
        strokeLinecap="round"
      />
      <path
        d="M57 98 C57 36, 183 36, 183 98"
        fill="none"
        stroke={p.pad[1]}
        strokeOpacity="0.55"
        strokeWidth="4"
        strokeLinecap="round"
      />
      <path
        d="M58 70 C80 30, 160 30, 182 70"
        fill="none"
        stroke="#fff"
        strokeOpacity={p.shine * 0.6}
        strokeWidth="2"
        strokeLinecap="round"
      />

      <use href={`#${id}-cup`} />
      <use href={`#${id}-cup`} transform="translate(240 0) scale(-1 1)" />
    </svg>
  );
}
