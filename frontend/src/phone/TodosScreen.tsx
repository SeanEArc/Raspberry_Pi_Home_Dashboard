import { useState } from 'react'

import { type User, logout, useUsers } from '../api/auth'
import { type CompletedTodo, type Todo, useTodos, useUncheckTodo } from '../api/todos'
import styles from './Phone.module.css'
import TodoForm from './TodoForm'
import TodoRow from './TodoRow'

/** The phone's home: Today, This week, Upcoming and Done, with an Add button. */
export default function TodosScreen({ me }: { me: User }) {
  const todos = useTodos()
  const users = useUsers().data ?? []
  const [editing, setEditing] = useState<Todo | 'new' | null>(null)

  if (editing) {
    return (
      <main className={styles.page}>
        <TodoForm
          todo={editing === 'new' ? undefined : editing}
          users={users}
          onClose={() => setEditing(null)}
        />
      </main>
    )
  }

  const lists = todos.data
  const rows = (items: Todo[], empty: string) =>
    items.length === 0 ? (
      <p className={styles.empty}>{empty}</p>
    ) : (
      <ul>
        {items.map((todo) => (
          <TodoRow key={todo.id} todo={todo} me={me} users={users} onEdit={() => setEditing(todo)} />
        ))}
      </ul>
    )

  return (
    <main className={styles.page}>
      <header className={styles.header}>
        <h1 className={styles.title}>Todos</h1>
        <button className={styles.linkButton} onClick={logout}>
          {me.name} · switch
        </button>
      </header>

      {todos.isError && <p className={styles.error}>Can't load todos: {todos.error.message}</p>}
      {todos.isPending && <p className={styles.muted}>Loading…</p>}

      {lists && (
        <>
          <Section title="Today">{rows(lists.today, 'Nothing due today')}</Section>
          <Section title="This week">{rows(lists.week, 'Nothing else this week')}</Section>
          <Section title="Upcoming">{rows(lists.upcoming, 'Nothing planned')}</Section>
          <Section title="Done this week">
            {lists.done.length === 0 ? (
              <p className={styles.empty}>Nothing done yet</p>
            ) : (
              <ul>
                {lists.done.map((entry) => (
                  <DoneRow key={entry.completion_id} entry={entry} users={users} />
                ))}
              </ul>
            )}
          </Section>
        </>
      )}

      <button className={`${styles.button} ${styles.primary} ${styles.addButton}`} onClick={() => setEditing('new')}>
        + Add todo
      </button>
    </main>
  )
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className={styles.section}>
      <div className={styles.sectionHeader}>
        <h2 className={styles.label}>{title}</h2>
      </div>
      {children}
    </section>
  )
}

/** A completion: who did it, the points, and Uncheck for the latest one. */
function DoneRow({ entry, users }: { entry: CompletedTodo; users: User[] }) {
  const uncheck = useUncheckTodo()
  const name = (id: number | null | undefined) => users.find((user) => user.id === id)?.name ?? 'Someone'
  const who = entry.with_id ? `${name(entry.completed_by)} with ${name(entry.with_id)}` : name(entry.completed_by)

  return (
    <li className={styles.row}>
      <div className={styles.rowMain}>
        <button
          className={`${styles.check} ${styles.checked}`}
          aria-label={`Uncheck ${entry.title}`}
          disabled={!entry.can_uncheck || uncheck.isPending}
          onClick={() => uncheck.mutate(entry.todo_id)}
        >
          ✓
        </button>
        <div className={styles.rowText}>
          <span className={`${styles.rowTitle} ${styles.muted}`}>{entry.title}</span>
          <span className={styles.rowMeta}>
            {who} · {new Date(entry.completed_at).toLocaleDateString('en-US', { weekday: 'short' })}
          </span>
        </div>
        <span className={styles.points}>+{entry.points}</span>
      </div>
      {uncheck.isError && <p className={styles.error}>{uncheck.error.message}</p>}
    </li>
  )
}
