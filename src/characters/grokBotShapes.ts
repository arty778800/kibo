// The six coloured Grok Bot models (green cloud, orange triangle, plain white circle, pink starburst,
// blue tilted rounded square, purple heart blob). Each is the Avatar Lab Grok Bot renderer
// (@bible-strong/avatar-web) with its own body and eye colours, and the renderer's round head is swapped
// every frame for the model's traced silhouette below (see applyGrokBotShape). The outlines were traced
// from the reference picture, in the renderer's viewBox units (-150..150), and the eye colour is the
// reference's near-black. The white one has no badge.

export interface GrokBotShape {
  /** Silhouette path in the avatar viewBox (-150..150). */
  d: string;
}

export const GROK_BOT_SHAPES: Record<string, GrokBotShape> = {
  "grok-green": {
    d: "M2.1 -101.3C14.3 -102.0 15.7 -104.1 23.6 -103.0C31.5 -101.8 42.5 -98.0 49.3 -94.4C56.2 -90.8 59.8 -87.0 64.8 -81.5C69.8 -76.1 73.4 -67.5 79.4 -61.8C85.4 -56.1 95.7 -51.8 100.8 -47.2C106.0 -42.6 107.4 -40.8 110.3 -34.3C113.1 -27.9 116.7 -15.7 118.0 -8.6C119.3 -1.4 118.7 2.9 118.0 8.6C117.3 14.3 116.7 19.3 113.7 25.7C110.7 32.2 104.3 41.9 100.0 47.2C95.7 52.5 100.7 49.3 88.0 57.5C75.2 65.7 37.9 89.1 23.6 96.1C9.3 103.1 12.2 99.4 2.1 99.5C-7.9 99.7 -26.5 96.4 -36.5 97.0C-46.5 97.5 -49.3 103.6 -57.9 103.0C-66.5 102.4 -79.7 97.8 -88.0 93.5C-96.3 89.3 -102.7 84.2 -107.7 77.2C-112.7 70.2 -116.3 59.4 -118.0 51.5C-119.7 43.6 -118.7 37.2 -118.0 30.0C-117.3 22.9 -113.7 17.2 -113.7 8.6C-113.7 0.0 -118.6 -11.4 -118.0 -21.5C-117.4 -31.5 -114.6 -42.2 -110.3 -51.5C-106.0 -60.8 -99.5 -70.2 -92.3 -77.2C-85.0 -84.2 -73.7 -90.0 -66.5 -93.5C-59.4 -97.1 -60.8 -97.4 -49.3 -98.7C-37.9 -100.0 -10.0 -100.6 2.1 -101.3Z",
  },
  "grok-orange": {
    d: "M-75.3 -115.6C-69.9 -116.9 -60.4 -119.8 -50.9 -118.0C-41.4 -116.2 -43.4 -120.0 -18.3 -105.0C6.8 -89.9 78.1 -43.1 99.7 -27.7C121.3 -12.2 108.4 -17.5 111.1 -12.2C113.8 -6.9 116.0 -2.0 116.0 4.1C116.0 10.2 113.8 18.3 111.1 24.4C108.4 30.5 106.3 33.8 99.7 40.7C93.0 47.6 78.7 59.9 71.2 65.9C63.7 71.9 61.7 72.4 54.9 76.5C48.1 80.6 43.4 84.5 30.5 90.3C17.6 96.2 -8.1 106.9 -22.4 111.5C-36.6 116.1 -45.4 116.9 -54.9 118.0C-64.4 119.1 -73.2 118.5 -79.3 118.0C-85.4 117.5 -87.5 116.8 -91.6 114.7C-95.6 112.7 -100.2 110.0 -103.8 105.8C-107.3 101.6 -110.7 94.9 -112.7 89.5C-114.7 84.1 -117.5 97.7 -116.0 73.2C-114.5 48.8 -107.7 -28.5 -103.8 -57.0C-99.8 -85.4 -95.8 -88.8 -92.4 -97.7C-89.0 -106.5 -86.3 -106.9 -83.4 -109.9C-80.6 -112.8 -80.7 -114.2 -75.3 -115.6Z",
  },
  "grok-white": {
    d: "M-21.9 -116.3C-8.7 -119.5 2.9 -118.9 13.1 -118.0C23.3 -117.1 30.6 -114.2 39.3 -111.0C48.1 -107.8 55.6 -106.3 65.6 -98.8C75.5 -91.2 91.2 -75.5 98.8 -65.6C106.3 -55.6 107.8 -48.1 111.0 -39.3C114.2 -30.6 117.3 -24.0 118.0 -13.1C118.7 -2.2 118.6 13.1 115.4 26.2C112.2 39.3 107.1 53.5 98.8 65.6C90.5 77.6 75.5 91.2 65.6 98.8C55.6 106.3 48.1 107.8 39.3 111.0C30.6 114.2 24.0 117.3 13.1 118.0C2.2 118.7 -13.1 118.6 -26.2 115.4C-39.3 112.2 -53.5 107.1 -65.6 98.8C-77.6 90.5 -91.2 75.5 -98.8 65.6C-106.3 55.6 -107.8 48.1 -111.0 39.3C-114.2 30.6 -117.3 24.0 -118.0 13.1C-118.7 2.2 -118.6 -13.1 -115.4 -26.2C-112.2 -39.3 -107.1 -53.5 -98.8 -65.6C-90.5 -77.6 -78.4 -90.3 -65.6 -98.8C-52.7 -107.2 -35.0 -113.0 -21.9 -116.3Z",
  },
  "grok-pink": {
    d: "M-38.1 -114.6C-34.3 -116.2 -34.3 -115.8 -30.5 -114.6C-26.6 -113.3 -20.9 -111.8 -15.2 -107.0C-9.5 -102.1 -1.3 -90.3 3.8 -85.6C8.9 -81.0 11.4 -79.8 15.2 -78.8C19.0 -77.8 20.3 -77.8 26.6 -79.6C33.0 -81.3 46.9 -88.1 53.3 -89.5C59.6 -90.8 61.7 -88.8 64.7 -87.9C67.8 -87.0 69.4 -86.4 71.6 -84.1C73.7 -81.8 76.6 -77.8 77.7 -74.2C78.7 -70.7 78.5 -67.9 77.7 -62.8C76.8 -57.7 72.8 -49.5 72.3 -43.8C71.8 -38.1 72.7 -32.7 74.6 -28.5C76.5 -24.4 77.8 -23.2 83.7 -18.7C89.7 -14.1 104.8 -5.8 110.4 -1.1C116.0 3.6 116.0 5.8 117.2 9.5C118.5 13.2 118.6 17.1 118.0 20.9C117.4 24.7 116.6 28.0 113.4 32.4C110.3 36.7 106.1 42.3 99.0 46.8C91.9 51.4 76.3 52.7 70.8 59.8C65.3 66.9 68.8 82.0 66.2 89.5C63.7 96.9 59.6 100.5 55.6 104.7C51.5 108.9 46.1 112.9 41.9 114.6C37.7 116.2 34.3 115.5 30.5 114.6C26.6 113.7 24.7 114.1 19.0 109.2C13.3 104.4 1.9 90.7 -3.8 85.6C-9.5 80.6 -11.4 79.8 -15.2 78.8C-19.0 77.8 -20.3 77.8 -26.6 79.6C-33.0 81.3 -46.3 88.6 -53.3 89.5C-60.3 90.3 -64.7 88.1 -68.5 84.9C-72.3 81.7 -75.7 77.3 -76.1 70.4C-76.5 63.6 -71.6 50.1 -70.8 43.8C-70.0 37.4 -70.0 36.0 -71.6 32.4C-73.1 28.7 -74.1 26.4 -79.9 21.7C-85.8 17.0 -100.5 9.4 -106.6 4.2C-112.7 -1.0 -114.6 -6.0 -116.5 -9.5C-118.4 -13.1 -118.6 -13.3 -118.0 -17.1C-117.4 -20.9 -115.8 -27.4 -112.7 -32.4C-109.5 -37.3 -105.9 -42.3 -99.0 -46.8C-92.0 -51.4 -76.4 -52.7 -70.8 -59.8C-65.2 -66.9 -68.4 -82.0 -65.5 -89.5C-62.6 -96.9 -57.9 -100.5 -53.3 -104.7C-48.7 -108.9 -41.9 -112.9 -38.1 -114.6Z",
  },
  "grok-blue": {
    d: "M28.5 -106.2C48.1 -111.1 33.9 -106.9 36.6 -106.2C39.3 -105.5 40.8 -105.9 44.8 -102.1C48.7 -98.3 49.5 -103.5 60.2 -83.4C70.9 -63.3 99.8 -1.4 109.0 18.3C118.3 38.0 114.5 29.8 115.6 34.6C116.6 39.3 117.2 42.0 115.6 46.8C113.9 51.5 111.5 58.1 105.8 63.1C100.1 68.1 102.4 70.0 81.4 76.9C60.4 83.8 -0.7 99.7 -20.3 104.6C-40.0 109.5 -31.3 107.7 -36.6 106.2C-41.9 104.7 -42.0 112.3 -52.1 95.6C-62.1 78.9 -86.5 27.8 -96.8 6.1C-107.1 -15.6 -111.2 -25.1 -113.9 -34.6C-116.6 -44.1 -115.2 -45.6 -113.1 -50.9C-111.1 -56.2 -107.0 -62.0 -101.7 -66.3C-96.4 -70.7 -103.1 -70.3 -81.4 -76.9C-59.7 -83.5 8.8 -101.3 28.5 -106.2Z",
  },
  "grok-purple": {
    d: "M27.9 -105.6C32.9 -107.0 32.2 -107.6 36.5 -107.3C40.8 -107.0 45.1 -107.0 53.6 -103.8C62.2 -100.7 80.8 -92.1 88.0 -88.4C95.1 -84.7 93.1 -85.5 96.5 -81.5C100.0 -77.5 105.0 -72.2 108.6 -64.4C112.1 -56.5 117.6 -44.3 118.0 -34.3C118.4 -24.3 118.3 -23.6 111.1 -4.3C104.0 15.0 83.2 64.9 75.1 81.5C66.9 98.1 66.5 91.7 62.2 95.3C57.9 98.8 54.4 101.0 49.3 103.0C44.3 105.0 38.6 107.0 32.2 107.3C25.7 107.6 17.2 106.3 10.7 104.7C4.3 103.1 9.3 105.6 -6.4 97.8C-22.2 90.1 -68.7 66.8 -83.7 58.4C-98.7 49.9 -92.4 51.9 -96.5 47.2C-100.7 42.5 -105.0 37.9 -108.6 30.0C-112.1 22.2 -116.4 7.9 -118.0 0.0C-119.6 -7.9 -118.9 -11.4 -118.0 -17.2C-117.1 -22.9 -115.3 -28.6 -112.9 -34.3C-110.4 -40.0 -108.3 -45.3 -103.4 -51.5C-98.5 -57.6 -91.3 -66.1 -83.7 -71.2C-76.1 -76.4 -69.4 -79.7 -57.9 -82.4C-46.5 -85.1 -25.7 -84.8 -15.0 -87.5C-4.3 -90.3 -0.7 -95.7 6.4 -98.7C13.6 -101.7 22.9 -104.1 27.9 -105.6Z",
  },
};

/** The reference eyes are tilted pills: top leans to the left (degrees, SVG clockwise-positive). */
const EYE_TILT = -24;

/**
 * Swap the round head for this model's silhouette and tilt the eyes. The renderer rewrites its
 * paths every frame, so this runs again on each change (see watchGrokBotShape). The head path, its
 * clip path (which keeps the eyes inside the body) and the eyes are all in the same moved group,
 * so the silhouette follows the avatar's bobs, squashes and turns.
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
  for (const eye of svg.querySelectorAll<SVGPathElement>("g[clip-path] > path")) {
    if (!eye.getAttribute("d")) continue;
    let box: DOMRect;
    try {
      box = eye.getBBox();
    } catch {
      continue;
    }
    if (!box.width && !box.height) continue;
    const cx = (box.x + box.width / 2).toFixed(2);
    const cy = (box.y + box.height / 2).toFixed(2);
    const t = `rotate(${EYE_TILT} ${cx} ${cy})`;
    if (eye.getAttribute("transform") !== t) eye.setAttribute("transform", t);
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
  observer.observe(host, { subtree: true, childList: true, attributes: true, attributeFilter: ["d"] });
  apply();
  return () => observer.disconnect();
}
