import { invoke } from "@tauri-apps/api/core";

import type {
  ApiError,
  Customer,
  CustomerInput,
  DatabaseHealth,
  Product,
  ProductInput,
  RecordStatus,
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
export const createProduct = (input: ProductInput) =>
  invokeTyped<Product>("create_product", { input });
export const updateProduct = (id: number, input: ProductInput) =>
  invokeTyped<Product>("update_product", { id, input });
export const archiveProduct = (id: number) =>
  invokeTyped<Product>("archive_product", { id });
export const reactivateProduct = (id: number) =>
  invokeTyped<Product>("reactivate_product", { id });

export const listCustomers = (search: string, status: RecordStatus) =>
  invokeTyped<Customer[]>("list_customers", { search, status });
export const getCustomer = (id: number) => invokeTyped<Customer>("get_customer", { id });
export const createCustomer = (input: CustomerInput) =>
  invokeTyped<Customer>("create_customer", { input });
export const updateCustomer = (id: number, input: CustomerInput) =>
  invokeTyped<Customer>("update_customer", { id, input });
export const archiveCustomer = (id: number) =>
  invokeTyped<Customer>("archive_customer", { id });
export const reactivateCustomer = (id: number) =>
  invokeTyped<Customer>("reactivate_customer", { id });
