import { useEffect, useState } from 'react'

import Clock from '../shared/Clock'
import Weather from '../shared/Weather'
import HaloPanel from './HaloPanel'
import styles from './MirrorPage.module.css'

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

/** The mirror: Editorial top (fixed), empty middle for the reflection, Halo panel at the bottom. */
export default function MirrorPage() {
  const scale = useStageScale()

  return (
    <div className={styles.viewport}>
      <div className={styles.stage} style={{ width: GRID_W, height: GRID_H, scale }}>
        <header className={styles.editorial}>
          <Clock />
          <hr className={styles.rule} />
          <Weather />
        </header>
        <HaloPanel />
      </div>
    </div>
  )
}
