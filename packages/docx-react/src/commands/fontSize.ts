/** Preset font sizes in points, in ladder order. */
export const FONT_SIZES: readonly number[] = [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36, 48, 72];

/**
 * The size one step from `current` on the preset ladder: the next preset in
 * `direction`, or one point past the ladder's end, clamped to `minSize`..`maxSize`.
 */
export function nextFontSize(
  current: number,
  direction: 'increase' | 'decrease',
  sizes: readonly number[] = FONT_SIZES,
  minSize = 1,
  maxSize = 400
): number {
  if (direction === 'increase') {
    for (const size of sizes) {
      if (size > current) return size;
    }
    return Math.min(current + 1, maxSize);
  }
  for (let i = sizes.length - 1; i >= 0; i--) {
    if (sizes[i] < current) return sizes[i];
  }
  return Math.max(current - 1, minSize);
}
