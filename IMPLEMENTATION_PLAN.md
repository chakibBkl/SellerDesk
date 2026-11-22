# SellerDesk — Implementation Plan

**Document status:** Authoritative  
**Version:** 1.0  
**Approach:** Small, verifiable phases; no speculative scope expansion.

## 1. Working rules for the coding agent

1. Read `PROJECT_SPEC.md`, `DATABASE_SCHEMA.md`, and this document before changing files.
2. Treat those documents as authoritative.
3. Do not change the stack, schema, financial rules, or scope without asking the product owner.
4. Do not implement multiple phases in one task unless explicitly instructed.
5. Before editing, inspect the existing repository and report its state.
6. Prefer small, focused changes.
7. Never fabricate test results. Run the checks and report actual output.
8. Do not silently add dependencies. Explain why a new dependency is needed.
9. Do not use mock data as a substitute for a feature's real database integration, except in explicitly labelled UI prototypes.
10. Do not create a cloud service, API server, authentication system, or inventory subsystem.
11. Keep business rules in Rust services, not duplicated across React components.
12. Frontend must call typed Tauri commands through a small typed API layer.
13. Financial mutations must be transactional and validated by the backend.
14. Do not start the next phase until the current phase's acceptance criteria pass.
15. If a requirement is ambiguous or contradictory, stop and ask rather than guessing.

## 2. Target stack

- Windows desktop: Tauri 2
- Frontend: React + TypeScript + Vite
- Styling: Tailwind CSS 4 + shadcn/ui
- Backend: Rust with Tauri commands
- SQLite: `rusqlite` (bundled SQLite preferred)
- Query state: TanStack Query
- Routing: React Router
- Forms: React Hook Form + Zod
- Icons: Lucide
- Tests: Rust unit/integration tests and frontend checks appropriate to the chosen setup

No separate Node/Express server. No Supabase, Firebase, PostgreSQL, or cloud dependency.

## 3. Proposed repository layout

**Note:** The repository layout shown is organizational. Create folders as features are implemented.

Do not create empty boilerplate files just to fill the tree.

```text
SellerDesk/
├── PROJECT_SPEC.md
├── DATABASE_SCHEMA.md
├── IMPLEMENTATION_PLAN.md
├── README.md
├── .gitignore
│
├── docs/
│   └── (future technical notes, decisions, screenshots)
│
├── src/
│   ├── app/
│   ├── components/
│   │   ├── ui/
│   │   ├── layout/
│   │   ├── common/
│   │   └── data-table/
│   ├── features/
│   │   ├── dashboard/
│   │   ├── customers/
│   │   ├── products/
│   │   ├── sales/
│   │   ├── payments/
│   │   └── ledger/
│   ├── hooks/
│   ├── lib/
│   └── types/
│
└── src-tauri/
    ├── src/
    │   ├── commands/
    │   ├── database/
    │   │   └── migrations/
    │   ├── models/
    │   ├── repositories/
    │   └── services/
    ├── capabilities/
    └── icons/
```

The folders are organizational targets. Create them as features are implemented; do not create empty boilerplate files just to fill the tree.

## 4. Phase 0 — Repository and environment inspection

**Goal:** Confirm the Windows development environment and initialize the repository without implementing business features.

Tasks:
- Confirm Windows version and architecture.
- Confirm Node.js/npm and Rust/Cargo availability.
- Confirm Tauri prerequisites and WebView2 runtime.
- Create or initialize the Tauri + React + TypeScript + Vite project.
- Configure Tailwind CSS 4.
- Initialize Git.
- Add `.gitignore`.
- Confirm the app launches in development mode.
- Confirm a Windows build can be produced if the environment allows.

Acceptance:
- Clean project starts locally.
- Tauri desktop window opens.
- Frontend type-check/build succeeds.
- Rust check succeeds.
- No business/database features are implemented yet.

## 5. Phase 1 — Foundation and database

**Goal:** Establish reliable local persistence and a typed frontend/backend boundary.

