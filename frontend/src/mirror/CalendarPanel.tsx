import { useSearchParams } from 'react-router'

import { type CalendarEvent, useEvents } from '../api/events'
import { type People, usePeople } from '../api/points'
import { eventOnDay, toIso } from '../shared/dates'
import { useNow } from '../shared/useNow'
import styles from './CalendarPanel.module.css'
import { Marker } from './TodoRows'

const WEEKDAY_NAMES = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat']

/** Event lines that fit in a day cell, by the number of week rows in the grid.
 *  With more events, one fewer is shown and the last line counts the rest. */
const MAX_LINES: Record<number, number> = { 4: 11, 5: 9, 6: 7 }

/** Which calendar the page shows: everything, the Shared calendar, or one
 *  person's own calendar (by user id). */
type Filter = 'all' | 'shared' | number

/** Reads `?show=` (`shared` or a user id); anything else means all. Kept in
 *  the URL so the phone remote (milestone 1.8) can switch it later. */
function parseFilter(value: string | null, people: People): Filter {
  if (value === 'shared') return 'shared'
  const id = Number(value)
  return value && people.has(id) ? id : 'all'
}

function matches(event: CalendarEvent, filter: Filter): boolean {
  if (filter === 'all') return true
  if (filter === 'shared') return event.owner_id == null
  return event.owner_id === filter
}

/**
 * The Calendar page: this month as a Sunday-to-Saturday grid, with today
 * highlighted. Shows every calendar by default; the chips above the grid
 * narrow it to one person's calendar or the Shared one.
 */
export default function CalendarPanel() {
  // Re-render each minute so the highlight and the month move on at midnight.
  const now = useNow(60_000)
  const people = usePeople()
  const [params, setParams] = useSearchParams()
  const filter = parseFilter(params.get('show'), people)

  const today = toIso(now)
  const weeks = monthGrid(now)
  const gridStart = weeks[0][0].iso
  const gridEnd = weeks[weeks.length - 1][6].iso
  const events = (useEvents(gridStart, gridEnd).data ?? []).filter((event) => matches(event, filter))
  const maxLines = MAX_LINES[weeks.length] ?? 7

  const choices: { key: string; label: string; filter: Filter }[] = [
    { key: 'all', label: 'All', filter: 'all' },
    ...[...people.values()].map((person) => ({
      key: String(person.user_id),
      label: person.name,
      filter: person.user_id,
    })),
    { key: 'shared', label: 'Shared', filter: 'shared' },
  ]

  return (
    <section className={styles.panel}>
      <div className={styles.header}>
        <h2 className={styles.title}>
          {now.toLocaleDateString('en-US', { month: 'long', year: 'numeric' })}
        </h2>
        <ul className={styles.filters}>
          {choices.map((choice) => (
            <li key={choice.key}>
              <button
                type="button"
                className={choice.filter === filter ? `${styles.filter} ${styles.active}` : styles.filter}
                onClick={() => setParams(choice.filter === 'all' ? {} : { show: choice.key })}
              >
                {typeof choice.filter === 'number' && <Marker person={people.get(choice.filter)} />}
                {choice.filter === 'shared' && <Marker />}
                {choice.label}
              </button>
            </li>
          ))}
        </ul>
      </div>

      <ol className={styles.weekdays}>
        {WEEKDAY_NAMES.map((name) => (
          <li key={name}>{name}</li>
        ))}
      </ol>

      <ol className={styles.grid} style={{ gridTemplateRows: `repeat(${weeks.length}, 1fr)` }}>
        {weeks.flat().map((day) => {
          const dayEvents = events.filter((event) => eventOnDay(event, day.iso))
          const shown = dayEvents.length > maxLines ? maxLines - 1 : maxLines
          const classes = [styles.day]
          if (!day.inMonth) classes.push(styles.otherMonth)
          if (day.iso < today) classes.push(styles.past)
          if (day.iso === today) classes.push(styles.today)
          return (
            <li key={day.iso} className={classes.join(' ')}>
              <span className={styles.date}>{day.date}</span>
              <ul className={styles.events}>
                {dayEvents.slice(0, shown).map((event) => (
                  <EventLine key={event.id} event={event} day={day.iso} people={people} />
                ))}
                {dayEvents.length > shown && (
                  <li className={styles.more}>+{dayEvents.length - shown} more</li>
                )}
              </ul>
            </li>
          )
        })}
      </ol>
    </section>
  )
}

/** One event in a day cell. All-day and multi-day events sit on a chip;
 *  timed events show their start time (none on later days of the event). */
function EventLine({ event, day, people }: { event: CalendarEvent; day: string; people: People }) {
  const startsToday = event.start.slice(0, 10) === day
  const timed = !event.all_day && startsToday
  return (
    <li className={timed ? styles.event : `${styles.event} ${styles.allDay}`}>
      <Marker person={event.owner_id == null ? undefined : people.get(event.owner_id)} />
      {timed && <span className={styles.time}>{shortTime(event.start.slice(11))}</span>}
      <span className={styles.eventTitle}>{event.title}</span>
    </li>
  )
}

/** "9:30a", "3p": short enough for a day cell. */
function shortTime(time: string): string {
  const [h, m] = time.split(':').map(Number)
  const hour = h % 12 === 0 ? 12 : h % 12
  return `${hour}${m === 0 ? '' : `:${String(m).padStart(2, '0')}`}${h < 12 ? 'a' : 'p'}`
}

interface GridDay {
  iso: string
  date: number
  inMonth: boolean
}

/** The weeks (Sunday to Saturday) covering `now`'s month: 4 to 6 rows,
 *  with the days of the months before and after filling the first and last. */
function monthGrid(now: Date): GridDay[][] {
  const first = new Date(now.getFullYear(), now.getMonth(), 1)
  const daysInMonth = new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate()
  const rows = Math.ceil((first.getDay() + daysInMonth) / 7)
  return Array.from({ length: rows }, (_, row) =>
    Array.from({ length: 7 }, (_, col) => {
      const d = new Date(first.getFullYear(), first.getMonth(), 1 - first.getDay() + row * 7 + col)
      return { iso: toIso(d), date: d.getDate(), inMonth: d.getMonth() === first.getMonth() }
    }),
  )
}
