import { useCallback, useEffect, useRef, useState } from 'react';
import type React from 'react';

export interface UseResizablePaneOptions {
  persistedWidth?: number;
  defaultWidth: number;
  minWidth: number;
  maxWidth: number;
  minRemainingWidth?: number;
  getContainerWidth?: () => number;
  onCommitWidth: (width: number) => void;
}

export function clampPaneWidth(
  value: number,
  minWidth: number,
  maxWidth: number,
  containerWidth: number,
  minRemainingWidth: number
): number {
  const safeVal = Number.isFinite(value) ? value : minWidth;
  const viewportCap = Math.max(minWidth, containerWidth - minRemainingWidth);
  const effectiveMax = Math.max(minWidth, Math.min(maxWidth, viewportCap));
  return Math.round(Math.min(effectiveMax, Math.max(minWidth, safeVal)));
}

export function useResizablePane({
  persistedWidth,
  defaultWidth,
  minWidth,
  maxWidth,
  minRemainingWidth = 360,
  getContainerWidth,
  onCommitWidth,
}: UseResizablePaneOptions) {
  const getAvailable = useCallback(() => {
    if (getContainerWidth) {
      const w = getContainerWidth();
      if (Number.isFinite(w) && w > 0) return w;
    }
    return typeof window !== 'undefined' ? window.innerWidth : maxWidth + minRemainingWidth;
  }, [getContainerWidth, maxWidth, minRemainingWidth]);

  const computeEffectiveMax = useCallback(() => {
    const viewportCap = Math.max(minWidth, getAvailable() - minRemainingWidth);
    return Math.max(minWidth, Math.min(maxWidth, viewportCap));
  }, [getAvailable, maxWidth, minRemainingWidth, minWidth]);

  const clamp = useCallback(
    (val: number) => clampPaneWidth(val, minWidth, maxWidth, getAvailable(), minRemainingWidth),
    [getAvailable, maxWidth, minRemainingWidth, minWidth]
  );

  const [width, setWidth] = useState<number>(() =>
    clamp(persistedWidth !== undefined ? persistedWidth : defaultWidth)
  );
  const [effectiveMaxWidth, setEffectiveMaxWidth] = useState<number>(() => computeEffectiveMax());
  const [isDragging, setIsDragging] = useState(false);

  const widthRef = useRef(width);
  widthRef.current = width;

  const onCommitWidthRef = useRef(onCommitWidth);
  onCommitWidthRef.current = onCommitWidth;

  const dragCleanupRef = useRef<(() => void) | null>(null);

  // Sync if persistedWidth changes externally (e.g. async settings load or import/reset)
  useEffect(() => {
    if (isDragging) return;
    const target = persistedWidth !== undefined ? persistedWidth : defaultWidth;
    setWidth(clamp(target));
  }, [persistedWidth, defaultWidth, clamp, isDragging]);

  // Clamp dynamically on window resize
  useEffect(() => {
    const handleResize = () => {
      setEffectiveMaxWidth(computeEffectiveMax());
      setWidth((prev) => clamp(prev));
    };
    window.addEventListener('resize', handleResize);
    return () => window.removeEventListener('resize', handleResize);
  }, [clamp, computeEffectiveMax]);

  // Cleanup active drag listeners & body styles on unmount
  useEffect(() => {
    return () => {
      dragCleanupRef.current?.();
      dragCleanupRef.current = null;
    };
  }, []);

  const handlePointerDown = useCallback(
    (e: React.PointerEvent<HTMLElement>) => {
      if (e.button !== 0) return;
      e.preventDefault();
      e.stopPropagation();

      dragCleanupRef.current?.();

      const startX = e.clientX;
      const startWidth = widthRef.current;
      const prevCursor = document.body.style.cursor;
      const prevUserSelect = document.body.style.userSelect;

      document.body.style.cursor = 'col-resize';
      document.body.style.userSelect = 'none';
      setIsDragging(true);
      setEffectiveMaxWidth(computeEffectiveMax());

      const handlePointerMove = (ev: PointerEvent) => {
        const next = clamp(startWidth + (ev.clientX - startX));
        widthRef.current = next;
        setWidth(next);
      };

      const finishDrag = () => {
        cleanup();
        setIsDragging(false);
        onCommitWidthRef.current(widthRef.current);
      };

      const cleanup = () => {
        window.removeEventListener('pointermove', handlePointerMove);
        window.removeEventListener('pointerup', finishDrag);
        window.removeEventListener('pointercancel', finishDrag);
        document.body.style.cursor = prevCursor;
        document.body.style.userSelect = prevUserSelect;
        dragCleanupRef.current = null;
      };

      dragCleanupRef.current = cleanup;
      window.addEventListener('pointermove', handlePointerMove);
      window.addEventListener('pointerup', finishDrag);
      window.addEventListener('pointercancel', finishDrag);
    },
    [clamp, computeEffectiveMax]
  );

  const resetWidth = useCallback(() => {
    const next = clamp(defaultWidth);
    widthRef.current = next;
    setWidth(next);
    onCommitWidthRef.current(next);
  }, [clamp, defaultWidth]);

  const stepWidth = useCallback(
    (delta: number) => {
      const next = clamp(widthRef.current + delta);
      widthRef.current = next;
      setWidth(next);
      onCommitWidthRef.current(next);
    },
    [clamp]
  );

  return {
    width,
    minWidth,
    maxWidth: effectiveMaxWidth,
    isDragging,
    handlePointerDown,
    resetWidth,
    stepWidth,
  };
}