Tasks:
- Configure SQLite in the Tauri backend.
- Place database in the Windows application data directory, never the installation folder.
- Enable foreign keys for each connection.
- Configure WAL mode and busy timeout as appropriate.
- Add migration tracking and first migration.
- Implement typed Rust models.
- Implement Tauri command registration and typed frontend wrappers.
- Add a health/diagnostic command that verifies database readiness.
- Add a minimal app shell and navigation placeholders.

Acceptance:
- App opens with a persistent local database.
- Migrations run on first launch.
- Reopening the app preserves the database.
- Foreign key enforcement is verified.
- No frontend component accesses SQLite directly.
- Rust and frontend checks pass.

Implement French and Arabic only in V1, with a user-accessible language switcher. Centralize all UI strings and translations. French must use a left-to-right (LTR) layout and Arabic must use proper right-to-left (RTL) layout behavior across the complete interface, not merely translated text. Do not introduce additional languages in V1 or hard-code user-facing copy throughout components.

## 6. Phase 2 — Products and customers

**Goal:** Implement catalogue and customer management. Existing functionality from previous work is confirmed; newly approved changes are marked for implementation.

### 6.1 Completed (from prior work)
- List/search products
- Create/edit product
- Enforce strictly positive whole-DZD product prices in frontend and backend; zero-priced products are prohibited in V1
- Archive/reactivate product
- Validate name and integer price
- CRUD and archive behavior persists after restart
- Archived products cannot be selected for new sales
- Archived customers cannot be selected for new sales unless reactivated
- Historical records are not deleted
- Validation is enforced in Rust as well as the UI

### 6.2 Newly approved (requires implementation)
- Set stock quantity and minimum stock threshold when creating/editing a product
- Product stock fields (stock_quantity, min_stock_threshold) are persisted and visible in the product form
- Archived products preserve their `stock_quantity`; they are not silently set to 0
- If the owner wants to dispose of remaining stock, that must be an explicit stock decrease with a reason before or during a separately defined archive workflow
- Product form displays stock fields

### 6.3 Stock movement history (newly approved)
- Record every stock change in the `stock_movements` table using unambiguous types:
  * `initial_stock` — added when product is created
  * `sale` — deducted when a sale item is sold (linked to the sale_id)
  * `manual_increase` — added manually (with reason)
  * `manual_decrease` — removed manually (with reason)
- Each movement records a positive integer quantity; its type determines direction
- `related_sale_id` references the sale that caused the change; NULL for initial_stock and manual movements
- Stock quantity is derived by summing: (initial_stock + manual_increase) - (sale + manual_decrease)
- The `reason` field documents the business context (e.g., `sale`, `return`, `adjustment`, `initial_stock`)
- Archived products retain their stock movement history; movements are never deleted
- Low-stock alert: `stock_quantity <= min_stock_threshold`; out-of-stock: `stock_quantity = 0`

### 6.4 Native smoke tests (pending verification)
- CRUD and archive behavior persists after restart
- Archived products cannot be selected for new sales
- Archived customers cannot be selected for new sales unless reactivated
- Historical records are not deleted
- Validation is enforced in Rust as well as the UI

## 7. Phase 3 — Sales creation

**Goal:** Implement the complete new-sale workflow.

Tasks:
- Select active named customer or Walk-in.
- Search and select active products.
- Edit quantities and remove cart lines before posting.
- Calculate line subtotals and sale total in Rust.
- Snapshot product names and prices.
- Allow initial payment from zero through sale total.
- Create sale, sale items, optional payment, and allocation in one transaction.
- Deduct sold quantities from product stock atomically (within the same transaction).
- Generate a unique sale number in `SD-YYYYMMDD-NNNN` format, using the seller's local calendar date and a transaction-safe daily sequence.
- Prevent double submission.

Acceptance:
- Named sale with no payment works.
- Walk-in sale with no payment works.
- Partial and fully paid sales work.
- Initial payment is allocated to the new sale.
- Invalid input and injected failure roll back the complete operation (including stock changes).
- Historical snapshots are correct.
- Stock quantity is correctly reduced by the sold quantity.
- If the sale fails, stock is not deducted (transaction atomicity).

## 8. Phase 4 — Customer ledger and payments

**Goal:** Implement the most financially sensitive part of the application.

