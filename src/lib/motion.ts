/** Duration for JavaScript driven motion; zero when reduced motion is asked for. */
export const ms = (duration: number) =>
  window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : duration;
