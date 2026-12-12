import { type FormEvent, useState } from 'react'

import { type Reward, useCreateReward, useUpdateReward } from '../api/rewards'
import styles from './Phone.module.css'

const MAX_COST = 100_000

interface Props {
  /** The reward to edit, or nothing to add a new one. */
  reward?: Reward
  onClose: () => void
}

/** Add or edit a reward: title and cost; when editing, turn it on or off. */
export default function RewardForm({ reward, onClose }: Props) {
  const create = useCreateReward()
  const update = useUpdateReward()
  const saving = create.isPending || update.isPending
  const serverError = create.error ?? update.error

  const [title, setTitle] = useState(reward?.title ?? '')
  const [cost, setCost] = useState(String(reward?.cost ?? 100))
  const [active, setActive] = useState(reward?.active ?? true)
  const [problem, setProblem] = useState<string | null>(null)

  function submit(event: FormEvent) {
    event.preventDefault()
    // Quick checks for a clear message; the server checks everything again.
    if (!title.trim()) return setProblem('Give it a title.')
    const points = Number(cost)
    if (!Number.isInteger(points) || points < 1 || points > MAX_COST) {
      return setProblem(`The cost must be 1 to ${MAX_COST.toLocaleString('en-US')} points.`)
    }
    setProblem(null)

    const input = { title: title.trim(), cost: points, active }
    if (reward) update.mutate({ id: reward.id, input }, { onSuccess: onClose })
    else create.mutate(input, { onSuccess: onClose })
  }

  return (
    <form className={styles.form} onSubmit={submit}>
      <header className={styles.header}>
        <h1 className={styles.title}>{reward ? 'Edit reward' : 'New reward'}</h1>
        <button type="button" className={styles.linkButton} onClick={onClose}>
          Cancel
        </button>
      </header>

      <label className={styles.field}>
        <span className={styles.label}>Reward</span>
        <input
          className={styles.input}
          value={title}
          maxLength={200}
          placeholder="1 free Canes run"
          autoFocus={!reward}
          onChange={(event) => setTitle(event.target.value)}
        />
      </label>

      <label className={styles.field}>
        <span className={styles.label}>Cost in points</span>
        <input
          className={styles.input}
          type="number"
          inputMode="numeric"
          min={1}
          max={MAX_COST}
          required
          value={cost}
          onChange={(event) => setCost(event.target.value)}
        />
      </label>

      {reward && (
        <div className={styles.field}>
          <span className={styles.label}>Can be redeemed</span>
          <div className={styles.choices}>
            <button
              type="button"
              className={`${styles.choice} ${active ? styles.chosen : ''}`}
              onClick={() => setActive(true)}
            >
              On
            </button>
            <button
              type="button"
              className={`${styles.choice} ${!active ? styles.chosen : ''}`}
              onClick={() => setActive(false)}
            >
              Off
            </button>
          </div>
        </div>
      )}

      {(problem ?? serverError) && <p className={styles.error}>{problem ?? serverError?.message}</p>}

      <div className={styles.formButtons}>
        <button type="button" className={styles.button} onClick={onClose}>
          Cancel
        </button>
        <button type="submit" className={`${styles.button} ${styles.primary}`} disabled={saving}>
          {reward ? 'Save' : 'Add reward'}
        </button>
      </div>
    </form>
  )
}
