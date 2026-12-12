import type { Repeat, Weekday } from '../api/todos'

// Dates travel as `YYYY-MM-DD` strings in the server's (and phone's) local
// time. They are compared as strings and only turned into `Date`s for labels.

export const WEEKDAYS: Weekday[] = ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun']

export function toIso(date: Date): string {
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`
}

/** Reads `YYYY-MM-DD` as a local date (not UTC, which can shift the day). */
function fromIso(iso: string): Date {
  const [y, m, d] = iso.split('-').map(Number)
  return new Date(y, m - 1, d)
}

export function todayIso(): string {
  return toIso(new Date())
}

export function addDays(iso: string, days: number): string {
  const date = fromIso(iso)
  date.setDate(date.getDate() + days)
  return toIso(date)
}

/** "Thu 17" within the next week, "Mon, Dec 21" further out or in the past. */
export function shortDate(iso: string, today = todayIso()): string {
  const date = fromIso(iso)
  const near = iso >= today && iso <= addDays(today, 6)
  // Built by hand: browsers disagree on the order of { weekday, day } alone.
  if (near) return `${date.toLocaleDateString('en-US', { weekday: 'short' })} ${date.getDate()}`
  return date.toLocaleDateString('en-US', { weekday: 'short', month: 'short', day: 'numeric' })
}

/** "Today", "Tomorrow", "Overdue · Mon, Dec 14", or a short date. */
export function dueLabel(due: string | null | undefined, today = todayIso()): string {
  if (!due) return ''
  if (due === today) return 'Today'
  if (due < today) return `Overdue · ${shortDate(due, today)}`
  if (due === addDays(today, 1)) return 'Tomorrow'
  return shortDate(due, today)
}

const capitalize = (day: string) => day[0].toUpperCase() + day.slice(1)

/** "Every day", "Weekly · Mon, Thu", "Every 2 weeks · Sat · until Jan 31". */
export function repeatLabel(repeat: Repeat): string {
  const { unit, every } = repeat
  let label: string
  if (unit === 'day') {
    label = every === 1 ? 'Every day' : `Every ${every} days`
  } else {
    const days = (repeat.weekdays ?? []).map(capitalize).join(', ')
    label = `${every === 1 ? 'Weekly' : `Every ${every} weeks`} · ${days}`
  }
  if (repeat.until) {
    const until = fromIso(repeat.until).toLocaleDateString('en-US', { month: 'short', day: 'numeric' })
    label += ` · until ${until}`
  }
  return label
}

export function weekdayLabel(day: Weekday): string {
  return capitalize(day)
}
