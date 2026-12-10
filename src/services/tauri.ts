import { invoke, isTauri } from '@tauri-apps/api/core';

function normalizeError(error: unknown): Error {
  if (error instanceof Error) {
    return error;
  }

  if (typeof error === 'string') {
    return new Error(error);
  }

  return new Error(String(error));
}

export async function invokeCommand<T>(command: string, payload?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) {
    throw new Error('The native Ousia runtime is only available inside the Tauri app.');
  }

  try {
    return await invoke<T>(command, payload ? { payload } : undefined);
  } catch (error) {
    throw normalizeError(error);
  }
}
