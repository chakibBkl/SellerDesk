export interface PurchaseLine {
  productId: number;
  quantity: number;
  unitPrice: string;
  saleUnit?: "unit" | "pack" | "cigarette" | "bundle" | "gram";
  bundleId?: number;
  priceOverride?: number;
  overrideReason?: string;
  overridePin?: string;
}

export function addPurchaseLine(lines: PurchaseLine[], productId: number, stockQuantity: number, defaultPrice: number): PurchaseLine[] {
  const existing = lines.find((line) => line.productId === productId);
  if (existing) {
    if (existing.quantity >= stockQuantity) return lines;
    return lines.map((line) => line.productId === productId ? { ...line, quantity: line.quantity + 1 } : line);
  }
  if (stockQuantity < 1) return lines;
  return [...lines, { productId, quantity: 1, unitPrice: String(defaultPrice) }];
}

export function removePurchaseLine(lines: PurchaseLine[], productId: number): PurchaseLine[] {
  return lines.filter((line) => line.productId !== productId);
}

export function changePurchaseQuantity(lines: PurchaseLine[], productId: number, change: number, stockQuantity: number): PurchaseLine[] {
  return lines.map((line) => line.productId === productId
    ? { ...line, quantity: Math.max(1, Math.min(stockQuantity, line.quantity + change)) }
    : line);
}
