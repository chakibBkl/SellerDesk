export interface PricedQuantity {
  quantity: number;
  unitPrice: number;
}

export function calculatePurchaseTotal(lines: PricedQuantity[]): number {
  return lines.reduce((total, line) => total + line.quantity * line.unitPrice, 0);
}

export function calculateRemainingDebt(total: number, paid: number): number {
  return Math.max(total - paid, 0);
}

export function isValidInitialPayment(total: number, paid: number): boolean {
  return Number.isSafeInteger(total) && total > 0 &&
    Number.isSafeInteger(paid) && paid >= 0 && paid <= total;
}
