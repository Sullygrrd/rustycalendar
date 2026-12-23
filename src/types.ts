// Types pour RustyCalendar

export type Priorite = 'basse' | 'moyenne' | 'haute';

export type EventType = 'personnel' | 'professionnel' | 'santé' | 'autre';
export type TaskType = 'travail' | 'personnel' | 'sante' | 'autre';
export type TaskStatus = 'en-cours' | 'termine' | 'reporte';

/** Lien d'une entrée avec son calendrier CalDAV (phase 3). Absent : entrée locale. */
export interface RemoteRef {
  accountId: string;
  calendarUrl: string;
  calendarName: string;
  href: string;
  etag: string;
  uid: string;
  /** Clé de l'occurrence pour une série récurrente, vide sinon. */
  occurrence: string;
  recurring: boolean;
  /** Calendrier accessible en écriture et entrée non récurrente. */
  editable: boolean;
  /** Valeurs reçues du serveur, renvoyées telles quelles quand l'utilisateur n'y touche pas. */
  raw: {
    start: string | null;
    end: string | null;
    due: string | null;
    priority: Priorite | null;
    category: RemoteCategory;
  };
}

/** Catégorie neutre échangée avec Rust (CATEGORIES iCalendar). */
export type RemoteCategory = 'work' | 'personal' | 'health' | 'other';

export interface Event {
  id: string;
  title: string;
  description?: string;
  startDate: Date;
  /** Fin. Pour une journée entière : minuit du lendemain du dernier jour (exclusive). */
  endDate: Date;
  location?: string;
  priority?: Priorite;
  type: EventType;
  allDay?: boolean;
  remote?: RemoteRef;
}

export interface Task {
  id: string;
  title: string;
  description?: string;
  /** Toujours présente pour une tâche locale ; une tâche CalDAV peut ne pas en avoir (Q11). */
  dueDate: Date | null;
  priority: Priorite;
  status: TaskStatus;
  type: TaskType;
  remote?: RemoteRef;
}

/** Clé de couleur commune aux événements et aux tâches (voir app.css, classes .t-*).
 *  Une entrée CalDAV prend la couleur de son calendrier : « cal c-<code> » (classes t-cal et c-<code>). */
export type ColorKey = 'pro' | 'perso' | 'sante' | 'autre' | `cal c-${string}`;

export type ViewMode = 'day' | 'month' | 'year' | 'reminders';

/** Élément ouvert dans la fiche de détail. */
export interface DetailTarget {
  kind: 'event' | 'task';
  id: string;
  /** Rectangle de l'élément cliqué, pour placer la fiche à côté. Absent : fiche centrée. */
  anchor?: { left: number; top: number; right: number; bottom: number };
  /** Ouvre la fiche directement sur la confirmation de suppression (clic droit « Supprimer » d'un widget). */
  confirm?: boolean;
}
