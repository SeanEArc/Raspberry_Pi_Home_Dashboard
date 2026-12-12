import { useQuery } from '@tanstack/react-query'

import { api } from './client'
import type { components } from './schema'

export type Balance = components['schemas']['Balance']

export const POINTS = ['points']

/** Everyone's point balance. Refetched every minute until live sync (milestone 1.8). */
export function usePoints() {
  return useQuery({
    queryKey: POINTS,
    queryFn: () => api<Balance[]>('GET', '/api/points'),
    refetchInterval: 60 * 1000,
  })
}

/** Each person by user id, with their name, marker color and balance. */
export type People = Map<number, Balance>

export function usePeople(): People {
  const balances = usePoints().data ?? []
  return new Map(balances.map((person) => [person.user_id, person]))
}