Tasks:
- Record a named customer's payment.
- Display current amount due and customer credit before entry.
- Implement FIFO allocation to oldest outstanding sales.
- Implement manual allocation across eligible sales.
- Keep unallocated remainder as customer credit.
- Add an explicit Apply Credit workflow to allocate existing unallocated payment amounts to eligible sales.
- Validate customer ownership and allocation limits.
- Create payment and allocations in one transaction.
- Build ledger queries with running balance.
- Show sale balances and derived statuses.

Acceptance:
- A payment can cover several sales.
- A sale can receive multiple payments.
- FIFO order is deterministic.
- Manual allocation rejects ineligible sales.
- Cross-customer allocation is impossible.
- Payment allocations cannot exceed payment amount.
- Sale allocations cannot exceed sale total.
- Customer due/credit and sale balances agree with the documented formulas.
- Tests cover no debt, partial debt, exact payment, overpayment/credit, multiple sales, multiple payments, and allocation boundaries.

## 9. Phase 5 — Sales and payment management

**Goal:** Provide useful operational history.

Tasks:
- Sales list, search, filters, and details.
- Derived payment status and balances.
- Payments list, search, filters, and details.
- Payment allocation breakdown.
- Customer account activity and chronological ledger.
- Clear empty/loading/error states.

Acceptance:
- Filters return correct records.
- Details agree with database calculations.
- Financial records cannot be silently edited or deleted.
- Walk-in transactions are clearly labelled.

## 10. Phase 6 — Dashboard

**Goal:** Give the seller a trustworthy overview.

Metrics:
- Sales total by selected period.
- Payments received by selected period.
- Total outstanding customer debt.
- Total customer credit.
- Unpaid and partially paid sale counts.
- Recent sales and payments.
- Active product count.
- Sales and profit trends.
- Top-selling products ranked by quantity sold.
- Low-stock and out-of-stock products.

Acceptance:
- Sales and collections are not conflated.
- Period filters use documented timestamp boundaries.
- Dashboard values reconcile with underlying records.
- Empty database displays sensible zero states.
- Active product count reflects products with `is_active = 1`.
- Top-selling products are ranked by total quantity sold (from sale items).
- Low-stock products have `stock_quantity > 0` but `stock_quantity <= min_stock_threshold`.
- Out-of-stock products have `stock_quantity = 0`.

## 11. Phase 7 — Reliability, backup, and testing

Tasks:
- Add automated backup using SQLite online backup or WAL-safe equivalent.
- Mandatory prerequisite: before applying any future migration to an existing data-bearing database, create and verify a WAL-safe backup using SQLite's online backup API or an equivalent mechanism. Never copy only the main database file while WAL is active.
- Add manual backup.
- Add restore with explicit confirmation and pre-restore safety backup.
- Verify restored database integrity.
- Add Rust tests for financial calculations and allocation rules.
- Add repository/service integration tests using temporary databases.
- Test migration from fresh database and prior schema.
- Test application restart and offline operation.
- Test malformed inputs, database errors, and interrupted transactions.

Acceptance:
- Backup can be restored successfully.
- Restore does not silently overwrite data.
- `PRAGMA integrity_check` passes.
- Financial edge-case tests pass.
- Failed transactions leave no partial financial records.

## 12. Phase 8 — Windows release

Tasks:
- Configure app metadata and icon.
- Configure Windows installer/bundle.
- Test clean install on Windows.
- Test upgrade/reinstall without losing user data.
- Confirm database resides in application data directory.
- Confirm app works with network disconnected.
- Write short user instructions for backup/restore.

Acceptance:
- Installer runs on the target Windows machine.
- App launches after installation.
- Data survives app restart and application update.
- Backup and restore work in the packaged application.

## 13. Required checks after each phase

Run the checks relevant to changed code and report actual results:
- Frontend TypeScript check.
- Frontend lint.
- Frontend production build.
- Rust formatting check.
- Rust tests.
- Rust compilation/check.
- Database migration and integrity tests.

Do not claim a check passed unless it was run.

## 14. Definition of done

SellerDesk V1 is done only when every acceptance criterion in `PROJECT_SPEC.md` passes, the packaged Windows app has been tested, and backup/restore has been verified.

A visually complete screen with mock data is not a completed feature.
