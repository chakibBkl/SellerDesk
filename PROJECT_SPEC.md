# SellerDesk — Project Specification

**Document status:** Authoritative  
**Version:** 1.0  
**Product:** SellerDesk  
**Target:** Windows desktop, offline-first  
**Currency:** DZD (whole dinars only)

## 1. Product summary

SellerDesk is a lightweight, single-business desktop application for managing a seller's product catalogue, customer records, sales, customer account balances, and payments.

The application is designed for one seller using one Windows computer. It must work without an internet connection. It is not a full accounting package, inventory system, multi-branch system, or cloud SaaS product.

The central business concept is a **customer account ledger**:

- A sale increases the customer's amount owed.
- A payment reduces the customer's amount owed.
- A payment may be allocated across one or more sales.
- Any payment amount not allocated to a sale remains as customer credit.
- Walk-in sales are allowed without creating a customer profile.

## 2. Goals

1. Record sales containing one or more catalogue products.
2. Support named customers and anonymous walk-in sales.
3. Record no payment, a partial initial payment, or a full initial payment when creating a sale.
4. Record later customer payments independently of sales.
5. Allocate a payment automatically to the oldest outstanding sales, or manually to selected sales.
6. Show customer debt, customer credit, sale balances, and payment history accurately.
7. Provide searchable customer, product, sales, and payment screens.
8. Work fully offline and persist data locally.
9. Provide reliable database backup and restore.
10. Produce a Windows installer.

## 3. Explicit non-goals for V1

Do not implement these unless the product owner approves a scope change:

- Cloud synchronization, accounts, multi-device access, or remote APIs.
- Full accounting, tax calculation, or bookkeeping exports.
- Supplier management or purchasing.
- Barcode scanning.
- Recurring invoices.
- PDF invoice generation or printing.
- Multi-currency or fractional DZD.
- Advanced refunds or credit-note workflows.
- Mobile or web applications.

**Note:** Inventory quantities, stock deduction, and stock movement history are now approved requirements (see Phase 2 and Phase 3). Warehouse management and complex inventory forecasting remain out of scope.

## 4. Locked product decisions

| Area | Decision |
|---|---|
| Product name | SellerDesk |
| Platform | Windows desktop only |
| Desktop framework | Tauri 2 |
| Frontend | React + TypeScript + Vite |
| Styling | Tailwind CSS 4 + shadcn/ui |
| Backend | Rust through Tauri commands |
| Database | SQLite, stored locally |
| Database access | `rusqlite` (or another crate only with approval) |
| State/data fetching | TanStack Query |
| Routing | React Router |
| Forms | React Hook Form + Zod |
| Currency | DZD, integer whole dinars |
| Connectivity | Offline-first; internet not required |
| Users | One local seller; no login in V1 |
| Customer handling | Named customers and anonymous walk-in sales |
| Payment model | Customer account ledger |
| Inventory | Excluded |

Do not add a Node/Express server, Supabase, Firebase, PostgreSQL, or another remote backend. The Rust backend runs locally inside the Tauri application.

## 5. Core domain concepts

### 5.1 Customer

A named person or business with a profile and an account ledger. A customer can have multiple sales and multiple payments. Customers can be archived, not permanently deleted when historical transactions exist.

### 5.2 Walk-in sale

A sale with no customer profile. It is independent and must not create a fake customer. Any payment recorded for a walk-in sale must be allocated to that sale. Walk-in transactions do not have a reusable customer account.

### 5.3 Product

A catalogue item with a current name, purchase price, and selling price. Products can be archived.

- `purchase_price`: The cost per unit paid to acquire the product. Used to calculate profit per unit (`price - purchase_price`). Zero purchase price is allowed (representing no cost).
- `price`: The selling price per unit. Must be a strictly positive whole-DZD integer in V1.
- `stock_quantity`: Current quantity on hand. Derived from stock movement history; never stored as a mutable counter that can drift.
- `min_stock_threshold`: Minimum stock level that triggers a low-stock alert when `stock_quantity <= min_stock_threshold`.
- `image_path`: Relative path within the app's data directory to a locally stored product photo. No cloud uploads; no SQLite BLOBs.

Archived products preserve their `stock_quantity` and cannot be added to new sales. If the owner wants to dispose of remaining stock, that must be an explicit stock decrease with a reason before or during a separately defined archive workflow.

### 5.4 Sale

A purchase transaction containing one or more sale items. The sale stores a fixed total and snapshots of each item's name, unit price, and purchase unit cost at the time of sale.

Profit per unit is calculated historically as `unit_price - purchase_unit_cost` using the snapshots preserved at sale creation. Historical gross profit must never change when the product's current purchase price changes later.

### 5.5 Payment

Money received from a customer. A named customer's payment belongs to that customer's account and can be allocated to one or more of that customer's sales. A walk-in payment is linked to its anonymous sale.

### 5.6 Payment allocation

The portion of a payment assigned to a particular sale. Allocations connect payments and sales and make it possible for one payment to cover multiple sales.

