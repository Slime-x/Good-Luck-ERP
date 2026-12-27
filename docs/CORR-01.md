# CORR-01 · Historical correction release blockers

**Status: Open. Resolution is mandatory before final production release and before any real-data migration.** The owner approved the verified M08 subset for continued development and publication to GitHub `main` on 17 December 2026. The original historical-correction acceptance remains open. Owner-operated end-to-end acceptance remains scheduled for the M15 synthetic pilot. [Decision record](DECISIONS.md#m08-development-checkpoint-approval--2026-12-17)

All five items below are release-blocking. A verified refusal is evidence that the current guard works. Each item also requires a successful implementation fixture and regressions before closure. [Acceptance cases](TEST_CASES.md#corr-01-open-acceptance-cases)

The owner approved the M14a design and policy and authorized M14b. Implementation and independent evidence are tracked per substage. [M14a audit and acceptance matrix](M14A_AUDIT.md#corr-01-audit-and-implementation-map) · [Approval](DECISIONS.md#m14a-policy-approval-and-m14b-authorization) · [Implementation status](STATUS.md#m14b--historical-reconciliation)

The supported and unsupported paths in the sections below describe the published M13 baseline. The M14 candidate implements reviewed dispatch and account corrections, return and refund reconciliation, customer and supplier opening corrections, and historical stock and supplier transaction replay. The desktop exposes them through the existing transaction records and entry dialogs. Review the consequence summaries before confirming and use the expandable history to inspect earlier records and references. CORR-01 stays open through independent release verification and owner sign-off. [Candidate schema](DATABASE.md) · [Backend evidence](STATUS.md#m14b--historical-reconciliation) · [Desktop and viewer evidence](STATUS.md#m14c--desktop-correction-and-reader-integration)

The M14e review records the independent accounting and stock comparison, technical evidence by acceptance item and the proposed owner-operated synthetic checklist. [M14e verification](M14E_VERIFICATION.md#corr-01-technical-evidence)

## CORR-01.1 · In-place dispatch corrections

- **Supported.** Posted dispatches keep their original reference and line, price, cost and packing snapshots. An eligible dispatch can be voided under that reference or reversed under a linked reference after stock and account preview.
- **Unsupported.** Changing a posted dispatch's effective lines, quantities, price, cost, branch or business date through an audited edit of the same dispatch. The posted detail offers only eligible cancellation actions.
- **Technical reason.** The current model records one immutable dispatch and its original physical deductions and obligation. Cancellation suppresses the effective dispatch. It provides no versioned replacement of the lines or deterministic replay of the resulting finance and inventory effects.
- **Required implementation.** Add a revision-bound preview and append-only dispatch edit with a reason. Preserve the original UUID, fiscal reference, line snapshots and audit. Recompute effective deductions, receivable and margin effects at the correct business date. Route any dependent activity through the other CORR-01 items and reject unsupported dependencies atomically.
- **Acceptance.** Edit a posted multi-line dispatch with packed and unpacked stock, a dated price override and later production. Reconcile quantities, cartons and due, compare current and original detail, and verify stale review, duplicate request, rollback and snapshot restore. [CORR-01.1 acceptance](TEST_CASES.md#corr-011--in-place-dispatch-correction)

## CORR-01.2 · Dependent payment allocations

- **Supported.** Same-business-date receipt amount correction and void can replay a supported account history. Original receipts and allocations are retained. An ineligible manual or settlement allocation requires a specific replacement and separate confirmation. An eligible unallocated dispatch may be cancelled.
- **Unsupported.** Correcting or cancelling a dispatch with dependent cash allocations, waivers, credits or advances. Receipt replay also refuses a later explicit advance that the revised cash can no longer fund.
- **Technical reason.** The receipt replay changes receipt cash and allocation effects through its existing correction model. The dispatch cancellation model requires an independent obligation. There is no approved replay path from a changed dispatch face, date or cost through those dependent postings together.
- **Required implementation.** Derive effective obligations, FIFO, manual allocations, waivers, advance sources and realised margin from the corrected timeline. Preserve the original receipts and snapshots, show every affected reference, require confirmation for any manual replacement, and commit stock and financial effects together.
- **Acceptance.** Change an invoice with automatic and manual allocations, a waiver and a later advance application. Independently reconcile due, advances, exact margin and receipt cash. Check that unconfirmed manual changes or unfunded explicit amounts fail with the original balances intact. [CORR-01.2 acceptance](TEST_CASES.md#corr-012--dependent-payment-allocations)

## CORR-01.3 · Subsequent returns and refunds

- **Supported.** Linked and eligible legacy returns, return credits, cash-backed advances, separate actual refunds, and voids of returns with no later customer history that the guard treats as dependent. A return and every refund remain traceable to their source records.
- **Unsupported.** Editing or cancelling a dispatch with a linked return, changing historical receipt cash on an account with recorded return history, voiding a return after later dependent activity, or correcting a previously posted refund. Posted refund records are read-only.
- **Technical reason.** The return planner stores the original-sale eligibility, release of identified receipt cash, credits and refundable lots at posting. The refund consumes named lots. The current replay cannot rebuild these relationships after an earlier source changes or reverse an actual cash outflow using an approved correction model.
- **Required implementation.** Replay return eligibility, classification, original costs, prior credits, cash sources, later advance consumption and refund provenance in order. Preserve the refund's actual cash history and require an approved audited treatment for a mistaken refund entry. Reject any replay with a shortfall or uncertain cash provenance.
- **Acceptance.** Correct a supported original posting followed by partial returns, advance application and a refund. Independently verify remaining eligible pairs, stock, cash and margins. Attempt corrections that would invalidate an issued refund or require an undefined cash treatment and confirm atomic rejection. [CORR-01.3 acceptance](TEST_CASES.md#corr-013--subsequent-returns-and-refunds)

## CORR-01.4 · Dependent opening-balance corrections

- **Supported.** A customer opening due can be corrected with an audit reason when the account meets the receipt and return dependency guards. Its original balance, cost certainty and audit remain available.
- **Unsupported.** Changing a customer opening amount or cost after recorded customer receipts or return credits applied to an opening. The current receipt guard applies to the whole account, including receipts allocated elsewhere.
- **Technical reason.** Opening corrections replace the effective opening revision. Later applications refer to the earlier obligation and depend on its face, historical cost and ordering. The current opening write cannot remap those dependencies and verify the resulting ledger and margin together.
- **Required implementation.** Preserve the original opening identity and historical-cost certainty. Reconcile dependent credits, receipts, waivers and advance lots against the corrected opening, with explicit review of manual allocations and resulting margins. Validate the result through a staged restore and candidate migration before enabling it for real data.
- **Acceptance.** Correct known- and unknown-cost openings after FIFO and manual payments and an eligible return credit. Independently verify due, advance, cash, waived amounts and known or unknown margin. Inject a late failure and restore a verified snapshot. [CORR-01.4 acceptance](TEST_CASES.md#corr-014--dependent-opening-balance-corrections)

## CORR-01.5 · Broader historical inventory and financial replay

- **Supported.** Existing stock count, production and eligible return or cancellation replay preserves saved downstream dispatch deductions and reconciles safe changes to packing and carton use. The supported receipt replay stays on the original receipt business date. Required shortage approvals remain explicit.
- **Unsupported.** Backdating a dispatch before later effective stock activity or an incompatible customer timeline, changing a receipt's original business date, and cross-module corrections that need a different saved downstream physical deduction, customer allocation or shortage approval. Unsafe backdated returns and refunds are rejected when later customer activity exists.
- **Technical reason.** Stock replay and financial replay have narrower entry points and dependency checks. They cannot yet preview, approve and commit a joint replacement of dependent dispatch deductions, carton effects and customer accounting across all affected dates and records.
- **Required implementation.** Use one deterministic, revision-bound reconciliation from the earliest affected business date and immutable sequence. Preview physical counts, carton usage, shortages, obligations, cash allocations, credit and margin together. Preserve original references and recorded dates, require explicit approval for changed manual allocations and material shortages, and commit or roll back the entire correction.
- **Acceptance.** Replay the D02 four-posting case and a case with later production, carton use, dispatch, receipt and return. Compare signed inventory and accounting effects with independent calculations, including same-date ordering, exact rounding, stale previews, rollback, restart and restore. [CORR-01.5 acceptance](TEST_CASES.md#corr-015--joint-inventory-and-financial-replay)

## M10a supplier and material dependencies

M10a adds safe same-date edits and voids for eligible material and supplier transactions. A same-date replacement preserves the original fiscal reference and retains the superseded version, line amounts and allocations in history. Opening supplier changes are refused while effective supplier payment or application history exists. A supplier posting, edit or void is refused if a later effective payment or advance application may depend on the affected account ordering. Moving the business date of a posted transaction requires future historical reconciliation. Stock changes that create or worsen a downstream manual or automatic shortage are also refused. The affected write rolls back in full.

These safeguards extend the historical limitations relevant to CORR-01.4 and CORR-01.5. Resolution requires positive scenarios that replay affected supplier obligations, payment/application sources and dependent stock effects with explicit review, and validation of the resulting original and effective records after staged restore. The existing release and real-data migration gates apply. Complex supplier returns and refunds remain a separate business deferral under D09.

## Operator handling while CORR-01 is open

Keep the original transaction and its real business date. For an unsupported in-place dispatch edit or posted refund correction, record the reference and the discrepancy for owner review. For a refused correction, capture the affected dispatch, receipt, return, refund, opening or stock references named by the guard. Use a physical count only for an actual observation of stock. Use the supported refund flow only for an actual eligible cash outflow. An unsupported correction remains open for reconciliation.

## Separately approved business deferrals

- **M08-01 · Returns against waived obligations.** The return is deferred until the owner approves how prior waivers are attributed. The original waiver, stock, cash, customer balance and margin remain the posting of record.
- **M08-04 · Damaged-stock disposition.** Damaged intake and original estimated cost retention are supported. Recovery, salvage and write-off await approved quantity, cost and margin treatment.

These are owner-approved business deferrals tracked in the [decision register](DECISIONS.md#m08a-owner-approval--2026-12-15). Their deferral provides no evidence that any CORR-01 item has passed.

## Required resolution checkpoint

Before production sign-off in M14 and before any M15 real-data migration, implement and independently verify all five items on synthetic data. Record expected and actual outcomes for the positive cases, safe refusals, required confirmations, atomic rollback, migration from the published schema, and actual restore. Run the automated and native regressions and reconcile inventory and financial balances independently. Record owner approval of the resolved historical scope in `STATUS.md` before clearing CORR-01. Keep the M15 owner-operated acceptance and real-data authorization separate. [Roadmap gate](ROADMAP.md#corr-01--mandatory-historical-correction-checkpoint)
