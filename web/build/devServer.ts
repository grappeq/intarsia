// The server the dev server passes /api on to, from the environment.

/** INTARSIA_SERVER; INLAY_SERVER, its name before the rename, when that is not set. */
export function devServerUrl(env: Record<string, string | undefined>): string | undefined {
  return env.INTARSIA_SERVER || env.INLAY_SERVER || undefined;
}

/** The port the dev server listens on: PORT when it is a whole number from 1024 to 65535, else 5173. */
export const DEFAULT_DEV_PORT = 5173;
export function devServerPort(env: Record<string, string | undefined>): number {
  const text = (env.PORT ?? "").trim();
  if (!/^\d+$/.test(text)) return DEFAULT_DEV_PORT;
  const port = Number(text);
  return port >= 1024 && port <= 65535 ? port : DEFAULT_DEV_PORT;
}
