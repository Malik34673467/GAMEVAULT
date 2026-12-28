/**
 * How much the interface is enlarged (Settings → Size). Mouse positions and
 * `getBoundingClientRect()` are measured on the screen, `left`/`top`/`scrollTop` are not:
 * divide by this when one is used for the other.
 */
export function uiZoom(): number {
  const root = document.documentElement;
  const known = (root as HTMLElement & { currentCSSZoom?: number }).currentCSSZoom;
  return known || Number((root.style as CSSStyleDeclaration & { zoom: string }).zoom) || 1;
}
