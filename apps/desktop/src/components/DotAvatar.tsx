import { useMemo, type CSSProperties } from "react";
import type { DotState } from "@glm/shared";
import { createDot, hashSeed, mouthPath, smoothPath } from "../lib/dot";

export interface DotAvatarProps {
  seed: string;
  state?: DotState;
  size?: number;
  name?: string;
  className?: string;
  /** Affiche un halo lumineux derrière l'avatar (états vides, héros). */
  glow?: boolean;
}

/**
 * Avatar Dot animé, 100 % SVG + CSS. Léger et déterministe :
 * le même seed produit toujours le même visage.
 */
export function DotAvatar({
  seed,
  state = "idle",
  size = 36,
  name,
  className,
  glow = false,
}: DotAvatarProps) {
  const dot = useMemo(() => createDot(seed), [seed]);
  const bodyPath = useMemo(() => smoothPath(dot.points), [dot.points]);
  const gradientId = useMemo(() => `dot-shade-${hashSeed(dot.seed)}`, [dot.seed]);

  const eyeOffset = dot.eyeGap / 2;
  const leftEye = 50 - eyeOffset;
  const rightEye = 50 + eyeOffset;
  const lensRadius = dot.eyeStyle === "wide" ? 8.4 : 7;

  const style = {
    "--dot-accent": dot.accent,
    "--dot-body": dot.body,
    width: size,
    height: size,
    "--blink-delay": `${(Math.abs(dot.seed.length * 37) % 30) / 10}s`,
  } as CSSProperties;

  const stateClass = `dot dot--${state}${glow ? " dot--glow" : ""}${
    className ? ` ${className}` : ""
  }`;

  return (
    <span
      className={stateClass}
      style={style}
      role="img"
      aria-label={`Dot ${name ?? dot.seed} — ${state}`}
      data-seed={dot.seed}
    >
      <svg viewBox="0 0 100 100" width="100%" height="100%" aria-hidden="true">
        <defs>
          <radialGradient id={gradientId} cx="35%" cy="28%" r="80%">
            <stop offset="0%" stopColor="#ffffff" stopOpacity="0.35" />
            <stop offset="55%" stopColor="#ffffff" stopOpacity="0.04" />
            <stop offset="100%" stopColor="#000000" stopOpacity="0.22" />
          </radialGradient>
        </defs>

        <ellipse cx="50" cy="88" rx="26" ry="4" fill="rgba(0,0,0,0.35)" />

        {dot.accessory === "antenna" && (
          <g className="dot-antenna">
            <path
              d="M50 19 L50 9"
              stroke={dot.accent}
              strokeWidth="2.4"
              strokeLinecap="round"
            />
            <circle cx="50" cy="7" r="3.6" fill={dot.accent} />
          </g>
        )}

        <g className="dot-body-group">
          <path d={bodyPath} fill={dot.body} />
          <path d={bodyPath} fill={`url(#${gradientId})`} />

          {dot.accessory === "hat" && (
            <path
              d="M28 30 Q50 8 72 30 L70 33 Q50 16 30 33 Z"
              fill={dot.accent}
              opacity="0.95"
            />
          )}

          {dot.accessory === "glasses" && (
            <g
              stroke={dot.ink}
              strokeWidth="1.9"
              fill="none"
              strokeLinecap="round"
            >
              <circle cx={leftEye} cy={dot.eyeY} r={lensRadius} />
              <circle cx={rightEye} cy={dot.eyeY} r={lensRadius} />
              <path
                d={`M${leftEye + lensRadius} ${dot.eyeY - 1} Q50 ${dot.eyeY - 2.6} ${rightEye - lensRadius} ${dot.eyeY - 1}`}
              />
              <path
                d={`M${leftEye - lensRadius} ${dot.eyeY - 1} L${leftEye - lensRadius - 5} ${dot.eyeY - 2.4}`}
              />
              <path
                d={`M${rightEye + lensRadius} ${dot.eyeY - 1} L${rightEye + lensRadius + 5} ${dot.eyeY - 2.4}`}
              />
            </g>
          )}

          <g className="dot-eyes">
            {dot.eyeStyle === "sleepy" ? (
              <>
                <path
                  d={`M${leftEye - 6} ${dot.eyeY} Q${leftEye} ${dot.eyeY + 4} ${leftEye + 6} ${dot.eyeY}`}
                  stroke={dot.ink}
                  strokeWidth="3"
                  strokeLinecap="round"
                  fill="none"
                />
                <path
                  d={`M${rightEye - 6} ${dot.eyeY} Q${rightEye} ${dot.eyeY + 4} ${rightEye + 6} ${dot.eyeY}`}
                  stroke={dot.ink}
                  strokeWidth="3"
                  strokeLinecap="round"
                  fill="none"
                />
              </>
            ) : (
              <>
                <ellipse
                  className="dot-eye"
                  cx={leftEye}
                  cy={dot.eyeY}
                  rx={dot.eyeStyle === "wide" ? 6.4 : 4.6}
                  ry={dot.eyeStyle === "wide" ? 7.2 : 5.6}
                  fill={dot.ink}
                />
                <ellipse
                  className="dot-eye"
                  cx={rightEye}
                  cy={dot.eyeY}
                  rx={dot.eyeStyle === "wide" ? 6.4 : 4.6}
                  ry={dot.eyeStyle === "wide" ? 7.2 : 5.6}
                  fill={dot.ink}
                />
                <circle
                  cx={leftEye - 1.6}
                  cy={dot.eyeY - 1.8}
                  r="1.5"
                  fill="#ffffff"
                  opacity="0.85"
                />
                <circle
                  cx={rightEye - 1.6}
                  cy={dot.eyeY - 1.8}
                  r="1.5"
                  fill="#ffffff"
                  opacity="0.85"
                />
              </>
            )}
          </g>

          {dot.accessory === "headphones" && (
            <g stroke={dot.ink} fill={dot.accent}>
              <path
                d="M24 50 Q24 26 50 26 Q76 26 76 50"
                strokeWidth="3"
                fill="none"
              />
              <rect x="19" y="44" width="8" height="14" rx="4" />
              <rect x="73" y="44" width="8" height="14" rx="4" />
            </g>
          )}

          {dot.hasCheeks && (
            <g fill={dot.accent} opacity="0.55">
              <circle cx="30" cy="58" r="4.2" />
              <circle cx="70" cy="58" r="4.2" />
            </g>
          )}

          {dot.hasFreckles && (
            <g fill={dot.ink} opacity="0.25">
              <circle cx="34" cy="60" r="0.9" />
              <circle cx="38" cy="62" r="0.8" />
              <circle cx="62" cy="62" r="0.8" />
              <circle cx="66" cy="60" r="0.9" />
            </g>
          )}

          <path
            className="dot-mouth"
            d={mouthPath(state)}
            stroke={dot.ink}
            strokeWidth="3"
            strokeLinecap="round"
            fill="none"
          />
        </g>
      </svg>
    </span>
  );
}
