import { describe, expect, it } from 'vitest';

import { formatError } from '../src/logger';

describe('logger helpers', () => {
  it('formats Error instances with name and message', () => {
    const formatted = formatError(new TypeError('clipboard denied'));
    expect(formatted).toContain('TypeError: clipboard denied');
  });

  it('formats plain strings, Error-like non-enumerable objects, circular values, and structured objects', () => {
    expect(formatError('plain failure')).toBe('plain failure');
    expect(formatError({ code: 42, ok: false })).toBe('{"code":42,"ok":false}');

    const nonEnumerableError = {};
    Object.defineProperty(nonEnumerableError, 'name', { value: 'NotAllowedError' });
    Object.defineProperty(nonEnumerableError, 'message', { value: 'Clipboard denied' });
    Object.defineProperty(nonEnumerableError, 'code', { value: 12 });
    expect(formatError(nonEnumerableError)).toBe('NotAllowedError [12]: Clipboard denied');

    const circular: Record<string, unknown> = {};
    circular['self'] = circular;
    expect(formatError(circular)).toBe('[object Object]');
  });
});

