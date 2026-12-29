import React from 'react';
import { ArrowLeft, ArrowRight } from 'lucide-react';
import type { SwipeNavigationState } from '../hooks/useSwipeNavigation';

interface SwipeNavigationIndicatorProps {
  swipeState: SwipeNavigationState;
  backLabel?: string | null;
  forwardLabel?: string | null;
}

const RING_RADIUS = 13;
const RING_CIRCUMFERENCE = 2 * Math.PI * RING_RADIUS;

export const SwipeNavigationIndicator: React.FC<SwipeNavigationIndicatorProps> = ({
  swipeState,
  backLabel,
  forwardLabel,
}) => {
  if ((!swipeState.active && !swipeState.settling) || !swipeState.direction) {
    return null;
  }

  const isBack = swipeState.direction === 'back';
  const label = isBack ? backLabel || 'Previous Page' : forwardLabel || 'Next Page';
  const strokeDashoffset = RING_CIRCUMFERENCE * (1 - swipeState.progress);
  const absOffset = Math.abs(swipeState.visualOffset);
  const translateX = isBack ? Math.min(115, absOffset * 0.68) : -Math.min(115, absOffset * 0.68);
  const extraStretch = Math.max(0, absOffset - 95) * 0.22;
  const opacity = swipeState.settling ? 0 : Math.min(1, 0.45 + swipeState.progress * 0.55);

  return (
    <div
      aria-hidden="true"
      className={`pointer-events-none fixed top-1/2 z-50 ${isBack ? 'left-3' : 'right-3'}`}
      style={{
        opacity,
        transform: `translate3d(${translateX}px, -50%, 0) scale(${swipeState.armed ? 1.04 : 0.96})`,
        transition: swipeState.settling
          ? 'transform 220ms cubic-bezier(0.22, 1, 0.36, 1), opacity 180ms ease'
          : 'none',
        willChange: 'transform, opacity',
      }}
    >
      <div
        style={{
          paddingLeft: isBack ? `${12 + extraStretch}px` : '12px',
          paddingRight: isBack ? '12px' : `${12 + extraStretch}px`,
        }}
        className={`flex items-center gap-2.5 rounded-full border py-2 shadow-xl backdrop-blur-md transition-colors duration-150 ${
          isBack ? 'flex-row' : 'flex-row-reverse'
        } ${
          swipeState.armed
            ? 'border-[var(--md-sys-color-primary)] bg-[var(--md-sys-color-primary-container)] text-[var(--md-sys-color-on-primary-container)]'
            : 'border-[var(--md-sys-color-outline-variant)] bg-[var(--md-sys-color-surface-container-high)]/95 text-[var(--md-sys-color-on-surface)]'
        }`}
      >
        <div className="relative flex h-8 w-8 items-center justify-center shrink-0">
          <svg className="h-8 w-8 -rotate-90" viewBox="0 0 32 32">
            <circle
              cx="16"
              cy="16"
              r={RING_RADIUS}
              fill="none"
              stroke="currentColor"
              strokeOpacity="0.16"
              strokeWidth="2.5"
            />
            <circle
              cx="16"
              cy="16"
              r={RING_RADIUS}
              fill="none"
              stroke={swipeState.armed ? 'currentColor' : 'var(--md-sys-color-primary)'}
              strokeWidth="2.5"
              strokeLinecap="round"
              strokeDasharray={RING_CIRCUMFERENCE}
              strokeDashoffset={strokeDashoffset}
            />
          </svg>
          <span className="absolute inset-0 flex items-center justify-center">
            {isBack ? <ArrowLeft className="h-4 w-4" /> : <ArrowRight className="h-4 w-4" />}
          </span>
        </div>

        <span className="max-w-[160px] truncate pr-1 text-xs font-semibold tracking-tight">
          {label}
        </span>
      </div>
    </div>
  );
};
