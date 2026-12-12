import { type ReactNode, useEffect, useState } from 'react'

import { type People, usePeople } from '../api/points'
import { type Todo, useTodos } from '../api/todos'
import { addDays, toIso, todayIso } from '../shared/dates'
import { useNow } from '../shared/useNow'
import styles from './HaloPanel.module.css'
import { OpenTodos } from './TodoRows'

const VIEWS = ['Today', 'Week ahead', 'Coming up'] as const
const ROTATE_MS = 10_000

/**
 * The bottom panel. Rotates through Today, Week ahead and Coming up every 10 s;
 * the dots show which view is up. Todos come from `/api/todos` (weeks run
 * Sunday to Saturday); events arrive in milestone 1.6, so the schedule is
 * still empty. The Todos page is TodosPanel.
 */
export default function HaloPanel() {
  const [index, setIndex] = useState(0)
  const lists = useTodos().data
  const people = usePeople()
  const today = todayIso()
  const upcoming = lists?.upcoming ?? []
  const todos: TodoData = {
    today: lists?.today ?? [],
    week: lists?.week ?? [],
    nextSevenDays: [
      ...(lists?.today ?? []),
      ...(lists?.week ?? []),
      ...upcoming.filter((todo) => todo.due_date != null && todo.due_date <= addDays(today, 6)),
    ],
    laterThisMonth: upcoming.filter(
      (todo) => todo.due_date != null && todo.due_date <= endOfMonth(today),
    ),
    people,
    todayDate: today,
  }

  // Restart the timer whenever the view changes, so a manual jump gets a full 10 s.
  useEffect(() => {
    const id = setTimeout(() => setIndex((i) => (i + 1) % VIEWS.length), ROTATE_MS)
    return () => clearTimeout(id)
  }, [index])

  return (
    <section className={styles.panel}>
      <div className={styles.header}>
        <h2 className={styles.title}>{VIEWS[index]}</h2>
        <div className={styles.dots}>
          {VIEWS.map((name, i) => (
            <button
              key={name}
              type="button"
              aria-label={`Show ${name}`}
              className={i === index ? `${styles.dot} ${styles.active}` : styles.dot}
              onClick={() => setIndex(i)}
            />
          ))}
        </div>
      </div>

      {index === 0 && <TodayView todos={todos} />}
      {index === 1 && <WeekAheadView todos={todos} />}
      {index === 2 && <ComingUpView todos={todos} />}
    </section>
  )
}

/** The todo lists the views draw from, plus what a row needs to label itself. */
interface TodoData {
  /** Due today or overdue. */
  today: Todo[]
  /** Due after today and by Saturday. */
  week: Todo[]
  /** Overdue or due in the 7 days the Week ahead strip shows. */
  nextSevenDays: Todo[]
  /** Due after this week and by the end of this month. */
  laterThisMonth: Todo[]
  people: People
  /** Today as `YYYY-MM-DD`, for the due labels. */
  todayDate: string
}

/** The last day of the month `iso` is in, as `YYYY-MM-DD`. */
function endOfMonth(iso: string): string {
  const [year, month] = iso.split('-').map(Number)
  return toIso(new Date(year, month, 0))
}

function TodayView({ todos }: { todos: TodoData }) {
  return (
    <div className={styles.columns}>
      <ListSection label="Schedule">
        <p className={styles.empty}>No events today</p>
      </ListSection>
      <ListSection label="To do">
        <TodoList todos={todos} items={todos.today} empty="Nothing to do" />
      </ListSection>
    </div>
  )
}

function WeekAheadView({ todos }: { todos: TodoData }) {
  // Re-render each minute so the strip moves on at midnight.
  const now = useNow(60_000)
  const days = Array.from({ length: 7 }, (_, i) => {
    const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() + i)
    return {
      key: d.toDateString(),
      name: d.toLocaleDateString('en-US', { weekday: 'short' }),
      date: d.getDate(),
    }
  })

  return (
    <>
      <ol className={styles.week}>
        {days.map((day, i) => (
          <li key={day.key} className={i === 0 ? `${styles.weekDay} ${styles.today}` : styles.weekDay}>
            <span className={styles.weekName}>{day.name}</span>
            <span className={styles.weekDate}>{day.date}</span>
          </li>
        ))}
      </ol>
      <div className={styles.divider} />
      <ListSection label="Due in the next 7 days">
        <TodoList todos={todos} items={todos.nextSevenDays} empty="Nothing due" />
      </ListSection>
    </>
  )
}

function ComingUpView({ todos }: { todos: TodoData }) {
  return (
    <div className={styles.columns}>
      <ListSection label="Due this week">
        <TodoList todos={todos} items={[...todos.today, ...todos.week]} empty="Nothing due" />
      </ListSection>
      <ListSection label="Later this month">
        <TodoList todos={todos} items={todos.laterThisMonth} empty="Nothing planned" />
      </ListSection>
    </div>
  )
}

function TodoList({ todos, items, empty }: { todos: TodoData; items: Todo[]; empty: string }) {
  return <OpenTodos todos={items} empty={empty} people={todos.people} today={todos.todayDate} />
}

function ListSection({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div>
      <h3 className={styles.label}>{label}</h3>
      {children}
    </div>
  )
}
