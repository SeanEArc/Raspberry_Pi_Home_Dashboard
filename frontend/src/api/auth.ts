import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'

import { api, setToken, useToken } from './client'
import type { components } from './schema'

export type User = components['schemas']['User']
type LoginRequest = components['schemas']['LoginRequest']
type LoginResponse = components['schemas']['LoginResponse']

/** Both people. Changes rarely, so it is fetched once per session. */
export function useUsers() {
  return useQuery({
    queryKey: ['users'],
    queryFn: () => api<User[]>('GET', '/api/users'),
    staleTime: Infinity,
  })
}

/** The logged-in user, or `undefined` with no token. A stale token is cleared by `api`. */
export function useMe() {
  const token = useToken()
  return useQuery({
    queryKey: ['me', token],
    queryFn: () => api<User>('GET', '/api/me'),
    enabled: token !== null,
    staleTime: Infinity,
    retry: false,
  })
}

export function useLogin() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (request: LoginRequest) => api<LoginResponse>('POST', '/api/login', request),
    onSuccess: ({ token, user }) => {
      queryClient.setQueryData(['me', token], user)
      setToken(token)
    },
  })
}

/** Forgets the token on this phone, so the other person can log in. */
export function logout() {
  setToken(null)
}
