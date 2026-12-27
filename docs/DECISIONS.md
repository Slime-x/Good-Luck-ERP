# Decision register

Confirmed requirements are in [REQUIREMENTS.md](REQUIREMENTS.md). The [owner-approved entries](#owner-approval-and-corrections--2026-12-01) govern this checkout. Earlier proposals are preserved below for decision history. Log decisions with date, rationale, affected acceptance tests and approval status.

## Delegated engineering defaults (use unless strong documented reason)
- Tauri 2, React/TypeScript, Rust service layer, SQLite via a maintained Rust library (e.g. rusqlite with bundled SQLite if compatible), Vite, Tailwind/shadcn-style shared components. Choose compatible stable versions and pin lockfiles. No Python service. Verify current official docs and platform dependencies before choosing packages. Use typed IPC contracts; frontend never writes SQL directly. Rust owns financial and stock calculations; static viewer consumes canonical read projections or ported pure logic with shared golden fixtures, not an independent source of business truth.
- Exact integer paisa and bounded scaled material quantities; define rounding (nearest paisa with deterministic tie rule, cumulative rounding to avoid split-payment drift), overflow, nonnegative unit prices/quantities. Negative finished and material stock require explicit confirmation under R04 and D09. Transaction event IDs, foreign keys, indexes, schema migrations, audit history. Append-only audit; posted edit revision, delete void, reversal linked opposite effects; don't physically destroy posted history. Consistent snapshots, staged migration/restore, automated tests. Separate customer-safe print models. Packaging per OS. No real data in code repository.
- Dispatch-time estimated cost snapshot (including colour overrides, editable) preserves old sales. This is standard/estimated costing, not actual FIFO/weighted-average inventory valuation. Negative stock allowed; keep optional opening/production cost history for future features. Do not call margin actual net profit.

## M04 owner protocol · 2026-12-03

The owner authorized M04a from published M03. The protocol confirms physical packed, unpacked and damaged counts. Unpacked pairs stay unpacked at any quantity. Opening stock and physical counts use no additional cartons, and neither affects production or purchases. The count service stores the actual nonnegative quantities and the signed difference with a mandatory reason. Confirmed negative book stock from operational shortages remains part of its approved future workflows. [Packing and count rules](ARCHITECTURE.md#packing-and-stock-rules).

R06 and R10 establish opening customer dues, with an optional historical cost, and R08 and R10 establish opening supplier dues. D09 approves supplier advances for the later payment workflow. Opening advances depend on owner-confirmed migration treatment for existing prepaid balances, including whether to enter them and how to handle a party with both a due and an advance. The schema distinguishes due and advance and the M04a posting contract accepts opening dues. [Opening account schema](DATABASE.md#m04a-opening-accounts-and-inventory).

After the M04e report, the owner approved M04 for continued development and publication subject to the full technical verification gate. Final owner-operated acceptance is deferred to the M15 pilot when the ERP workflows are interconnected. Automated, native GUI, database integrity and regression testing remain required. [M04 publication record](STATUS.md#m04-publication-and-owner-approval).

## M05 owner protocol · 2026-12-04

The owner authorized M05a from published M04. D01–D02 continue to govern physical packing by article and colour. D06 permits historical corrections while keeping new production on active variants. D09 requires explicit confirmation of negative carton stock and keeps the recommended minimum independent. The staged protocol requires a stop after M05a and explicit authorization for M05b–M05d after a change to High reasoning. M05e requires a separate authorization after returning to Very High reasoning. Final owner-operated acceptance remains scheduled for M15.

The service binds the posting review to the data revision and records shortage confirmation with the production audit. An opening establishes stock before its operational movements. A backdated physical count that would create or worsen a downstream carton shortage returns a reconciliation error. The count can be posted once the affected production or carton history is reconciled. [Production reconciliation and IPC](DATABASE.md#m05a-production-and-stock-reconciliation).

The owner subsequently authorized M05b–M05d in order. The production period presets run through the current Nepal business date. The week starts on Sunday. Month and year use the selected BS or AD calendar. Production uses the existing audit and stock rules. Wage settlement remains scheduled for M09.

The owner authorized M05e for technical verification and scoped fixes. Personal end-to-end acceptance remains deferred to M15. The owner subsequently approved M05 for continued development and authorized publication of the verified checkpoint to GitHub `main`. M06 awaits separate authorization.

## Original proposed business defaults

This table and the M00 preflight below preserve the proposals as presented. Use the [owner-approved decisions](#owner-approval-and-corrections--2026-12-01) for current rules and unresolved details.

| ID | Default / issue | Why and safety boundary |
|---|---|---|
| D01 | Fixed packing mode per article, boxed 20 or loose 30; each article has one mapped big-carton material SKU (same SKU may be reused by articles if physically same). Default boxed. | Reconciles immutable carton capacity with later two packing modes. If owner needs same article in both modes, model packing variants/lots and do not merge carton counts blindly; decide before schema. Confirm whether physical cartons differ. |
| D02 | Carry production remainders per article-colour across production entries, not based on saleable balance after dispatch. Example 210 boxed pairs uses 10 cartons, next 10 same variant uses 1. Opening stock not charged again; dispatch never consumes big cartons. Small individual shoe boxes manual unless explicitly requested otherwise. | Avoid double counting or losing remainder pairs. Production edit/void needs deterministic recompute and signed material adjustments; preserve audit. Rare physical discrepancies corrected manually. Decide whether remainder pooling across colours is permitted (default no). |
| D03 | Customer estimated realised margin = allocated cash / eligible face value × estimated gross margin, rounded cumulatively per obligation; waiver is not cash. For settlement, account for unrecovered allocated cost on waived amount; final realised margin after full settlement equals actual cash retained minus estimated cost. Example 95k face/75k cost: 47.5k cash => 10k; 90k cash + 5k waiver => 15k final. | Confirm waiver recognition timing (default at settlement business date), partial returns, refunds, credits and advance allocation recognition date (default applied-to-sale date; cash receipt remains original date). Unknown cost produces unknown margin with known/unknown breakdown. Do not treat this management metric as statutory revenue recognition. |
| D04 | FIFO by business date then immutable sequence; manual allocations only to eligible existing obligations, no over-allocation. Advances automatically apply to new obligations unless manual override. Reallocation on backdating/edit/void previews impact and preserves cash history; explicitly confirm changes to manual allocations. | Avoid double counting and lost payments. If complex mutation cannot safely reconcile, reject with actionable explanation rather than partially write. |
| D05 | Linked returns default original selling price, manual override with reason. Sellable return reverses proportional original estimated cost; damaged return separately records original cost as loss or retains cost until disposition (proposed retain cost in margin until repaired/write-off policy approved). Paid return creates advance/credit; refund is separate actual cash outflow. Unlinked legacy returns require explicit credit and cost known/unknown. | Need exact damage/recovery/credit/rounding rule before returns milestone. Require golden tests for fully and partially paid returns, discounts and refunds; no invented cost or silent loss. |
| D06 | Archived article/colour can be selected only for returns/corrections and explicit sell-through of remaining stock (warn), not new production. | Preserve history and allow legitimate stock clearance. |
| D07 | Calendar: canonical AD business date with verified BS conversion; default fiscal ref year is BS fiscal start year suffix, separate type counters; custom fiscal setting versioned for future refs only and cannot collide with old refs. Reject future posted dates unless owner approves. “To current” starts from most recent transition to no outstanding due (including advance), show brought-forward balance. | Owner can confirm numbering/date policy at M02; never renumber existing posted rows. |
| D08 | Customer branch default designated collection branch; prices per customer+article (not per colour for now). Regional report includes shared debt exactly once, assigned to designated collection location. | Owner accepted shared ledger and designated location. |
| D09 | Supplier partial payments, advances, optional returns/adjustments with signed payable ledger; receipt total-only mode leaves individual cost unknown, no forced allocation. Material stock negative after explicit warning if actual shortage recorded; manual quantity correction with reason. | Supplier return/advance rules not specified in detail; implement only lightweight agreed subset, defer unsupported complex cases instead of guessing. |
| D10 | Employee cash payment separate from settlement coverage. Partial/advance recorded without changing unpaid rows; selected rows explicitly marked paid. No wage rate calculation; paid correction warns. Packing cash amount deduct once from realised margin on payment date; other wage cash payments visible but not deducted again. | Owner confirmed. Net cash profit label must explicitly say estimate less packing payments only, not full net income. |

## Open gates before owner review
M00: approve D01–D02 in particular. They reconcile the only unresolved packing/capacity ambiguity. Also approve D03–D04 and D07 before accounting/schema assumptions become hard to change; D05 before return implementation; D09 before supplier edge cases. Owner may delegate defaults explicitly. Keep uncertain cases visible, no endless interview. Exact implementation choices not requiring business approval may be recorded by Codex. Dates and decisions made later append here, never overwrite history without trace.

## M00 owner review — 2026-12-01

This section records the proposals as they were presented. The approval and corrections below resolve or supersede them.

### Confirmed requirements used in the review

The requirements, roadmap and acceptance cases agree on pairs as the finished-stock unit, opening entries kept apart from regular activity, automatic big-carton usage at finished production, separate sellable and damaged stock, and a warning before confirmed negative finished stock. Dispatch preserves costs and prices. Cash receipts, allocations, advances and waivers have distinct effects. Opening cost can be unknown. The customer has one ledger across branches (D08), and packing cash is deducted once in a separate estimate with explicit wage coverage for shoes and uppers (D10). Audit and correction must account for stock, balances, margins and allocations together. The open items below affect how to implement these rules. [Requirements](REQUIREMENTS.md), [acceptance cases](TEST_CASES.md).

### Proposals presented for M00 approval

| Decisions | Proposed behavior for owner approval | When it affects the work |
|---|---|---|
| D01–D02 · Packing | Pick one fixed mode for each article, boxed 20 or loose 30, and map it to one big-carton material item. Tell us whether boxed and loose packing use the same physical carton, and whether any article must use both modes. Default boxed. Carry unpacked production pairs forward by article and colour, independently of sales. For 210 boxed pairs, consume 10 cartons and carry 10 pairs. The next 10 of that colour consume another carton even if a dispatch took 10 loose pairs in between. If the factory instead tracks which unpacked pairs were dispatched, choose that explicitly because it changes the stock model. Keep small shoe boxes manual. | Decide the fixed-mode model before M03. Carry and correction behavior affect M05 and M08 (AC04, AC07–09, AC13, AC16). |
| D03–D04 · Receipts, waivers, advances | Apply receipts to eligible debt as of the receipt business date, oldest business date then immutable sequence. Allow deliberate manual allocations, with confirmation before a correction changes them. Excess cash becomes an advance. When applied later, it affects the sale margin on the application date, while the cash remains on the original receipt date. For a positive-face obligation before returns, recognise the estimated cost for the share cleared by cash or waiver. Recognise the waiver effect on its settlement date. An example and the exact proposal appear below. | Agree before wiring dispatch to accounts. M06–M08 (AC03, AC09, AC11–13). |
| D07 · Calendar, references, reports | Use AD business dates internally, show BS by default, and derive the day for future-date validation in Nepal time. Allow reconciled backdates and reject future posts. Default fiscal references to the BS fiscal start-year suffix with separate type counters. Apply revised fiscal settings to newly issued refs and keep them unique, including if a displayed suffix is reused. Keep posted refs on correction. Treat the most recent transition from positive due to zero due or an advance as the start of “To current,” include the brought-forward balance, and show full history if the ledger has never made that transition. | Decide fiscal behavior before M02 (AC02). Confirm the report interpretation before M11 (AC17). |

Proposed D03 calculation for an obligation with original face value `F > 0`, known estimated cost `K`, cumulative allocated cash `C` (including applied advances), and cumulative waiver `W`, with `C + W <= F`. Round `C − K × (C + W) / F` to the nearest paisa, with ties away from zero. Each entry records the difference from the previous rounded total so splitting a payment preserves the same cumulative margin. Rs 47,500 allocated on a Rs 95,000 sale with Rs 75,000 estimated cost realises Rs 10,000. A total of Rs 90,000 paid plus Rs 5,000 waived settles it and realises Rs 15,000. Unknown cost stays unknown. A confirmed zero-total dispatch would be settled at posting with no cash or receivable and show its known cost as an estimated loss on that date. Confirm zero-total handling with D03. Return-driven adjustments belong to D05 below.

### Details raised at preflight

| Decision | Remaining choice and recommendation | Gate |
|---|---|---|
| D06 · Archived variants | Confirm whether staff may explicitly sell through existing stock with a warning. Allow returns and corrections on historical variants and keep new production on active variants. | M03–M06 archive and selection behavior (AC04, AC08–09). |
| D09 · Material shortages | Agree whether to allow negative material levels after explicit confirmation. The proposal covers automatic big-carton deductions and manual material use so the actual transaction can be recorded even when the book count is short. Keep low-stock alerts separate from this confirmation. | M05 for cartons and M10 for other materials (AC07, AC16). |
| D05 · Returns, damage and refunds | For a plain linked return, recommend applying the credit to unpaid amount first and releasing previously allocated cash as customer advance up to the remaining credit. A refund is a separate recorded cash outflow from that advance. For a sellable return, reverse the proportional original estimated cost. For a damaged return, recommend keeping the original estimated cost in margin and using the damaged stock bucket. Confirm disposition/recovery treatment separately. For legacy returns with no dispatch, require explicit credit and keep original cost unknown unless supplied. Decide how to handle returns against waived amounts or credits above the remaining due and allocated cash, and how to round and date the adjustments. | M08 (AC13). Keep any case without an approved rule out of posting. |
| D09 · Supplier edge cases | R08 establishes purchase quantities, one of two amount modes, payments and payable history. For the first supplier workflow, recommend applying payments up to outstanding due, leaving line costs unknown for total-only receipts, and deferring supplier advances and returns until their rules are approved. | M10 (AC16). |

These proposals were awaiting approval at the initial review. The entries below record the owner's decisions and the details that remain open at later milestones.

## Owner approval and corrections — 2026-12-01

The owner approved Tauri 2, React, TypeScript, Rust, SQLite, Vite, Tailwind CSS and shadcn-style components. The decisions below take precedence over earlier proposals. See [acceptance cases](TEST_CASES.md) for the expected examples.

| ID and status | Approved rule | Affected work |
|---|---|---|
| D01 · Approved with clarification | Each article has one fixed mode. The default is boxed (20 pairs with individual shoe boxes). Loose mode is 30 pairs without individual boxes. The two big cartons are physically different and must have separate material SKUs. Map the article to its matching SKU, keep capacity fixed after creation, and preserve the original packing configuration in transaction history. | M03–M06, AC04, AC07–10 |
| D02 · Approved with correction | Finished production consumes big cartons. Track physically packed and unpacked stock by article and colour. Unpacked pairs carry forward only while still on hand. For a boxed variant, produce 210 pairs, dispatch the 10 unpacked pairs, and produce 10 more twice. The four postings consume 10, 0, 0 and 1 big cartons respectively. Opening inventory uses no additional cartons. Dispatch uses no new cartons. Track shoe boxes, tape, stickers, paper and other supplies through manual consumption. The architecture defines proposed handling for mixed dispatch, opening, corrections, returns and negative stock. | M04–M08, AC06–09, AC13, AC16 |
| D03 · Approved | Use the cumulative proportional calculation documented above for obligations before returns. Recognise waivers on the settlement date and applied advances on their allocation date. Record actual cash separately. A posted zero-total dispatch recognises its known cost as an estimated loss on the dispatch business date. Preserve unknown cost as unknown. Manufacturing wages are already included in estimated production cost except for packing department wages. | M06–M08, AC02, AC09, AC11–14 |
| D04 · Approved | Allocate eligible debt in FIFO order by business date and immutable sequence, with optional manual allocation. Apply advances to future obligations automatically with a manual override. Preserve actual cash history and preview affected allocations on correction. Require confirmation to change a manual allocation. | M06–M08, AC03, AC11–13 |
| D05 · Ordinary returns approved | Default to original selling price and record the reason for an override. Reduce outstanding debt first, record remaining eligible credit as a customer advance, and record a refund as a separate cash outflow. Reverse the corresponding original estimated cost for sellable returns. Keep damaged items in damaged inventory with the original estimate retained until approved recovery or write-off. Preserve unknown cost as unknown. | M08, AC13 |
| D06 · Approved | Allow explicit sale of remaining archived stock after a warning. Block new production. Keep historical reporting, returns and corrections available for archived articles and colours. | M03–M06, AC04, AC08–09 |
| D07 · Approved | Use Gregorian business dates internally and display BS by default with an AD switch. Use Nepal time for validation. Default to the Nepali fiscal year with configurable settings and separate type reference sequences. Keep posted references on correction. Allow reconciled backdating with warnings, reject future posts, and start “To current” at the most recent positive-to-zero-due/advance transition with brought-forward balance. Use full history if no such transition exists. | M02 and M11, AC02, AC17 |
| D08 · Reconfirmed | Keep one customer ledger and count it once under the designated collection location for regional reports. | M03 and M11, AC04, AC17 |
| D09 · Approved with addition | Support supplier purchases, partial payments, outstanding balances and supplier advances. Keep total-only and individual-material-price purchase modes. Allow negative material stock after explicit confirmation, including for automatic carton consumption, with a separate low-stock alert. Defer complex supplier returns and unsupported adjustments. | M05 and M10, AC07, AC16 |
| D10 · Reconfirmed | Record actual department payments manually. No per-pair wage-rate calculation. Partial payments and advances leave production settlement to an explicit operator action. Packing payments are independent of quantities. Deduct actual packing payments once from realised estimated margin without deducting shoe and upper wages again. | M09, AC14 |

### Details to settle before implementation of the affected case

- **D02.** The [packing plan](ARCHITECTURE.md#packing-and-stock-rules) defines deterministic defaults for classifying opening stock and count corrections, fulfilling mixed dispatches, handling shortages, and classifying returns. Confirm these details before implementing each affected stock path. The approved four-posting example is the required baseline.
- **D05.** Before affected M08 work, confirm returns after previous waivers, excessive credits, damaged-stock recovery/write-off, and the distribution and timing of return-driven margin adjustments. Confirm how a linked credit is routed when multiple invoices are outstanding. The ordinary return rules above are approved.
- **D09.** Supplier advances are in scope for M10. Confirm the method and effective date for allocating advances to later bills. The plan uses a distinct cash event and an explicit allocation as its initial proposal. Approve rules separately before enabling complex supplier returns or adjustments.

The owner approved prerequisite installation in principle and then separately approved executing `sudo pacman -Syu --needed webkit2gtk-4.1 nodejs-lts-krypton npm rustup` after reviewing the full system update and package changes. [Setup procedure](M00_SETUP.md#after-approval).

## M01 scope and shell choices · 2026-12-01

The owner confirmed M00 at `92a1bd0` and authorized M01 only. The shell groups planned desktop areas in the sidebar and module picker. It keeps Overview open and restores the open tabs and selected theme within each WebView origin. The initial theme follows the system. Below 761 CSS pixels the sidebar gives way to the module picker. These choices affect workspace navigation and presentation.

The installed Oxlint binary exited with an illegal instruction during the Linux check. ESLint 10 with TypeScript and React Hooks rules is the project linter. The locked TypeScript 6.0 release satisfies the linter parser’s supported range. The local Rust and frontend build commands are recorded in [architecture](ARCHITECTURE.md#development-and-verification-commands).

The owner selected Obsidian for M01 dark mode. Its background is `#09090B`, sidebar `#111113`, cards `#18181B`, borders and selected surfaces `#27272A`, primary text `#FAFAFA`, muted text `#A1A1AA`, and interactive accent `#D4D4D8`. The accent also identifies keyboard focus and the current sidebar module.

The owner requested the Obsidian treatment for light mode as well. The paired light palette uses a `#FAFAFA` background, `#F4F4F5` sidebar, white cards, `#D4D4D8` borders, and `#E4E4E7` selection fills. Primary and muted text use `#18181B` and `#52525B`. The `#27272A` accent carries through to actions, focus and selection markers.

The owner approved M01, including both Obsidian themes, and authorized publishing the verified checkpoint to GitHub. M02 requires separate authorization.

## M02 foundation choices · 2026-12-01

The owner approved the M01 checkpoint at `ccc9028` and authorized M02 only. D03 and D07 govern the exact-value and calendar services.

- Material values use six decimal places as delegated engineering precision. Paisa and pairs use signed 64-bit integers with sign checks where required. Intermediate arithmetic and ties-away-from-zero rounding follow the approved D03 calculation.
- Calendar conversion ships the three published BS years 2081–2083 and rejects other years. Fiscal configuration changes the recurring BS start month and day. Counters share their high-water mark by type prefix and displayed suffix across policy versions, including after a restore. This preserves each previously issued number even when older records are recovered.
- Restore uses the staged SQLite image and returns the pre-restore recovery copy. The recovered data revision is the selected image's revision. M12 will refresh exports after restore and handle user-facing recovery of photos, settings and external-drive backups. M02 exposes local managed snapshot creation and keeps replacement in the Rust service.

See [database implementation and limits](DATABASE.md).

### M02 owner review · calendar coverage

The owner requested reliable coverage through at least 2100 BS and excluded approximations. This review extends the contiguous range to 2063–2083 BS. The 2084–2100 portion remains pending authoritative calendar data. The conversion table uses fixed per-year Gregorian anchors so adding verified years preserves every existing mapping and posted date. A saved fiscal policy remains readable and restorable when a newly covered year lacks its recurring start day. Issuing a new reference for that fiscal year requires a valid policy. [Evidence and extension procedure](DATABASE.md#calendar-evidence-and-updates)

On 2 December 2026 the owner approved M02 with the current coverage limit and authorized publication to GitHub main. The owner confirmed that later calendar mappings must come from verified sources. [CAL-01](ROADMAP.md#cal-01--production-calendar-readiness) tracks calendar extension, an advance expiry warning and a safe update procedure before production deployment. Unrelated development milestones retain their own approval gates.

## M03a foundation choices · 2026-12-02

The owner authorized the database and service stage only after the published M02 checkpoint at `b4470dd`. D01, D06, D08 and D09 continue to govern the catalogue, supplier and customer relationships. M03b–M03d and M03e require separate authorization in sequence.

- Schema 3 seeds one stable carton material for each of the two approved modes and a shared carton measurement unit. Display labels and minimum thresholds can be revised. The unit and assignments are fixed to protect future consumption. The designated customer collection location has its own foreign key, and branches can each refer to a location independently.
- Master writes use the existing global data revision, idempotency check and append-only audit with before/after state and optimistic revision checks. Archived master identities remain available for history. Unique article/PAN keys stay reserved while the corresponding record is archived. A customer can assign a fresh active price after archiving an earlier override.
- Product photographs use bounded, normalized PNG blobs in SQLite. This gives one consistent backup for catalogue data, historical references and photo bytes. M12 will review storage growth and the existing snapshot cap. [Database schema and lifecycle](DATABASE.md#m03a-master-data).

## M03 workspace choices · 2026-12-02

The owner authorized M03b–M03d in sequence. Catalogue, locations and parties use the existing M03a models and revision checks. Record tabs persist UUIDs in the workspace preferences and load their labels from the database. Drafts are kept in memory and ask for confirmation when discarded. An explicitly created inline location is a committed reusable record, so it remains available if the parent form is cancelled. The browser converts supported JPEGs to validated PNGs locally. The supplier form initially selects Business and lets the operator select Individual or Miscellaneous. The approval gate for M03e remains separate.

## M03e review choices · 2026-12-02

The owner authorized the independent M03 review. Backup verification now checks the relationship between current master state, audit history, duplicate keys and managed photo bytes. The database schema remains at version 3. Historical catalogue searches include archived colour names when the archived records are in view. Save uses the revision captured at the start of an edit. The [manual acceptance checklist](DATABASE.md#manual-m03-acceptance-on-linux) covers the owner review.

## M03 navigation follow-up · 2026-12-02

The owner approved M03 functionality and asked for browser-style workspace history before the checkpoint commit. History spans the current session and can restore a closed destination by its existing tab ID. Startup restores the existing open and active tabs. New visits after Back discard the forward branch. Native mouse buttons and Alt+arrow use the workspace reducer. A modal editor preserves its draft when those inputs arrive.

## M06a dispatch foundation · 2026-12-05

The owner authorized M06a from the published M05 checkpoint and directed it to follow the documented mixed dispatch, carton opening and shortage rules. D01–D02, D03–D04, D06–D08 apply. Delivery branches share the customer UUID's ledger. D06 sell-through is limited to remaining sellable stock and requires confirmation. D03 records the known estimated loss on a zero-value dispatch on its business date.

M06a stores physical deficits as shortage pairs in the stock projection. Confirmed deficits stay separate from physical cartons, unpacked pairs and damaged stock. Counts reconcile the deficit to actual stock. Subsequent production clears the deficit from new pairs before packing. Dispatch references use the approved `D` prefix. The service allows confirmed backdates after affected stock and account activity and defers reconciliation of earlier dates to M08. Opening dues remain effective, and application of advances stays with the M07 receipt and allocation work. [Dispatch database contract](DATABASE.md#m06a-dispatch-and-customer-obligations).

## M07a customer accounting foundation · 2026-12-05

The owner authorized M07a from published M06. D03–D04, D07–D08 and AC11–12 govern the services. Receipt and settlement events use fiscal prefix `P`. Cash stays on the original receipt date. Advance application and waivers use their allocation and settlement dates respectively. Settlement requires explicit allocation and waiver confirmation. A dispatch override can hold all available advance or apply a specified amount. Existing customer identities remain valid for settling their accounts after archive. M04's due-only opening workflow remains in effect.

Confirmed receipt backdates can clear debt eligible on the receipt date when later financial effects remain valid. Backdates that require advance or receipt reallocation and changes to customer openings after receipt or waiver activity require M08 reconciliation. Owner-operated acceptance remains deferred to M15. M07b–M07d require separate authorization at High reasoning. M07e requires authorization at Very High reasoning. [Technical contract](DATABASE.md#m07a-customer-accounting).


## M07b–M07d authorized continuation

The owner authorized M07b, M07c and M07d in sequence and deferred the independent M07e review until separate authorization. Payment and waiver entry use the approved M07a accounting rules. Selected account periods use inclusive business dates with balances brought forward from earlier events. Dispatch margin stays separate from realised margin. The printable ledger and “To current” workflow remain scheduled for M11. [Milestone handover](STATUS.md#m07bm07d--authorized-sequence).

## M07e accounting review · 2026-12-08

The owner authorized M07e on the verified M07a–M07d worktree. D03 still recognises a known cost loss on a zero-total dispatch. A zero opening balance carries no realised margin. Changing a payment date keeps previously entered manual allocations in the draft until the operator explicitly clears rows that became ineligible. Schema 8 seals the original receipt input and allocations for backup verification. Personal end-to-end acceptance remains scheduled for M15. [Review evidence](STATUS.md#m07e--independent-accounting-and-release-review).

## M07 owner approval · 2026-12-15

On 15 December 2026 the owner approved M07 for continued development and authorized publication of the verified checkpoint to GitHub `main`. Owner-operated acceptance remains deferred to M15. M08 requires separate authorization. [Publication handover](STATUS.md#m07--owner-approval-and-publication).

## M08a preflight · 2026-12-15 · Awaiting owner decisions

The owner authorized M08a from published M07. D05 already approves original-price credit with a reason for overrides, debt before eligible advance, a separate actual cash refund, reversal of original estimated cost for sellable returns, and retention of damaged cost pending disposition. D02 and the M08 protocol require physical stock classification and no automatic use of new carton supplies on intake. D03 defines margin before returns. D04 requires explicit confirmation of any change to a manual allocation. The examples below use synthetic NPR amounts. Each recommended treatment awaits owner approval.

| ID and open rule | Factory example and alternatives | Recommended treatment and resulting effects |
|---|---|---|
| M08-01 · Previous waivers | A Rs. 95,000 invoice cleared with Rs. 90,000 cash and a Rs. 5,000 waiver. On a Rs. 19,000 return, either recalculate the historical waiver, attribute some of it to the returned goods, or defer. | Defer waived-obligation returns until there is a rule for assigning the waiver. Keep the original waiver, stock, customer balance, cash and margin as posted while the return is unresolved. |
| M08-02 · Credit exceeds eligible debt and cash | Of a linked Rs. 10,000 sale, Rs. 4,000 remains unpaid and Rs. 6,000 was paid. The operator proposes a Rs. 12,000 return credit. Either cap with an explicit revised quote, treat the difference as separate goodwill, or reject it. | Require a revised credit within the remaining eligible sale value and cash. The largest eligible credit here is Rs. 10,000. An approved return at that amount restores the classified stock, reduces due by Rs. 4,000 and creates a Rs. 6,000 cash-backed advance. Actual cash changes only on refund. Margin follows M08-05. |
| M08-03 · Multiple obligations | An older invoice has Rs. 8,000 due. The returned sale has Rs. 4,000 due and Rs. 6,000 paid. Allocate the Rs. 10,000 credit to all debt FIFO, restore the source sale first, or have the owner pick. | Reduce the source debt by Rs. 4,000, then apply up to Rs. 6,000 of released original cash to other eligible debt in D04 FIFO order, then retain any residual as an advance. The older invoice ends with Rs. 2,000 due. The returned stock is recorded once and receipts stay at Rs. 6,000. Recognise margin adjustments on the return date. |
| M08-04 · Existing shortage and later damaged disposition | Twenty boxed pairs come back loose while the variant has a 5-pair book shortage. Either record the full physical intake and reconcile the shortage separately or use five returned pairs to clear the shortage. Ten damaged pairs might later be repaired, discarded or held for a decision. | Apply the required physical classification and consume no cartons on intake. Leave the existing shortage for production or an audited count, preserving all 20 unpacked pairs in the intake record. Keep damaged cost and defer recovery and write-off until their quantity, cost and margin treatment is approved. The physical classification leaves credit, cash and receivables to the separate financial rules. |
| M08-05 · Return-driven realised margin and timing | A Rs. 95,000 sale cost Rs. 75,000 and is fully paid. Twenty sellable pairs are credited Rs. 19,000 with Rs. 15,000 of cost recovered. Alternatives are restating the old allocation periods, adjusting at return, or adjusting at refund. | Keep the original Rs. 20,000 realised margin and post a Rs. −4,000 adjustment on the return date. Use revised face and estimated cost with D03 cumulative rounding and eligible remaining allocations. The sale ends with Rs. 76,000 net face, Rs. 60,000 net cost and Rs. 16,000 realised margin. Due stays zero, Rs. 19,000 goes to advance if there is no other debt, and actual receipts stay Rs. 95,000. For a damaged return of the same size, retain the full Rs. 75,000 estimated cost, giving Rs. 1,000 margin when fully settled. Record a later Rs. 19,000 refund as cash out and an advance reduction on its actual business date, with zero further sale-margin change. For a fully credited, zero-net-face sale, recognise any known retained cost as loss. |
| M08-06 · Legacy returns | The factory accepts 20 pairs from a paper sale for which the ERP has no dispatch or reliable cost record. Options are defer all legacy returns, issue unrestricted credit, or allow documented credit against debt. | Allow an explicitly identified customer and variant, physical classification, credit, reason, and optional supported historical cost. Limit the credit to eligible outstanding debt FIFO pending a rule for legacy cash provenance. The debt falls by the allowed credit, stock goes to the recorded bucket, unknown cost stays unknown and the return creates no cash receipt, refundable advance or invented sale. Report the return and any known cost recovery separately on its business date. |
| M08-07 · Historical corrections and manual allocations | A Rs. 60,000 receipt should have been Rs. 50,000. It first paid Rs. 40,000 automatically and later funded a Rs. 20,000 manual allocation. Alternatives include retroactive replay, adjusting the present day, or carrying an unsupported negative balance. | For a historical error, replay from the corrected business date and original sequence, preserving eligible manual instructions and re-running FIFO. Ask for approval of specific replacement allocations or reject when they cannot be preserved. In the example, preserving the first allocation leaves only Rs. 10,000 for the manual one. Once approved, replay restores Rs. 10,000 due and recalculates margin on affected business dates, with the original audit still available. No new cash outflow occurs. A genuine current refund remains a separate cash event. Apply analogous replay to stock and carton effects, with the original transaction identity retained. |

## M08a owner approval · 2026-12-15

The owner approved all seven recommendations in the M08a preflight. M08-01 defers returns against previously waived obligations. M08-02 rejects excess linked credits and requires revision to the eligible amount. M08-03 applies relief to the original due first, then routes released original cash FIFO before retaining the remainder as a cash-backed advance. M08-04 preserves actual packed and unpacked intake, damaged pairs and existing shortage, with no intake carton consumption. Damaged recovery and write-off remain deferred. M08-05 recognises changes to cumulative estimated realised margin on the return business date and accounts for a later actual refund separately. M08-06 allows reasoned legacy returns against eligible debt with supported or unknown historical cost. M08-07 approves historical replay with preserved manual choices or explicitly confirmed replacements. [Factory examples and full treatments](#m08a-preflight--2026-12-15--awaiting-owner-decisions).

M08a uses separate `RET`, `REF` and `COR` fiscal reference sequences for returns, refunds and financial receipt corrections. A return releases the latest contributing original receipt amounts first to preserve older allocation history where possible. Other eligible debt receives this cash in D04 FIFO order. A later dispatch consumes unused advance amounts from an original receipt in creation order. Refunds consume the selected return's remaining advance; the original receipt and every release, allocation and refund stay traceable. [Database contract](DATABASE.md#m08a-return-refund-and-replay-write-contracts).

## M08 development checkpoint approval · 2026-12-17

The owner approved the verified M08 functionality for continued development and publication to GitHub `main`. Full historical-correction acceptance remains open. [CORR-01](CORR-01.md) records five release-blocking limitations and must be resolved before final production release and real-data migration. Waived-obligation returns and damaged-stock disposition remain the separate approved business deferrals under M08-01 and M08-04. Personal end-to-end acceptance remains deferred to M15. The owner subsequently authorized M09a under the staged M09 protocol.

## M09a authorization and D10 implementation · 2026-12-18

The owner authorized the wage payment and settlement foundation only. M09b–M09d require explicit authorization and High reasoning. M09e requires separate authorization and Very High reasoning. Owner-operated end-to-end acceptance remains at M15.

M09a records actual cash with `WAGE` references and explicit production coverage with `WSET` references. The coverage is evidence for the reviewed version of each production record. Changing that version requires acknowledging the affected coverage. The replacement needs its own confirmation of coverage. An erroneous payment correction or reversal preserves the original reference and audit and changes the effective payment projection. A linked payment version stays visible in the historical settlement, which records a separate production decision. [Database contract](DATABASE.md#m09a-department-wage-payments-and-settlements)

## M09b–M09d authorization

The owner authorized the Shoes and Uppers wage workspace, then Packing, then production and financial integration. The approved treatment in D10 still governs all projections. Current coverage appears with effective production. Historical coverage and corrections retain their reviewed records. M09e requires separate owner authorization.


## M09 development checkpoint approval

The owner approved M09 as a verified development checkpoint and authorized publication to GitHub `main` with commit message `Verify M09 department wages and production settlement`. CAL-01 and CORR-01 remain mandatory production release requirements. Personal end-to-end acceptance remains at M15. M10 awaits separate authorization.


## M10a authorization and D09 allocation rules · 2026-12-18

The owner authorized M10a from the published M09 checkpoint. This approval resolves the earlier D09 allocation proposal. Use FIFO against eligible supplier obligations including opening dues, and allow manual selection. Cash above eligible debt creates an advance. Later purchases create their full payable. Apply an advance explicitly with an identified payment, purchase, amount and business date. Preserve original cash, allocation dates and audit history. Keep historical opening advances out of the posting contract. Complex supplier returns, refunds and unsupported historical adjustments remain deferred.

M10a follows the existing nearest-paisa calculation for individual line prices and keeps total-only line costs unknown. Each advance-application posting uses one payment and one purchase so both source revisions remain visible. M10a supports same-date audited replacement and void where stock and supplier dependencies permit. New purchases use active suppliers. Payments and advance applications can settle existing accounts for archived suppliers. New material lines and replacement lines use active materials and the recorded catalogue unit. Existing archived material movements remain available for review and an eligible void. See the recorded historical limitations before any future expansion. [M10a status](STATUS.md#m10a--supplier-and-material-domain-foundation) · [CORR-01 dependencies](CORR-01.md#m10a-supplier-and-material-dependencies)

## M10b–M10d authorization · 2026-12-19

The owner approved the verified M10a foundation and authorized M10b, M10c and M10d in sequence, with verification and documentation before each transition. Stop after M10d for owner review. M10e requires separate authorization and Very High reasoning. The M10 interfaces use the approved D09 accounting and shortage rules. [Workspace checkpoints](STATUS.md#m10bm10d--authorized-sequence)

## M10e authorization · 2026-12-19

The owner authorized independent M10e verification and fixes for defects found during that review. The manual payment editor requires an explicit decision when a date excludes a selected obligation. The supplier ledger uses the selected calendar consistently for its effective dates. The existing D09 allocation, pricing and shortage rules and the CORR-01 refusal rules govern these flows. CAL-01 and CORR-01 remain production release requirements. The authorization ends at M10e and excludes committing, pushing and beginning M11. [Verification report](M10E_VERIFICATION.md)

## M10 development checkpoint approval · 2026-12-20

The owner approved the verified M10 development checkpoint and authorized committing and pushing `Complete M10 suppliers, materials and payable accounting` to GitHub `main`. CAL-01 and CORR-01 remain mandatory production release requirements, with CORR-01 also gating real-data migration. Personal end-to-end acceptance remains deferred to M15. M11 awaits separate authorization. [Checkpoint review](STATUS.md#m10-development-checkpoint-approval)

## M11 owner protocol · 2026-12-20

The owner authorized M11a from published M10 and required a stop with a change to High reasoning before M11b. M11b–M11d follow in order when authorized, with a separate Very High review gate before M11e. D03–D10 continue to govern report figures. The M11a contract resolves the D07 “To current” transition in effective business-date and event order, including same-day brought-forward activity. Fiscal report windows use the current saved recurring boundary, while posted references retain their original fiscal policy. Regional reporting follows D08's designated collection location. [Reporting contracts](DATABASE.md#m11a-report-contract-version-1)

The owner approved the verified M11a checkpoint and authorized M11b, M11c and M11d in order with verification between stages. Publication, M11e and subsequent milestones remain separate gates.

M11d pins jsPDF 4.2.1 in the npm lockfile for local PDF generation. Canvas supplies PNG pages and draws Unicode text runs where the PDF's standard Latin font lacks characters. One paginated layout controls both outputs. Export uses an application-managed report directory and returns its path in the preview after a successful save. Customer-facing selection is an allowlist projection. [Report rendering architecture](ARCHITECTURE.md#m11bm11d-reporting-workspace-and-documents)

The owner authorized M11e independent verification, including defect fixes and regressions. The verification applied the existing D03–D10 financial rules. Its authorization ended at verification of the development checkpoint. [Independent verification report](M11E_VERIFICATION.md)

## M11 development checkpoint approval · 2026-12-21

The owner approved M11 as a verified development checkpoint and authorized committing and pushing `Complete M11 dashboard, reporting and document exports` to GitHub `main`. CAL-01 and CORR-01 remain mandatory production release requirements. CORR-01 also gates real-data migration. Personal end-to-end acceptance remains deferred to M15. M12a was separately authorized after publication. [Checkpoint review](STATUS.md#m11-development-checkpoint-approval)

## M12a foundation choices · 2026-12-21

The owner authorized M12a only after publication of M11. The five-stage gate in the roadmap supersedes the earlier single M12 checkpoint. SQLite remains authoritative and the M11 projections supply workbook report values. The local database identity lives beside SQLite and advances its restore generation before activation, so the same numeric revision in two generations can never make an older job current. This keeps migration 0012 as the latest schema change.

- The worker batches commits with a 750 ms default quiet period and a five-second maximum batch delay. It attempts export on each launch and retries failures after two seconds, with backoff up to 30 seconds. The default managed destination is the database directory's `exports/` folder. User-selected destinations and debounce settings are part of M12b.
- XLSX writing uses pinned `rust_xlsxwriter` 0.106.0. Calamine 0.40.0 reads each staged workbook independently before publication. Both are Rust libraries and run locally without Office or a network connection. The Cargo lockfile records their transitive dependencies. [Writer documentation](https://docs.rs/rust_xlsxwriter/0.106.0/rust_xlsxwriter/) · [Reader documentation](https://docs.rs/calamine/0.40.0/calamine/)
- The managed recovery format starts with a directory, a strict JSON manifest and one bounded SQLite image. The existing SHA-256 dependency gives a file integrity check. SQLite already stores the catalogue PNGs and fiscal policy, so the backup includes them once. The stand-alone image and existing pre-migration snapshots retain their separate recovery path. Backup policy, desktop settings and external destinations are M12c work. [Artifact contracts](DATABASE.md#m12a-artifact-contracts)

## M12b–M12d authorization

The owner approved M12a and authorized M12b, M12c and M12d sequentially, with a separate verification and documentation checkpoint after each. M12b uses workbook format 2 and keeps the exact decimal-string contract. Existing folders are entered by path in the export panel. Stop after M12d and request Very High reasoning before any independent M12e review.

- M12c defaults to one backup per 24 hours of elapsed time since the last verified copy and retains 14 automatic versions per configured destination. The app checks the schedule while running and uses a persisted drive marker for external delivery. Safety and manual copies fall outside automatic retention. Shell theme and in-database business settings travel with the backup. Delivery destinations and workspace navigation are installation preferences.
- M12d prepares a verified safety copy before requesting confirmation. A prepared restore becomes stale after any intervening database commit or restore. SQLite owns activation and fiscal reference preservation. The desktop starts a fresh Overview and clears cached transaction views after activation.

## M12e independent verification authorization · 2026-12-23

The owner authorized the independent R10, AC19 and AC20 review after the verified M12d checkpoint. The work includes reproduced defects, focused regression tests, the native regression, and isolated failures and interruptions. The external delivery receipt records historical success and triggers a full verification of that copy after startup or reconnect before the app clears the external error. The workbook worker resolves the current export settings after coalescing pending wakeups. The approved accounting rules, schema, CAL-01 and CORR-01 gates continue to apply. Publication and M13 require separate authorization. [Verification report](M12E_VERIFICATION.md)

## M12 development checkpoint approval · 2026-12-23

The owner approved M12 as a verified development checkpoint and authorized committing and pushing `Complete M12 automatic exports, backups and recovery` to GitHub `main`. CAL-01 and CORR-01 remain mandatory production release requirements. CORR-01 also gates real-data migration. Personal end-to-end acceptance remains deferred to M15. M13 requires separate authorization. [Checkpoint review](STATUS.md#m12e--independent-verification-complete-on-linux)

## M13a viewer import foundation · 2026-12-23

The owner authorized M13a only from published M12 at `8600b30`. The static React and TypeScript build lives in `viewer/` and uses its own Vite config. There is no desktop IPC dependency. The initial import contract is exact SQLite schema 12 and M12 workbook format 2. Standalone SQLite origin, restore generation and export time are represented as unavailable because the M12 image omits them. The viewer preserves stored posting times separately from business dates and export time.

The npm lock pins SQLite WASM 3.55.0-build1, zip.js 2.28.1 and Saxes 6.0.0. The readers use one common `bigint` record and projection model. Current and date-bounded projections follow M11's effective activity, recorded allocations and stock effects, explicit wage coverage and once-only packing adjustment. Calendar data and table definitions are generated from the pinned desktop sources. The loader uses a disposable worker per attempt and retains one active dataset in memory. [SQLite WASM API](https://sqlite.org/wasm/doc/trunk/api-oo1.md) · [ZIP reader](https://gildas-lormeau.github.io/zip.js/api/classes/ZipReader.html) · [Import limits and evidence](M13A_VERIFICATION.md)

## M13b–M13d controlled continuation

The owner approved M13a and authorized M13b, M13c and M13d in sequence, with verification and documentation between stages. The authorization ends at the M13d local build. The viewer uses shared Obsidian tokens and stores only its theme preference. All imported data remains in its worker and transient page state. Snapshot age is stated as potentially outdated without inferring desktop synchronization or using the file modification time. [Stage review](M13BCD_VERIFICATION.md)

M13d uses the default service-worker update lifecycle. A prepared update waits for existing viewer tabs to close and activates with a clean in-memory view. A scope-specific cache holds the build-time allowlist of code, fonts, install icons, manifest and WASM. Chromium verified offline reopening and update activation under CSP. [Offline lifecycle and static host options](VIEWER_GUIDE.md#static-hosting-for-a-separately-approved-release)

## M13e independent viewer review · 2026-12-24

The owner authorized independent R10 and AC21 verification, including fixes backed by regressions. A failed app update removes its incomplete cache. An offline reopen reuses the current service-worker registration, and explicit checks for newer builds use the online state. The phone layout uses a labelled module selector and material reports show below-minimum and negative-stock alerts independently. The format contract remains M12 workbook format 2 and standalone SQLite schema 12. Physical mobile verification, CAL-01, CORR-01 and the M15 acceptance gates remain open. [Independent verification](M13E_VERIFICATION.md)


## M13 development checkpoint approval · 2026-12-24

The owner approved the verified M13 checkpoint and authorized committing and pushing `Complete M13 offline read-only ERP web viewer` to GitHub `main`. The approval covers the R10 and AC21 development evidence. CAL-01 and CORR-01 remain mandatory production release requirements. CORR-01 also gates real-data migration. Physical iPhone Safari and Android verification remain pending. Personal end-to-end acceptance remains deferred to M15. Public website deployment and M14 require separate authorization. [Checkpoint evidence](M13E_VERIFICATION.md)

## M14a authorization and decisions pending · 2026-12-24

The owner authorized only the architecture and release audit after successful publication of M13. The audit covers the original AC13 correction scope, all CORR-01 dependencies including M10, CAL-01 and AC22. M14b requires separate authorization. M14c, M14d and M14e each have a review stop. Final sign-off on CORR-01 and CAL-01 and owner-operated M15 acceptance are separate gates. [Controlled stages](M14A_AUDIT.md#controlled-implementation-plan)

Pending owner approval are the treatments for mistaken refund records, invalidated manual splits or explicit advances, conflicting dates or obligations, historical return credits and physical packing conflicts. The proposed calendar warning lead time is 90 days. D02–D10 and the approved waived-return, damaged-stock disposition and complex supplier deferrals still govern existing behavior. [Owner decisions and factory examples](M14A_AUDIT.md#financial-decisions-for-owner-review) · [Calendar source and warning proposal](M14A_AUDIT.md#cal-01--source-evidence-and-update-design)

## M14a policy approval and M14b authorization

The owner approved the M14a architecture and authorized M14b through CORR-01.1–05, including the M10 supplier and material dependencies. The owner approved the following treatments.

- **F1.** Correct mistaken refund records only with adequate evidence, reason and confirmation. Preserve the original record and every genuine outflow. Money actually recovered later has its own transaction and actual business date. Refuse any undefined recovery, refund or adjustment pending owner approval.
- **F2a and F2b.** Preserve valid deliberate manual allocations, waivers and advance funding instructions. A replacement or amended application requires explicit documented review of targets, amounts and sources. Preserve cash and waiver totals and reject unfunded applications.
- **F3 and CORR-01.1.** Use corrected business dates and immutable sequence for deterministic replay. Keep original identities, fiscal references and immutable audit, including across fiscal boundaries. Dispatch edits keep their original identity. Use the effective date for reporting. Preserve historical price and cost snapshots and require a documented reason and explicit confirmation for intentional cost changes.
- **F4.** Review affected return credits against the sale and return documents. Preserve actual intake, classifications and source relationships and reconcile eligible cost reversals. Refuse changes that invalidate a genuine refund or its provenance.
- **F5a and F5b.** Recalculate derived stock deductions from documented requests and observations. Retain actual counts and packing facts. Require exact confirmation of new or worsened shortages. Unresolved conflicts stay visible and a failed or unapproved write keeps the prior database revision.
- **CORR-01.4–05.** Replay approved customer and supplier openings, purchases, payments, advances and material dependencies. Keep opening cost uncertainty, preserve exact paisa and scaled quantities, and retain D09's named supplier advance sources. Derived carton changes keep otherwise valid settlement coverage. Actual changes to production inputs use M09 settlement review. Wage rates and automatic wage liabilities remain outside scope.
- **CAL-01.** Start the warning 90 calendar days before the last supported date, using the Nepal business date. Calendar implementation and verification remain in M14c. The CAL-01 and CORR-01 release gates stay open.

Existing deferrals for returns against waived obligations, damaged-stock disposition and complex supplier returns or refunds still apply. Implement and verify each M14b substage before advancing. Stop after M14b for review. M14c, committing, publishing and real-data migration require separate authorization. [Approved architecture and acceptance matrix](M14A_AUDIT.md)

## M14c integration authorization

The owner approved M14b as the verified backend checkpoint and authorized M14c desktop correction reviews, the 90-day Nepal calendar warning, schema 22 and workbook format 3 compatibility, and synthetic end-to-end verification. Extend the calendar only with verified contiguous mappings. CORR-01 and CAL-01 stay open through complete release acceptance and owner sign-off. M14d, Git publication, deployment, production release and real-data migration require separate authorization. The M08 and D09 deferrals still apply. [Execution and verification status](STATUS.md#m14c--desktop-correction-and-reader-integration)

## M14d hardening and packaging authorization

The owner approved M14c as a verified development checkpoint and authorized security remediation and review, synthetic performance measurement, local Linux release packaging and upgrade verification, macOS and Windows preparation, static viewer build and owner documentation. M14e, Git publication, deployment, production release and real-data migration require separate approval. CAL-01 and CORR-01 stay open through their release acceptance and owner sign-off. [Execution status](STATUS.md#m14d--security-performance-and-local-release-packages)

## M14e independent release review authorization

The owner approved M14d as a verified development checkpoint and authorized the independent M14e review. Acceptance requires direct reconciliation of original and effective SQLite records, positive and refusal cases, native workflows, isolated installation and recovery, security review and measured performance. The M15 owner-operated synthetic checklist is a planning deliverable. CORR-01 awaits explicit owner sign-off and CAL-01 remains a release blocker until verified calendar data and acceptance are complete. M15, Git publication, deployment, production release and real-data migration require separate authorization. [Execution status](STATUS.md#m14e--independent-release-review)

## M14 development checkpoint approval · 2026-12-27

The owner approved M14 as a verified technical development checkpoint and authorized committing and pushing `Complete M14 historical corrections, hardening and release verification` to GitHub `main`. CAL-01 and CORR-01 remain open. M15, production release, public website deployment and real business data migration require separate authorization. [Independent verification](M14E_VERIFICATION.md)
