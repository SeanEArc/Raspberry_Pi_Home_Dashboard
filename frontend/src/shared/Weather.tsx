import { useWeather } from '../api/weather'
import styles from './Weather.module.css'
import WeatherIcon from './WeatherIcon'

const deg = (t: number) => `${Math.round(t)}°`

/** "THU" from "2026-12-10", read as a local date (not UTC). */
function shortWeekday(isoDate: string): string {
  const [y, m, d] = isoDate.split('-').map(Number)
  return new Date(y, m - 1, d).toLocaleDateString('en-US', { weekday: 'short' })
}

/** Current conditions in one line, then the 5-day forecast strip. */
export default function Weather() {
  const { data } = useWeather()

  // Before the first fetch (or if the server has no location set), keep the
  // space so the layout does not jump when weather arrives.
  if (!data) {
    return (
      <div className={styles.weather}>
        <p className={`${styles.now} ${styles.empty}`}>Weather unavailable</p>
        <div className={styles.forecast} />
      </div>
    )
  }

  const { current, today, forecast } = data
  return (
    <div className={styles.weather}>
      <p className={styles.now}>
        <WeatherIcon icon={current.condition.icon} size={58} />
        <span>
          {deg(current.temperature)}, {current.condition.label.toLowerCase()} — high{' '}
          {deg(today.high)}, low {deg(today.low)}
        </span>
      </p>

      <ul className={styles.forecast}>
        {forecast.map((day) => (
          <li key={day.date} className={styles.day}>
            <span className={styles.dayName}>{shortWeekday(day.date)}</span>
            <span className={styles.dayIcon}>
              <WeatherIcon icon={day.condition.icon} size={60} />
            </span>
            <span className={styles.condition}>{day.condition.label}</span>
            <span className={styles.temps}>
              {deg(day.high)} <span className={styles.low}>/ {deg(day.low)}</span>
            </span>
          </li>
        ))}
      </ul>
    </div>
  )
}
