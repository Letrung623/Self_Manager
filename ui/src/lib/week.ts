import type { TimetableEvent } from './types';

export function clockMinutes(hhmm: string): number {
  const [h, m] = hhmm.split(':').map(Number);
  return h * 60 + m;
}

/** An event with a day and hours, in minutes from its midnight. `to` passes 1440 when it ends the next day. */
export interface PlacedEvent {
  event: TimetableEvent;
  weekday: number;
  from: number;
  to: number;
}

export function placedEvents(events: TimetableEvent[]): PlacedEvent[] {
  return events
    .flatMap((event) => {
      if (event.weekday === null || !event.start || !event.end) return [];
      const from = clockMinutes(event.start);
      const end = clockMinutes(event.end);
      return [{ event, weekday: event.weekday, from, to: end < from ? end + 1440 : end }];
    })
    .sort((a, b) => a.weekday - b.weekday || a.from - b.from);
}

/** The whole hours the week grid covers: 7 to 17, stretched to hold every event. */
export function gridHours(events: PlacedEvent[]): { first: number; last: number } {
  return {
    first: Math.min(7, ...events.map((e) => Math.floor(e.from / 60))),
    last: Math.max(17, ...events.map((e) => Math.ceil(e.to / 60)))
  };
}
