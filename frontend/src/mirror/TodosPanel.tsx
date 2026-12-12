import { type People, usePeople } from '../api/points'
import type { CompletedTodo } from '../api/todos'
import { useTodos } from '../api/todos'
import { toIso, todayIso } from '../shared/dates'
import halo from './HaloPanel.module.css'
import { Marker, OpenTodos, Rows } from './TodoRows'
import rows from './TodoRows.module.css'
import styles from './TodosPanel.module.css'

/**
 * The Todos page's bottom panel: each person's point balance, open todos for
 * today and this week, and todos done this week (weeks run Sunday to Saturday).
 */
export default function TodosPanel() {
  const lists = useTodos().data
  const people = usePeople()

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
        {[...people.values()].map((person) => (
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
          <OpenTodos todos={open} empty="Nothing to do" people={people} today={today} />
        </div>

        <div>
          <h3 className={halo.label}>
            Done · {doneToday} today, {done.length} this week
          </h3>
          <Rows
            items={done}
            empty="Nothing done yet"
            render={(entry: CompletedTodo) => (
              <li key={entry.completion_id} className={rows.row}>
                <Marker person={people.get(entry.completed_by)} />
                <span className={`${rows.title} ${rows.doneTitle}`}>{entry.title}</span>
                <span className={rows.meta}>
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

function whoDid(entry: CompletedTodo, people: People): string {
  const name = (id: number) => people.get(id)?.name ?? 'Someone'
  return entry.with_id == null ? name(entry.completed_by) : `${name(entry.completed_by)} & ${name(entry.with_id)}`
}

function doneDay(completedAt: string, today: string): string {
  const date = new Date(completedAt)
  return toIso(date) === today ? 'Today' : date.toLocaleDateString('en-US', { weekday: 'short' })
}
