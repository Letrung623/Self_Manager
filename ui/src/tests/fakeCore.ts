import { setApiTransport } from '../lib/api';
import type { AppError } from '../lib/types';

type Handler = (input: Record<string, unknown>) => unknown;

export function appError(code: AppError['code'], message: string): AppError {
  return { code, message, details: { reason: 'test' } };
}

/** Answers commands from a table and records every call. */
export function fakeCore(handlers: Record<string, Handler>) {
  const calls: { name: string; input: Record<string, unknown> }[] = [];
  setApiTransport(async <T>(name: string, input: Record<string, unknown> = {}) => {
    calls.push({ name, input });
    const handler = handlers[name];
    if (!handler) throw appError('UNSUPPORTED', `no handler for ${name}`);
    return handler(input) as T;
  });
  return {
    calls,
    inputsOf: (name: string) => calls.filter((c) => c.name === name).map((c) => c.input)
  };
}
