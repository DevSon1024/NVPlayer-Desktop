import { useEffect, useRef, useState } from 'react';
import { isEditableTarget } from '../utils/shortcuts';

export type SwipeDirection = 'back' | 'forward';

export interface SwipeNavigationState {
  active: boolean;
  settling: boolean;
  direction: SwipeDirection | null;
  progress: number;
  armed: boolean;
  visualOffset: number;
}

interface UseSwipeNavigationOptions {
  enabled: boolean;
  canGoBack: boolean;
  canGoForward: boolean;
  onGoBack: () => void;
  onGoForward: () => void;
}

const COMMIT_DISTANCE = 115;
const FLICK_MIN_DISTANCE = 48;
const FLICK_MIN_VELOCITY = 0.65; // px/ms
const MAX_VISUAL_STRETCH = 175;
const WHEEL_LIFT_SETTLE_MS = 120;
const INTER_SWIPE_GAP_MS = 130;
const SPRING_BACK_DURATION_MS = 200;

const IDLE_STATE: SwipeNavigationState = {
  active: false,
  settling: false,
  direction: null,
  progress: 0,
  armed: false,
  visualOffset: 0,
};

function rubberBand(raw: number): number {
  const abs = Math.abs(raw);
  if (abs === 0) return 0;
  return Math.sign(raw) * MAX_VISUAL_STRETCH * (1 - Math.exp(-abs / 180));
}

function hasScrollableHorizontalAncestor(target: EventTarget | null, deltaX: number): boolean {
  let el = target instanceof HTMLElement ? target : null;
  while (el && el !== document.body && el !== document.documentElement) {
    if (
      el.dataset.noSwipe === 'true' ||
      el.getAttribute('role') === 'slider' ||
      (el instanceof HTMLInputElement && el.type === 'range')
    ) {
      return true;
    }
    const style = window.getComputedStyle(el);
    const overflowX = style.overflowX;
    if ((overflowX === 'auto' || overflowX === 'scroll') && el.scrollWidth > el.clientWidth + 1) {
      if (deltaX < 0 && el.scrollLeft > 1) {
        return true;
      }
      if (deltaX > 0 && el.scrollLeft + el.clientWidth < el.scrollWidth - 1) {
        return true;
      }
    }
    el = el.parentElement;
  }
  return false;
}

