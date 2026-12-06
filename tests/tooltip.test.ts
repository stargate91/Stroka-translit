import { describe, expect, it } from 'vitest';

import { computeTooltipPosition } from '../src/tooltip';

describe('tooltip positioning geometry', () => {
  const viewport = { width: 600, height: 450 };
  const tooltip = { width: 160, height: 32 };

  it('places tooltip above bottom controls by default and flips near the top bar', () => {
    const bottomBtn = { left: 420, top: 400, right: 500, bottom: 432, width: 80, height: 32 };
    const topResult = computeTooltipPosition(bottomBtn, tooltip, viewport, 'top');
    expect(topResult.side).toBe('top');
    expect(topResult.top).toBe(360);

    const titlebarBtn = { left: 510, top: 4, right: 538, bottom: 30, width: 28, height: 26 };
    const flipped = computeTooltipPosition(titlebarBtn, tooltip, viewport, 'top');
    expect(flipped.side).toBe('bottom');
    expect(flipped.top).toBe(38);
  });

  it('clamps tooltip horizontally within viewport margins', () => {
    const farRightBtn = { left: 560, top: 200, right: 590, bottom: 228, width: 30, height: 28 };
    const rightClamped = computeTooltipPosition(farRightBtn, tooltip, viewport, 'top');
    expect(rightClamped.left).toBe(432);

    const farLeftBtn = { left: 6, top: 200, right: 34, bottom: 228, width: 28, height: 28 };
    const leftClamped = computeTooltipPosition(farLeftBtn, tooltip, viewport, 'top');
    expect(leftClamped.left).toBe(8);
  });
});

