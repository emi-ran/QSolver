import type { AppError, Commands, ErrorCode, Events } from './types';

export interface Backend {
  invoke(command: string, args?: Record<string, unknown>): Promise<unknown>;
  listen(event: string, handler: (payload: unknown) => void): Promise<() => void>;
}

let backend: Backend;

export async function initBackend() {
  if (import.meta.env.DEV && !('__TAURI_INTERNALS__' in window)) {
    backend = (await import('./mock')).mock;
    return;
  }
  const [{ invoke }, { listen }] = await Promise.all([
    import('@tauri-apps/api/core'),
    import('@tauri-apps/api/event'),
  ]);
  backend = {
    invoke: (command, args) => invoke(command, args),
    listen: (event, handler) => listen(event, (e) => handler(e.payload)),
  };
}

export function call<K extends keyof Commands>(
  command: K,
  ...[args]: Commands[K][0] extends undefined ? [] : [Commands[K][0]]
): Promise<Commands[K][1]> {
  return backend.invoke(command, args as Record<string, unknown> | undefined) as Promise<Commands[K][1]>;
}

export function on<K extends keyof Events>(event: K, handler: (payload: Events[K]) => void) {
  return backend.listen(event, handler as (payload: unknown) => void);
}

export const openSettings = () => call('open_main', { view: 'settings' });

export function toAppError(error: unknown): AppError {
  if (error && typeof error === 'object' && 'code' in error) {
    const { code, message } = error as { code: ErrorCode; message?: string };
    return { code, message: message ?? '' };
  }
  return { code: 'unknown', message: String(error) };
}