export function useSwipeNavigation({
  enabled,
  canGoBack,
  canGoForward,
  onGoBack,
  onGoForward,
}: UseSwipeNavigationOptions): SwipeNavigationState {
  const [swipeState, setSwipeState] = useState<SwipeNavigationState>(IDLE_STATE);

  const rawOffsetRef = useRef(0);
  const activeRef = useRef(false);
  const velocityRef = useRef(0);
  const lastWheelTimeRef = useRef(0);
  const settleTimerRef = useRef<number | null>(null);
  const springTimerRef = useRef<number | null>(null);
  const rafRef = useRef<number | null>(null);

  // Strict 1-swipe = 1-navigation lock for the duration of a continuous wheel/inertia stream
  const committedThisStreamRef = useRef(false);
  const committedMinAbsDeltaRef = useRef(Infinity);
  const lastAbsDeltaRef = useRef(0);
  const peakAbsDeltaRef = useRef(0);
  const decayCountRef = useRef(0);

  // Touchscreen 2-finger tracking (exact finger count + exact touchend lift)
  const touchActiveRef = useRef(false);
  const touchLastMidXRef = useRef(0);
  const touchLastMidYRef = useRef(0);
  const touchLastTimeRef = useRef(0);

  const latestRef = useRef({
    enabled,
    canGoBack,
    canGoForward,
    onGoBack,
    onGoForward,
  });
  latestRef.current = { enabled, canGoBack, canGoForward, onGoBack, onGoForward };

  useEffect(() => {
    const clearTimers = () => {
      if (settleTimerRef.current !== null) {
        window.clearTimeout(settleTimerRef.current);
        settleTimerRef.current = null;
      }
      if (springTimerRef.current !== null) {
        window.clearTimeout(springTimerRef.current);
        springTimerRef.current = null;
      }
      if (rafRef.current !== null) {
        window.cancelAnimationFrame(rafRef.current);
        rafRef.current = null;
      }
    };

    const isArmed = (raw: number, velocity: number): boolean => {
      const absRaw = Math.abs(raw);
      const absVel = Math.abs(velocity);
      if (absRaw >= COMMIT_DISTANCE) return true;
      if (absRaw >= FLICK_MIN_DISTANCE && absVel >= FLICK_MIN_VELOCITY) return true;
      return false;
    };

    const computeProgress = (raw: number, velocity: number): number => {
      const absRaw = Math.abs(raw);
      const distProgress = absRaw / COMMIT_DISTANCE;
      const flickProgress =
        Math.abs(velocity) >= FLICK_MIN_VELOCITY ? absRaw / FLICK_MIN_DISTANCE : 0;
      return Math.min(1, Math.max(distProgress, flickProgress));
    };

    const finishGesture = (committedDir: SwipeDirection | null, lockStream: boolean) => {
      if (settleTimerRef.current !== null) {
        window.clearTimeout(settleTimerRef.current);
        settleTimerRef.current = null;
      }
      if (rafRef.current !== null) {
        window.cancelAnimationFrame(rafRef.current);
        rafRef.current = null;
      }

      rawOffsetRef.current = 0;
      activeRef.current = false;
      velocityRef.current = 0;
      peakAbsDeltaRef.current = 0;
      decayCountRef.current = 0;

      if (lockStream) {
        committedThisStreamRef.current = true;
        committedMinAbsDeltaRef.current = lastAbsDeltaRef.current;
      }

      if (committedDir) {
        setSwipeState(IDLE_STATE);
        if (committedDir === 'back' && latestRef.current.canGoBack) {
          latestRef.current.onGoBack();
        } else if (committedDir === 'forward' && latestRef.current.canGoForward) {
          latestRef.current.onGoForward();
        }
        return;
      }

      setSwipeState((prev) =>
        prev.active
          ? {
              ...prev,
              active: false,
              settling: true,
              progress: 0,
              armed: false,
              visualOffset: 0,
            }
          : IDLE_STATE
      );

      if (springTimerRef.current !== null) {
        window.clearTimeout(springTimerRef.current);
      }
      springTimerRef.current = window.setTimeout(() => {
        springTimerRef.current = null;
        setSwipeState(IDLE_STATE);
      }, SPRING_BACK_DURATION_MS);
    };

    const scheduleVisualUpdate = () => {
      if (rafRef.current !== null) return;
      rafRef.current = window.requestAnimationFrame(() => {
        rafRef.current = null;
        if (!activeRef.current && !touchActiveRef.current) return;
        const raw = rawOffsetRef.current;
        const vel = velocityRef.current;
        const direction: SwipeDirection | null = raw > 2 ? 'back' : raw < -2 ? 'forward' : null;
        const progress = computeProgress(raw, vel);
        const armed = direction !== null && isArmed(raw, vel);
        const visualOffset = rubberBand(raw);

        setSwipeState({
          active: true,
          settling: false,
          direction,
          progress,
          armed,
          visualOffset,
        });
      });
    };

    // 1. Windows Precision Touchpad (2-finger wheel stream)
    const handleWheel = (e: WheelEvent) => {
      if (touchActiveRef.current) return;
      const { enabled: isEnabled, canGoBack: backAvail, canGoForward: fwdAvail } = latestRef.current;

      if (!isEnabled) {
        if (activeRef.current) finishGesture(null, false);
        return;
      }

      if (e.deltaMode !== 0 || e.ctrlKey) return;
      if (isEditableTarget(e.target)) return;

      const absX = Math.abs(e.deltaX);
      const absY = Math.abs(e.deltaY);
      if (absX < 1 || absX <= absY * 1.35) return;

      const now = Date.now();
      const gapMs = now - lastWheelTimeRef.current;
      lastWheelTimeRef.current = now;

      // Once a swipe commits, lock the rest of that continuous wheel/inertia stream
      // until a genuine pause (>= INTER_SWIPE_GAP_MS) OR a clear new swipe burst after decay.
      if (committedThisStreamRef.current) {
        const minSeen = Math.min(committedMinAbsDeltaRef.current, absX);
        committedMinAbsDeltaRef.current = minSeen;
        const isClearNewSwipeAfterDecay = minSeen <= 5 && absX >= 16;
        if (gapMs < INTER_SWIPE_GAP_MS && !isClearNewSwipeAfterDecay) {
          lastAbsDeltaRef.current = absX;
          return;
        }
        committedThisStreamRef.current = false;
        committedMinAbsDeltaRef.current = Infinity;
      }

      if (!activeRef.current) {
        if (hasScrollableHorizontalAncestor(e.target, e.deltaX)) {
          return;
        }
        if (springTimerRef.current !== null) {
          window.clearTimeout(springTimerRef.current);
          springTimerRef.current = null;
        }
        peakAbsDeltaRef.current = absX;
        decayCountRef.current = 0;
        velocityRef.current = 0;
      } else {
        const dt = Math.max(4, gapMs);
        const instantVel = -e.deltaX / dt;
        velocityRef.current = velocityRef.current * 0.55 + instantVel * 0.45;

        if (absX > peakAbsDeltaRef.current) {
          peakAbsDeltaRef.current = absX;
          decayCountRef.current = 0;
        } else if (
          peakAbsDeltaRef.current >= 14 &&
          absX < lastAbsDeltaRef.current &&
          absX < peakAbsDeltaRef.current * 0.35
        ) {
          decayCountRef.current += 1;
        } else {
          decayCountRef.current = 0;
        }
      }

      lastAbsDeltaRef.current = absX;

      let nextRaw = rawOffsetRef.current - e.deltaX;
      if (nextRaw > 0 && !backAvail) nextRaw = 0;
      if (nextRaw < 0 && !fwdAvail) nextRaw = 0;

      if (nextRaw === 0 && !activeRef.current) {
        return;
      }

      activeRef.current = true;
      rawOffsetRef.current = nextRaw;

      // Commit once on clear OS inertia tail after lifting fingers, and lock the stream
      if (decayCountRef.current >= 3 && isArmed(rawOffsetRef.current, velocityRef.current)) {
        const dir: SwipeDirection = rawOffsetRef.current > 0 ? 'back' : 'forward';
        finishGesture(dir, true);
        return;
      }

      scheduleVisualUpdate();

      if (settleTimerRef.current !== null) {
        window.clearTimeout(settleTimerRef.current);
      }
      settleTimerRef.current = window.setTimeout(() => {
        const finalRaw = rawOffsetRef.current;
        const finalDir: SwipeDirection | null =
          finalRaw > 2 ? 'back' : finalRaw < -2 ? 'forward' : null;
        const shouldCommit = finalDir !== null && isArmed(finalRaw, velocityRef.current);
        finishGesture(shouldCommit ? finalDir : null, shouldCommit);
      }, WHEEL_LIFT_SETTLE_MS);
    };

    // 2. Touchscreen 2-Finger Swipe (exact finger count + exact touchend lift)
    const handleTouchStart = (e: TouchEvent) => {
      if (!latestRef.current.enabled || isEditableTarget(e.target)) return;
      if (e.touches.length !== 2) {
        if (touchActiveRef.current) {
          touchActiveRef.current = false;
          finishGesture(null, false);
        }
        return;
      }
      const t0 = e.touches[0];
      const t1 = e.touches[1];
      if (!t0 || !t1) return;

      const midX = (t0.clientX + t1.clientX) / 2;
      const midY = (t0.clientY + t1.clientY) / 2;

      if (springTimerRef.current !== null) {
        window.clearTimeout(springTimerRef.current);
        springTimerRef.current = null;
      }

      committedThisStreamRef.current = false;
      touchActiveRef.current = true;
      activeRef.current = true;
      rawOffsetRef.current = 0;
      velocityRef.current = 0;
      touchLastMidXRef.current = midX;
      touchLastMidYRef.current = midY;
      touchLastTimeRef.current = Date.now();
    };

    const handleTouchMove = (e: TouchEvent) => {
      if (!touchActiveRef.current) return;
      if (e.touches.length !== 2 || !latestRef.current.enabled) {
        touchActiveRef.current = false;
        finishGesture(null, false);
        return;
      }
      const t0 = e.touches[0];
      const t1 = e.touches[1];
      if (!t0 || !t1) return;

      const midX = (t0.clientX + t1.clientX) / 2;
      const midY = (t0.clientY + t1.clientY) / 2;
      const dx = midX - touchLastMidXRef.current;
      const dy = midY - touchLastMidYRef.current;

      if (Math.abs(rawOffsetRef.current) < 4 && Math.abs(dy) > Math.abs(dx) * 1.2) {
        touchActiveRef.current = false;
        finishGesture(null, false);
        return;
      }

      const now = Date.now();
      const dt = Math.max(4, now - touchLastTimeRef.current);
      const instantVel = dx / dt;
      velocityRef.current = velocityRef.current * 0.5 + instantVel * 0.5;
      touchLastMidXRef.current = midX;
      touchLastMidYRef.current = midY;
      touchLastTimeRef.current = now;

      let nextRaw = rawOffsetRef.current + dx;
      if (nextRaw > 0 && !latestRef.current.canGoBack) nextRaw = 0;
      if (nextRaw < 0 && !latestRef.current.canGoForward) nextRaw = 0;

      rawOffsetRef.current = nextRaw;
      scheduleVisualUpdate();
    };

    const handleTouchEndOrCancel = (e: TouchEvent) => {
      if (!touchActiveRef.current) return;
      if (e.touches.length >= 2) return;

      touchActiveRef.current = false;
      const finalRaw = rawOffsetRef.current;
      const finalDir: SwipeDirection | null =
        finalRaw > 2 ? 'back' : finalRaw < -2 ? 'forward' : null;
      const shouldCommit = finalDir !== null && isArmed(finalRaw, velocityRef.current);
      finishGesture(shouldCommit ? finalDir : null, false);
    };

    window.addEventListener('wheel', handleWheel, { passive: true });
    window.addEventListener('touchstart', handleTouchStart, { passive: true });
    window.addEventListener('touchmove', handleTouchMove, { passive: true });
    window.addEventListener('touchend', handleTouchEndOrCancel, { passive: true });
    window.addEventListener('touchcancel', handleTouchEndOrCancel, { passive: true });

    return () => {
      clearTimers();
      window.removeEventListener('wheel', handleWheel);
      window.removeEventListener('touchstart', handleTouchStart);
      window.removeEventListener('touchmove', handleTouchMove);
      window.removeEventListener('touchend', handleTouchEndOrCancel);
      window.removeEventListener('touchcancel', handleTouchEndOrCancel);
    };
  }, []);

  useEffect(() => {
    if (!enabled && (activeRef.current || touchActiveRef.current)) {
      rawOffsetRef.current = 0;
      activeRef.current = false;
      touchActiveRef.current = false;
      setSwipeState(IDLE_STATE);
    }
  }, [enabled]);

  return swipeState;
}
