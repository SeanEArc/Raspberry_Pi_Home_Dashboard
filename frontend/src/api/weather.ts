import { useQuery } from '@tanstack/react-query'

import type { components } from './schema'

// Types come from the backend's OpenAPI spec. Regenerate with `npm run gen:api`.
export type Weather = components['schemas']['Weather']
export type Icon = components['schemas']['Icon']

async function fetchWeather(): Promise<Weather> {
  const response = await fetch('/api/weather')
  if (!response.ok) throw new Error(`GET /api/weather: ${response.status}`)
  return response.json()
}

/** The server refreshes weather every 15 minutes; asking it every 5 is cheap. */
export function useWeather() {
  return useQuery({
    queryKey: ['weather'],
    queryFn: fetchWeather,
    refetchInterval: 5 * 60 * 1000,
  })
}
