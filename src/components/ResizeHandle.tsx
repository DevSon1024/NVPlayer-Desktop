import React from 'react';

export interface ResizeHandleProps {
  width: number;
  minWidth: number;
  maxWidth: number;
  isDragging: boolean;
  ariaLabel: string;
  onPointerDown: (e: React.PointerEvent<HTMLElement>) => void;
  onReset: () => void;
  onStep: (delta: number) => void;
}

export const ResizeHandle: React.FC<ResizeHandleProps> = ({
  width,
  minWidth,
  maxWidth,
  isDragging,
  ariaLabel,
  onPointerDown,
  onReset,
  onStep,
}) => {
  const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === 'ArrowLeft') {
      e.preventDefault();
      e.stopPropagation();
      onStep(-12);
    } else if (e.key === 'ArrowRight') {
      e.preventDefault();
      e.stopPropagation();
      onStep(12);
    } else if (e.key === 'Home') {
      e.preventDefault();
      e.stopPropagation();
      onReset();
    }
  };

  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={ariaLabel}
      aria-valuenow={Math.round(width)}
      aria-valuemin={minWidth}
      aria-valuemax={maxWidth}
      tabIndex={0}
      onPointerDown={onPointerDown}
      onDoubleClick={(e) => {
        e.preventDefault();
        e.stopPropagation();
        onReset();
      }}
      onKeyDown={handleKeyDown}
      title="Drag to resize, double-click to reset"
      className="absolute top-0 bottom-0 -right-[3px] w-[7px] z-20 cursor-col-resize select-none touch-none group flex items-center justify-center outline-none"
    >
      <div
        className={`w-[2px] h-full transition-colors duration-150 ${
          isDragging
            ? 'bg-primary'
            : 'bg-transparent group-hover:bg-primary/70 group-focus-visible:bg-primary'
        }`}
      />
    </div>
  );
};
