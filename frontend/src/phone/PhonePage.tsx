import { useMe } from '../api/auth'
import { useToken } from '../api/client'
import LoginScreen from './LoginScreen'
import styles from './Phone.module.css'
import TodosScreen from './TodosScreen'

/** The phone app at `/`: log in once, then the todo lists. */
export default function PhonePage() {
  const token = useToken()
  const me = useMe()

  if (!token) return <LoginScreen />
  if (me.data) return <TodosScreen me={me.data} />

  // A rejected token is cleared by the API client, which shows the login
  // screen again; anything else means the server can't be reached.
  return (
    <main className={styles.page}>
      <h1 className={styles.title}>Mirror</h1>
      {me.isError ? (
        <>
          <p className={styles.error}>Can't reach the mirror: {me.error.message}</p>
          <button className={styles.button} onClick={() => me.refetch()}>
            Try again
          </button>
        </>
      ) : (
        <p className={styles.muted}>Loading…</p>
      )}
    </main>
  )
}
