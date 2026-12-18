export interface CancellationAmounts {
  refund: number;
  cancelledDebt: number;
}

export function calculateCancellationAmounts(total: number, paid: number): CancellationAmounts {
  if (!Number.isSafeInteger(total) || total < 0 || !Number.isSafeInteger(paid) || paid < 0) {
    throw new RangeError("Sale amounts must be non-negative whole DZD values.");
  }
  return { refund: paid, cancelledDebt: Math.max(total - paid, 0) };
}
