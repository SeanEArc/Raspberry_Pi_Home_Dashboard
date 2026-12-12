import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'

import { api } from './client'
import { POINTS } from './points'
import type { components } from './schema'

export type Todo = components['schemas']['Todo']
export type TodoLists = components['schemas']['TodoLists']
export type TodoInput = components['schemas']['TodoInput']
export type CompletedTodo = components['schemas']['CompletedTodo']
export type Repeat = components['schemas']['Repeat']
export type Weekday = components['schemas']['Weekday']

const TODOS = ['todos']

/** Today, Week, Upcoming and the recent done list. Refetched every minute so
 *  the lists roll over at midnight (live sync arrives in milestone 1.8). */
export function useTodos() {
  return useQuery({
    queryKey: TODOS,
    queryFn: () => api<TodoLists>('GET', '/api/todos'),
    refetchInterval: 60 * 1000,
  })
}

/** A mutation that refreshes the todo lists and balances when it finishes, either way. */
function useTodoMutation<V>(request: (vars: V) => Promise<unknown>) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: request,
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: TODOS }),
        queryClient.invalidateQueries({ queryKey: POINTS }),
      ]),
  })
}

export const useCreateTodo = () =>
  useTodoMutation((input: TodoInput) => api<Todo>('POST', '/api/todos', input))

export const useUpdateTodo = () =>
  useTodoMutation(({ id, input }: { id: number; input: TodoInput }) =>
    api<Todo>('PUT', `/api/todos/${id}`, input),
  )

export const useDeleteTodo = () =>
  useTodoMutation((id: number) => api<void>('DELETE', `/api/todos/${id}`))

export const useCompleteTodo = () =>
  useTodoMutation(({ id, withId }: { id: number; withId?: number }) =>
    api<Todo>('POST', `/api/todos/${id}/complete`, { with_id: withId ?? null }),
  )

export const useUncheckTodo = () =>
  useTodoMutation((id: number) => api<Todo>('DELETE', `/api/todos/${id}/complete`))

export const useSkipTodo = () =>
  useTodoMutation((id: number) => api<Todo>('POST', `/api/todos/${id}/skip`))

export const useMoveTodo = () =>
  useTodoMutation(({ id, date }: { id: number; date: string }) =>
    api<Todo>('POST', `/api/todos/${id}/move`, { date }),
  )
