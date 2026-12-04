/** The app icon (src-tauri/icons/icon.svg) at UI size, for the panel header. */
export function AppMark({ size = 24 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="100 100 824 824" aria-hidden="true">
      <defs>
        <linearGradient id="appmark-bg" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#4aa3ff" />
          <stop offset="1" stopColor="#0a5fe0" />
        </linearGradient>
      </defs>
      <rect x="100" y="100" width="824" height="824" rx="185" fill="url(#appmark-bg)" />
      <path
        d="M302 600 V 520 A 210 210 0 0 1 722 520 V 600"
        fill="none"
        stroke="#fff"
        strokeWidth="58"
        strokeLinecap="round"
      />
      <rect x="252" y="548" width="140" height="232" rx="62" fill="#fff" />
      <rect x="632" y="548" width="140" height="232" rx="62" fill="#fff" />
      <g fill="#fff" fillOpacity="0.92">
        <rect x="448" y="626" width="32" height="76" rx="16" />
        <rect x="496" y="586" width="32" height="156" rx="16" />
        <rect x="544" y="612" width="32" height="104" rx="16" />
      </g>
    </svg>
  );
}
