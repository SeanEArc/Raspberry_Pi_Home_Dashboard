import { type ReactNode, useEffect, useState } from 'react'

import { type CalendarEvent, useEvents } from '../api/events'
import { type People, usePeople } from '../api/points'
import { type Todo, useTodos } from '../api/todos'
import { addDays, eventOnDay, toIso, todayIso } from '../shared/dates'
import { useNow } from '../shared/useNow'
import styles from './HaloPanel.module.css'
import { EventRows, Marker, OpenTodos } from './TodoRows'

const VIEWS = ['Today', 'Week ahead', 'Coming up'] as const
const ROTATE_MS = 10_000

/** Event chips per day in the Week ahead strip; the rest are counted. */
const MAX_CHIPS = 3
/** Todo rows in lists that share the panel with event chips or another list,
 *  so the 790 px panel does not overflow. */
const SHORT_LIST_ROWS = 3

/**
 * The bottom panel. Rotates through Today, Week ahead and Coming up every 10 s;
 * the dots show which view is up. Todos come from `/api/todos` (weeks run
 * Sunday to Saturday) and events from `/api/events`, today through the end of
 * the month (at least a week). The Todos page is TodosPanel.
 */
export default function HaloPanel() {
  const [index, setIndex] = useState(0)
  const lists = useTodos().data
  const people = usePeople()
  const today = todayIso()
  const upcoming = lists?.upcoming ?? []
  const weekEnd = addDays(today, 6)
  const monthEnd = endOfMonth(today)
  const events = useEvents(today, monthEnd > weekEnd ? monthEnd : weekEnd).data ?? []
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
    events,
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
  /** Calendar events from today through the end of the month (at least a week). */
  events: CalendarEvent[]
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
        <EventRows
          events={todos.events.filter((event) => eventOnDay(event, todos.todayDate))}
          empty="No events today"
          people={todos.people}
          day={todos.todayDate}
        />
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
    const iso = toIso(d)
    return {
      iso,
      name: d.toLocaleDateString('en-US', { weekday: 'short' }),
      date: d.getDate(),
      events: todos.events.filter((event) => eventOnDay(event, iso)),
    }
  })

  return (
    <>
      <ol className={styles.week}>
        {days.map((day, i) => (
          <li key={day.iso} className={styles.weekColumn}>
            <div className={i === 0 ? `${styles.weekDay} ${styles.today}` : styles.weekDay}>
              <span className={styles.weekName}>{day.name}</span>
              <span className={styles.weekDate}>{day.date}</span>
            </div>
            <ul className={styles.chips}>
              {day.events.slice(0, MAX_CHIPS).map((event) => (
                <li key={event.id} className={styles.chip}>
                  <Marker
                    person={event.owner_id == null ? undefined : todos.people.get(event.owner_id)}
                  />
                  <span className={styles.chipTitle}>{event.title}</span>
                </li>
              ))}
              {day.events.length > MAX_CHIPS && (
                <li className={styles.chipMore}>+{day.events.length - MAX_CHIPS} more</li>
              )}
            </ul>
          </li>
        ))}
      </ol>
      <div className={styles.divider} />
      <ListSection label="Due in the next 7 days">
        <TodoList
          todos={todos}
          items={todos.nextSevenDays}
          empty="Nothing due"
          max={SHORT_LIST_ROWS}
        />
      </ListSection>
    </>
  )
}


function ComingUpView({ todos }: { todos: TodoData }) {
  // After the 7 days the Week ahead strip covers.
  const weekEnd = addDays(todos.todayDate, 6)
  const laterEvents = todos.events.filter((event) => event.start.slice(0, 10) > weekEnd)
  return (
    <div className={styles.columns}>
      <ListSection label="Events later this month">
        <EventRows
          events={laterEvents}
          empty="Nothing planned"
          people={todos.people}
          day={todos.todayDate}
          withDate
        />
      </ListSection>
      <div className={styles.stack}>
        <ListSection label="Due this week">
          <TodoList
            todos={todos}
            items={[...todos.today, ...todos.week]}
            empty="Nothing due"
            max={SHORT_LIST_ROWS}
          />
        </ListSection>
        <ListSection label="Due later this month">
          <TodoList
            todos={todos}
            items={todos.laterThisMonth}
            empty="Nothing due"
            max={SHORT_LIST_ROWS}
          />
        </ListSection>
      </div>
    </div>
  )
}

function TodoList({
  todos,
  items,
  empty,
  max,
}: {
  todos: TodoData
  items: Todo[]
  empty: string
  max?: number
}) {
  return (
    <OpenTodos todos={items} empty={empty} people={todos.people} today={todos.todayDate} max={max} />
  )
}

function ListSection({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div>
      <h3 className={styles.label}>{label}</h3>
      {children}
    </div>
  )
}
