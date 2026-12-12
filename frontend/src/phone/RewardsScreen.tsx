import { type ReactNode, useState } from 'react'

import { type User, logout, useUsers } from '../api/auth'
import { usePoints } from '../api/points'
import {
  type Reward,
  type Voucher,
  useMarkVoucherUsed,
  useRedeemReward,
  useRewards,
  useUndoVoucher,
  useVouchers,
} from '../api/rewards'
import styles from './Phone.module.css'
import RewardForm from './RewardForm'

/** Rewards to redeem with your points, and the vouchers you've both redeemed. */
export default function RewardsScreen({ me, tabs }: { me: User; tabs: ReactNode }) {
  const rewards = useRewards()
  const vouchers = useVouchers()
  const users = useUsers().data ?? []
  const balance = usePoints().data?.find((person) => person.user_id === me.id)?.balance
  const [editing, setEditing] = useState<Reward | 'new' | null>(null)

  if (editing) {
    return (
      <main className={styles.page}>
        <RewardForm reward={editing === 'new' ? undefined : editing} onClose={() => setEditing(null)} />
      </main>
    )
  }

  const on = rewards.data?.filter((reward) => reward.active) ?? []
  const off = rewards.data?.filter((reward) => !reward.active) ?? []
  const unused = vouchers.data?.filter((voucher) => !voucher.used_at) ?? []
  const used = vouchers.data?.filter((voucher) => voucher.used_at) ?? []
  const name = (id: number | null | undefined) => users.find((user) => user.id === id)?.name ?? 'Someone'

  return (
    <main className={styles.page}>
      <header className={styles.header}>
        {tabs}
        <button className={styles.linkButton} onClick={logout}>
          {me.name} · switch
        </button>
      </header>

      <p className={styles.balance}>
        You have <strong>{balance?.toLocaleString('en-US') ?? '…'}</strong> points
      </p>

      {rewards.isError && <p className={styles.error}>Can't load rewards: {rewards.error.message}</p>}
      {vouchers.isError && <p className={styles.error}>Can't load vouchers: {vouchers.error.message}</p>}

      <Section title="Rewards">
        {on.length === 0 ? (
          <p className={styles.empty}>No rewards yet. Add one below.</p>
        ) : (
          <ul>
            {on.map((reward) => (
              <RewardRow key={reward.id} reward={reward} balance={balance} onEdit={() => setEditing(reward)} />
            ))}
          </ul>
        )}
      </Section>

      <Section title="Vouchers to use">
        {unused.length === 0 ? (
          <p className={styles.empty}>No vouchers waiting</p>
        ) : (
          <ul>
            {unused.map((voucher) => (
              <VoucherRow key={voucher.id} voucher={voucher} name={name} />
            ))}
          </ul>
        )}
      </Section>

      {used.length > 0 && (
        <Section title="Used in the last 30 days">
          <ul>
            {used.map((voucher) => (
              <VoucherRow key={voucher.id} voucher={voucher} name={name} />
            ))}
          </ul>
        </Section>
      )}

      {off.length > 0 && (
        <Section title="Turned off">
          <ul>
            {off.map((reward) => (
              <RewardRow key={reward.id} reward={reward} balance={balance} onEdit={() => setEditing(reward)} />
            ))}
          </ul>
        </Section>
      )}

      <button className={`${styles.button} ${styles.primary} ${styles.addButton}`} onClick={() => setEditing('new')}>
        + Add reward
      </button>
    </main>
  )
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className={styles.section}>
      <div className={styles.sectionHeader}>
        <h2 className={styles.label}>{title}</h2>
      </div>
      {children}
    </section>
  )
}

/** A reward: tap the text to edit; Redeem asks first, since it spends points. */
function RewardRow({ reward, balance, onEdit }: { reward: Reward; balance?: number; onEdit: () => void }) {
  const redeem = useRedeemReward()
  const short = reward.cost - (balance ?? 0)
  const note = !reward.active ? 'Turned off' : short > 0 ? `${short.toLocaleString('en-US')} more points needed` : 'You can redeem this'

  function confirmRedeem() {
    if (window.confirm(`Spend ${reward.cost.toLocaleString('en-US')} points on "${reward.title}"?`)) {
      redeem.mutate(reward.id)
    }
  }

  return (
    <li className={styles.row}>
      <div className={styles.rowMain}>
        <button className={styles.rowText} onClick={onEdit}>
          <span className={styles.rowTitle}>{reward.title}</span>
          <span className={styles.rowMeta}>{note}</span>
        </button>
        <span className={styles.points}>{reward.cost.toLocaleString('en-US')} pts</span>
        {reward.active && (
          <button
            className={`${styles.button} ${styles.primary}`}
            disabled={short > 0 || redeem.isPending}
            onClick={confirmRedeem}
          >
            Redeem
          </button>
        )}
      </div>
      {redeem.isError && <p className={styles.error}>{redeem.error.message}</p>}
    </li>
  )
}

/** A voucher: who redeemed it and when; Use it, or Undo to give the points back. */
function VoucherRow({ voucher, name }: { voucher: Voucher; name: (id: number | null | undefined) => string }) {
  const markUsed = useMarkVoucherUsed()
  const undo = useUndoVoucher()
  const busy = markUsed.isPending || undo.isPending
  const error = markUsed.error ?? undo.error

  function confirmUndo() {
    const points = voucher.cost.toLocaleString('en-US')
    if (window.confirm(`Undo "${voucher.title}" and give ${points} points back to ${name(voucher.user_id)}?`)) {
      undo.mutate(voucher.id)
    }
  }

  return (
    <li className={styles.row}>
      <div className={styles.rowMain}>
        <div className={styles.rowText}>
          <span className={styles.rowTitle}>{voucher.title}</span>
          <span className={styles.rowMeta}>
            <span>
              {name(voucher.user_id)} · {shortDay(voucher.redeemed_at)}
            </span>
            {voucher.used_at && (
              <span>
                used {shortDay(voucher.used_at)} by {name(voucher.used_by)}
              </span>
            )}
          </span>
        </div>
        {!voucher.used_at && (
          <>
            <button className={styles.button} disabled={busy} onClick={confirmUndo}>
              Undo
            </button>
            <button
              className={`${styles.button} ${styles.primary}`}
              disabled={busy}
              onClick={() => markUsed.mutate(voucher.id)}
            >
              Use it
            </button>
          </>
        )}
      </div>
      {error && <p className={styles.error}>{error.message}</p>}
    </li>
  )
}

/** "Dec 12" from a stored UTC timestamp, in local time. */
function shortDay(stamp: string): string {
  return new Date(stamp).toLocaleDateString('en-US', { month: 'short', day: 'numeric' })
}
