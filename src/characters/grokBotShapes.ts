// The coloured Grok Bot models. Green cloud, orange triangle, pink starburst, blue tilted rounded
// square and purple heart/pick are the Avatar Lab Grok Bot renderer (@bible-strong/avatar-web) with
// their own body and eye colours, and the renderer's round head is swapped every frame for the
// model's silhouette below (see watchGrokBotShape). The silhouettes are clean geometric outlines
// (rounded polygons, a polar flower curve, a smooth cloud) in the renderer's viewBox units (-150..150).
// Grok Bot White is not listed: it is the OG black Grok Bot exactly, only with a white body and dark eyes.

export interface GrokBotShape {
  /** Silhouette path in the avatar viewBox (-150..150). */
  d: string;
}

export const GROK_BOT_SHAPES: Record<string, GrokBotShape> = {
  "grok-green": {
    d: "M117.9 -10.0C117.8 -6.7 116.5 -3.3 116.1 0.1C115.6 3.4 115.1 6.8 115.0 10.2C114.9 13.7 115.7 17.4 115.6 20.9C115.5 24.4 115.0 28.0 114.1 31.4C113.3 34.8 112.0 38.2 110.5 41.3C108.9 44.4 106.9 47.4 104.7 50.2C102.5 52.9 99.9 55.4 97.1 57.6C94.3 59.8 91.2 61.8 87.9 63.3C84.7 64.9 81.1 66.1 77.5 66.9C73.8 67.7 69.8 67.8 66.1 68.0C62.3 68.2 58.0 67.0 55.0 67.9C52.1 68.9 50.7 71.4 48.6 73.7C46.6 75.9 45.0 78.9 42.9 81.2C40.8 83.6 38.4 85.8 35.9 87.8C33.5 89.7 30.8 91.5 28.0 93.0C25.2 94.5 22.2 95.8 19.2 96.9C16.2 97.9 13.1 98.7 9.9 99.2C6.8 99.6 3.6 99.9 0.4 99.8C-2.8 99.8 -6.0 99.5 -9.1 98.9C-12.2 98.3 -15.3 97.4 -18.3 96.3C-21.3 95.2 -24.2 93.8 -26.9 92.2C-29.7 90.6 -32.3 88.8 -34.8 86.7C-37.2 84.7 -39.5 82.4 -41.5 80.0C-43.5 77.6 -45.4 74.9 -47.0 72.3C-48.6 69.6 -49.4 66.0 -51.3 64.0C-53.3 62.0 -55.6 60.9 -58.8 60.3C-62.0 59.8 -66.6 60.9 -70.4 60.6C-74.1 60.3 -77.9 59.6 -81.4 58.4C-84.8 57.3 -88.1 55.8 -91.1 54.0C-94.1 52.1 -96.9 49.9 -99.4 47.5C-101.8 45.1 -104.1 42.4 -105.9 39.5C-107.7 36.7 -109.3 33.5 -110.4 30.3C-111.6 27.1 -112.3 23.7 -112.8 20.3C-113.4 17.0 -113.2 13.5 -113.9 10.1C-114.5 6.8 -115.9 3.5 -116.6 0.2C-117.3 -3.2 -118.0 -6.6 -118.0 -10.0C-118.0 -13.4 -117.5 -16.9 -116.5 -20.2C-115.4 -23.5 -114.0 -26.8 -112.0 -29.8C-109.9 -32.7 -107.4 -35.6 -104.4 -38.0C-101.3 -40.4 -96.8 -42.1 -93.7 -44.1C-90.7 -46.2 -87.8 -48.0 -86.1 -50.4C-84.4 -52.7 -84.4 -55.8 -83.4 -58.4C-82.3 -61.1 -81.1 -63.7 -79.7 -66.1C-78.3 -68.6 -76.6 -70.9 -74.7 -73.1C-72.9 -75.2 -70.8 -77.3 -68.6 -79.1C-66.5 -80.9 -64.1 -82.5 -61.6 -83.9C-59.1 -85.3 -56.5 -86.4 -53.8 -87.4C-51.1 -88.3 -48.3 -89.0 -45.5 -89.5C-42.7 -89.9 -39.8 -90.0 -37.0 -90.1C-34.2 -90.1 -31.2 -89.3 -28.7 -89.7C-26.1 -90.1 -24.0 -91.4 -21.6 -92.5C-19.3 -93.6 -17.2 -95.3 -14.8 -96.4C-12.4 -97.5 -9.9 -98.3 -7.4 -98.9C-4.8 -99.5 -2.2 -99.8 0.4 -99.8C3.0 -99.9 5.6 -99.7 8.2 -99.2C10.7 -98.8 13.2 -97.7 15.7 -97.1C18.3 -96.5 20.7 -95.8 23.4 -95.8C26.2 -95.8 29.2 -96.8 32.2 -97.1C35.1 -97.3 38.2 -97.5 41.2 -97.3C44.1 -97.1 47.1 -96.6 50.0 -95.9C52.9 -95.2 55.8 -94.2 58.5 -93.0C61.3 -91.8 63.9 -90.3 66.4 -88.6C68.9 -87.0 71.2 -85.1 73.4 -83.0C75.5 -80.9 77.5 -78.6 79.2 -76.2C81.0 -73.8 82.5 -71.2 83.8 -68.5C85.1 -65.8 86.1 -62.9 87.0 -60.1C87.9 -57.2 87.7 -54.0 89.4 -51.5C91.0 -49.0 94.2 -47.3 97.1 -45.1C100.0 -42.9 104.0 -40.9 106.7 -38.4C109.4 -35.9 111.6 -32.9 113.4 -29.9C115.1 -26.8 116.3 -23.5 117.1 -20.2C117.9 -16.9 118.1 -13.4 117.9 -10.0Z",
  },
  "grok-orange": {
    d: "M-145.6 -36.0C-145.6 -90.3 -105.3 -116.8 -55.4 -95.1L44.8 -51.4C109.8 -23.0 109.8 23.0 44.8 51.4L-55.4 95.1C-105.3 116.8 -145.6 90.3 -145.6 36.0L-145.6 -36.0Z",
  },
  "grok-pink": {
    d: "M104.0 5.2C107.2 8.3 110.8 11.5 113.1 15.1C115.4 18.6 117.4 22.9 117.9 26.5C118.3 30.1 117.6 33.6 115.7 36.7C113.8 39.8 110.3 42.8 106.7 45.1C103.1 47.3 98.5 48.7 94.3 50.1C90.0 51.5 84.9 52.3 81.1 53.4C77.3 54.6 73.8 55.4 71.3 57.0C68.9 58.6 67.5 60.3 66.5 63.0C65.4 65.7 65.4 69.3 65.1 73.2C64.8 77.0 65.3 81.5 64.9 86.0C64.5 90.4 64.0 95.9 62.7 99.9C61.4 104.0 59.7 107.8 57.1 110.3C54.5 112.9 51.0 114.8 47.3 115.3C43.7 115.8 39.1 114.8 35.2 113.4C31.2 112.0 27.2 109.2 23.5 106.8C19.7 104.3 15.9 100.8 12.7 98.6C9.5 96.3 7.0 94.2 4.2 93.4C1.5 92.5 -1.1 92.4 -3.8 93.2C-6.6 94.0 -9.1 96.0 -12.3 98.2C-15.4 100.4 -19.1 103.9 -22.9 106.4C-26.7 108.9 -31.2 111.9 -35.2 113.4C-39.1 114.9 -43.2 115.8 -46.8 115.4C-50.4 114.9 -54.1 113.2 -56.7 110.7C-59.3 108.3 -61.2 104.6 -62.5 100.6C-63.9 96.5 -64.4 91.1 -64.8 86.7C-65.3 82.2 -64.8 77.7 -65.1 73.8C-65.3 69.9 -65.3 66.1 -66.3 63.3C-67.4 60.6 -69.0 58.6 -71.3 57.0C-73.7 55.4 -76.8 54.7 -80.6 53.6C-84.3 52.5 -89.3 51.7 -93.6 50.3C-97.9 49.0 -102.5 47.6 -106.1 45.4C-109.8 43.2 -113.4 40.2 -115.4 37.2C-117.4 34.1 -118.3 30.6 -117.9 27.0C-117.6 23.4 -115.8 19.2 -113.5 15.6C-111.1 12.0 -107.2 8.3 -104.0 5.2C-100.8 2.1 -97.0 -0.4 -94.1 -3.1C-91.2 -5.7 -88.3 -8.0 -86.8 -10.5C-85.3 -13.0 -84.7 -15.1 -85.0 -18.0C-85.2 -20.9 -86.7 -24.2 -88.1 -27.8C-89.6 -31.4 -91.9 -35.2 -93.5 -39.4C-95.1 -43.6 -97.0 -48.6 -97.6 -52.9C-98.2 -57.2 -98.1 -61.8 -96.9 -65.3C-95.7 -68.7 -93.5 -71.5 -90.5 -73.5C-87.5 -75.5 -82.9 -76.6 -78.7 -77.1C-74.5 -77.5 -69.8 -76.8 -65.3 -76.2C-60.9 -75.6 -55.9 -74.1 -52.1 -73.5C-48.2 -72.9 -45.0 -72.1 -42.1 -72.4C-39.3 -72.8 -36.9 -73.8 -34.8 -75.8C-32.6 -77.8 -31.0 -81.1 -29.1 -84.4C-27.2 -87.8 -25.6 -92.0 -23.3 -95.9C-21.0 -99.7 -18.3 -104.4 -15.3 -107.5C-12.4 -110.6 -9.2 -113.2 -5.7 -114.4C-2.3 -115.6 1.8 -115.6 5.2 -114.6C8.7 -113.5 11.9 -111.0 14.9 -108.0C17.9 -105.0 20.6 -100.4 23.0 -96.5C25.4 -92.5 27.2 -87.8 29.1 -84.4C31.0 -81.0 32.4 -78.1 34.5 -76.1C36.6 -74.1 38.9 -72.9 41.7 -72.5C44.6 -72.0 47.7 -72.8 51.5 -73.4C55.3 -74.0 60.2 -75.5 64.6 -76.1C69.1 -76.7 73.8 -77.5 78.1 -77.1C82.3 -76.7 86.9 -75.8 90.0 -73.8C93.2 -71.8 95.7 -68.6 96.9 -65.3C98.2 -61.9 98.3 -57.7 97.7 -53.5C97.2 -49.3 95.3 -44.2 93.7 -40.0C92.2 -35.8 89.8 -31.9 88.4 -28.3C86.9 -24.7 85.3 -21.3 85.0 -18.4C84.7 -15.5 85.1 -13.4 86.6 -10.9C88.0 -8.4 90.7 -6.1 93.6 -3.4C96.5 -0.8 100.7 2.1 104.0 5.2Z",
  },
  "grok-blue": {
    d: "M-113.2 -35.9C-117.7 -53.0 -107.6 -70.6 -90.5 -75.1L40.8 -110.3C57.9 -114.9 75.5 -104.8 80.0 -87.7L113.2 35.9C117.7 53.0 107.6 70.6 90.5 75.1L-40.8 110.3C-57.9 114.9 -75.5 104.8 -80.0 87.7L-113.2 -35.9Z",
  },
  "grok-purple": {
    d: "M-85.0 -1.0C-111.6 -71.9 -72.6 -118.9 1.9 -105.7L39.3 -99.0C111.2 -86.4 132.4 -30.0 86.7 27.0L47.1 76.4C8.4 124.7 -40.6 116.9 -62.4 59.0L-85.0 -1.0Z",
  },
};

