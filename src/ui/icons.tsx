/** A small set of line icons (24 x 24 grid, 1.75 stroke), from Benchtop (MIT) with a few added. */
import type { ComponentChildren } from 'preact';

const PATHS = {
  keyboard: (
    <>
      <rect x="2.5" y="6" width="19" height="12.5" rx="2" />
      <path d="M6 10h.01M9.5 10h.01M13 10h.01M16.5 10h.01M6 13.5h.01M18 13.5h.01M9 15.5h6" />
      <path d="M9.5 13.5h.01M13 13.5h.01M16.5 10h1.5" />
    </>
  ),
  spellcheck: (
    <>
      <path d="M3.5 14 7 5l3.5 9M4.8 10.8h4.4" />
      <path d="M13.5 14V5h2.7a2.2 2.2 0 0 1 0 4.4h-2.7m2.7 0a2.3 2.3 0 0 1 0 4.6h-2.7" />
      <path d="m10 17.5 3 3 7.5-7.5" />
    </>
  ),
  columns: (
    <>
      <rect x="3.5" y="4.5" width="17" height="15" rx="2" />
      <path d="M12 4.5v15" />
    </>
  ),
  rows: (
    <>
      <rect x="3.5" y="4.5" width="17" height="15" rx="2" />
      <path d="M3.5 12h17" />
    </>
  ),
  shuffle: (
    <>
      <path d="M3.5 7h3.2c2.3 0 3.6 1.3 4.8 3.4l1 1.7c1.2 2.1 2.5 3.4 4.8 3.4h3.2" />
      <path d="m17.5 4.5 3 2.5-3 2.5" />
      <path d="M3.5 17h3.2c1.4 0 2.4-.5 3.3-1.4M14 8.4c.9-.9 1.9-1.4 3.3-1.4" />
      <path d="m17.5 14.5 3 2.5-3 2.5" />
    </>
  ),
  globe: (
    <>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M3.5 12h17M12 3.5c2.3 2.4 3.5 5.2 3.5 8.5s-1.2 6.1-3.5 8.5c-2.3-2.4-3.5-5.2-3.5-8.5S9.7 5.9 12 3.5z" />
    </>
  ),
  translate: (
    <>
      <path d="M4 5.5h9M8.5 4v1.5M11 5.5c-.8 3.8-3.2 6.8-6.5 8.5" />
      <path d="M6.5 9c1 2 2.6 3.6 4.8 4.6" />
      <path d="m12.5 20 4-9 4 9M14 17h5" />
    </>
  ),
  download: (
    <>
      <path d="M12 3.5v11.5" />
      <path d="m7.5 10.5 4.5 4.5 4.5-4.5" />
      <path d="M4.5 16.5v2a1.5 1.5 0 0 0 1.5 1.5h12a1.5 1.5 0 0 0 1.5-1.5v-2" />
    </>
  ),
  folder: <path d="M3.5 18V6.5a1.5 1.5 0 0 1 1.5-1.5h4l2 2.5h8a1.5 1.5 0 0 1 1.5 1.5V18a1.5 1.5 0 0 1-1.5 1.5H5A1.5 1.5 0 0 1 3.5 18z" />,
  'new-file': (
    <>
      <path d="M13.5 3.5H7a1.5 1.5 0 0 0-1.5 1.5v14A1.5 1.5 0 0 0 7 20.5h10a1.5 1.5 0 0 0 1.5-1.5V8.5z" />
      <path d="M13.5 3.5v5h5M12 11.5v5M9.5 14h5" />
    </>
  ),
  'word-doc': (
    <>
      <path d="M13.5 3.5H7a1.5 1.5 0 0 0-1.5 1.5v14A1.5 1.5 0 0 0 7 20.5h10a1.5 1.5 0 0 0 1.5-1.5V8.5z" />
      <path d="M13.5 3.5v5h5" />
      <path d="m8.5 12 1.2 5 1.8-4 1.8 4 1.2-5" />
    </>
  ),
  external: (
    <>
      <path d="M13.5 4.5h6v6M19.5 4.5 11 13" />
      <path d="M17.5 13.5v4.5a1.5 1.5 0 0 1-1.5 1.5H6A1.5 1.5 0 0 1 4.5 18V8A1.5 1.5 0 0 1 6 6.5h4.5" />
    </>
  ),
  stop: <rect x="6.5" y="6.5" width="11" height="11" rx="1.5" />,
  replace: (
    <>
      <path d="M4.5 8h11M12 4.5 15.5 8 12 11.5" />
      <path d="M19.5 16h-11M12 12.5 8.5 16l3.5 3.5" />
    </>
  ),

  search: (
    <>
      <circle cx="11" cy="11" r="6.5" />
      <path d="m16 16 4.5 4.5" />
    </>
  ),
  star: <path d="m12 3.5 2.6 5.4 5.9.8-4.3 4.1 1 5.9-5.2-2.8-5.2 2.8 1-5.9-4.3-4.1 5.9-.8z" />,
  copy: (
    <>
      <rect x="8.5" y="8.5" width="11" height="11" rx="2" />
      <path d="M15.5 8.5v-2a2 2 0 0 0-2-2h-7a2 2 0 0 0-2 2v7a2 2 0 0 0 2 2h2" />
    </>
  ),
  save: (
    <>
      <path d="M12 4v11" />
      <path d="m7.5 11 4.5 4.5 4.5-4.5" />
      <path d="M5 19.5h14" />
    </>
  ),
  paste: (
    <>
      <rect x="5.5" y="5" width="13" height="15.5" rx="2" />
      <path d="M9 5V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v1" />
      <path d="M9 11h6M9 15h4" />
    </>
  ),
  // An arrow leaving a tray: hand a result to another tool.
  share: (
    <>
      <path d="M12 14.5V4" />
      <path d="m8 7.5 4-3.5 4 3.5" />
      <path d="M6.5 11H5.5a1 1 0 0 0-1 1v7a1 1 0 0 0 1 1h13a1 1 0 0 0 1-1v-7a1 1 0 0 0-1-1h-1" />
    </>
  ),
  open: <path d="M3.5 18V6.5a1.5 1.5 0 0 1 1.5-1.5h4l2 2.5h8a1.5 1.5 0 0 1 1.5 1.5V18a1.5 1.5 0 0 1-1.5 1.5H5A1.5 1.5 0 0 1 3.5 18z" />,
  clear: (
    <>
      <path d="M5 7h14" />
      <path d="M9.5 7V5h5v2" />
      <path d="m7 7 .8 12a1.5 1.5 0 0 0 1.5 1.4h5.4a1.5 1.5 0 0 0 1.5-1.4L17 7" />
    </>
  ),
  swap: (
    <>
      <path d="M4 8.5h14" />
      <path d="m14.5 5 3.5 3.5-3.5 3.5" />
      <path d="M20 15.5H6" />
      <path d="M9.5 12 6 15.5 9.5 19" />
    </>
  ),
  play: <path d="M7.5 5.2v13.6a.6.6 0 0 0 .9.5l11-6.8a.6.6 0 0 0 0-1L8.4 4.7a.6.6 0 0 0-.9.5z" />,
  pause: (
    <>
      <rect x="6.5" y="5" width="3.5" height="14" rx="1" />
      <rect x="14" y="5" width="3.5" height="14" rx="1" />
    </>
  ),
  refresh: (
    <>
      <path d="M19.5 12a7.5 7.5 0 1 1-2.4-5.5" />
      <path d="M19.5 4.5v4h-4" />
    </>
  ),
  settings: (
    <>
      <path d="M4 7h9M17 7h3M4 17h3M11 17h9" />
      <circle cx="15" cy="7" r="2" />
      <circle cx="9" cy="17" r="2" />
    </>
  ),
  sun: (
    <>
      <circle cx="12" cy="12" r="3.8" />
      <path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6 7 7M17 17l1.4 1.4M5.6 18.4 7 17M17 7l1.4-1.4" />
    </>
  ),
  moon: <path d="M19.5 14.2A7.8 7.8 0 0 1 9.8 4.5a7.8 7.8 0 1 0 9.7 9.7z" />,
  monitor: (
    <>
      <rect x="3.5" y="4.5" width="17" height="11.5" rx="1.5" />
      <path d="M9 20h6M12 16v4" />
    </>
  ),
  chevron: <path d="m9 6 6 6-6 6" />,
  close: <path d="m6 6 12 12M18 6 6 18" />,
  check: <path d="m5 12.5 4.5 4.5L19 7.5" />,
  alert: (
    <>
      <path d="M12 4 3 19.5h18z" />
      <path d="M12 10v4.5M12 17.2v.3" />
    </>
  ),
  info: (
    <>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M12 11v5.5M12 7.7v.3" />
    </>
  ),
  sample: (
    <>
      <path d="M9.5 3.5h5M10.5 3.5v5.8L5.3 18a1.7 1.7 0 0 0 1.5 2.5h10.4a1.7 1.7 0 0 0 1.5-2.5l-5.2-8.7V3.5" />
      <path d="M8 15h8" />
    </>
  ),
  menu: <path d="M4 7h16M4 12h16M4 17h16" />,
  home: (
    <>
      <path d="m4 11 8-6.5 8 6.5" />
      <path d="M6.5 9.5V19h11V9.5" />
    </>
  ),
  plus: <path d="M12 5.5v13M5.5 12h13" />,
  up: <path d="m6.5 14 5.5-5.5 5.5 5.5" />,
  down: <path d="m6.5 10 5.5 5.5 5.5-5.5" />,
  dice: (
    <>
      <rect x="4.5" y="4.5" width="15" height="15" rx="2.5" />
      <path d="M9 9v.1M15 15v.1M15 9v.1M9 15v.1M12 12v.1" />
    </>
  ),
  file: (
    <>
      <path d="M7 3.5h7l4 4V19a1.5 1.5 0 0 1-1.5 1.5h-9.5A1.5 1.5 0 0 1 5.5 19V5A1.5 1.5 0 0 1 7 3.5z" />
      <path d="M14 3.5V8h4" />
    </>
  ),
  wrap: (
    <>
      <path d="M4 6.5h16M4 17.5h6" />
      <path d="M4 12h12.5a2.8 2.8 0 0 1 0 5.5H13" />
      <path d="m15 15.5-2 2 2 2" />
    </>
  ),
  eye: (
    <>
      <path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z" />
      <circle cx="12" cy="12" r="2.8" />
    </>
  ),
  image: (
    <>
      <rect x="3.5" y="4.5" width="17" height="15" rx="2" />
      <circle cx="8.5" cy="9.5" r="1.5" />
      <path d="m4 17 5-4.5 3.5 3 3-2.5 4.5 4" />
    </>
  ),
  'rotate-left': (
    <>
      <path d="M4.5 9.5A8 8 0 1 1 5 15" />
      <path d="M4.5 4.5v5h5" />
    </>
  ),
  'rotate-right': (
    <>
      <path d="M19.5 9.5A8 8 0 1 0 19 15" />
      <path d="M19.5 4.5v5h-5" />
    </>
  ),
  left: <path d="m14.5 6-6 6 6 6" />,
  right: <path d="m9.5 6 6 6-6 6" />,
  trash: (
    <>
      <path d="M4.5 7h15" />
      <path d="M9.5 7V5a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v2" />
      <path d="m6.5 7 1 12.5a1.5 1.5 0 0 0 1.5 1.5h6a1.5 1.5 0 0 0 1.5-1.5l1-12.5" />
    </>
  ),
} as const;

export type IconName = keyof typeof PATHS;

export function Icon({ name, size = 16, filled = false, title }: { name: IconName; size?: number; filled?: boolean; title?: string }) {
  const paths: ComponentChildren = PATHS[name];
  return (
    <svg
      class="icon"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill={filled ? 'currentColor' : 'none'}
      stroke="currentColor"
      stroke-width="1.75"
      stroke-linecap="round"
      stroke-linejoin="round"
      role={title ? 'img' : undefined}
      aria-label={title}
      aria-hidden={title ? undefined : 'true'}
    >
      {paths}
    </svg>
  );
}
