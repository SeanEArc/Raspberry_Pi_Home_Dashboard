import { type People, usePeople } from '../api/points'
import { type Reward, useRewards } from '../api/rewards'
import type { CompletedTodo } from '../api/todos'
import { useTodos } from '../api/todos'
import { addDays, toIso, todayIso } from '../shared/dates'
import halo from './HaloPanel.module.css'
import { Marker, OpenTodos, Rows } from './TodoRows'
import rows from './TodoRows.module.css'
import styles from './TodosPanel.module.css'

/** Rows per list, split across its two columns; the rest are counted in a
 *  "+N more" line. */
const TODAY_ROWS = 8
const NEXT_ROWS = 12
const DONE_ROWS = 8
/** How far ahead To do looks, in days after today. */
const LOOKAHEAD_DAYS = 14
/** Rewards shown across the two reward columns. */
const REWARD_ROWS = 8

/**
 * The Todos and rewards page, filling the stage below the clock (no weather):
 * To do, split into Today (due today or overdue) and the next two weeks,
 * then todos done this week (each list in two columns), then the rewards on
 * offer, then each person's point balance.
 * Weeks run Sunday to Saturday. A repeating todo shows its next occurrence only.
 */
export default function TodosPanel() {
  const lists = useTodos().data
  const people = usePeople()
  const rewards = (useRewards().data ?? []).filter((reward) => reward.active)

  const today = todayIso()
  const horizon = addDays(today, LOOKAHEAD_DAYS)
  const later = (lists?.upcoming ?? [])
    .filter((todo) => todo.due_date != null && todo.due_date <= horizon)
    .sort((a, b) => (a.due_date ?? '').localeCompare(b.due_date ?? ''))
  const dueToday = lists?.today ?? []
  const next = [...(lists?.week ?? []), ...later]
  const done = lists?.done ?? []
  const doneToday = done.filter((entry) => toIso(new Date(entry.completed_at)) === today).length

  return (
    <section className={styles.panel}>
      <div className={styles.todos}>
        <div>
          <h2 className={`${styles.heading} ${styles.underlined}`}>To do</h2>
          <div className={styles.twoColumns}>
            <p className={halo.label}>Today · {dueToday.length}</p>
            <OpenTodos
              todos={dueToday}
              empty="Nothing due today"
              people={people}
              today={today}
              max={TODAY_ROWS}
              showPoints
            />
          </div>
          <div className={`${styles.twoColumns} ${styles.subsection}`}>
            <p className={halo.label}>Next two weeks · {next.length}</p>
            <OpenTodos
              todos={next}
              empty="Nothing else in the next two weeks"
              people={people}
              today={today}
              max={NEXT_ROWS}
              showPoints
            />
          </div>
        </div>

        <div className={styles.twoColumns}>
          <h2 className={`${styles.heading} ${styles.underlined}`}>Done</h2>
          <p className={halo.label}>
            {doneToday} today · {done.length} this week
          </p>
          <Rows
            items={done}
            empty="Nothing done yet"
            max={DONE_ROWS}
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

      <div className={styles.rewards}>
        <h2 className={styles.heading}>Rewards</h2>
        <RewardGrid rewards={rewards} people={people} />
      </div>

      <ol className={styles.points}>
        {[...people.values()].map((person) => (
          <li key={person.user_id} className={styles.person}>
            <span className={styles.name}>
              <Marker person={person} />
              {person.name}
            </span>
            <span className={styles.balance}>{person.balance.toLocaleString('en-US')}</span>
            <span className={styles.unit}>points</span>
          </li>
        ))}
      </ol>
    </section>
  )
}

/** Active rewards, cheapest first, down the left column then the right.
 *  Each shows its cost and a dot for everyone who has enough points for it. */
function RewardGrid({ rewards, people }: { rewards: Reward[]; people: People }) {
  if (rewards.length === 0) return <p className={halo.empty}>No rewards yet</p>

  const shown = rewards.slice(0, REWARD_ROWS)
  const extra = rewards.length - shown.length
  return (
    <>
      <ul
        className={styles.rewardGrid}
        style={{ gridTemplateRows: `repeat(${Math.ceil(shown.length / 2)}, auto)` }}
      >
        {shown.map((reward) => {
          const able = [...people.values()].filter((person) => person.balance >= reward.cost)
          return (
            <li key={reward.id} className={able.length > 0 ? rows.row : `${rows.row} ${styles.outOfReach}`}>
              <span className={rows.title}>{reward.title}</span>
              <span className={styles.affordable}>
                {able.map((person) => (
                  <Marker key={person.user_id} person={person} />
                ))}
              </span>
              <span className={styles.cost}>{reward.cost.toLocaleString('en-US')} pts</span>
            </li>
          )
        })}
      </ul>
      {extra > 0 && <p className={rows.more}>+{extra} more</p>}
    </>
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
