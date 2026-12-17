// The app version shown in the companion's hover tip. Baked in at build time from
// package.json (see vite.config.ts), so it follows every version bump.
declare const __APP_VERSION__: string;

export const APP_VERSION = typeof __APP_VERSION__ === "string" ? __APP_VERSION__.replace(/\+(\d+)$/, ".$1") : "";