### 5.7 Customer credit

The portion of a named customer's received payments that has not been allocated to sales. Credit is not a sale and must be displayed separately. In V1, credit is retained on the customer account and can be allocated to future or existing eligible sales through the payment-allocation workflow.

## 6. Financial rules — authoritative

All monetary values are integer DZD. Never use floating-point numbers for money.

### 6.1 Sale total

For every sale item:

`subtotal = unit_price × quantity`

`sale_total = sum(all sale item subtotals)`

Product prices and sale item unit prices must be positive whole-dinar amounts in V1. A sale must have at least one item and a total greater than zero. Use checked integer arithmetic and reject overflow. The backend calculates totals; do not trust totals submitted by the frontend.

### 6.2 Sale balance

For an active sale:

`allocated_paid = sum(active payment allocations for the sale)`

`sale_balance = sale_total - allocated_paid`

A sale's status is derived:

- **Unpaid:** allocated paid is zero.
- **Partially paid:** allocated paid is greater than zero and less than the sale total.
- **Fully paid:** allocated paid equals the sale total.

A sale must never have a negative balance. Allocations to a sale cannot exceed its remaining balance.

### 6.3 Customer account balance

For a named customer, considering active, non-voided transactions:

`account_net_balance = total_active_sales - total_active_payments`

Display:

- **Amount due:** `max(account_net_balance, 0)`
- **Customer credit:** `max(-account_net_balance, 0)`

This is the customer's net account position. It can differ from the sum of individual sale balances when the customer has unallocated credit.

### 6.4 Allocation and credit

- A payment may be split across multiple sales.
- A sale may receive allocations from multiple payments.
- A payment's total allocations must not exceed its amount.
- A sale's total active allocations must not exceed its total.
- A named customer's payment can only be allocated to sales belonging to that same customer.
- A payment with no customer may only be allocated to its associated walk-in sale.
- Default automatic allocation is oldest outstanding sale first (FIFO by sale creation timestamp, then ID).
- Manual allocation allows the seller to choose eligible sales.
- Any unallocated amount remains customer credit.
- The UI must clearly show payment amount, allocated amount, and unallocated amount.

### 6.5 Applying existing customer credit

Existing unallocated customer credit is not silently applied to a new sale. From the customer ledger, the seller can explicitly choose **Apply credit**, select one or more outstanding sales (or choose FIFO), and allocate available credit from existing payment records. This creates allocation rows; it does not create a new payment. The operation must be atomic and must preserve the original payment records.

### 6.6 Initial payment at sale creation

When creating a sale, the seller may enter an initial payment from zero up to the sale total.

- For a named customer, create a customer payment and allocate it to the new sale.
- For a walk-in sale, create a payment linked to and allocated to that sale.
- Sale, sale items, initial payment, and allocation must be saved atomically.
- A zero initial payment creates no payment record.

### 6.7 Payment entry

When recording a payment for a named customer:

1. Validate a positive integer amount.
2. Show the customer's current amount due and credit.
3. Let the seller choose automatic FIFO allocation or manual allocation.
4. Do not allow allocations beyond eligible sale balances.
5. Save payment and allocations atomically.
6. Retain any unallocated amount as customer credit.
7. Refresh the account ledger and affected sale statuses.

The payment amount may exceed the customer's current debt; the excess becomes credit. Do not silently discard or reject a legitimate overpayment.

### 6.8 Walk-in payments

A walk-in payment is recorded as part of a walk-in sale workflow and allocated to that sale. Do not expose a general anonymous customer account or anonymous customer credit balance in V1.

### 6.9 Corrections and voiding

Financial history must not be silently edited or permanently deleted.

For V1:
- Products and customers can be archived.
- Sales and payments are immutable after posting.
- Do not expose generic delete or edit actions for posted financial records.
- If a seller reports a posted transaction error, show a clear message that correction is not supported in V1 rather than changing historical data.
- A dedicated audited void/reversal workflow is a future enhancement and must not be improvised by the coding agent.

## 7. Functional requirements

### 7.1 Dashboard

Show:
- Sales total for the selected period.
- Payments received for the selected period.
- Total outstanding customer debt.
- Total customer credit.
- Count of unpaid and partially paid sales.
- Recent sales and payments.

Clearly distinguish **sales** from **cash collected**. A sale is revenue recorded; a payment is money received.

### 7.2 Products

- List, search, create, edit, and archive products.
- Store name, optional description, current price, active status, and timestamps.
- Product price must be a strictly positive whole-DZD integer. Zero-priced products and zero-priced sale items are not supported in V1; validate this in both the UI and Rust backend.
- Archived products cannot be selected for new sales.
- Existing sale item snapshots remain unchanged after product edits or archiving.

### 7.3 Customers

- List, search, create, edit, and archive customers.
- Store name, optional phone, optional address, optional notes, and timestamps.
- Customer profile shows account amount due, credit, sales history, payment history, and chronological ledger.
- Archived customers remain visible in historical transactions and must not be selectable for new sales unless explicitly reactivated.

