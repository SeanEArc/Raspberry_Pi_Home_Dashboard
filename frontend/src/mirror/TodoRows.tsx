import type { ReactNode } from 'react'

import type { CalendarEvent } from '../api/events'
import type { Balance, People } from '../api/points'
import type { CompletedTodo, Todo } from '../api/todos'
import { dueLabel, eventTimeLabel, shortDate, toIso } from '../shared/dates'
import halo from './HaloPanel.module.css'
import styles from './TodoRows.module.css'

/** Rows per list; the rest are counted in a "+N more" line. */
const MAX_ROWS = 6

/** Up to `max` rows, or the empty text when there are none. */
export function Rows<T>({
  items,
  empty,
  render,
  max = MAX_ROWS,
}: {
  items: T[]
  empty: string
  render: (item: T) => ReactNode
  max?: number
}) {
  if (items.length === 0) return <p className={halo.empty}>{empty}</p>
  const extra = items.length - max
  return (
    <ul className={styles.list}>
      {items.slice(0, max).map(render)}
      {extra > 0 && <li className={styles.more}>+{extra} more</li>}
    </ul>
  )
}

/** A dot in the person's color; an outline for shared todos. */
export function Marker({ person }: { person?: Balance }) {
  return person ? (
    <span className={styles.marker} style={{ background: person.color }} />
  ) : (
    <span className={`${styles.marker} ${styles.shared}`} />
  )
}

/** Open todos: assignee marker, title and when it's due. With `showPoints`,
 *  each todo's points come before its title. */
export function OpenTodos({
  todos,
  empty,
  people,
  today,
  max,
  showPoints = false,
}: {
  todos: Todo[]
  empty: string
  people: People
  today: string
  max?: number
  showPoints?: boolean
}) {
  return (
    <Rows
      items={todos}
      empty={empty}
      max={max}
      render={(todo) => (
        <li key={todo.id} className={styles.row}>
          <Marker person={todo.assignee_id == null ? undefined : people.get(todo.assignee_id)} />
          {showPoints && <span className={styles.points}>+{todo.points}</span>}
          <span className={styles.title}>{todo.title}</span>
          <span className={styles.meta}>{dueLabel(todo.due_date, today)}</span>
        </li>
      )}
    />
  )
}

/** Completed todos: the completer's marker, title, and "Done today" or, when
 *  finished before the due date, "Early · Fri 19". */
export function DoneTodos({
  entries,
  empty,
  people,
  today,
  max,
}: {
  entries: CompletedTodo[]
  empty: string
  people: People
  today: string
  max?: number
}) {
  return (
    <Rows
      items={entries}
      empty={empty}
      max={max}
      render={(entry) => {
        const doneOn = toIso(new Date(entry.completed_at))
        const when =
          doneOn < entry.for_date ? `Early · ${shortDate(entry.for_date, today)}` : 'Done today'
        return (
          <li key={entry.completion_id} className={styles.row}>
            <Marker person={people.get(entry.completed_by)} />
            <span className={styles.title}>{entry.title}</span>
            <span className={styles.meta}>{when}</span>
          </li>
        )
      }}
    />
  )
}

/** Calendar events: owner marker, title, and when. Seen from the day `day`
 *  ("9:30 am"), or with `withDate` for events on later days ("Mon, Dec 28 · 7 pm"). */
export function EventRows({
  events,
  empty,
  people,
  day,
  withDate = false,
}: {
  events: CalendarEvent[]
  empty: string
  people: People
  day: string
  withDate?: boolean
}) {
  return (
    <Rows
      items={events}
      empty={empty}
      render={(event) => {
        const first = event.start.slice(0, 10)
        const when = withDate
          ? `${shortDate(first, day)} · ${eventTimeLabel(event, first)}`
          : eventTimeLabel(event, day)
        return (
          <li key={event.id} className={styles.row}>
            <Marker person={event.owner_id == null ? undefined : people.get(event.owner_id)} />
            <span className={styles.title}>{event.title}</span>
            <span className={styles.meta}>{when}</span>
          </li>
        )
      }}
    />
  )
}
