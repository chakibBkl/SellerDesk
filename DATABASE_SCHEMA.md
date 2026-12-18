1	# SellerDesk — Database Schema & Data Rules
2	
3	**Document status:** Authoritative  
4	**Version:** 1.0  
5	**Database:** SQLite  
6	**Money representation:** INTEGER, whole DZD only
7
8	This document defines the persistent data model and the rules that all database repositories and services must enforce.
9
10	## 1. Design principles
11
12	- SQLite is the single source of truth.
13	- Use foreign keys and enable `PRAGMA foreign_keys = ON` for every connection.
14	- Use migrations; never rely on ad-hoc schema creation after V1.
15	- Use integer DZD values. Never use REAL/FLOAT/DOUBLE for money.
16	- Use UTC ISO-8601 timestamps for storage; convert to local time for display.
17	- Use parameterized SQL.
18	- Use transactions for all multi-record financial and stock operations.
19	- Historical sale item descriptions and prices are snapshots.
20	- Posted sales and payments are immutable in V1.
21	- Archive catalogue records instead of deleting records referenced by history.
22	- Stock movements are append-only; never decrement or modify existing stock movement records.
23	- Low-stock and out-of-stock states are derived from current stock vs. threshold; alerts are notifications, not data mutations.
24
25	## 2. Entity relationship overview
26
27	```mermaid
28	erDiagram
29	    CUSTOMERS ||--o{ SALES : makes
30	    CUSTOMERS ||--o{ PAYMENTS : makes
31	    SALES ||--|{ SALE_ITEMS : contains
32	    PRODUCTS o|--o{ SALE_ITEMS : referenced_by
33	    PAYMENTS ||--o{ PAYMENT_ALLOCATIONS : has
34	    SALES ||--o{ PAYMENT_ALLOCATIONS : receives
35	
36	    CUSTOMERS {
37	        integer id PK
38	        text name
39	        text phone
40	        text address
41	        text notes
42	        text created_at
43	        text archived_at
44	    }
45    PRODUCTS {
46        integer id PK
47        text name
48        text description
49        integer purchase_price
50        integer price
51        integer is_active
52        text created_at
53        text updated_at
54        integer stock_quantity
55        integer min_stock_threshold
56        text image_path
57    }
58    SALES {
59        integer id PK
60        text sale_number UK
61        integer customer_id FK
62        integer total_amount
63        text notes
64        text created_at
65    }
66    SALE_ITEMS {
67        integer id PK
68        integer sale_id FK
69        integer product_id FK
70        text product_name
71        integer unit_price
72        integer quantity
73        integer subtotal
74    }
75    PAYMENTS {
76        integer id PK
77        integer customer_id FK
78        integer amount
79        text payment_method
80        text payment_date
81        text notes
82        text created_at
83    }
84    PAYMENT_ALLOCATIONS {
85        integer id PK
86        integer payment_id FK
87        integer sale_id FK
88        integer amount
89    }
90
91	`customers` and `payments.customer_id` are nullable where needed to support walk-in sales. A walk-in payment must be allocated to its walk-in sale. Named-customer payments must belong to that customer.
92
93	## 3. Tables
94
95	### 3.1 `customers`
96
97	| Column | SQLite type | Constraints / meaning |
98	|---|---|---|
99	| `id` | INTEGER | PK |
100	| `name` | TEXT | NOT NULL; trimmed, non-empty |
101	| `phone` | TEXT | NULL allowed |
102	| `address` | TEXT | NULL allowed |
103	| `notes` | TEXT | NULL allowed |
104	| `created_at` | TEXT | NOT NULL, UTC ISO-8601 |
105	| `updated_at` | TEXT | NOT NULL, UTC ISO-8601 |
106	| `archived_at` | TEXT | NULL means active |
107
108	Do not hard-delete customers with historical transactions. A customer may be archived.
109
110	### 3.2 `products`
111
112	| Column | SQLite type | Constraints / meaning |
113	|---|---|---|
114	| `id` | INTEGER | PK |
115	| `name` | TEXT | NOT NULL; trimmed, non-empty |
116	| `description` | TEXT | NULL allowed |
117	| `purchase_price` | INTEGER | NOT NULL, default 0, CHECK `>= 0` |
118	| `price` | INTEGER | NOT NULL, CHECK `price > 0` |
119	| `is_active` | INTEGER | NOT NULL, default 1, CHECK 0 or 1 |
120	| `created_at` | TEXT | NOT NULL |
121	| `updated_at` | TEXT | NOT NULL |
122	| `stock_quantity` | INTEGER | NOT NULL, default 0, CHECK `>= 0` |
123	| `min_stock_threshold` | INTEGER | NOT NULL, default 0, CHECK `>= 0` |
124	| `image_path` | TEXT | NULL allowed; relative path within the app's data directory |
125
126	`purchase_price` is the cost per unit paid to acquire the product. Profit per unit = `price - purchase_price`. Both fields must be non-negative whole-DZD integers; zero purchase price is allowed (representing no cost), but zero selling price is prohibited in V1.
127
128	When `stock_quantity` falls to or below `min_stock_threshold`, a low-stock alert is triggered. Archived products preserve their `stock_quantity` and cannot be added to new sales. Existing sale item snapshots are unaffected.
129
130	### 3.3 `sale_items`
131
132	| Column | SQLite type | Constraints / meaning |
133	|---|---|---|
134	| `id` | INTEGER | PK |
135	| `sale_id` | INTEGER | NOT NULL, FK sales |
136	| `product_id` | INTEGER | NULL allowed for historical integrity if catalogue record is unavailable |
137	| `product_name` | TEXT | NOT NULL snapshot |
138	| `unit_price` | INTEGER | NOT NULL, CHECK `> 0` snapshot |
139	| `purchase_unit_cost` | INTEGER | NOT NULL, CHECK `>= 0` snapshot |
140	| `quantity` | INTEGER | NOT NULL, CHECK `> 0` |
141	| `subtotal` | INTEGER | NOT NULL, CHECK `>= 0` |
142
143	Calculate `subtotal = unit_price * quantity` using checked integer arithmetic. V1 requires positive unit prices and a positive sale total. Copy product name, unit price, and purchase unit cost at sale creation. Never recalculate historical line items from the current product catalogue.
144
145	### 3.4 `sales`
146
147	| Column | SQLite type | Constraints / meaning |
148	|---|---|---|
149	| `id` | INTEGER | PK |
150	| `sale_number` | TEXT | NOT NULL, UNIQUE |
151	| `customer_id` | INTEGER | NULL for walk-in; FK customers |
152	| `total_amount` | INTEGER | NOT NULL, CHECK `> 0` |
153	| `notes` | TEXT | NULL allowed |
154	| `created_at` | TEXT | NOT NULL |
155	| `voided_at` | TEXT | Reserved for a future audited void workflow; unused in V1 |
156
157	A sale must contain at least one sale item. Its `total_amount` must equal the sum of its item subtotals. The backend computes the total; the frontend never supplies an authoritative total.
158
159	### 3.5 `sale_item_purchase_snapshots`
160
161	This table preserves the purchase cost at the time of each sale, ensuring historical gross profit never changes when the product's purchase price changes later.
162
135	| Column | SQLite type | Constraints / meaning |
136	|---|---|---|
137	| `id` | INTEGER | PK |
138	| `sale_id` | INTEGER | NOT NULL, FK sales |
139	| `product_id` | INTEGER | FK products |
140	| `purchase_unit_cost` | INTEGER | NOT NULL, CHECK `>= 0` |
141
142	### 3.6 `stock_movements`
163
164	Record every change to product stock. This is append-only; existing records are never modified.
165
166	| Column | SQLite type | Constraints / meaning |
167	|---|---|---|
168	| `id` | INTEGER | PK |
169	| `product_id` | INTEGER | NOT NULL, FK products |
170	| `change_type` | TEXT | NOT NULL; `initial_stock`, `sale`, `manual_increase`, `manual_decrease` |
171	| `change_amount` | INTEGER | NOT NULL, CHECK `> 0` |
172	| `reason` | TEXT | NOT NULL; e.g. `sale`, `return`, `adjustment`, `initial_stock` |
173	| `related_sale_id` | INTEGER | NULL allowed; FK sales; references the sale that caused the change |
174	| `created_at` | TEXT | NOT NULL, UTC ISO-8601 |
175
176	Every movement records a positive integer quantity. Its type determines its direction:
* `initial_stock` — stock added at product creation; `related_sale_id` is NULL
* `sale` — stock deducted when a sale item is sold; `related_sale_id` references the sale
* `manual_increase` — stock added manually; `related_sale_id` is NULL
* `manual_decrease` — stock removed manually; `related_sale_id` is NULL
177
`related_payment_id` is removed. Stock movements should not be coupled to customer payment records.
178
The current `stock_quantity` for a product is derived by summing all `stock_movements.change_amount` for `change_type IN ('initial_stock', 'manual_increase')` minus the sum for `change_type IN ('sale', 'manual_decrease')`. The `reason` field documents the business context.
179
```sql
CREATE INDEX idx_stock_movements_product
    ON stock_movements(product_id, created_at, id);

