import { memo } from "react";

const BOLTS = [0, 45, 90, 135, 180, 225, 270, 315];
const RIVETS = Array.from({ length: 24 }, (_, i) => i * 15 + 7.5);
const TICKS = Array.from({ length: 60 }, (_, i) => i * 6);
const RING = 205;
const LENGTH = 2 * Math.PI * RING;

/**
 * The GAMEVAULT vault door (the logo, built as a real door). `progress` (0–1) fills the
 * coloured ring; without it the ring is complete.
 */
export const VaultDoor = memo(function VaultDoor({ progress }: { progress?: number | null }) {
  const filled = progress == null ? 1 : Math.max(0, Math.min(1, progress));
  return (
    <>
      {/* The door is thick: a stack of rims behind the front. */}
      {Array.from({ length: 12 }, (_, i) => (
        <span key={i} className="vault-edge" style={{ transform: `translateZ(${-(i + 1) * 3.6}px)` }} />
      ))}
      <span className="vault-back" style={{ transform: "translateZ(-44px)" }} />
      <div className="vault-face">
        <svg viewBox="0 0 600 600" aria-hidden>
          <defs>
            <linearGradient id="vault-ring" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0" stopColor="color-mix(in oklab, var(--gv-accent) 58%, white)" />
              <stop offset="1" stopColor="color-mix(in oklab, var(--gv-accent) 88%, black)" />
            </linearGradient>
            <linearGradient id="vault-steel" x1="0" y1="0" x2="0.4" y2="1">
              <stop offset="0" stopColor="#ffffff" />
              <stop offset="1" stopColor="#b4b8c6" />
            </linearGradient>
            <radialGradient id="vault-inner" cx="0.42" cy="0.34" r="0.75">
              <stop offset="0" stopColor="#2c2a3a" />
              <stop offset="1" stopColor="#14141b" />
            </radialGradient>
          </defs>
          {BOLTS.map((a) => (
            <g key={a} transform={`rotate(${a} 300 300)`}>
              <rect className="vault-bolt" x="283" y="-22" width="34" height="52" rx="8" fill="#c3c7d3" stroke="#6c7080" strokeWidth="2" />
            </g>
          ))}
          <circle cx="300" cy="300" r="298" fill="none" stroke="#0c0d11" strokeWidth="4" />
          <circle cx="300" cy="300" r="256" fill="none" stroke="rgb(0 0 0 / 0.45)" strokeWidth="3" />
          <circle cx="300" cy="300" r="253" fill="none" stroke="rgb(255 255 255 / 0.1)" strokeWidth="2" />
          {RIVETS.map((a) => (
            <g key={a} transform={`rotate(${a} 300 300)`}>
              <circle cx="300" cy="24" r="7.5" fill="#14161b" />
              <circle cx="300" cy="22.6" r="6" fill="#6e7383" />
              <circle cx="298.4" cy="20.8" r="2" fill="#c9cdd9" />
            </g>
          ))}
          <circle cx="300" cy="300" r={RING} fill="url(#vault-inner)" stroke="rgb(0 0 0 / 0.5)" strokeWidth="40" />
          <circle cx="300" cy="300" r={RING} fill="none" stroke="color-mix(in oklab, var(--gv-accent) 24%, #16171d)" strokeWidth="26" />
          <circle
            cx="300"
            cy="300"
            r={RING}
            fill="none"
            stroke="url(#vault-ring)"
            strokeWidth="26"
            strokeLinecap={filled < 1 ? "round" : "butt"}
            strokeDasharray={filled < 1 ? `${filled * LENGTH} ${LENGTH}` : undefined}
            transform="rotate(-90 300 300)"
            opacity={filled > 0 ? 1 : 0}
            style={{ transition: "stroke-dasharray 260ms ease-out" }}
          />
          {TICKS.map((a) => (
            <line
              key={a}
              x1="300"
              y1="126"
              x2="300"
              y2={a % 30 === 0 ? 142 : 134}
              stroke={a % 30 === 0 ? "#a5a9b8" : "#565a68"}
              strokeWidth={a % 30 === 0 ? 3 : 2}
              transform={`rotate(${a} 300 300)`}
            />
          ))}
          <g className="vault-wheel">
            <g stroke="rgb(0 0 0 / 0.4)" strokeWidth="30" strokeLinecap="round" transform="translate(5 9)">
              <line x1="300" y1="300" x2="300" y2="186" />
              <line x1="300" y1="300" x2="399" y2="357" />
              <line x1="300" y1="300" x2="201" y2="357" />
            </g>
            <g stroke="url(#vault-steel)" strokeWidth="26" strokeLinecap="round">
              <line x1="300" y1="300" x2="300.01" y2="186" />
              <line x1="300" y1="300" x2="399" y2="357" />
              <line x1="300" y1="300" x2="201" y2="357" />
            </g>
            <g fill="#f5f6fa" stroke="#8d92a3" strokeWidth="2">
              <circle cx="300" cy="180" r="23" />
              <circle cx="404" cy="360" r="23" />
              <circle cx="196" cy="360" r="23" />
            </g>
          </g>
          <circle cx="300" cy="300" r="46" fill="url(#vault-ring)" stroke="#f5f6fa" strokeWidth="10" />
          <circle cx="288" cy="286" r="12" fill="rgb(255 255 255 / 0.35)" />
        </svg>
      </div>
    </>
  );
});
