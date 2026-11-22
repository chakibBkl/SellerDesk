# SellerDesk

Offline-first Windows desktop application for managing products, customers, sales, customer account ledgers, and payments.

## Before development

Read these documents in order:

1. [`PROJECT_SPEC.md`](PROJECT_SPEC.md) — product scope and authoritative business requirements.
2. [`DATABASE_SCHEMA.md`](DATABASE_SCHEMA.md) — database structure, financial calculations, and integrity rules.
3. [`IMPLEMENTATION_PLAN.md`](IMPLEMENTATION_PLAN.md) — phased implementation and acceptance criteria.

These documents are the source of truth. Do not change requirements or architecture without approval from the product owner.

## Planned stack

- Tauri 2
- React + TypeScript + Vite
- Tailwind CSS 4 + shadcn/ui
- Rust backend
- SQLite
- TanStack Query
- React Router
- React Hook Form + Zod

## Scope

Windows only, one local seller, offline-first, DZD whole-dinar amounts, no inventory, named customers plus walk-in sales, and customer-ledger payments.

## Current status

Planning and repository preparation. No application features have been implemented yet.
