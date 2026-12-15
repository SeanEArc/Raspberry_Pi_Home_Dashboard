import { type ReactNode, useEffect, useState } from 'react'

import { type CalendarEvent, useEvents } from '../api/events'
import { type People, usePeople } from '../api/points'
import { type CompletedTodo, type Todo, useTodos } from '../api/todos'
import { addDays, eventOnDay, eventTimeLabel, toIso, todayIso } from '../shared/dates'
import { useNow } from '../shared/useNow'
import styles from './HaloPanel.module.css'
import { DoneTodos, EventRows, Marker, OpenTodos } from './TodoRows'

const VIEWS = ['Today', '8-day lookout', 'Coming up'] as const
const ROTATE_MS = 10_000

/** Days in the 8-day lookout grid: two rows of four. */
const WEEK_AHEAD_DAYS = 8
/** Event chips that fit under a day in the 8-day lookout grid. With more events,
 *  one fewer is shown and the last line counts the rest. */
const MAX_CHIPS = 4
/** Todo rows in lists that share the panel with another list,
 *  so the 790 px panel does not overflow. */
const SHORT_LIST_ROWS = 3

/**
 * The bottom panel. Rotates through Today, 8-day lookout and Coming up every 10 s;
 * the dots show which view is up. Todos come from `/api/todos` (weeks run
 * Sunday to Saturday) and events from `/api/events`, today through the end of
 * the month (at least a week). The Todos page is TodosPanel.
 */
export default function HaloPanel() {
  const [index, setIndex] = useState(0)
  const lists = useTodos().data
  const people = usePeople()
  const today = todayIso()
  const weekEnd = addDays(today, WEEK_AHEAD_DAYS - 1)
  const monthEnd = endOfMonth(today)
  const events = useEvents(today, monthEnd > weekEnd ? monthEnd : weekEnd).data ?? []
  const todos: TodoData = {
    today: lists?.today ?? [],
    week: lists?.week ?? [],
    doneTodayOrEarly: (lists?.done ?? []).filter((entry) => {
      const doneOn = toIso(new Date(entry.completed_at))
      return doneOn === today || doneOn < entry.for_date
    }),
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
  /** Completions from today, plus this week's that came before their due date
   *  (newest first). The server's done list only goes back to Sunday. */
  doneTodayOrEarly: CompletedTodo[]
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

/** Calendar only: the next 8 days in two rows of four, with each day's events
 *  and their start times. */
function WeekAheadView({ todos }: { todos: TodoData }) {
  // Re-render each minute so the strip moves on at midnight.
  const now = useNow(60_000)
  const days = Array.from({ length: WEEK_AHEAD_DAYS }, (_, i) => {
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
    <ol className={styles.week}>
      {days.map((day, i) => {
        const shown = day.events.length > MAX_CHIPS ? MAX_CHIPS - 1 : MAX_CHIPS
        return (
          <li key={day.iso} className={styles.weekColumn}>
            <div className={i === 0 ? `${styles.weekDay} ${styles.today}` : styles.weekDay}>
              <span className={styles.weekName}>{day.name}</span>
              <span className={styles.weekDate}>{day.date}</span>
            </div>
            <ul className={styles.chips}>
              {day.events.slice(0, shown).map((event) => {
                const time = eventTimeLabel(event, day.iso)
                return (
                  <li key={event.id} className={styles.chip}>
                    <Marker
                      person={event.owner_id == null ? undefined : todos.people.get(event.owner_id)}
                    />
                    {time !== 'All day' && <span className={styles.chipTime}>{time}</span>}
                    <span className={styles.chipTitle}>{event.title}</span>
                  </li>
                )
              })}
              {day.events.length > shown && (
                <li className={styles.chipMore}>+{day.events.length - shown} more</li>
              )}
            </ul>
          </li>
        )
      })}
    </ol>
  )
}

function ComingUpView({ todos }: { todos: TodoData }) {
  // Shared events (no owner) from today to the end of the month, including
  // those the 8-day lookout also shows.
  const monthEnd = endOfMonth(todos.todayDate)
  const laterEvents = todos.events.filter(
    (event) => event.owner_id == null && event.start.slice(0, 10) <= monthEnd,
  )
  return (
    <div className={styles.columns}>
      <ListSection label="Events this month">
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
        <ListSection label="Done today or early">
          <DoneTodos
            entries={todos.doneTodayOrEarly}
            empty="Nothing done yet"
            people={todos.people}
            today={todos.todayDate}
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
