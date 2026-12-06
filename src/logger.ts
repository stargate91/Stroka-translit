import { invoke } from '@tauri-apps/api/core';

type LogLevel = 'debug' | 'info' | 'warn' | 'error';

let globalHandlersInstalled = false;

/**
 * True when running inside the Tauri desktop WebView rather than a standalone browser preview.
 */
export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

/**
 * Format an arbitrary thrown value into a concise diagnostic string.
 */
export function formatError(err: unknown): string {
  if (err instanceof Error) {
    return err.stack ? `${err.name}: ${err.message} | ${err.stack}` : `${err.name}: ${err.message}`;
  }
  if (typeof err === 'string') {
    return err;
  }
  if (typeof err === 'object' && err !== null) {
    const nameVal = Reflect.get(err, 'name') as unknown;
    const msgVal = Reflect.get(err, 'message') as unknown;
    const codeVal = Reflect.get(err, 'code') as unknown;
    if (typeof msgVal === 'string' && msgVal.length > 0) {
      const namePart = typeof nameVal === 'string' && nameVal.length > 0 ? nameVal : 'Error';
      const codePart =
        typeof codeVal === 'string' || typeof codeVal === 'number' ? ` [${String(codeVal)}]` : '';
      return `${namePart}${codePart}: ${msgVal}`;
    }
    try {
      const serialized = JSON.stringify(err);
      if (serialized && serialized !== '{}') {
        return serialized;
      }
    } catch {
      // Fall through to String(err) below when serialization hits circular/unserializable values.
    }
  }
  return String(err);
}

function forwardToBackend(level: LogLevel, source: string, message: string): void {
  if (!isTauriRuntime()) {
    return;
  }
  void invoke('log_frontend_event', { level, source, message }).catch((ipcErr: unknown) => {
    console.error('[stroka:logger] Failed to forward log to backend:', formatError(ipcErr));
  });
}

function emit(level: LogLevel, source: string, message: string, forward: boolean): void {
  const formatted = `[stroka:${source}] ${message}`;
  if (level === 'warn') {
    console.warn(formatted);
  } else if (level === 'error') {
    console.error(formatted);
  }
  if (forward) {
    forwardToBackend(level, source, message);
  }
}

export function logInfo(source: string, message: string): void {
  emit('info', source, message, true);
}

export function logWarn(source: string, message: string, err?: unknown): void {
  const details = err === undefined ? message : `${message}: ${formatError(err)}`;
  emit('warn', source, details, true);
}

export function logError(source: string, message: string, err?: unknown): void {
  const details = err === undefined ? message : `${message}: ${formatError(err)}`;
  emit('error', source, details, true);
}

/**
 * Capture uncaught frontend exceptions and unhandled promise rejections into the Stroka log.
 */
export function installGlobalErrorHandlers(): void {
  if (globalHandlersInstalled || typeof window === 'undefined') {
    return;
  }
  globalHandlersInstalled = true;

  window.addEventListener('error', (event) => {
    const location = event.filename
      ? `${event.filename}:${String(event.lineno)}:${String(event.colno)}`
      : 'unknown location';
    const rawError: unknown = event.error;
    const errDetail = rawError !== undefined ? formatError(rawError) : event.message;
    logError('window.onerror', `Uncaught error at ${location} — ${errDetail}`);
  });

  window.addEventListener('unhandledrejection', (event) => {
    logError('window.unhandledrejection', 'Unhandled promise rejection', event.reason);
  });
}
