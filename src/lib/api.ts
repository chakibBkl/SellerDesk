import { invoke } from "@tauri-apps/api/core";

import type {
  ApiError,
  ApplyCreditInput,
  Customer,
  CustomerFinancialSummary,
  CustomerInput,
  CustomerListItem,
  CustomerPayment,
  DatabaseHealth,
  ManagementSecurityStatus,
  OutstandingSale,
  PaymentAllocationDetail,
  Product,
  PosProduct,
  PosCustomer,
  ProductCreateInput,
  ProductInput,
  ProductClassificationInput,
  TobaccoBundle,
  TobaccoBundleInput,
  FlexySummary,
  FlexyRecharge,
  FlexyReplenishment,
  FlexySettings,
  PaymentStatus,
  ProductPhoto,
  RecordPaymentInput,
  RecordStatus,
  Sale,
  SaleDetail,
  SaleInput,
  SpecialSaleInput,
  StockAlert,
  StockMovement,
  StockReconciliation,
  DashboardData,
  DashboardOverview,
  TrendPoint,
  ProductSalesRow,
  SalesReport,
  ProfitReport,
  InventoryReport,
  CustomerFinancialReport,
  PaymentsReport,
  Supplier,
  SupplierInput,
  SupplierListItem,
  SupplierFinancialSummary,
  SupplierPayment,
  SupplierPaymentInput,
  SupplierPaymentAllocationDetail,
  OutstandingPurchase,
  ApplySupplierCreditInput,
  Purchase,
  PurchaseDetail,
  PurchaseInput,
  PurchaseCancellationInput,
  SpecialPurchaseInput,
} from "../types/api";

export type {
  CustomerFinancialReport,
  DashboardData,
  DashboardOverview,
  InventoryReport,
  PaymentsReport,
  ProductSalesRow,
  ProfitReport,
  SalesReport,
  TrendPoint,
} from "../types/api";

export class ApiClientError extends Error {
  readonly code: string;

  constructor(error: ApiError) {
    super(error.message);
    this.name = "ApiClientError";
    this.code = error.code;
  }
}

export function apiErrorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

async function invokeTyped<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error: unknown) {
    if (
      typeof error === "object" &&
      error !== null &&
      "code" in error &&
      "message" in error
    ) {
      throw new ApiClientError({
        code: String(error.code),
        message: String(error.message),
      });
    }

    throw new ApiClientError({
      code: "INVOKE_FAILED",
      message: error instanceof Error ? error.message : String(error),
    });
  }
}

export const getDatabaseHealth = () => invokeTyped<DatabaseHealth>("get_database_health");
export const getManagementSecurityStatus = () => invokeTyped<ManagementSecurityStatus>("get_management_security_status");
export const configureManagementPin = (pin: string) => invokeTyped<void>("configure_management_pin", { pin });
export const unlockManagement = (pin: string) => invokeTyped<void>("unlock_management", { pin });
export const lockManagementArea = () => invokeTyped<void>("lock_management_area");
export const touchManagementSession = () => invokeTyped<void>("touch_management_session");
export const changeManagementPin = (currentPin: string, newPin: string) =>
  invokeTyped<void>("change_management_pin", { currentPin, newPin });

export const listProducts = (search: string, status: RecordStatus) =>
  invokeTyped<Product[]>("list_products", { search, status });
export const listPosProducts = () => invokeTyped<PosProduct[]>("list_pos_products");
export const listPosCustomers = () => invokeTyped<PosCustomer[]>("list_pos_customers");
export const getProduct = (id: number) => invokeTyped<Product>("get_product", { id });
export const createProduct = (input: ProductCreateInput) =>
  invokeTyped<Product>("create_product", { input });
export const updateProduct = (id: number, input: ProductInput) =>
  invokeTyped<Product>("update_product", { id, input });
export const archiveProduct = (id: number) =>
  invokeTyped<Product>("archive_product", { id });
export const reactivateProduct = (id: number) =>
  invokeTyped<Product>("reactivate_product", { id });
export const setProductClassification = (id: number, input: ProductClassificationInput) =>
  invokeTyped<Product>("set_product_classification", { id, input });
export const listTobaccoBundles = (productId: number) =>
  invokeTyped<TobaccoBundle[]>("list_tobacco_bundles", { productId });
export const saveTobaccoBundle = (productId: number, input: TobaccoBundleInput) =>
  invokeTyped<TobaccoBundle[]>("save_tobacco_bundle", { productId, input });
export const setTobaccoBundleActive = (bundleId: number, active: boolean) =>
  invokeTyped<void>("set_tobacco_bundle_active", { bundleId, active });
export const getFlexySummary = () => invokeTyped<FlexySummary>("get_flexy_summary");
export const createFlexyManualTransaction = (input: { amountDzd: number; profitDzd: number }) =>
  invokeTyped<import("../types/api").FlexyManualTransaction>("create_flexy_manual_transaction", { input });