### 7.4 New sale

- Select an existing active customer or choose Walk-in.
- Add one or more active products.
- Change quantities and remove items before saving.
- Show item subtotals and total.
- Optionally record initial payment.
- Show resulting amount due before confirmation.
- Save all records atomically.
- Prevent duplicate submission.

### 7.5 Sales

- Search and filter by sale number, customer, date range, and derived payment status.
- Show sale number, date, customer or Walk-in, total, allocated paid, remaining balance, and status.
- Sale details show immutable item snapshots and allocations/payment references.

### 7.6 Payments

- List payments with date, customer or Walk-in sale, amount, method, allocated amount, and unallocated amount.
- Filter by date and payment method.
- Show payment allocation breakdown.
- Support cash, bank transfer, and other as V1 payment methods.
- No payment gateway integration.

### 7.7 Ledger

For each named customer, show a chronological ledger containing:
- Sale debits (increase amount owed).
- Payment credits (reduce amount owed).
- Running net balance.
- Payment allocation detail where useful.

Sort by transaction timestamp ascending for calculation; display newest first by default. Use deterministic tie-breaking by record ID.

### 7.8 Settings and data safety

- Show application version and database location.
- Manual backup and restore.
- Display last successful backup time.
- Confirm before restore; explain that restore replaces current local data.
- Use SQLite's online backup API or another WAL-safe backup mechanism. Do not simply copy a live database file while it may be in use.
- Create a backup before migrations and before restore.
- Store database and backups in the user's Windows application data directory, not in the installation directory.

## 8. UX principles

- V1 supports French and Arabic, with a user-accessible language switcher. Centralize all translations; do not hard-code user-facing strings in components. French uses LTR layout; Arabic must support RTL layout, including navigation, forms, tables, dialogs, and directional icons where appropriate.
- Desktop-first layout with persistent left navigation.
- Light theme by default; restrained blue accent and neutral surfaces.
- Clear typography and compact, readable tables.
- Currency formatted consistently as `1,000 DA` (or localized equivalent).
- Use explicit status labels: Unpaid, Partially paid, Fully paid.
- Use clear visual distinction between amount due and customer credit.
- Prefer inline validation and confirmation dialogs for consequential actions.
- Never communicate financial success until the backend confirms the transaction.
- Support keyboard navigation and sensible focus order.
- Avoid unnecessary animations and visual clutter.

## 9. Non-functional requirements

- Must launch and operate without internet.
- Must persist data across restarts.
- Must use parameterized SQL.
- Enable SQLite foreign keys on every connection.
- Use WAL mode where appropriate.
- All multi-record writes must use database transactions.
- Use checked integer arithmetic for money and quantities.
- Handle database errors without losing user-entered form data where practical.
- No secrets or credentials are required for V1.
- Include automated tests for financial rules and critical repository/service operations.
- Build and test a Windows installer.

## 10. Acceptance criteria

V1 is not complete until all of the following pass:

1. Create, edit, search, and archive a product.
2. Create, edit, search, and archive a customer.
3. Create a walk-in sale with multiple items and no payment.
4. Create a named-customer sale with no payment.
5. Create a sale with a partial initial payment.
6. Create a sale with a full initial payment.
7. Record a later payment against a named customer.
8. Automatically allocate a payment FIFO across multiple outstanding sales.
9. Manually allocate a payment across eligible sales.
10. Retain unallocated payment as customer credit.
11. Show correct account amount due and credit.
12. Show correct individual sale balances and derived statuses.
13. Prevent cross-customer allocations.
14. Prevent over-allocation of payments and sales.
15. Preserve historical item names and prices after product edits.
16. Ensure failed multi-record operations leave no partial records.
17. Restart the application and retain all data.
18. Create a backup and successfully restore it.
19. Run offline.
20. Build and install on Windows.

## 11. Confirmed V1 product decisions

- Interface languages: French and Arabic only; do not introduce additional languages in V1.
- Provide a user-accessible language switcher.
- French uses a left-to-right (LTR) layout. Arabic uses a right-to-left (RTL) layout.
- Arabic support must include proper RTL layout behavior throughout the interface, not merely translated text.
- Centralize UI strings and translations so both languages are supported consistently; do not hard-code user-facing strings in components.
- Existing customer credit is never applied automatically to a new sale. The seller must explicitly use **Apply credit** from the customer ledger. This creates allocation rows against eligible sales and does not create a new payment.
- Zero-priced products and sale items are prohibited in V1. Product prices and sale-item unit prices must be strictly positive whole-DZD integers. Enforce this in both frontend validation and backend commands.

## 12. Change control

These requirements are authoritative. If implementation reveals a conflict, ambiguity, or missing rule:
1. Stop work on the affected behavior.
2. Explain the issue and propose options.
3. Wait for product-owner approval.
4. Update this document and the relevant database/implementation document before coding the changed behavior.

Do not silently change scope, schema, business rules, or stack.
