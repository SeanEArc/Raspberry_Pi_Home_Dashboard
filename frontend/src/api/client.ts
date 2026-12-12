import { useSyncExternalStore } from 'react'

// The phone's login token, kept in localStorage so it survives reloads.
// Components read it with `useToken()`; any 401 from the server clears it,
// which sends the phone back to the login screen.

const TOKEN_KEY = 'mirror.token'
const listeners = new Set<() => void>()

export function getToken(): string | null {
  return localStorage.getItem(TOKEN_KEY)
}

export function setToken(token: string | null) {
  if (token) localStorage.setItem(TOKEN_KEY, token)
  else localStorage.removeItem(TOKEN_KEY)
  listeners.forEach((notify) => notify())
}

function subscribe(notify: () => void) {
  listeners.add(notify)
  return () => listeners.delete(notify)
}

export function useToken(): string | null {
  return useSyncExternalStore(subscribe, getToken)
}

/** An error the server explained: its `{"error": "..."}` message and status. */
export class ApiError extends Error {
  status: number
  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}

/**
 * Calls the JSON API with the saved token. Throws `ApiError` with the server's
 * message on failure. Returns `undefined` for an empty response (204).
 */
export async function api<T>(method: string, path: string, body?: unknown): Promise<T> {
  const headers: Record<string, string> = {}
  const token = getToken()
  if (token) headers.Authorization = `Bearer ${token}`
  if (body !== undefined) headers['Content-Type'] = 'application/json'

  const response = await fetch(path, {
    method,
    headers,
    body: body === undefined ? undefined : JSON.stringify(body),
  })
  if (response.status === 401 && token) setToken(null)
  if (!response.ok) throw new ApiError(response.status, await errorMessage(response))
  if (response.status === 204) return undefined as T
  return response.json()
}

// Most errors are `{"error": "..."}`. A body the server couldn't read (such as
// an impossible date) comes back as plain text instead.
async function errorMessage(response: Response): Promise<string> {
  const text = await response.text()
  try {
    const parsed = JSON.parse(text)
    if (typeof parsed?.error === 'string') return parsed.error
  } catch {
    // Not JSON: fall through to the plain text.
  }
  return text.trim() || `request failed (${response.status})`
}
