import { useEffect, useState } from 'react'

import { useNow } from '../shared/useNow'
import styles from './HaloPanel.module.css'

const VIEWS = ['Today', 'Week ahead', 'Coming up'] as const
const ROTATE_MS = 10_000

/**
 * The bottom panel. Rotates through Today, Week ahead and Coming up every 10 s;
 * the dots show which view is up. These lists don't read events (milestone
 * 1.6) or todos yet, so they show empty states. The Todos page is TodosPanel.
 */
export default function HaloPanel() {
  const [index, setIndex] = useState(0)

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

      {index === 0 && <TodayView />}
      {index === 1 && <WeekAheadView />}
      {index === 2 && <ComingUpView />}
    </section>
  )
}

function TodayView() {
  return (
    <div className={styles.columns}>
      <ListSection label="Schedule" empty="No events today" />
      <ListSection label="To do" empty="Nothing to do" />
    </div>
  )
}

function WeekAheadView() {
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
      <ListSection label="This week" empty="Nothing due this week" />
    </>
  )
}

function ComingUpView() {
  return (
    <div className={styles.columns}>
      <ListSection label="Due this week" empty="Nothing due" />
      <ListSection label="Later this month" empty="Nothing planned" />
    </div>
  )
}

function ListSection({ label, empty }: { label: string; empty: string }) {
  return (
    <div>
      <h3 className={styles.label}>{label}</h3>
      <p className={styles.empty}>{empty}</p>
    </div>
  )
}
