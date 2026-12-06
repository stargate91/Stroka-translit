import { describe, expect, it } from 'vitest';

import { sanitizeUserThemeCss } from '../src/theme';

describe('user theme sanitization', () => {
  it('preserves valid CSS custom properties and color-mix rules', () => {
    const css = `:root { --bg-app: #11111b; --border-subtle: color-mix(in srgb, #cdd6f4 10%, transparent); }`;
    expect(sanitizeUserThemeCss(css)).toBe(css);
  });

  it('strips external @import directives and url() calls', () => {
    const dirty = `@import url("https://evil.example/a.css"); :root { --bg-app: #000; background: url(http://x); }`;
    const cleaned = sanitizeUserThemeCss(dirty);
    expect(cleaned).not.toContain('@import');
    expect(cleaned).not.toContain('http://x');
    expect(cleaned).toContain('--bg-app: #000;');
  });
});

