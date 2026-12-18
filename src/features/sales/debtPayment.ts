export function isValidDebtPayment(outstandingDebt: number, amount: number): boolean {
  return Number.isSafeInteger(outstandingDebt) && outstandingDebt > 0 &&
    Number.isSafeInteger(amount) && amount > 0 && amount <= outstandingDebt;
}

export function calculateDebtAfterPayment(outstandingDebt: number, amount: number): number {
  return Math.max(outstandingDebt - amount, 0);
}

export function createSubmissionLock() {
  let locked = false;
  return {
    tryAcquire() {
      if (locked) return false;
      locked = true;
      return true;
    },
    release() {
      locked = false;
    },
  };
}
