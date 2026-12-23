// Catégories dynamiques des widgets : dérivées des listes réellement présentes dans les
// tâches/événements de l'utilisateur (CalDAV + appareil local), et non d'un jeu de
// catégories figé dans le code. Une « catégorie » = une source :
//   - « local » : les entrées de l'appareil ;
//   - sinon une liste CalDAV, identifiée par « accountId||nom de la liste ».

/** Éléments portant une référence CalDAV (Task et Event en ont une). */
export interface CategoryItem {
  remote?: { accountId: string; calendarName: string } | null;
}

export interface CategoryOption {
  /** « all », « local » ou « accountId||nom de liste ». */
  value: string;
  /** Nom affiché dans le menu déroulant. */
  label: string;
}

/** Clé d'une source : « local » ou « accountId||nom de la liste ». */
export function sourceKeyOf(item: CategoryItem): string {
  if (!item.remote) return 'local';
  return `${item.remote.accountId}||${item.remote.calendarName}`;
}

/**
 * Catégories réellement présentes dans les éléments fournis, triées par nom.
 * La liste d'entrée reste telle quelle ; seul l'ordre des options est déterministe.
 */
export function categoryOptions(items: CategoryItem[]): CategoryOption[] {
  const labels = new Map<string, string>();
  for (const item of items) {
    const key = sourceKeyOf(item);
    if (labels.has(key)) continue;
    labels.set(key, key === 'local' ? 'Cet appareil' : item.remote?.calendarName || key);
  }
  return [...labels.entries()]
    .map(([value, label]) => ({ value, label }))
    .sort((a, b) => a.label.localeCompare(b.label, 'fr'));
}

/** Un élément correspond-il à la catégorie choisie (null ou « all » : tout) ? */
export function matchesCategory(item: CategoryItem, value: string | null | undefined): boolean {
  if (!value || value === 'all') return true;
  return sourceKeyOf(item) === value;
}

/** Libellé d'une option ; retombe sur la valeur brute si la liste a changé depuis le choix. */
export function categoryLabel(options: CategoryOption[], value: string): string {
  return options.find((o) => o.value === value)?.label ?? value;
}