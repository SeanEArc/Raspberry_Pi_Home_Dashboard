import type { ReactNode } from 'react'

import { type Balance, usePoints } from '../api/points'
import type { CompletedTodo, Todo } from '../api/todos'
import { useTodos } from '../api/todos'
import { dueLabel, toIso, todayIso } from '../shared/dates'
import halo from './HaloPanel.module.css'
import styles from './TodosPanel.module.css'

/** Rows per column; the rest are counted in a "+N more" line. */
const MAX_ROWS = 6

type People = Map<number, Balance>

/**
 * The Todos page's bottom panel: each person's point balance, open todos for
 * today and this week, and todos done this week (weeks run Sunday to Saturday).
 */
export default function TodosPanel() {
  const lists = useTodos().data
  const balances = usePoints().data ?? []
  const people: People = new Map(balances.map((person) => [person.user_id, person]))

  const today = todayIso()
  const open = [...(lists?.today ?? []), ...(lists?.week ?? [])]
  const done = lists?.done ?? []
  const doneToday = done.filter((entry) => toIso(new Date(entry.completed_at)) === today).length

  return (
    <section className={halo.panel}>
      <div className={halo.header}>
        <h2 className={halo.title}>Todos</h2>
      </div>

      <ol className={styles.balances}>
        {balances.map((person) => (
          <li key={person.user_id} className={styles.person}>
            <Marker person={person} />
            <span className={styles.name}>{person.name}</span>
            <span className={styles.balance}>{person.balance.toLocaleString('en-US')}</span>
            <span className={styles.unit}>pts</span>
          </li>
        ))}
      </ol>

      <div className={halo.divider} />

      <div className={halo.columns}>
        <div>
          <h3 className={halo.label}>To do · today and this week</h3>
          <Rows
            items={open}
            empty="Nothing to do"
            render={(todo: Todo) => (
              <li key={todo.id} className={styles.row}>
                <Marker person={todo.assignee_id == null ? undefined : people.get(todo.assignee_id)} />
                <span className={styles.title}>{todo.title}</span>
                <span className={styles.meta}>{dueLabel(todo.due_date, today)}</span>
              </li>
            )}
          />
        </div>

        <div>
          <h3 className={halo.label}>
            Done · {doneToday} today, {done.length} this week
          </h3>
          <Rows
            items={done}
            empty="Nothing done yet"
            render={(entry: CompletedTodo) => (
              <li key={entry.completion_id} className={styles.row}>
                <Marker person={people.get(entry.completed_by)} />
                <span className={`${styles.title} ${styles.doneTitle}`}>{entry.title}</span>
                <span className={styles.meta}>
                  {whoDid(entry, people)} · {doneDay(entry.completed_at, today)}
                </span>
              </li>
            )}
          />
        </div>
      </div>
    </section>
  )
}

function Rows<T>({ items, empty, render }: { items: T[]; empty: string; render: (item: T) => ReactNode }) {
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
function Marker({ person }: { person?: Balance }) {
  return person ? (
    <span className={styles.marker} style={{ background: person.color }} />
  ) : (
    <span className={`${styles.marker} ${styles.shared}`} />
  )
}

function whoDid(entry: CompletedTodo, people: People): string {
  const name = (id: number) => people.get(id)?.name ?? 'Someone'
  return entry.with_id == null ? name(entry.completed_by) : `${name(entry.completed_by)} & ${name(entry.with_id)}`
}

function doneDay(completedAt: string, today: string): string {
  const date = new Date(completedAt)
  return toIso(date) === today ? 'Today' : date.toLocaleDateString('en-US', { weekday: 'short' })
}
