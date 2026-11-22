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
  isActive: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface ProductInput {
  name: string;
  description: string | null;
  price: number;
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