export const listFlexyManualTransactions = (start: string, end: string) =>
  invokeTyped<import("../types/api").FlexyManualTransaction[]>("list_flexy_manual_transactions", { start, end });
export const getFlexySettings = () => invokeTyped<FlexySettings>("get_flexy_settings");
export const configureFlexyWallet = (openingBalanceDzd: number) => invokeTyped<void>("configure_flexy_wallet", { input:{openingBalanceDzd} });
export const updateFlexySettings = (input:{defaultMarginMode:"fixed"|"percentage";fixedMarginDzd:number;percentageMarginBasisPoints:number}) => invokeTyped<void>("update_flexy_settings", { input });
export const addFlexyReplenishment = (input:{amountDzd:number;paymentDate:string|null;notes:string|null}) => invokeTyped<FlexyReplenishment>("add_flexy_replenishment", { input });
export const createFlexyRecharge = (input:{customerId:number|null;faceValueDzd:number;marginMode?:"fixed"|"percentage";marginConfiguredValue?:number;notes:string|null}) => invokeTyped<FlexyRecharge>("create_flexy_recharge", { input });
export const cancelFlexyRecharge = (id:number,input:{reason:string;cashRefundedDzd:number}) => invokeTyped<FlexyRecharge>("cancel_flexy_recharge",{id,input});
export const listFlexyRecharges = () => invokeTyped<FlexyRecharge[]>("list_flexy_recharges");
export const listFlexyReplenishments = () => invokeTyped<FlexyReplenishment[]>("list_flexy_replenishments");

export const increaseStock = (productId: number, quantity: number, reason: string) =>
  invokeTyped<StockMovement>("increase_stock", { productId, quantity, reason });
export const decreaseStock = (productId: number, quantity: number, reason: string) =>
  invokeTyped<StockMovement>("decrease_stock", { productId, quantity, reason });
export const listStockMovements = (productId: number) =>
  invokeTyped<StockMovement[]>("list_stock_movements", { productId });
export const listStockAlerts = () => invokeTyped<StockAlert[]>("list_stock_alerts");
export const reconcileStock = (productId: number) =>
  invokeTyped<StockReconciliation>("reconcile_stock", { productId });

export const saveProductPhoto = (productId: number, file: File) =>
  file.arrayBuffer().then((buffer) =>
    invokeTyped<Product>("save_product_photo", {
      productId,
      fileName: file.name,
      data: Array.from(new Uint8Array(buffer)),
    }),
  );
export const removeProductPhoto = (productId: number) =>
  invokeTyped<Product>("remove_product_photo", { productId });
export const getProductPhoto = (productId: number) =>
  invokeTyped<ProductPhoto | null>("get_product_photo", { productId });
export const getPosProductPhoto = (productId: number) =>
  invokeTyped<ProductPhoto | null>("get_pos_product_photo", { productId });

export const listCustomers = (search: string, status: RecordStatus) =>
  invokeTyped<Customer[]>("list_customers", { search, status });
export const listCustomersWithSummary = (search: string, status: RecordStatus) =>
  invokeTyped<CustomerListItem[]>("list_customers_with_summary", { search, status });
export const getCustomer = (id: number) => invokeTyped<Customer>("get_customer", { id });
export const createCustomer = (input: CustomerInput) =>
  invokeTyped<Customer>("create_customer", { input });
export const updateCustomer = (id: number, input: CustomerInput) =>
  invokeTyped<Customer>("update_customer", { id, input });
export const archiveCustomer = (id: number) =>
  invokeTyped<Customer>("archive_customer", { id });
export const reactivateCustomer = (id: number) =>
  invokeTyped<Customer>("reactivate_customer", { id });

export const getCustomerFinancialSummary = (id: number) =>
  invokeTyped<CustomerFinancialSummary>("get_customer_financial_summary", { id });
export const listCustomerPayments = (customerId: number) =>
  invokeTyped<CustomerPayment[]>("list_customer_payments", { customerId });
export const listCustomerOutstandingSales = (customerId: number) =>
  invokeTyped<OutstandingSale[]>("list_customer_outstanding_sales", { customerId });
export const getPaymentDetail = (paymentId: number) =>
  invokeTyped<CustomerPayment>("get_payment_detail", { paymentId });
export const recordCustomerPayment = (input: RecordPaymentInput) =>
  invokeTyped<CustomerPayment>("record_customer_payment", { input });
export const recordCustomerDebtPayment = (input: RecordPaymentInput) =>
  invokeTyped<CustomerPayment>("record_customer_debt_payment", { input });
export const applyCustomerCredit = (input: ApplyCreditInput) =>
  invokeTyped<PaymentAllocationDetail[]>("apply_customer_credit", { input });

