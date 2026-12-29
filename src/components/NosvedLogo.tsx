import React from 'react';

export interface NosvedLogoProps {
  className?: string;
  size?: number;
  variant?: 'badge' | 'mark';
  title?: string;
}

const NOSVED_LOGO_PATH = `
  M 252 204
  L 382.8 204
  A 56 56 0 0 1 417.2 215.8
  L 574 338
  L 574 248
  A 44 44 0 0 1 618 204
  L 748 204
  A 44 44 0 0 1 792 248
  L 792 752
  A 44 44 0 0 1 748 796
  L 638.3 796
  A 56 56 0 0 1 599.8 780.7
  L 426 616
  L 426 752
  A 44 44 0 0 1 382 796
  L 252 796
  A 44 44 0 0 1 208 752
  L 208 248
  A 44 44 0 0 1 252 204
  Z

  M 252 229
  A 19 19 0 0 0 233 248
  L 233 752
  A 19 19 0 0 0 252 771
  L 382 771
  A 19 19 0 0 0 401 752
  L 401 368
  A 9 9 0 0 1 414.6 360.3
  L 623.1 482.4
  A 10 10 0 0 1 623.1 499.6
  L 467.2 592.7
  A 16 16 0 0 0 464.4 618
  L 617 762.5
  A 31 31 0 0 0 638.3 771
  L 748 771
  A 19 19 0 0 0 767 752
  L 767 248
  A 19 19 0 0 0 748 229
  L 618 229
  A 19 19 0 0 0 599 248
  L 599 389.2
  L 401.8 235.5
  A 31 31 0 0 0 382.8 229
  Z

  M 433 428
  L 433 554
  A 11 11 0 0 0 449.6 563.5
  L 555.2 500.4
  A 11 11 0 0 0 555.2 481.6
  L 449.6 418.5
  A 11 11 0 0 0 433 428
  Z
`;

/**
 * Theme-adaptive Nosved Player SVG logo.
 * Automatically inherits current CSS theme tokens (`bg-primary-container`, `text-primary`,
 * `text-on-primary-container`) for dark, light, AMOLED, and dynamic accent palettes.
 */
export const NosvedLogo: React.FC<NosvedLogoProps> = ({
  className = '',
  size = 40,
  variant = 'badge',
  title,
}) => {
  if (variant === 'mark') {
    return (
      <svg
        xmlns="http://www.w3.org/2000/svg"
        viewBox="160 160 680 680"
        width={size}
        height={size}
        className={className}
        role="img"
        aria-label={title || 'Nosved Player'}
      >
        {title && <title>{title}</title>}
        <path fill="currentColor" fillRule="evenodd" d={NOSVED_LOGO_PATH} />
      </svg>
    );
  }

  return (
    <div
      style={{ width: size, height: size }}
      className={`rounded-xl bg-primary-container text-on-primary-container border border-primary/25 shadow-md flex items-center justify-center shrink-0 transition-colors ${className}`}
      title={title}
    >
      <svg
        xmlns="http://www.w3.org/2000/svg"
        viewBox="160 160 680 680"
        className="w-[72%] h-[72%] text-primary"
        role="img"
        aria-label={title || 'Nosved Player'}
      >
        <path fill="currentColor" fillRule="evenodd" d={NOSVED_LOGO_PATH} />
      </svg>
    </div>
  );
};
