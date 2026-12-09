import styles from './Clock.module.css'
import { useNow } from './useNow'

/** Weekday, date and time, as in the Editorial top. Updates every second. */
export default function Clock() {
  const now = useNow(1000)
  const weekday = now.toLocaleDateString('en-US', { weekday: 'long' })
  const date = now.toLocaleDateString('en-US', { month: 'long', day: 'numeric' })
  const time = now
    .toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' })
    .replace('AM', 'am')
    .replace('PM', 'pm')

  return (
    <div className={styles.clock}>
      <p className={styles.weekday}>{weekday}</p>
      <h1 className={styles.date}>{date}</h1>
      <p className={styles.time}>{time}</p>
    </div>
  )
}
