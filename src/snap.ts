// Aimantation des widgets (phase 4) : calcul pur, sans Tauri, testable à part.

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

const near = (a0: number, a1: number, b0: number, b1: number, margin: number) => a0 < b1 + margin && a1 > b0 - margin;

function best(candidates: number[], threshold: number): number {
  let pick = 0;
  let found = false;
  for (const d of candidates) {
    if (Math.abs(d) <= threshold && (!found || Math.abs(d) < Math.abs(pick))) {
      pick = d;
      found = true;
    }
  }
  return pick;
}

/**
 * Colle un widget aux bords de la zone de travail et aux autres widgets.
 * Déplacement : le widget glisse d'un bloc. Étirement : chaque bord se colle séparément.
 * `threshold` = distance d'attraction (16 px), `gap` = écart entre deux widgets (8 px, Q16), en pixels physiques.
 */
export function snapRect(
  r: Rect,
  area: Rect,
  others: Rect[],
  mode: 'move' | 'resize',
  threshold: number,
  gap: number,
  min: [number, number] = [0, 0]
): Rect {
  const L = r.x;
  const R = r.x + r.w;
  const T = r.y;
  const B = r.y + r.h;
  // Cibles pour chaque bord : bords de l'écran, voisins (avec l'écart), alignement sur un voisin.
  const left = [area.x];
  const right = [area.x + area.w];
  const top = [area.y];
  const bottom = [area.y + area.h];
  for (const o of others) {
    const oR = o.x + o.w;
    const oB = o.y + o.h;
    const sideBySide = near(T, B, o.y, oB, threshold);
    const stacked = near(L, R, o.x, oR, threshold);
    if (sideBySide) {
      left.push(oR + gap);
      right.push(o.x - gap);
    }
    if (stacked) {
      top.push(oB + gap);
      bottom.push(o.y - gap);
    }
    // Voisin à gauche ou à droite : mêmes hauts ou mêmes bas ; voisin dessus ou dessous : mêmes côtés.
    if (sideBySide && (Math.abs(L - (oR + gap)) <= threshold || Math.abs(R - (o.x - gap)) <= threshold)) {
      top.push(o.y);
      bottom.push(oB);
    }
    if (stacked && (Math.abs(T - (oB + gap)) <= threshold || Math.abs(B - (o.y - gap)) <= threshold)) {
      left.push(o.x);
      right.push(oR);
    }
  }

  let out: Rect;
  if (mode === 'move') {
    const dx = best([...left.map((c) => c - L), ...right.map((c) => c - R)], threshold);
    const dy = best([...top.map((c) => c - T), ...bottom.map((c) => c - B)], threshold);
    out = { x: r.x + dx, y: r.y + dy, w: r.w, h: r.h };
  } else {
    const nL = L + best(left.map((c) => c - L), threshold);
    const nR = R + best(right.map((c) => c - R), threshold);
    const nT = T + best(top.map((c) => c - T), threshold);
    const nB = B + best(bottom.map((c) => c - B), threshold);
    out = {
      x: nR - nL >= min[0] ? nL : L,
      y: nB - nT >= min[1] ? nT : T,
      w: nR - nL >= min[0] ? nR - nL : r.w,
      h: nB - nT >= min[1] ? nB - nT : r.h
    };
  }
  // Jamais sous la barre des tâches ni hors de l'écran.
  out.x = Math.min(Math.max(out.x, area.x), area.x + area.w - Math.min(out.w, area.w));
  out.y = Math.min(Math.max(out.y, area.y), area.y + area.h - Math.min(out.h, area.h));
  return { x: Math.round(out.x), y: Math.round(out.y), w: Math.round(out.w), h: Math.round(out.h) };
}
