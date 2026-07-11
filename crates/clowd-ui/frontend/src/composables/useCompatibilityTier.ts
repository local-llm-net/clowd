import type { CompatibilityTier } from '@/types'

/**
 * Shared presentation helpers for a model's memory-compatibility tier.
 * Used by ModelsView and CodingView so the labels/colors stay in sync.
 */
export function useCompatibilityTier() {
  function getTierColor(tier: CompatibilityTier) {
    switch (tier) {
      case 'runs_well': return 'bg-success/20 text-success'
      case 'may_be_slow': return 'bg-warning/20 text-warning'
      case 'wont_fit': return 'bg-error/20 text-error'
    }
  }

  function getTierLabel(tier: CompatibilityTier) {
    switch (tier) {
      case 'runs_well': return 'Runs Well'
      case 'may_be_slow': return 'May Be Slow'
      case 'wont_fit': return "Won't Fit"
    }
  }

  function getTierTooltip(tier: CompatibilityTier) {
    switch (tier) {
      case 'runs_well': return 'This model fits comfortably in your available memory'
      case 'may_be_slow': return 'This model may run slowly due to limited memory'
      case 'wont_fit': return 'This model is too large for your available memory'
    }
  }

  return { getTierColor, getTierLabel, getTierTooltip }
}
