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
  OutstandingSale,
  PaymentAllocationDetail,
  Product,
  ProductCreateInput,
  ProductInput,
  PaymentStatus,
  ProductPhoto,
  RecordPaymentInput,
  RecordStatus,
  Sale,
  SaleDetail,
  SaleInput,
  StockAlert,
  StockMovement,
  StockReconciliation,
} from "../types/api";

export class ApiClientError extends Error {
  readonly code: string;

  constructor(error: ApiError) {
    super(error.message);
    this.name = "ApiClientError";
    this.code = error.code;
  }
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

export const listProducts = (search: string, status: RecordStatus) =>
  invokeTyped<Product[]>("list_products", { search, status });
export const getProduct = (id: number) => invokeTyped<Product>("get_product", { id });
export const createProduct = (input: ProductCreateInput) =>
  invokeTyped<Product>("create_product", { input });
export const updateProduct = (id: number, input: ProductInput) =>
  invokeTyped<Product>("update_product", { id, input });
export const archiveProduct = (id: number) =>
  invokeTyped<Product>("archive_product", { id });
export const reactivateProduct = (id: number) =>
  invokeTyped<Product>("reactivate_product", { id });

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
export const applyCustomerCredit = (input: ApplyCreditInput) =>
  invokeTyped<PaymentAllocationDetail[]>("apply_customer_credit", { input });

export type SaleStatusFilter = "all" | PaymentStatus;

export const listSales = (search: string, status: SaleStatusFilter) =>
  invokeTyped<Sale[]>("list_sales", { search, status });
export const getSale = (id: number) => invokeTyped<SaleDetail>("get_sale", { id });
export const createSale = (input: SaleInput) =>
  invokeTyped<SaleDetail>("create_sale", { input });
