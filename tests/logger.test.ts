import { describe, expect, it } from 'vitest';

import { formatError } from '../src/logger';

describe('logger helpers', () => {
  it('formats Error instances with name and message', () => {
    const formatted = formatError(new TypeError('clipboard denied'));
    expect(formatted).toContain('TypeError: clipboard denied');
  });

  it('formats plain strings and structured objects cleanly', () => {
    expect(formatError('plain failure')).toBe('plain failure');
    expect(formatError({ code: 42, ok: false })).toBe('{"code":42,"ok":false}');
  });
});

