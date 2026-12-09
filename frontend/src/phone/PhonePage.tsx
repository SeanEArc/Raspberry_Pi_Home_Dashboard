import { Link } from 'react-router'

/** Placeholder until the phone app (todos, points, remote) starts in milestone 1.3. */
export default function PhonePage() {
  return (
    <main style={{ padding: 24, fontSize: 18, lineHeight: 1.5 }}>
      <h1 style={{ fontWeight: 400, color: 'var(--color-gold)' }}>Mirror</h1>
      <p>The phone app arrives with todos.</p>
      <p>
        <Link to="/mirror" style={{ color: 'var(--color-text)' }}>
          Open the mirror view
        </Link>
      </p>
    </main>
  )
}
