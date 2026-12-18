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

export interface ManagementSecurityStatus {
  pinConfigured: boolean;
  lockSecondsRemaining: number;
  idleTimeoutSeconds: number;
}
export interface FlexySummary {
  walletConfigured:boolean; openingBalanceDzd:number; currentBalanceDzd:number; replenishedDzd:number;
  rechargeFaceValueDzd:number; cashCollectedDzd:number; totalMarginDzd:number; cashRefundedDzd:number;
}
export interface FlexySettings { defaultMarginMode:"fixed"|"percentage"; fixedMarginDzd:number; percentageMarginBasisPoints:number }
export interface FlexyManualTransaction { id:number; amountDzd:number; profitDzd:number; totalCollectedDzd:number; createdAt:string }
export interface FlexyReplenishment { id:number; amountDzd:number; paymentDate:string; notes:string|null; createdAt:string }
export interface FlexyRecharge {
  id:number; customerId:number|null; customerName:string|null; faceValueDzd:number; marginMode:"fixed"|"percentage";
  marginConfiguredValue:number; marginDzd:number; cashCollectedDzd:number; createdAt:string; notes:string|null;
  cancelledAt:string|null; cancellationReason:string|null; cashRefundedDzd:number|null;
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
  productType: "standard" | "tobacco" | "nuts";
  origin: "local" | "imported" | null;
  stockUnit: "unit" | "cigarette" | "gram";
  packsPerCarton: number | null;
  cigarettesPerPack: number | null;
  tobaccoPackPrice: number | null;
  tobaccoCigarettePrice: number | null;
  nutsPurchasePricePerKg: number | null;
  nutsSellingPricePerKg: number | null;
  inventoryCostMilliDzd: number;
}

export interface PosProduct {
  id: number;
  name: string;
  price: number;
  stockQuantity: number;
  imagePath: string | null;
  productType: "standard" | "tobacco" | "nuts";
  origin: "local" | "imported" | null;
  tobaccoPackPrice: number | null;
  tobaccoCigarettePrice: number | null;
  cigarettesPerPack: number | null;
  nutsSellingPricePerKg: number | null;
  tobaccoBundles: TobaccoBundle[];
}

export interface PosCustomer { id: number; name: string; amountDue: number; availableCredit: number }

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

export interface ProductClassificationInput {
  productType: "standard" | "tobacco" | "nuts";
  origin: "local" | "imported" | null;
  packsPerCarton: number | null;
  cigarettesPerPack: number | null;
  packPrice: number | null;
  cigarettePrice: number | null;
  nutsPurchasePricePerKg: number | null;
  nutsSellingPricePerKg: number | null;
}
export interface TobaccoBundle { id: number; productId: number; cigaretteQuantity: number; sellingPrice: number; isActive: boolean }
export interface TobaccoBundleInput { cigaretteQuantity: number; sellingPrice: number }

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

export type PaymentStatus = "unpaid" | "partially_paid" | "fully_paid" | "cancelled";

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

export type SupplierPaymentStatus = "no_purchases" | "unpaid" | "partially_paid" | "fully_paid";
export type PurchaseStatus = "unpaid" | "partially_paid" | "fully_paid" | "cancelled";

export interface Supplier {
  id: number; name: string; phone: string | null; address: string | null; notes: string | null;
  createdAt: string; updatedAt: string; archivedAt: string | null;
}
export interface SupplierInput { name: string; phone: string | null; address: string | null; notes: string | null }
export interface SupplierListItem {
  id: number; name: string; phone: string | null; archivedAt: string | null;
  totalPurchases: number; totalPayments: number; amountDue: number; availableCredit: number;
  remainingPurchaseBalance: number; purchaseCount: number; paymentCount: number; paymentStatus: SupplierPaymentStatus;
}
export interface SupplierFinancialSummary {
  totalPurchases: number; totalPayments: number; totalAllocated: number; unallocatedAmount: number;
  netBalance: number; amountDue: number; availableCredit: number; remainingPurchaseBalance: number;
  paymentStatus: SupplierPaymentStatus; purchaseCount: number; paymentCount: number;
}
export interface SupplierPaymentAllocationDetail { id: number; purchaseId: number; purchaseNumber: string; amount: number; reversedAmount: number }
export interface SupplierPayment {
  id: number; amount: number; paymentMethod: string; paymentDate: string; notes: string | null;
  createdAt: string; allocatedAmount: number; unallocatedAmount: number; allocations: SupplierPaymentAllocationDetail[];
}
export interface OutstandingPurchase {
  id: number; purchaseNumber: string; totalAmount: number; paidAmount: number; remainingAmount: number; createdAt: string;
}
export interface SupplierPaymentAllocationInput { purchaseId: number; amount: number }
export interface SupplierPaymentInput {
  supplierId: number; amount: number; paymentMethod: string; notes: string | null;
  allocations: SupplierPaymentAllocationInput[];
}
export interface ApplySupplierCreditInput { supplierId: number; allocations: SupplierPaymentAllocationInput[] }
export interface Purchase {
  id: number; purchaseNumber: string; supplierId: number; supplierName: string; totalAmount: number;
  paidAmount: number; remainingAmount: number; paymentStatus: PurchaseStatus; notes: string | null; createdAt: string;
}
export interface PurchaseItem {
  id: number; purchaseId: number; productId: number; productName: string; quantity: number;
  unitPurchasePrice: number; subtotal: number;
}
export interface PurchaseCancellation { id: number; reason: string; cancelledAt: string; paidAmount: number; cancelledDebt: number }
export interface PurchaseDetail {
  purchase: Purchase; items: PurchaseItem[]; payments: SupplierPayment[]; cancellation: PurchaseCancellation | null;
}
export interface PurchaseItemInput { productId: number; quantity: number; unitPurchasePrice: number }
export interface PurchaseInput {
  supplierId: number; items: PurchaseItemInput[]; initialPayment: number; paymentMethod: string; notes: string | null;
}
export interface SpecialPurchaseItemInput { productId:number; quantity:string; purchaseUnit?:"unit"|"carton"|"gram"|"kg"; unitPurchasePrice:number }
export interface SpecialPurchaseInput { supplierId:number; items:SpecialPurchaseItemInput[]; initialPayment:number; paymentMethod:string; notes:string|null }
export interface PurchaseCancellationInput { reason: string }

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
  cancellation: SaleCancellation | null;
}

