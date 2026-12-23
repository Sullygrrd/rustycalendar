// Données de démonstration écrites au tout premier lancement (voir store.ts)

import type { Event, Task } from './types';

const at = (base: Date, hours: number, minutes = 0): Date =>
  new Date(base.getFullYear(), base.getMonth(), base.getDate(), hours, minutes);

// Événements fictifs pour aujourd'hui
export function generateMockEvents(today: Date = new Date()): Event[] {
  return [
    {
      id: 'evt-001',
      title: 'Réunion équipe Quotidienne',
      description: 'Point hebdomadaire sur les avancées du projet',
      startDate: at(today, 9),
      endDate: at(today, 10),
      location: 'Salle de conférence A',
      priority: 'moyenne',
      type: 'professionnel'
    },
    {
      id: 'evt-002',
      title: 'Dîner en famille',
      description: 'Préparation pour le dîner du dimanche',
      startDate: at(today, 19),
      endDate: at(today, 21),
      location: 'Maison',
      priority: 'basse',
      type: 'personnel'
    },
    {
      id: 'evt-003',
      title: 'Prise de médicaments',
      description: 'Médicaments du matin',
      startDate: at(today, 8),
      endDate: at(today, 8, 30),
      location: 'Maison',
      priority: 'haute',
      type: 'santé'
    }
  ];
}

// Tâches fictives pour aujourd'hui
export function generateMockTasks(today: Date = new Date()): Task[] {
  const due = at(today, 18);
  return [
    {
      id: 'tsk-001',
      title: 'Faire la lessive',
      description: 'Lessive du linge de famille et vêtements de sport',
      dueDate: due,
      priority: 'moyenne',
      status: 'en-cours',
      type: 'personnel'
    },
    {
      id: 'tsk-002',
      title: 'Acheter des provisions',
      description: 'Lait, pain, œufs et fruits pour la semaine',
      dueDate: due,
      priority: 'haute',
      status: 'en-cours',
      type: 'personnel'
    },
    {
      id: 'tsk-003',
      title: 'Appeler les parents',
      description: 'Demander des nouvelles et programmer une visite',
      dueDate: due,
      priority: 'basse',
      status: 'en-cours',
      type: 'personnel'
    },
    {
      id: 'tsk-004',
      title: 'Payer les factures',
      description: 'Électricité, eau et Internet pour décembre',
      dueDate: due,
      priority: 'haute',
      status: 'en-cours',
      type: 'personnel'
    },
    {
      id: 'tsk-005',
      title: 'Préparer la présentation',
      description: 'Slide deck pour la réunion de demain',
      dueDate: due,
      priority: 'haute',
      status: 'en-cours',
      type: 'travail'
    }
  ];
}
