import { useEffect, useState } from 'react'
import { Route, Routes, useMatch } from 'react-router'

import Clock from '../shared/Clock'
import Weather from '../shared/Weather'
import CalendarPanel from './CalendarPanel'
import HaloPanel from './HaloPanel'
import styles from './MirrorPage.module.css'
import TodosPanel from './TodosPanel'

// The design is laid out on a 1440 × 2560 grid. The stage is drawn at that
// size and scaled to fit: 1.5× on the 2160 × 3840 mirror, smaller on a laptop.
const GRID_W = 1440
const GRID_H = 2560

function useStageScale(): number {
  const fit = () => Math.min(window.innerWidth / GRID_W, window.innerHeight / GRID_H)
  const [scale, setScale] = useState(fit)
  useEffect(() => {
    const onResize = () => setScale(fit())
    window.addEventListener('resize', onResize)
    return () => window.removeEventListener('resize', onResize)
  }, [])
  return scale
}

/**
 * The mirror: Editorial top (fixed), empty middle for the reflection, and a
 * bottom panel that depends on the page: Home at `/mirror`. The Calendar
 * page (`/mirror/calendar`) drops the weather and fills the middle with the
 * month; the Todos and rewards page (`/mirror/todos`) drops it too and fills
 * the middle with todos, rewards and points. Switching pages from the phone comes in milestone 1.8.
 */
export default function MirrorPage() {
  const scale = useStageScale()
  // The Calendar and Todos pages fill the middle, so they drop the weather.
  const isCalendar = useMatch('/mirror/calendar') != null
  const isTodos = useMatch('/mirror/todos') != null
  const noWeather = isCalendar || isTodos

  return (
    <div className={styles.viewport}>
      <div className={styles.stage} style={{ width: GRID_W, height: GRID_H, scale }}>
        <header className={styles.editorial}>
          <Clock />
          <hr className={styles.rule} />
          {!noWeather && <Weather />}
        </header>
        <Routes>
          <Route path="calendar" element={<CalendarPanel />} />
          <Route path="todos" element={<TodosPanel />} />
          <Route path="*" element={<HaloPanel />} />
        </Routes>
      </div>
    </div>
  )
}
