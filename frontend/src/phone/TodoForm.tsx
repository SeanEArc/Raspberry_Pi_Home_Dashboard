import { type FormEvent, useState } from 'react'

import type { User } from '../api/auth'
import { type Todo, type TodoInput, type Weekday, useCreateTodo, useUpdateTodo } from '../api/todos'
import { WEEKDAYS, todayIso, weekdayLabel } from '../shared/dates'
import styles from './Phone.module.css'

type RepeatKind = 'none' | 'day' | 'week'

interface Props {
  /** The todo to edit, or nothing to add a new one. */
  todo?: Todo
  users: User[]
  onClose: () => void
}

/** Add or edit a todo: title, points, who, when, and how it repeats. */
export default function TodoForm({ todo, users, onClose }: Props) {
  const create = useCreateTodo()
  const update = useUpdateTodo()
  const saving = create.isPending || update.isPending
  const serverError = create.error ?? update.error

  const [title, setTitle] = useState(todo?.title ?? '')
  const [notes, setNotes] = useState(todo?.notes ?? '')
  const [points, setPoints] = useState(String(todo?.points ?? 20))
  const [assignee, setAssignee] = useState<number | null>(todo?.assignee_id ?? null)
  const [due, setDue] = useState(todo ? (todo.due_date ?? '') : todayIso())
  const [kind, setKind] = useState<RepeatKind>(todo?.repeat?.unit ?? 'none')
  const [every, setEvery] = useState(String(todo?.repeat?.every ?? 1))
  const [weekdays, setWeekdays] = useState<Weekday[]>(todo?.repeat?.weekdays ?? [])
  const [until, setUntil] = useState(todo?.repeat?.until ?? '')
  const [problem, setProblem] = useState<string | null>(null)

  function toggleDay(day: Weekday) {
    setWeekdays(weekdays.includes(day) ? weekdays.filter((d) => d !== day) : [...weekdays, day])
  }

  function submit(event: FormEvent) {
    event.preventDefault()
    // Quick checks for a clear message; the server checks everything again.
    if (!title.trim()) return setProblem('Give it a title.')
    if (kind !== 'none' && !due) return setProblem('A repeating todo needs a start date.')
    if (kind === 'week' && weekdays.length === 0) return setProblem('Pick at least one day.')
    setProblem(null)

    const input: TodoInput = {
      title: title.trim(),
      notes: notes.trim() || null,
      assignee_id: assignee,
      points: Number(points),
      due_date: due || null,
      repeat:
        kind === 'none'
          ? null
          : {
              unit: kind,
              every: Number(every),
              weekdays: kind === 'week' ? WEEKDAYS.filter((day) => weekdays.includes(day)) : [],
              until: until || null,
            },
    }
    if (todo) update.mutate({ id: todo.id, input }, { onSuccess: onClose })
    else create.mutate(input, { onSuccess: onClose })
  }

  return (
    <form className={styles.form} onSubmit={submit}>
      <header className={styles.header}>
        <h1 className={styles.title}>{todo ? 'Edit todo' : 'New todo'}</h1>
        <button type="button" className={styles.linkButton} onClick={onClose}>
          Cancel
        </button>
      </header>

      <label className={styles.field}>
        <span className={styles.label}>Title</span>
        <input
          className={styles.input}
          value={title}
          maxLength={200}
          autoFocus={!todo}
          onChange={(event) => setTitle(event.target.value)}
        />
      </label>

      <div className={styles.field}>
        <span className={styles.label}>Who</span>
        <div className={styles.choices}>
          <Choice chosen={assignee === null} onClick={() => setAssignee(null)}>
            Shared
          </Choice>
          {users.map((user) => (
            <Choice key={user.id} chosen={assignee === user.id} onClick={() => setAssignee(user.id)}>
              <span className={styles.marker} style={{ background: user.color }} />
              {user.name}
            </Choice>
          ))}
        </div>
      </div>

      <div className={styles.fieldRow}>
        <label className={styles.field}>
          <span className={styles.label}>Points</span>
          <input
            className={styles.input}
            type="number"
            inputMode="numeric"
            min={1}
            max={1000}
            required
            value={points}
            onChange={(event) => setPoints(event.target.value)}
          />
        </label>
        <label className={styles.field}>
          <span className={styles.label}>{kind === 'none' ? 'Due' : 'Starts'}</span>
          <input
            className={styles.input}
            type="date"
            value={due}
            onChange={(event) => setDue(event.target.value)}
          />
        </label>
      </div>
      {kind === 'none' && due && (
        <button type="button" className={styles.linkButton} onClick={() => setDue('')}>
          No due date
        </button>
      )}

      <div className={styles.field}>
        <span className={styles.label}>Repeat</span>
        <div className={styles.choices}>
          <Choice chosen={kind === 'none'} onClick={() => setKind('none')}>
            Never
          </Choice>
          <Choice chosen={kind === 'day'} onClick={() => setKind('day')}>
            Days
          </Choice>
          <Choice chosen={kind === 'week'} onClick={() => setKind('week')}>
            Weeks
          </Choice>
        </div>
      </div>

      {kind !== 'none' && (
        <>
          <label className={styles.field}>
            <span className={styles.label}>Every how many {kind === 'day' ? 'days' : 'weeks'}</span>
            <input
              className={styles.input}
              type="number"
              inputMode="numeric"
              min={1}
              max={99}
              required
              value={every}
              onChange={(event) => setEvery(event.target.value)}
            />
          </label>
          {kind === 'week' && (
            <div className={styles.field}>
              <span className={styles.label}>On</span>
              <div className={styles.choices}>
                {WEEKDAYS.map((day) => (
                  <Choice key={day} chosen={weekdays.includes(day)} onClick={() => toggleDay(day)}>
                    {weekdayLabel(day)}
                  </Choice>
                ))}
              </div>
            </div>
          )}
          <label className={styles.field}>
            <span className={styles.label}>Ends (optional)</span>
            <input
              className={styles.input}
              type="date"
              value={until}
              min={due || undefined}
              onChange={(event) => setUntil(event.target.value)}
            />
          </label>
        </>
      )}

      <label className={styles.field}>
        <span className={styles.label}>Notes (optional)</span>
        <textarea
          className={styles.input}
          rows={3}
          maxLength={2000}
          value={notes}
          onChange={(event) => setNotes(event.target.value)}
        />
      </label>

      {(problem ?? serverError) && <p className={styles.error}>{problem ?? serverError?.message}</p>}

      <div className={styles.formButtons}>
        <button type="button" className={styles.button} onClick={onClose}>
          Cancel
        </button>
        <button type="submit" className={`${styles.button} ${styles.primary}`} disabled={saving}>
          {todo ? 'Save' : 'Add todo'}
        </button>
      </div>
    </form>
  )
}

function Choice({
  chosen,
  onClick,
  children,
}: {
  chosen: boolean
  onClick: () => void
  children: React.ReactNode
}) {
  return (
    <button
      type="button"
      className={`${styles.choice} ${chosen ? styles.chosen : ''}`}
      aria-pressed={chosen}
      onClick={onClick}
    >
      {children}
    </button>
  )
}