CREATE INDEX idx_stock_movements_sale
    ON stock_movements(related_sale_id);
```
180
181	### 3.7 `sale_item_purchase_snapshots`
182
183	This table preserves the purchase cost at the time of each sale, ensuring historical gross profit never changes when the product's purchase price changes later.
184
136	| Column | SQLite type | Constraints / meaning |
137	|---|---|---|
138	| `id` | INTEGER | PK |
139	| `sale_id` | INTEGER | NOT NULL, FK sales |
140	| `product_id` | INTEGER | FK products |
141	| `purchase_unit_cost` | INTEGER | NOT NULL, CHECK `>= 0` |
142
143	### 3.8 `payments`
144
145	| Column | SQLite type | Constraints / meaning |
146	|---|---|---|
147	| `id` | INTEGER | PK |
148	| `customer_id` | INTEGER | NULL for walk-in payment; FK customers |
149	| `amount` | INTEGER | NOT NULL, CHECK `> 0` |
150	| `payment_method` | TEXT | NOT NULL; `cash`, `bank_transfer`, or `other` |
151	| `payment_date` | TEXT | NOT NULL, UTC ISO-8601 |
152	| `notes` | TEXT | NULL allowed |
153	| `created_at` | TEXT | NOT NULL |
154
155	A named customer's payment is account-level and may be allocated across several of that customer's sales. A walk-in payment must be allocated to its associated anonymous sale. In V1, every walk-in payment is created as part of the sale workflow.
156
157	### 3.9 `payment_allocations`
158
159	| Column | SQLite type | Constraints / meaning |
160	|---|---|---|
161	| `id` | INTEGER | PK |
162	| `payment_id` | INTEGER | NOT NULL, FK payments |
163	| `sale_id` | INTEGER | NOT NULL, FK sales |
164	| `amount` | INTEGER | NOT NULL, CHECK `> 0` |
165
166	Add `UNIQUE(payment_id, sale_id)` unless the implementation has a documented reason to support multiple allocation rows for the same payment/sale pair. Prefer one aggregated allocation row per pair.
167
168	## 4. Indexes
169
170	Create indexes in migrations:
171
172	```sql
173	CREATE INDEX idx_sales_customer_created
174	    ON sales(customer_id, created_at, id);
175
176	CREATE INDEX idx_sales_created
178	    ON sales(created_at, id);
179
180	CREATE INDEX idx_sale_items_sale
181	    ON sale_items(sale_id);
182
183	CREATE INDEX idx_payments_customer_date
184	    ON payments(customer_id, payment_date, id);
185
186	CREATE INDEX idx_payments_date
187	    ON payments(payment_date, id);
188
189	CREATE INDEX idx_allocations_payment
190	    ON payment_allocations(payment_id);
191
192	CREATE INDEX idx_allocations_sale
193	    ON payment_allocations(sale_id);
194
195	CREATE INDEX idx_products_active_name
196	    ON products(is_active, name);
197
198	CREATE INDEX idx_customers_name
199	    ON customers(name);
200
201	CREATE INDEX idx_stock_movements_product
202    ON stock_movements(product_id, created_at, id);
203
204	CREATE INDEX idx_stock_movements_sale
205    ON stock_movements(related_sale_id);
206
207	## 5. Derived financial values
208
209	Do not store mutable `paid_amount`, `remaining_amount`, or `payment_status` as independent authoritative columns. Derive them from active sales, payments, and allocations. A view or query may expose these values for convenience.
210
211	### 5.1 Sale values
212
213	For each sale:
214
215	```text
216	sale_total = SUM(sale_items.subtotal)
217	allocated_paid = SUM(payment_allocations.amount for the sale)
218	sale_balance = sale_total - allocated_paid
219	```
220
221	Derived status:
222	- `unpaid` when `allocated_paid = 0`
223	- `partially_paid` when `0 < allocated_paid < sale_total`
224	- `fully_paid` when `allocated_paid = sale_total`
225
226	V1 prohibits zero-priced products and zero-total sales. Product prices and sale-item unit prices must be strictly positive whole-DZD integers. Enforce this in the Rust command/service layer as well as in the UI; do not rely on frontend validation alone.
227
228	### 5.2 Payment values
229
230	For each payment:
231
232	```text
233	allocated_amount = SUM(payment_allocations.amount)
234	unallocated_amount = payment.amount - allocated_amount
235	```
236
237	Require `0 <= allocated_amount <= payment.amount`.
238
239	### 5.3 Customer values
240
241	For each named customer:
242
243	```text
244	total_sales = SUM(active sales.total_amount)
245	total_payments = SUM(active payments.amount)
246	account_net_balance = total_sales - total_payments
247	amount_due = MAX(account_net_balance, 0)
248	customer_credit = MAX(-account_net_balance, 0)
249	```
250
251	The customer's account balance is a net account value. If payments are deliberately left unallocated, the sum of individual sale balances may be greater than the customer's net amount due. The difference is unallocated credit.
252
253	For a customer with no sales and a payment, the payment is customer credit.
254
255	Walk-in sales are excluded from named-customer account totals.
256
257	## 6. Applying existing customer credit
258
259	Unallocated credit remains represented by the unallocated portion of existing payment records. The seller may explicitly apply it later by inserting allocation rows against eligible sales. This action does not create or alter a payment record; it only allocates part of an existing payment. It must validate the same ownership and allocation limits as normal payment allocation and run in a transaction. V1 does not silently apply existing credit during new-sale creation.
260
261	## 7. Allocation invariants
262
263	These rules must be validated in the service layer inside a database transaction. Where practical, add database triggers as a second line of defense.
264
265	1. Allocation amount must be a positive integer.
266	2. Sum of allocations for a payment cannot exceed payment amount.
267	3. Sum of allocations for a sale cannot exceed sale total.
268	4. Named-customer payment can only allocate to sales with the same `customer_id`.
269	5. Walk-in payment (`customer_id IS NULL`) can only allocate to a walk-in sale (`customer_id IS NULL`).
270	6. Walk-in payments must have exactly one allocation to their associated walk-in sale in V1.
271	7. Named-customer payment may have zero or more allocations; unallocated remainder is customer credit.
272	8. All allocation updates for a payment must be committed atomically.
273	9. Allocation must not be applied to an archived/voided transaction if a future void workflow is introduced.
274	10. Automatic allocation order is oldest sale first by `created_at`, then `id`.
275
276	## 8. Transaction boundaries
277
278	### 7.1 Create sale
279
280	One SQLite transaction must:
281	1. Validate customer is active, or customer is null for walk-in.
282	2. Load each active product and authoritative current price.
283	3. Validate quantities.
284	4. Create sale.
285	5. Create sale items with purchase cost snapshots.
286	6. Create stock movement (`sale` type, deduct quantity).
287	7. Calculate and store sale total.
288	8. If initial payment > 0, create payment.
289	9. Create payment allocation to the new sale.
290	10. Commit.
291
292	If any step fails, roll back everything.
293
294	### 7.2 Record named-customer payment
295
296	One transaction must:
297	1. Validate customer exists and is active.
298	2. Validate positive payment amount.
299	3. Create payment.
300	4. Determine eligible outstanding sales.
301	5. Apply FIFO or validated manual allocations.
302	6. Leave any unallocated amount as customer credit.
303	7. Commit.
304
305	### 7.3 Backup and restore
306
307	Use SQLite's online backup API or an equivalent WAL-safe mechanism. A raw copy of only the main database file while WAL is active is not a valid backup procedure.
308
309	Before restore:
310	- Verify backup can be opened.
311	- Create a safety backup of the current database.
312	- Require explicit confirmation.
313	- Replace/restore atomically where possible.
314	- Reopen the database and run integrity checks.
315
316	## 9. Migration policy
317
318	- Use numbered, ordered migrations.
319	- Record applied migrations in a migration tracking table.
320	- Never edit a migration that has shipped; add a new migration.
321	- Back up the database before applying migrations to an existing user database.
322	- Test migrations against both a fresh database and a prior-version database.
323	- Include `PRAGMA integrity_check` in diagnostic/restore verification.
324
325	## 10. Suggested initial schema SQL
326
327	This is a readable starting point. The implementation agent must turn it into a proper migration and add the validation safeguards described above.
328
329	```sql
330	PRAGMA foreign_keys = ON;
331	
332	CREATE TABLE customers (
333    id INTEGER PRIMARY KEY AUTOINCREMENT,
334    name TEXT NOT NULL CHECK(length(trim(name)) > 0),
335    phone TEXT,
336    address TEXT,
337    notes TEXT,
338    created_at TEXT NOT NULL,
339    updated_at TEXT NOT NULL,
340    archived_at TEXT
341
372	CREATE TABLE products (
373    id INTEGER PRIMARY KEY AUTOINCREMENT,
374    name TEXT NOT NULL CHECK(length(trim(name)) > 0),
375    description TEXT,
376    purchase_price INTEGER NOT NULL DEFAULT 0 CHECK(purchase_price >= 0),
377    price INTEGER NOT NULL CHECK(price > 0),
378    is_active INTEGER NOT NULL DEFAULT 1 CHECK(is_active IN (0, 1)),
379    created_at TEXT NOT NULL,
380    updated_at TEXT NOT NULL
381
382	CREATE TABLE sales (
383    id INTEGER PRIMARY KEY AUTOINCREMENT,
384    sale_number TEXT NOT NULL UNIQUE,
385    customer_id INTEGER REFERENCES customers(id),
386    total_amount INTEGER NOT NULL CHECK(total_amount > 0),
387    notes TEXT,
388    created_at TEXT NOT NULL,
389    voided_at TEXT
393	CREATE TABLE sale_items (
394    id INTEGER PRIMARY KEY AUTOINCREMENT,
395    sale_id INTEGER NOT NULL REFERENCES sales(id),
396    product_id INTEGER REFERENCES products(id),
397    product_name TEXT NOT NULL,
398    unit_price INTEGER NOT NULL CHECK(unit_price > 0),
399    purchase_unit_cost INTEGER NOT NULL CHECK(purchase_unit_cost >= 0),
400    quantity INTEGER NOT NULL CHECK(quantity > 0),
401    subtotal INTEGER NOT NULL CHECK(subtotal >= 0)
402
403	CREATE TABLE sale_item_purchase_snapshots (
397    id INTEGER PRIMARY KEY AUTOINCREMENT,
398    sale_id INTEGER NOT NULL REFERENCES sales(id),
399    product_id INTEGER REFERENCES products(id),
400    purchase_unit_cost INTEGER NOT NULL CHECK(purchase_unit_cost >= 0)
396
404	CREATE TABLE stock_movements (
405    id INTEGER PRIMARY KEY AUTOINCREMENT,
406    product_id INTEGER NOT NULL REFERENCES products(id),
407    change_type TEXT NOT NULL CHECK(change_type IN ('initial_stock', 'sale', 'manual_increase', 'manual_decrease')),
408    change_amount INTEGER NOT NULL CHECK(change_amount > 0),
409    reason TEXT NOT NULL,
410    related_sale_id INTEGER REFERENCES sales(id),
411    created_at TEXT NOT NULL
412
423	CREATE TABLE payment_allocations (
424    id INTEGER PRIMARY KEY AUTOINCREMENT,
425    payment_id INTEGER NOT NULL REFERENCES payments(id),
426    sale_id INTEGER NOT NULL REFERENCES sales(id),
427    amount INTEGER NOT NULL CHECK(amount > 0),
428    UNIQUE(payment_id, sale_id)
429
430	## 11. Open implementation details requiring careful handling
431
432	These are implementation details, not permission to change business rules:
433
434	- Use sale number format `SD-YYYYMMDD-NNNN`, where the date is the seller's local calendar date and `NNNN` is a four-digit daily sequence starting at `0001`. Generate it inside a write transaction and retain uniqueness. If more than 9,999 sales occur in one day, extend the sequence rather than reusing a number.
435	- Use a single well-defined timestamp format and deterministic ordering.
436	- Enforce the confirmed V1 rule that product prices and sale-item unit prices are strictly positive whole-DZD integers.
437	- Ensure a named customer cannot be archived while the UI still permits new sales for them.
438
## 13. As-built schema reconciliation and approved supplier extension

This section reconciles the original suggested schema above with shipped migrations `0001` through `0007`. Where the earlier draft differs, the migration layout below is authoritative. Migration `0008` retains existing customer, sales, customer-payment, and stock rows unchanged.

### 13.1 Corrections to the earlier draft

- Historical sale cost is stored in `sale_items.purchase_unit_cost` (added by migration `0004_sales_checkout.sql`). There is no `sale_item_purchase_snapshots` table.
- Implemented stock ledger columns are `movement_type`, `quantity_change`, `unit_cost`, `reference_id`, `reference_type`, `reason`, `notes`, and `created_at`; the live schema does not use `change_type`, `change_amount`, or `related_sale_id`.
- `products.stock_quantity` is a persisted cache updated in the same transaction as each stock movement. Reconciliation compares it with the append-only ledger; it is not a generated SQLite column.
- `stock_movements` permits `initial_stock`, `manual_increase`, `manual_decrease`, and `sale`. Supplier receipts use `manual_increase` with `reference_type = 'purchase'`; purchase cancellation uses `manual_decrease` with `reference_type = 'purchase_cancellation'`. This preserves the existing ledger without rebuilding it.
- Migration `0007_financial_ledger.sql` contains `CREATE TABLE IF NOT EXISTS payment_allocation_reversals`, which is a no-op after migration `0006` created that table with its cancellation relationship. Customer ledger tables remain customer-only.

### 13.2 Weighted-average cost

`products.purchase_price` is the current whole-DZD weighted-average unit cost. The initial product cost and opening stock establish its basis. A supplier purchase updates weighted-average cost using checked integer arithmetic and round-half-up to the nearest DZD:

```text
new_average = round_half_up((old_quantity * old_average + received_quantity * received_unit_cost)
                             / (old_quantity + received_quantity))
