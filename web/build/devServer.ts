// The server the dev server passes /api on to, from the environment.

/** INTARSIA_SERVER; INLAY_SERVER, its name before the rename, when that is not set. */
export function devServerUrl(env: Record<string, string | undefined>): string | undefined {
  return env.INTARSIA_SERVER || env.INLAY_SERVER || undefined;
}