export interface SaleCancellation {
  id: number;
  reason: string;
  cancelledAt: string;
  refundedAmount: number;
  cancelledDebt: number;
}

export interface SaleItemInput {
  productId: number;
  quantity: number;
  unitPrice?: number;
}

export interface SaleInput {
  customerId: number | null;
  items: SaleItemInput[];
  initialPayment: number;
  notes: string | null;
}
export interface SpecialSaleItemInput {
  productId:number; quantity:number; saleUnit?:"unit"|"pack"|"cigarette"|"bundle"|"gram";
  bundleId?:number; priceOverride?:number; overrideReason?:string; overridePin?:string;
}
export interface SpecialSaleInput { customerId:number|null; items:SpecialSaleItemInput[]; initialPayment:number; notes:string|null }

export interface ProductSalesRow {
  productId: number | null;
  productName: string;
  quantitySold: number;
  revenue: number;
  grossProfit: number;
}

export interface TrendPoint {
  period: string;
  revenue: number;
  grossProfit: number;
}

export interface DashboardOverview {
  todayRevenue: number;
  todayGrossProfit: number;
  todaySalesCount: number;
  outstandingDebt: number;
  availableCredit: number;
  activeProductCount: number;
  lowStockCount: number;
  outOfStockCount: number;
}

export interface RecentSale {
  id: number;
  saleNumber: string;
  customerName: string | null;
  totalAmount: number;
  paymentStatus: PaymentStatus;
  createdAt: string;
}

export interface ReportPayment {
  id: number;
  customerId: number | null;
  customerName: string | null;
  amount: number;
  allocatedAmount: number;
  unallocatedAmount: number;
  paymentDate: string;
  allocationSummary: string | null;
}

export interface DashboardData {
  overview: DashboardOverview;
  recentSales: RecentSale[];
  recentPayments: ReportPayment[];
}

export interface SalesDayRow {
  date: string;
  salesCount: number;
  quantity: number;
  revenue: number;
}

export interface SalesReport {
  salesCount: number;
  totalRevenue: number;
  totalQuantity: number;
  averageSaleValue: number;
  byDay: SalesDayRow[];
  byProduct: ProductSalesRow[];
  sales: Sale[];
}

export interface ProfitReport {
  totalRevenue: number;
  totalCost: number;
  totalGrossProfit: number;
  marginBps: number;
  byDay: { date: string; revenue: number; grossProfit: number }[];
  byProduct: ProductSalesRow[];
  localGrossProfit:number; importedGrossProfit:number; tobaccoGrossProfit:number; nutsGrossProfit:number;
  flexyGrossProfit:number; totalBusinessGrossProfit:number; purchasesTotal:number; cashReceived:number; cashPaid:number;
  netRecordedCashFlow:number; customerReceivables:number; supplierPayables:number; inventoryValue:number; flexyPrepaidBalance:number;
}

export interface InventoryProductRow {
  productId: number;
  name: string;
  stockQuantity: number;
  purchasePrice: number;
  inventoryValue: number;
  minStockThreshold: number;
}

export interface InventoryReport {
  activeProductCount: number;
  totalStockQuantity: number;
  totalStockValue: number;
  products: InventoryProductRow[];
  stockIncreases: number;
  stockDecreases: number;
  lowStock: StockAlert[];
  outOfStock: StockAlert[];
  movements: StockMovement[];
}

export interface CustomerBalanceRow {
  id: number;
  name: string;
  phone: string | null;
  remainingDebt: number;
  totalPurchases: number;
  availableCredit: number;
  paymentStatus: string;
}

export interface CustomerFinancialReport {
  totalOutstandingDebt: number;
  totalAvailableCredit: number;
  customersWithDebt: CustomerBalanceRow[];
  customersWithCredit: CustomerBalanceRow[];
  customers: CustomerBalanceRow[];
  paymentActivity: ReportPayment[];
}

export interface PaymentsReport {
  totalReceived: number;
  paymentCount: number;
  totalAllocated: number;
  totalUnallocated: number;
  payments: ReportPayment[];
}
