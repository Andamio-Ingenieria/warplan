import { Wrench, Terminal } from "lucide-react";

interface TechIconProps {
  tech: string;
  className?: string;
}

/**
 * Renderiza el ícono SVG distintivo de cada tecnología detectada en el stack
 */
export function TechIcon({ tech, className = "h-3.5 w-3.5 shrink-0" }: TechIconProps) {
  const key = tech.trim().toLowerCase();

  switch (key) {
    case "ruby":
    case "rails":
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
          <path
            d="M6.5 4h11l4 5.5L12 20.5 2.5 9.5 6.5 4Z"
            stroke="#e11d48"
            strokeWidth="1.75"
            strokeLinejoin="round"
            fill="#e11d48"
            fillOpacity="0.16"
          />
          <path d="M2.5 9.5h19M7.5 4l2.5 5.5L12 20.5l2-11L16.5 4" stroke="#e11d48" strokeWidth="1.3" strokeLinejoin="round" />
        </svg>
      );

    case "react":
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
          <circle cx="12" cy="12" r="2" fill="#2dd4bf" />
          <ellipse cx="12" cy="12" rx="9.5" ry="3.8" stroke="#2dd4bf" strokeWidth="1.4" />
          <ellipse
            cx="12"
            cy="12"
            rx="9.5"
            ry="3.8"
            transform="rotate(60 12 12)"
            stroke="#2dd4bf"
            strokeWidth="1.4"
          />
          <ellipse
            cx="12"
            cy="12"
            rx="9.5"
            ry="3.8"
            transform="rotate(120 12 12)"
            stroke="#2dd4bf"
            strokeWidth="1.4"
          />
        </svg>
      );

    case "docker":
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
          <rect x="4" y="9" width="3.2" height="3.2" rx="0.5" stroke="#94a3b8" strokeWidth="1.4" />
          <rect x="8.2" y="9" width="3.2" height="3.2" rx="0.5" stroke="#94a3b8" strokeWidth="1.4" />
          <rect x="12.4" y="9" width="3.2" height="3.2" rx="0.5" stroke="#94a3b8" strokeWidth="1.4" />
          <rect x="8.2" y="4.8" width="3.2" height="3.2" rx="0.5" stroke="#94a3b8" strokeWidth="1.4" />
          <path
            d="M2.5 13.5h15.5c1.8 0 3.2-1 3.5-2.3-.9-.4-2-.3-2.6.2-.2-.9-.8-1.6-1.6-2-.5.8-.5 1.8 0 2.6H2.5c0 4 2.8 7 7.5 7 4.8 0 8.5-2.6 9.5-5.5"
            stroke="#cbd5e1"
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );

    case "vite":
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
          <path
            d="M13.2 2.5 5 13.5h6l-1 8 9-11.5h-6l.2-7.5Z"
            stroke="#f59e0b"
            strokeWidth="1.6"
            strokeLinejoin="round"
            fill="#f59e0b"
            fillOpacity="0.16"
          />
        </svg>
      );

    case "next.js":
    case "nextjs":
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
          <circle cx="12" cy="12" r="9" stroke="#e4e4e7" strokeWidth="1.6" />
          <path d="M9 15.5v-7l7.5 9.2M15 8.5v4.5" stroke="#e4e4e7" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      );

    case "node.js":
    case "nodejs":
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
          <path
            d="M12 2.5 20 7v10l-8 4.5L4 17V7l8-4.5Z"
            stroke="#22c55e"
            strokeWidth="1.6"
            strokeLinejoin="round"
            fill="#22c55e"
            fillOpacity="0.14"
          />
          <path d="M9.5 14.5c0 1 .9 1.5 2.2 1.5 1.4 0 2.3-.6 2.3-1.6 0-.9-.7-1.3-2.2-1.6-1.5-.3-2.2-.7-2.2-1.6 0-.9.8-1.5 2.1-1.5 1.2 0 2 .5 2.1 1.3" stroke="#4ade80" strokeWidth="1.4" strokeLinecap="round" />
        </svg>
      );

    case "python":
    case "django":
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
          <path
            d="M12 3c-3.5 0-4 1.5-4 3.5V9h4v1H6.5C4.5 10 3 11.4 3 14s1.3 4 3.5 4H8v-2.2c0-1.6 1.3-2.8 3-2.8h4c1.4 0 2.5-1.1 2.5-2.5V6.5C17.5 4.3 15.8 3 12 3Z"
            stroke="#eab308"
            strokeWidth="1.5"
            strokeLinejoin="round"
          />
          <circle cx="10.2" cy="6" r="0.8" fill="#eab308" />
        </svg>
      );

    case "rust":
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
          <circle cx="12" cy="12" r="6.5" stroke="#f97316" strokeWidth="1.6" />
          <path
            d="M12 2.5v2.5M12 19v2.5M2.5 12H5M19 12h2.5M5.3 5.3l1.8 1.8M16.9 16.9l1.8 1.8M18.7 5.3l-1.8 1.8M7.1 16.9l-1.8 1.8"
            stroke="#f97316"
            strokeWidth="1.6"
            strokeLinecap="round"
          />
          <circle cx="12" cy="12" r="2.2" fill="#f97316" />
        </svg>
      );

    case "go":
      return (
        <svg viewBox="0 0 24 24" fill="none" className={className} aria-hidden="true">
          <path
            d="M4 12.5h5.5M5.5 9.5H10M3 15.5h5M16.5 9a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7Zm0 3.5h3"
            stroke="#2dd4bf"
            strokeWidth="1.6"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );

    case "make":
      return <Wrench className={`${className} text-zinc-400`} aria-hidden="true" />;

    default:
      return <Terminal className={`${className} text-zinc-400`} aria-hidden="true" />;
  }
}
