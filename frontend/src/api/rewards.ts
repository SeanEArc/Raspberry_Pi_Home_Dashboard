import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'

import { api } from './client'
import { POINTS } from './points'
import type { components } from './schema'

export type Reward = components['schemas']['Reward']
export type RewardInput = components['schemas']['RewardInput']
export type Voucher = components['schemas']['Voucher']

const REWARDS = ['rewards']
const VOUCHERS = ['vouchers']

/** Every reward, active ones first. Refetched every minute until live sync (1.8). */
export function useRewards() {
  return useQuery({
    queryKey: REWARDS,
    queryFn: () => api<Reward[]>('GET', '/api/rewards'),
    refetchInterval: 60 * 1000,
  })
}

/** Unused vouchers, plus ones used in the last 30 days. */
export function useVouchers() {
  return useQuery({
    queryKey: VOUCHERS,
    queryFn: () => api<Voucher[]>('GET', '/api/redemptions'),
    refetchInterval: 60 * 1000,
  })
}

/** A mutation that refreshes rewards, vouchers and balances when it finishes, either way. */
function useRewardMutation<V>(request: (vars: V) => Promise<unknown>) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: request,
    onSettled: () =>
      Promise.all([REWARDS, VOUCHERS, POINTS].map((queryKey) => queryClient.invalidateQueries({ queryKey }))),
  })
}

export const useCreateReward = () =>
  useRewardMutation((input: RewardInput) => api<Reward>('POST', '/api/rewards', input))

export const useUpdateReward = () =>
  useRewardMutation(({ id, input }: { id: number; input: RewardInput }) =>
    api<Reward>('PUT', `/api/rewards/${id}`, input),
  )

export const useRedeemReward = () =>
  useRewardMutation((id: number) => api<Voucher>('POST', `/api/rewards/${id}/redeem`))

export const useMarkVoucherUsed = () =>
  useRewardMutation((id: number) => api<Voucher>('POST', `/api/redemptions/${id}/use`))

export const useUndoVoucher = () =>
  useRewardMutation((id: number) => api<void>('DELETE', `/api/redemptions/${id}`))
