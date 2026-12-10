import type { ReactNode } from 'react';
import { motion, useReducedMotion, type HTMLMotionProps } from 'motion/react';

export const BRAND_GRADIENT = 'conic-gradient(from -42deg, #ff3b30, #ff9500, #ffcc00, #34c759, #00c7be, #007aff, #5856d6, #af52de, #ff2d55, #ff3b30)';

interface GradientRingButtonProps extends Omit<HTMLMotionProps<'button'>, 'title' | 'children'> {
  label: string;
  children?: ReactNode;
  spinning?: boolean;
  morphOnHover?: boolean;
}

export function GradientRingMark({
  size = '1.875rem',
  className = '',
  spinning = false,
  morphOnHover = false,
}: {
  size?: string;
  className?: string;
  spinning?: boolean;
  morphOnHover?: boolean;
}) {
  const shouldReduceMotion = useReducedMotion();

  if (morphOnHover) {
    return (
      <span aria-hidden="true" className={`gradient-stop-mark relative shrink-0 ${className}`}
        style={{ width: size, height: size }}>
        <span className="gradient-stop-outer absolute inset-0 overflow-hidden shadow-[0_10px_24px_rgba(15,23,42,0.12)]">
          <span className="gradient-stop-color absolute -inset-1/2"
            style={{ backgroundImage: BRAND_GRADIENT, animationPlayState: spinning ? undefined : 'paused' }} />
        </span>
        <span className="gradient-stop-inner gradient-ring-center absolute"
          style={{ inset: '16.6667%' }} />
      </span>
    );
  }

  return (
    <motion.span
      aria-hidden="true"
      className={`gradient-ring-mark relative flex items-center justify-center ${className}`.trim()}
      style={{ width: size, height: size }}
      animate={!shouldReduceMotion && spinning ? { rotate: 360 } : { rotate: 0 }}
      transition={!shouldReduceMotion && spinning ? { duration: 1.2, ease: 'linear', repeat: Infinity } : { duration: 0 }}
    >
      <span
        className="rounded-full shadow-[0_10px_24px_rgba(15,23,42,0.12)]"
        style={{ width: size, height: size, backgroundImage: BRAND_GRADIENT }}
      />
      <span
        className="gradient-ring-center absolute rounded-full"
        style={{
          width: `calc(${size} * 0.6667)`,
          height: `calc(${size} * 0.6667)`,
        }}
      />
    </motion.span>
  );
}

export function GradientRingButton({
  disabled = false,
  label,
  children,
  className = '',
  spinning = false,
  morphOnHover = false,
  ...buttonProps
}: GradientRingButtonProps) {
  const shouldReduceMotion = useReducedMotion();
  const layoutTransition = { layout: { duration: shouldReduceMotion ? 0 : 0.18, ease: 'easeOut' as const } };

  return (
    <motion.button
      type="button"
      aria-label={label}
      {...buttonProps}
      layout={!shouldReduceMotion}
      transition={layoutTransition}
      disabled={disabled}
      className={`analysis-entry-button ${className}`.trim()}
    >
      <motion.span
        layout="position"
        transition={layoutTransition}
        className="analysis-entry-ring"
        aria-hidden="true"
      >
        <GradientRingMark spinning={spinning} morphOnHover={morphOnHover} />
      </motion.span>
      <motion.span layout="position" transition={layoutTransition}
        className="analysis-entry-connector" aria-hidden="true" />
      <motion.span layout={!shouldReduceMotion} transition={layoutTransition} className="analysis-entry-label">
        <motion.span layout="position" transition={layoutTransition} className="min-w-0">
          {children ?? label}
        </motion.span>
      </motion.span>
    </motion.button>
  );
}
