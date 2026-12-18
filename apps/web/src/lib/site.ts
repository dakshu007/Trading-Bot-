/**
 * Static-site mode (GitHub Pages). The Pages build contains only the landing page:
 * the studio needs the local Rust engine/API, so app links point to the
 * "Run it locally" section instead of routes that would 404.
 */
export const STATIC_SITE = process.env.NEXT_PUBLIC_STATIC_SITE === "1";

export const REPO_URL = "https://github.com/dakshu007/Trading-Bot-";

/** Link target for an in-app route: the route itself, or the run-locally section on Pages. */
export function appHref(path: string): string {
  return STATIC_SITE ? "#run-locally" : path;
}
