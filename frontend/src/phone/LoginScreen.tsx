import { useState } from 'react'

import { type User, useLogin, useUsers } from '../api/auth'
import styles from './Phone.module.css'

/** "Who are you?", then the 4-digit PIN. Submits as soon as 4 digits are in. */
export default function LoginScreen() {
  const users = useUsers()
  const login = useLogin()
  const [user, setUser] = useState<User | null>(null)
  const [pin, setPin] = useState('')

  function typePin(value: string) {
    const digits = value.replace(/\D/g, '').slice(0, 4)
    setPin(digits)
    if (digits.length === 4 && user) {
      login.mutate({ user_id: user.id, pin: digits }, { onError: () => setPin('') })
    }
  }

  return (
    <main className={styles.page}>
      <p className={styles.label}>Mirror</p>
      <h1 className={styles.title}>{user ? `Hi, ${user.name}` : 'Who are you?'}</h1>

      {!user && (
        <div className={styles.people}>
          {users.isError && <p className={styles.error}>Can't reach the mirror: {users.error.message}</p>}
          {users.data?.length === 0 && (
            <p className={styles.error}>No users yet. Set USER1_PIN and USER2_PIN on the server.</p>
          )}
          {users.data?.map((person) => (
            <button key={person.id} className={styles.person} onClick={() => setUser(person)}>
              <span className={styles.marker} style={{ background: person.color }} />
              {person.name}
            </button>
          ))}
        </div>
      )}

      {user && (
        <form className={styles.form} onSubmit={(event) => event.preventDefault()}>
          <label className={styles.field}>
            <span className={styles.label}>PIN</span>
            <input
              className={`${styles.input} ${styles.pin}`}
              type="password"
              inputMode="numeric"
              autoComplete="off"
              autoFocus
              maxLength={4}
              value={pin}
              disabled={login.isPending}
              onChange={(event) => typePin(event.target.value)}
            />
          </label>
          {login.isError && <p className={styles.error}>{login.error.message}</p>}
          <button
            type="button"
            className={styles.linkButton}
            onClick={() => {
              setUser(null)
              setPin('')
              login.reset()
            }}
          >
            Not {user.name}?
          </button>
        </form>
      )}
    </main>
  )
}
