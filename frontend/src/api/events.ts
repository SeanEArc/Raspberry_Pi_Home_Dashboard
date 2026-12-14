import { useQuery } from '@tanstack/react-query'

import { api } from './client'
import type { components } from './schema'

export type CalendarEvent = components['schemas']['Event']

/** Events touching any day from `from` to `to` (`YYYY-MM-DD`, inclusive). The
 *  server refreshes calendars every 45 minutes; asking every 5 is cheap. Until
 *  its first fetch (or with no calendar set) it answers 503: the query keeps
 *  retrying every 30 s, and the panel shows no events meanwhile, so events
 *  appear soon after the Pi boots. */
export function useEvents(from: string, to: string) {
  return useQuery({
    queryKey: ['events', from, to],
    queryFn: () => api<CalendarEvent[]>('GET', `/api/events?from=${from}&to=${to}`),
    refetchInterval: 5 * 60 * 1000,
    retry: true,
    retryDelay: 30 * 1000,
  })
}
