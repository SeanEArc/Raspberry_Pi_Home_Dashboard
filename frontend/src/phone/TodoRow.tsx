import { useState } from 'react'

import type { User } from '../api/auth'
import {
  type Todo,
  useCompleteTodo,
  useDeleteTodo,
  useMoveTodo,
  useSkipTodo,
} from '../api/todos'
import { popConfetti } from '../shared/confetti'
import { dueLabel, repeatLabel, todayIso } from '../shared/dates'
import styles from './Phone.module.css'

interface Props {
  todo: Todo
  me: User
  users: User[]
  onEdit: () => void
}

/** One open todo. The circle completes it; tapping the text shows more actions. */
export default function TodoRow({ todo, me, users, onEdit }: Props) {
  const [open, setOpen] = useState(false)
  const [moveDate, setMoveDate] = useState<string | null>(null)
  const complete = useCompleteTodo()
  const skip = useSkipTodo()
  const move = useMoveTodo()
  const remove = useDeleteTodo()

  const today = todayIso()
  const assignee = users.find((user) => user.id === todo.assignee_id)
  const partner = users.find((user) => user.id !== me.id)
  const due = dueLabel(todo.due_date, today)
  const busy = complete.isPending || skip.isPending || move.isPending || remove.isPending
  const error = complete.error ?? skip.error ?? move.error ?? remove.error

  /** Completes the todo and, once the server confirms, pops confetti from the tapped button.
   *  Uses mutateAsync because this row unmounts when the refreshed list drops the todo,
   *  and TanStack skips per-call onSuccess callbacks after unmount. */
  const completeWithConfetti = (button: HTMLElement, withId?: number) => {
    const rect = button.getBoundingClientRect()
    complete
      .mutateAsync({ id: todo.id, withId })
      .then(() => popConfetti(rect.left + rect.width / 2, rect.top + rect.height / 2))
      .catch(() => {}) // the error is shown from complete.error
  }

  return (
    <li className={styles.row}>
      <div className={styles.rowMain}>
        <button
          className={styles.check}
          aria-label={`Complete ${todo.title}`}
          disabled={busy}
          onClick={(event) => completeWithConfetti(event.currentTarget)}
        />
        <button className={styles.rowText} aria-expanded={open} onClick={() => setOpen(!open)}>
          <span className={styles.rowTitle}>{todo.title}</span>
          <span className={styles.rowMeta}>
            <span>
              <span className={styles.marker} style={{ background: assignee?.color ?? 'var(--color-gold)' }} />
              {assignee?.name ?? 'Shared'}
            </span>
            {due && <span className={todo.due_date! < today ? styles.overdue : undefined}>{due}</span>}
            {todo.repeat && <span>{repeatLabel(todo.repeat)}</span>}
          </span>
        </button>
        <span className={styles.points}>{todo.points} pts</span>
      </div>

      {open && (
        <div className={styles.actions}>
          {todo.notes && <p className={styles.muted} style={{ width: '100%' }}>{todo.notes}</p>}
          {partner && (
            <button
              className={styles.button}
              disabled={busy}
              onClick={(event) => completeWithConfetti(event.currentTarget, partner.id)}
            >
              Done with {partner.name}
            </button>
          )}
          {todo.repeat && (
            <>
              <button className={styles.button} disabled={busy} onClick={() => skip.mutate(todo.id)}>
                Skip this one
              </button>
              <button
                className={styles.button}
                disabled={busy}
                onClick={() => setMoveDate(moveDate === null ? (todo.due_date ?? today) : null)}
              >
                Move…
              </button>
            </>
          )}
          <button className={styles.button} disabled={busy} onClick={onEdit}>
            Edit
          </button>
          <button
            className={`${styles.button} ${styles.danger}`}
            disabled={busy}
            onClick={() => {
              if (confirm(`Delete "${todo.title}"?`)) remove.mutate(todo.id)
            }}
          >
            Delete
          </button>
          {moveDate !== null && (
            <div className={styles.fieldRow} style={{ width: '100%' }}>
              <input
                className={styles.input}
                type="date"
                aria-label="Move to"
                value={moveDate}
                onChange={(event) => setMoveDate(event.target.value)}
              />
              <button
                className={`${styles.button} ${styles.primary}`}
                disabled={busy || !moveDate}
                onClick={() =>
                  move.mutate({ id: todo.id, date: moveDate }, { onSuccess: () => setMoveDate(null) })
                }
              >
                Move
              </button>
            </div>
          )}
        </div>
      )}
      {error && <p className={styles.error}>{error.message}</p>}
    </li>
  )
}