export const listSuppliers = (search: string, status: RecordStatus) =>
  invokeTyped<Supplier[]>("list_suppliers", { search, status });
export const listSuppliersWithSummary = (search: string, status: RecordStatus) =>
  invokeTyped<SupplierListItem[]>("list_suppliers_with_summary", { search, status });
export const getSupplier = (id: number) => invokeTyped<Supplier>("get_supplier", { id });
export const getSupplierFinancialSummary = (id: number) =>
  invokeTyped<SupplierFinancialSummary>("get_supplier_financial_summary", { id });
export const createSupplier = (input: SupplierInput) => invokeTyped<Supplier>("create_supplier", { input });
export const updateSupplier = (id: number, input: SupplierInput) => invokeTyped<Supplier>("update_supplier", { id, input });
export const archiveSupplier = (id: number) => invokeTyped<Supplier>("archive_supplier", { id });
export const reactivateSupplier = (id: number) => invokeTyped<Supplier>("reactivate_supplier", { id });
export const listSupplierPayments = (supplierId: number) => invokeTyped<SupplierPayment[]>("list_supplier_payments", { supplierId });
export const listSupplierOutstandingPurchases = (supplierId: number) =>
  invokeTyped<OutstandingPurchase[]>("list_supplier_outstanding_purchases", { supplierId });
export const recordSupplierPayment = (input: SupplierPaymentInput) => invokeTyped<SupplierPayment>("record_supplier_payment", { input });
export const applySupplierCredit = (input: ApplySupplierCreditInput) =>
  invokeTyped<SupplierPaymentAllocationDetail[]>("apply_supplier_credit", { input });
export const listPurchases = (search: string, status: string, supplierId: number | null = null) =>
  invokeTyped<Purchase[]>("list_purchases", { search, status, supplierId });
export const getPurchase = (id: number) => invokeTyped<PurchaseDetail>("get_purchase", { id });
export const createPurchase = (input: PurchaseInput) => invokeTyped<PurchaseDetail>("create_purchase", { input });
export const createSpecialPurchase = (input: SpecialPurchaseInput) => invokeTyped<PurchaseDetail>("create_special_purchase", { input });
export const cancelPurchase = (id: number, input: PurchaseCancellationInput) =>
  invokeTyped<PurchaseDetail>("cancel_purchase", { id, input });

export type SaleStatusFilter = "all" | PaymentStatus;

export const listSales = (search: string, status: SaleStatusFilter) =>
  invokeTyped<Sale[]>("list_sales", { search, status });
export const getSale = (id: number) => invokeTyped<SaleDetail>("get_sale", { id });
export const createSale = (input: SaleInput) =>
  invokeTyped<SaleDetail>("create_sale", { input });
export const createSpecialSale = (input: SpecialSaleInput) =>
  invokeTyped<SaleDetail>("create_special_sale", { input });
export const cancelSale = (id: number, reason: string, cashRefundedAmount: number) =>
  invokeTyped<SaleDetail>("cancel_sale", { id, input: { reason, cashRefundedAmount } });
export const createApplicationBackup = (destination: string) =>
  invokeTyped<string>("create_application_backup", { destination });
export const restoreApplicationBackup = (source: string) =>
  invokeTyped<string>("restore_application_backup", { source });
export const resetApplication = (backupDestination: string, confirmation: string) =>
  invokeTyped<string>("reset_application", { backupDestination, confirmation });

export const getDashboardOverview = () => invokeTyped<DashboardOverview>("get_dashboard_overview");
export const getDashboardData = () => invokeTyped<DashboardData>("get_dashboard_data");
export const getDashboardTrends = (start: string, end: string) =>
  invokeTyped<TrendPoint[]>("get_dashboard_trends", { start, end });
export const getDashboardTrendsMonthly = () =>
  invokeTyped<TrendPoint[]>("get_dashboard_trends_monthly");
export const getTopSellingProducts = (start: string, end: string, limit = 10, ranking: "quantity" | "revenue" | "gross_profit" = "quantity") =>
  invokeTyped<ProductSalesRow[]>("get_top_selling_products", { start, end, limit, ranking });
export const getInventoryAlerts = () => invokeTyped<StockAlert[]>("get_inventory_alerts");
export const getSalesReport = (start: string, end: string) =>
  invokeTyped<SalesReport>("get_sales_report", { start, end });
export const getProfitReport = (start: string, end: string) =>
  invokeTyped<ProfitReport>("get_profit_report", { start, end });
export const getInventoryReport = (start: string, end: string) =>
  invokeTyped<InventoryReport>("get_inventory_report", { start, end });
export const getCustomerFinancialReport = () =>
  invokeTyped<CustomerFinancialReport>("get_customer_financial_report");
export const getPaymentsReport = (start: string, end: string) =>
  invokeTyped<PaymentsReport>("get_payments_report", { start, end });
