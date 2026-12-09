import type { Icon } from '../api/weather'

const CLOUD = 'M8 19h9.5a4 4 0 0 0 .4-7.98A5.5 5.5 0 0 0 7.3 12.1 3.5 3.5 0 0 0 8 19z'

/** Thin line icons that take the surrounding text color. */
export default function WeatherIcon({ icon, size }: { icon: Icon; size: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.2}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {SHAPES[icon]}
    </svg>
  )
}

const SHAPES: Record<Icon, React.ReactNode> = {
  clear: (
    <>
      <circle cx="12" cy="12" r="4" />
      <path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M5.6 18.4 7 17M17 7l1.4-1.4" />
    </>
  ),
  'clear-night': <path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z" />,
  'partly-cloudy': (
    <>
      <path d="M8.5 9.6A3 3 0 0 1 12.8 7M7 3.5v1.2M3 7.5h1.2M4.2 4.2l.9.9M10.3 4.3l-.8.8" />
      <path d={CLOUD} />
    </>
  ),
  cloudy: <path d={CLOUD} />,
  fog: <path d="M4 9h16M3 13h18M5 17h14" />,
  rain: (
    <>
      <path d={CLOUD} transform="translate(0 -3)" />
      <path d="M9 19l-1 2M13 19l-1 2M17 19l-1 2" />
    </>
  ),
  snow: (
    <>
      <path d={CLOUD} transform="translate(0 -3)" />
      <path d="M9 20h.01M13 21h.01M17 20h.01" strokeWidth={2} />
    </>
  ),
  thunder: (
    <>
      <path d={CLOUD} transform="translate(0 -3)" />
      <path d="M13 17l-2 3h3l-2 3" />
    </>
  ),
}