```

When old quantity is zero, the new average is the received unit cost. Product cost cannot be manually changed while stock is on hand; posted supplier purchase costs update it through the purchase workflow. Sales keep the average cost snapshot captured at posting. Inventory valuation remains `stock_quantity * purchase_price`.

### 13.3 Supplier and purchase tables (migration `0008_supplier_purchasing.sql`)

Supplier tables are separate from `customers`, `payments`, `payment_allocations`, and customer balance calculations.

**`suppliers`** mirrors customer profile fields: `id`, `name`, nullable `phone`, `address`, `notes`, `created_at`, `updated_at`, and nullable `archived_at`. Suppliers are archived/reactivated, not deleted.

**`purchases`** contains `id`, unique `purchase_number`, required `supplier_id`, integer `total_amount >= 0`, nullable `notes`, and `created_at`. One immutable cancellation record marks a purchase cancelled; the posted purchase row itself is never edited.

**`purchase_items`** contains `id`, `purchase_id`, `product_id`, immutable `product_name`, nonnegative integer `unit_purchase_price`, positive integer `quantity`, and nonnegative integer `subtotal`. Product and purchase references use restrictive foreign keys. The backend checks multiplication and sum overflow and that purchase total equals the sum of item subtotals.

**`supplier_payments`** contains `id`, required `supplier_id`, positive integer `amount`, `payment_method` (`cash`, `bank_transfer`, or `other`), `payment_date`, nullable `notes`, and `created_at`.

**`purchase_payment_allocations`** contains `id`, `supplier_payment_id`, `purchase_id`, and positive integer `amount`. Multiple immutable rows may connect one payment and purchase so later explicit supplier-credit application can add allocations without editing history. A database trigger and service require both records to belong to the same supplier, prohibit allocation to cancelled purchases, and prevent allocation beyond the payment or remaining purchase balance.

**`purchase_cancellations`** contains one immutable record per purchase: `id`, `purchase_id`, `purchase_number` snapshot, non-empty `reason`, `cancelled_at`, `paid_amount`, and `cancelled_debt`.

**`purchase_payment_allocation_reversals`** contains immutable full reversals of allocations for a cancelled purchase: `id`, `cancellation_id`, `allocation_id`, positive `amount`, and `created_at`. Reversed payments remain in supplier payment history and become unallocated supplier credit; no payment is deleted or edited.

### 13.4 Supplier balance and cancellation invariants

For one supplier, using non-cancelled purchases:

```text
net_balance = total_purchase_amount - total_supplier_payments
amount_due = max(net_balance, 0)
supplier_credit = max(-net_balance, 0)
```

For an active purchase, paid amount is active allocations after reversals; remaining amount is purchase total minus paid amount. Payments may be allocated FIFO or manually across purchases belonging to that supplier. Unallocated payment is supplier credit and is never applied to a new purchase automatically; applying credit is an explicit transaction.

Purchase creation is one `IMMEDIATE` transaction: validate active supplier/products, calculate immutable line snapshots and totals with checked integer arithmetic, insert purchase/items, update product stock and weighted-average cost, append purchase-referenced stock movements, and insert/allocate any initial supplier payment. Any failure rolls all writes back.

Purchase cancellation is one transaction. It requires a reason, reverses each active purchase allocation, appends corresponding stock decreases, recomputes remaining-stock average cost, and adds an immutable cancellation record. It is rejected atomically if the full purchased quantity is no longer on hand or removing its recorded cost would make remaining inventory value negative. Reversed allocations become supplier credit. V1 does not record supplier refunds or purchase returns.

### 13.5 Migration and backup safeguards

- Migration `0008` adds supplier/purchase tables, indexes, and immutable/validation triggers. It does not rebuild existing tables or alter existing customer, sales, payment, or stock rows.
- Before automatic migrations on an existing data-bearing database, the application creates and verifies an online-backup-API snapshot and refuses to migrate if that backup fails. Fresh databases with no user data do not need a pre-migration snapshot.
- Migration tests cover fresh initialization, upgrading a populated version-7 database while preserving its rows, and backup integrity before migration.
- Never copy only the live SQLite main database file while WAL is active.

## 14. Phase 3 additive schema (migrations `0009` and `0010`)

Migrations `0001`–`0008` remain unchanged. Migration `0009_phase3_domains.sql` adds product type, independent origin, stock-unit and tobacco/nuts configuration fields; a milli-DZD cached inventory cost; configurable tobacco bundle records; sale-line type/origin/unit/conversion/configured-price/override/cost snapshots; purchase-line unit/conversion/cost/rounding snapshots; and optional milli-DZD inventory-cost deltas on stock movements. Legacy products retain `standard`/`unit` and an unknown origin. Legacy sale and purchase quantities are copied without reinterpretation. Append-only sale/purchase-item update guards are temporarily replaced only during the transactional snapshot backfill, then restored.

Migration `0010_management_and_flexy.sql` adds:

- `management_security`: one row maximum (`id = 1`), salted PIN hash and iteration count, persisted failed-attempt count, and temporary lock expiry. Plaintext PINs are never stored or returned.
- `management_audit_log`: immutable action, entity, timestamp, before/after JSON, optional reason, fixed `management_pin` authorization method, and neutral `PIN-authorized operator` actor description. It stores no identity.
- `flexy_wallet`: at most one configured opening-balance row.
- `flexy_settings`: one fixed/percentage margin settings row, with fixed margin default 20 DZD and percentage represented in integer basis points.
- `flexy_replenishments`, `flexy_recharges`, and `flexy_recharge_reversals`: immutable activity and reversal records. A recharge keeps face value, margin inputs/result, and cash collected; its reversal separately stores restored wallet credit, actual cash refund, and reversed margin. A unique recharge reference prevents duplicate cancellation.

Nuts quantities are stored in integer grams; tobacco quantities in integer cigarettes; standard units retain their existing meaning. DZD invoice/sale totals remain integer DZD. Special inventory cost and sale COGS snapshots use milli-DZD; `rounding_adjustment_milli_dzd = payable_dzd * 1000 - inventory_cost_milli_dzd` makes any whole-DZD payable versus precise inventory-cost difference explicit. Sale cost is allocated proportionally from current inventory cost with checked integer arithmetic and half-up rounding in milli-DZD. Inventory valuation rounds only after summing milli-DZD values. Existing classifications and historical snapshots are not inferred from product names or rewritten by later configuration changes.

Foreign keys for new bundle and Flexy customer references use `ON DELETE RESTRICT`; reversal references are restrictive and unique. Posted Flexy and audit records have update/delete guards. Cancellation is represented by one append-only reversal. Customer and supplier ledgers remain separate.

### 14.1 Sale cancellation refunds and cash flow

The existing `cash_refunds` table records the actual integer-DZD cash refunded for a sale cancellation in `amount`, with the transaction timestamp in `created_at`. Its unique `cancellation_id` allows at most one refund entry per cancellation; the entry may be partial or zero. Cancellation input records the actual refund amount and cannot exceed the cash allocated to the sale. Dashboard cash paid includes supplier payment outflows, Flexy replenishments, and these actual sale refunds, filtered by the local date of `cash_refunds.created_at`. It never infers a refund from sale total or paid amount. Cash refunds do not create expenses or change historical sales revenue or cost snapshots. No schema migration is required for this behavior.

### 14.2 Manual Flexy transactions (migration `0011_flexy_manual_transactions.sql`)

`flexy_manual_transactions` stores the simplified Flexy workflow independently of the legacy wallet. Each immutable row has an auto-generated unique `id`, non-negative whole-DZD `amount_dzd` and `profit_dzd`, checked `total_collected_dzd = amount_dzd + profit_dzd`, and `created_at`. Rust validates checked integer addition before insert; an audit row is written in the same transaction. The table has no customer or wallet foreign key.

The new table is additive. Existing wallet, settings, replenishment, recharge, reversal, and audit rows remain unchanged. For reporting, new manual profit contributes to Flexy gross profit and new total collected contributes once to cash received. Neither the Flexy amount nor the collected total is ordinary product sales revenue. Legacy recharge margin/cash and reversals retain their existing calculations; legacy replenishments remain in cash paid. Before migrating a populated database, `Database::open` must create and verify its WAL-safe online backup; failure prevents migration.