/**
 * Swap the round head for this model's silhouette. The renderer rewrites its paths every frame, so
 * this runs again on each change (see watchGrokBotShape). The head path and its clip path (which
 * keeps the eyes inside the body) are in the same moved group, so the silhouette follows the
 * avatar's bobs, squashes and turns. The eyes are left exactly as the renderer draws them.
 */
export function applyGrokBotShape(host: HTMLElement, shape: GrokBotShape) {
  const svg = host.querySelector("svg");
  if (!svg) return;
  const body = [...svg.querySelectorAll<SVGPathElement>(":scope > g > path")].find(
    (p) => p.getAttribute("visibility") === "visible",
  );
  const clip = svg.querySelector<SVGPathElement>('clipPath[id$="-head"] > path');
  for (const p of [body, clip]) {
    if (p && p.getAttribute("d") !== shape.d) p.setAttribute("d", shape.d);
  }
  // Thinking turns the head into a small shaded ball drawn over it; hide that ball so the model's
  // own silhouette stays clean (the thinking dots around it still show).
  const group = body?.parentElement;
  const disc = group?.querySelector<SVGPathElement>(":scope > path:last-of-type");
  if (disc && disc !== body && disc.getAttribute("opacity") !== null) {
    if (disc.style.display !== "none") disc.style.display = "none";
  }
}

/** Keep the silhouette applied while the avatar redraws. Returns a function that stops watching. */
export function watchGrokBotShape(host: HTMLElement, shape: GrokBotShape): () => void {
  let busy = false;
  const apply = () => {
    if (busy) return;
    busy = true;
    try {
      applyGrokBotShape(host, shape);
    } finally {
      busy = false;
    }
  };
  const observer = new MutationObserver(apply);
  observer.observe(host, { subtree: true, childList: true, attributes: true, attributeFilter: ["d", "opacity"] });
  apply();
  return () => observer.disconnect();
}

/** The six new coloured Grok Bots (White included). They skip the yellow keyboard-focus outline so their edges stay crisp. */
export function isColouredGrokBot(id: string): boolean {
  return id.startsWith("grok-") && id !== "grok-bot";
}
