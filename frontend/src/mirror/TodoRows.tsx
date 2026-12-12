import type { ReactNode } from 'react'

import type { Balance, People } from '../api/points'
import type { Todo } from '../api/todos'
import { dueLabel } from '../shared/dates'
import halo from './HaloPanel.module.css'
import styles from './TodoRows.module.css'

/** Rows per list; the rest are counted in a "+N more" line. */
const MAX_ROWS = 6

/** Up to MAX_ROWS rows, or the empty text when there are none. */
export function Rows<T>({
  items,
  empty,
  render,
}: {
  items: T[]
  empty: string
  render: (item: T) => ReactNode
}) {
  if (items.length === 0) return <p className={halo.empty}>{empty}</p>
  const extra = items.length - MAX_ROWS
  return (
    <ul className={styles.list}>
      {items.slice(0, MAX_ROWS).map(render)}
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

/** Open todos: assignee marker, title and when it's due. */
export function OpenTodos({
  todos,
  empty,
  people,
  today,
}: {
  todos: Todo[]
  empty: string
  people: People
  today: string
}) {
  return (
    <Rows
      items={todos}
      empty={empty}
      render={(todo) => (
        <li key={todo.id} className={styles.row}>
          <Marker person={todo.assignee_id == null ? undefined : people.get(todo.assignee_id)} />
          <span className={styles.title}>{todo.title}</span>
          <span className={styles.meta}>{dueLabel(todo.due_date, today)}</span>
        </li>
      )}
    />
  )
}
