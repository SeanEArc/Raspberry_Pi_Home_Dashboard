import { useState } from 'react'

import { useMe } from '../api/auth'
import { useToken } from '../api/client'
import LoginScreen from './LoginScreen'
import styles from './Phone.module.css'
import RewardsScreen from './RewardsScreen'
import TodosScreen from './TodosScreen'

const TABS = ['Todos', 'Rewards'] as const
type Tab = (typeof TABS)[number]

/** The phone app at `/`: log in once, then the Todos and Rewards tabs. */
export default function PhonePage() {
  const token = useToken()
  const me = useMe()
  const [tab, setTab] = useState<Tab>('Todos')

  if (!token) return <LoginScreen />
  if (me.data) {
    const tabs = (
      <nav className={styles.tabs}>
        {TABS.map((name) => (
          <button
            key={name}
            className={`${styles.tab} ${name === tab ? styles.tabActive : ''}`}
            aria-current={name === tab ? 'page' : undefined}
            onClick={() => setTab(name)}
          >
            {name}
          </button>
        ))}
      </nav>
    )
    return tab === 'Todos' ? <TodosScreen me={me.data} tabs={tabs} /> : <RewardsScreen me={me.data} tabs={tabs} />
  }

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
