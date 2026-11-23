export interface ApiError {
  code: string;
  message: string;
}

export interface DatabaseHealth {
  databasePath: string;
  sqliteVersion: string;
  schemaVersion: number;
  foreignKeysEnabled: boolean;
  journalMode: string;
  integrityCheck: string;
}

export type RecordStatus = "all" | "active" | "archived";

export interface Product {
  id: number;
  name: string;
  description: string | null;
  price: number;
  purchasePrice: number;
  stockQuantity: number;
  minStockThreshold: number;
  imagePath: string | null;
  isActive: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface ProductInput {
  name: string;
  description: string | null;
  price: number;
  purchasePrice: number;
  minStockThreshold: number;
}

export interface ProductCreateInput extends ProductInput {
  initialStock: number;
}

export type StockMovementType =
  | "initial_stock"
  | "manual_increase"
  | "manual_decrease"
  | "sale";

export interface StockMovement {
  id: number;
  productId: number;
  movementType: StockMovementType;
  quantityChange: number;
  unitCost: number | null;
  referenceId: number | null;
  referenceType: string | null;
  reason: string;
  notes: string | null;
  createdAt: string;
}

export type StockAlertStatus = "low_stock" | "out_of_stock";

export interface StockAlert {
  productId: number;
  name: string;
  stockQuantity: number;
  minStockThreshold: number;
  status: StockAlertStatus;
}

export interface StockReconciliation {
  productId: number;
  expectedQuantity: number;
  cachedQuantity: number;
  matches: boolean;
}

export interface ProductPhoto {
  mimeType: string;
  data: number[];
}

export interface Customer {
  id: number;
  name: string;
  phone: string | null;
  address: string | null;
  notes: string | null;
  createdAt: string;
  updatedAt: string;
  archivedAt: string | null;
}

export interface CustomerInput {
  name: string;
  phone: string | null;
  address: string | null;
  notes: string | null;
}

export type PaymentStatus = "unpaid" | "partially_paid" | "fully_paid";

export type CustomerPaymentStatus = PaymentStatus | "no_purchases";

export interface CustomerFinancialSummary {
  totalPurchases: number;
  totalPayments: number;
  totalAllocated: number;
  unallocatedAmount: number;
  netBalance: number;
  amountDue: number;
  availableCredit: number;
  remainingDebt: number;
  paymentStatus: CustomerPaymentStatus;
  purchaseCount: number;
  paymentCount: number;
}

export interface CustomerListItem {
  id: number;
  name: string;
  phone: string | null;
  address: string | null;
  archivedAt: string | null;
  totalPurchases: number;
  totalPayments: number;
  totalAllocated: number;
  unallocatedAmount: number;
  amountDue: number;
  availableCredit: number;
  paymentStatus: CustomerPaymentStatus;
}

export interface PaymentAllocationDetail {
  id: number;
  saleId: number;
  saleNumber: string;
  amount: number;
}

export interface CustomerPayment {
  id: number;
  amount: number;
  paymentMethod: string;
  paymentDate: string;
  notes: string | null;
  createdAt: string;
  allocatedAmount: number;
  unallocatedAmount: number;
  allocations: PaymentAllocationDetail[];
}

export interface OutstandingSale {
  id: number;
  saleNumber: string;
  totalAmount: number;
  paidAmount: number;
  remainingAmount: number;
  createdAt: string;
}

export interface AllocationInput {
  saleId: number;
  amount: number;
}

export interface RecordPaymentInput {
  customerId: number;
  amount: number;
  notes: string | null;
  allocations: AllocationInput[];
}

export interface ApplyCreditInput {
  customerId: number;
  allocations: AllocationInput[];
}

export interface Sale {
  id: number;
  saleNumber: string;
  customerId: number | null;
  customerName: string | null;
  customerPhone: string | null;
  totalAmount: number;
  paidAmount: number;
  remainingAmount: number;
  paymentStatus: PaymentStatus;
  notes: string | null;
  createdAt: string;
  voidedAt: string | null;
}

export interface SaleItem {
  id: number;
  saleId: number;
  productId: number | null;
  productName: string;
  quantity: number;
  unitPrice: number;
  purchaseUnitCost: number;
  subtotal: number;
}

export interface SalePayment {
  id: number;
  customerId: number | null;
  amount: number;
  paymentMethod: string;
  paymentDate: string;
  notes: string | null;
  createdAt: string;
  allocatedAmount: number;
}

export interface SaleDetail {
  sale: Sale;
  items: SaleItem[];
  payments: SalePayment[];
}

export interface SaleItemInput {
  productId: number;
  quantity: number;
}

export interface SaleInput {
  customerId: number | null;
  items: SaleItemInput[];
  initialPayment: number;
  notes: string | null;
}
