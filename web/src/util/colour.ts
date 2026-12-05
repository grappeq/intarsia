// Colours as #rrggbb, measured: how far apart two are as a person sees them (ΔE in CIE Lab), how much one stands out
// from another in lightness (WCAG contrast), and which of two inks shows on a colour. Nothing here touches the window.

/** Whether a text is a colour as the app keeps one: #rrggbb. */
export function isHexColour(text: unknown): text is string {
  return typeof text === "string" && /^#[0-9a-f]{6}$/i.test(text);
}

/** The three channels of #rrggbb, 0 to 1, in linear light. */
export function linearRgb(hex: string): [number, number, number] {
  return [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
}

/** A colour in linear light, in CIE Lab (D65). */
export function labOfLinear([r, g, b]: readonly number[]): [number, number, number] {
  const [x, y, z] = [(0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047, 0.2126 * r + 0.7152 * g + 0.0722 * b, (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883];
  const f = (t: number) => (t > 216 / 24389 ? Math.cbrt(t) : ((24389 / 27) * t + 16) / 116);
  return [116 * f(y) - 16, 500 * (f(x) - f(y)), 200 * (f(y) - f(z))];
}

/** A colour #rrggbb in CIE Lab. */
export function lab(hex: string): [number, number, number] {
  return labOfLinear(linearRgb(hex));
}

/** How far apart two colours in Lab are: ΔE, the straight distance. 2 to 3 is the least a person sees. */
export function labDistance(a: readonly number[], b: readonly number[]): number {
  return Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
}

/** How far apart two colours #rrggbb are, as ΔE. */
export function deltaE(a: string, b: string): number {
  return labDistance(lab(a), lab(b));
}

/** Relative luminance, as WCAG counts it. */
export function luminance(hex: string): number {
  const [r, g, b] = linearRgb(hex);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** How much one colour stands out from another in lightness, as WCAG counts it: 1 to 21. */
export function contrastRatio(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

/** Of a dark ink and a light one, the one that stands out more on a colour. */
export function inkOn(colour: string, dark: string, light: string): string {
  return contrastRatio(dark, colour) >= contrastRatio(light, colour) ? dark : light;
}
