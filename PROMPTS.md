# Copy-paste Codex prompts

Place this package's contents at the repository root. Use the first prompt once. After owner review, use the normal phase prompt for one milestone at a time. Do not paste the entire specification into every chat; the repository files are the durable context. Start new chats whenever necessary in the same working tree/branch. Verify the actual Git state.

## Prompt 0 — first session (no coding)

Read AGENTS.md and all docs in this repository. This is the Good Luck Footwear ERP project. Start milestone M00 only. Inspect git status, existing code and Linux toolchain; do not scaffold anything yet. Check that REQUIREMENTS.md, DECISIONS.md, ROADMAP.md and TEST_CASES.md are consistent. Identify ONLY implementation-critical ambiguities and propose the simplest safe defaults, using my prior choices. In particular review packing configuration/remainders, estimated realised profit, discounts, returns, advances and correction invariants. Present a short approval checklist; distinguish confirmed rules from provisional ones. Propose module boundaries, compatible Tauri/Rust/React/SQLite tooling, development/test commands and milestone dependencies. Record the plan and preflight findings in docs/STATUS.md and an architecture/plan document. No app code, database creation, installing packages, or starting M01 yet. Stop for my approval.

## Prompt 1 — normal milestone (replace MXX)

Implement ONLY milestone MXX from docs/ROADMAP.md and its approved subtasks. Follow AGENTS.md. Read the relevant requirements, decision register, acceptance tests, STATUS.md, existing code/migrations/tests and git state. First identify dependencies, existing implementation to reuse, unverified work and the smallest safe plan. Do not redo completed functionality or change the architecture without approval. If a business-critical decision is unapproved, stop the affected work and ask a focused question; continue only unrelated safe scoped work if appropriate. Implement the actual feature, validation, error handling and executable tests using synthetic data. Run relevant tests plus existing regression checks, lint/typecheck/build as applicable. Inspect the actual GUI if supported and record untested aspects. Fix regressions within scope, never weaken tests. Update docs/STATUS.md, schema/architecture docs and decision log. Summarize what changed, what evidence exists, remaining issues, exact commands to reproduce, and the owner manual checklist. Stop before the next milestone. Do not commit/push without approval.

## Prompt 2 — resume after token limit or new chat

Continue the existing Good Luck Footwear ERP project from its repository, NOT from memory. Read AGENTS.md, docs/STATUS.md, ROADMAP.md, REQUIREMENTS.md, DECISIONS.md, TEST_CASES.md and the active plan. Inspect git status, diff, recent commits, migrations, implementation and tests. Determine the last verified checkpoint and unfinished subtask; confirm against actual files, not just STATUS claims. Preserve uncommitted changes. Re-run relevant checks to establish a baseline if needed. Resume only the unfinished approved subtask; do not recreate existing code or move into the next milestone. Update handover and report actual results; stop at the next reviewable checkpoint.

## Prompt 3 — independent review (after each milestone)

Review the current milestone diff as a skeptical senior engineer and accounting-systems reviewer. Do not implement new features or refactor unrelated code. Compare actual changes with AGENTS.md, approved decisions, requirements and acceptance IDs. Check for incorrect balances, stock changes, allocation/rounding, snapshots, duplicate submissions, audit, transaction atomicity, migration compatibility, data leaks, keyboard workflow and regressions as relevant. Run tests yourself where possible and verify failure paths, not just happy paths. Report findings by severity with file/line, reproducible example, expected versus actual, and minimal recommended fix. Distinguish evidence from suspicion and state what could not be tested. Do not change files until I approve the fixes (except a review note in STATUS.md if requested).

## Prompt 4 — fix verified bugs

Fix only the approved review findings [paste IDs or descriptions]. Reproduce each issue with a failing regression test where feasible, identify root cause, implement minimal consistent fix, rerun the affected and existing tests, and check related workflows. Preserve correct existing behavior, data and migrations. Do not hide the symptom, alter expected business totals or disable tests. Update status and report before/after results. Stop for review.

## Prompt 5 — end-of-day handover

Do not start any new feature. Inspect git state, compare work against the active milestone, and update docs/STATUS.md with verified versus incomplete work, exact test commands/results, migration version, open issues, decisions, current branch/commit and uncommitted changes. Note the precise next smallest task and necessary files. Recommend a scoped commit only for reviewed stable work; do not commit/push without approval. If unfinished, preserve changes and clearly mark partial status. No claim of completion without test evidence.

## Prompt 6 — final release gate (after M14)

Do not add new features. Audit all requirements R01–R10 against actual code and acceptance IDs AC01–AC23. Run the full automated suite, relevant UI/manual tests, package/install/update checks on available OS, snapshot and restore drill, Excel/viewer parity and customer print privacy. Use isolated synthetic data. Report PASS, FAIL or NOT TESTED per requirement with evidence. Treat the [CORR-01 checkpoint](docs/ROADMAP.md#corr-01--mandatory-historical-correction-checkpoint) as mandatory before signing off the production release or any real-data migration. Provide blocking fixes and the release decision. Real-data migration requires my explicit authorization after the M15 pilot reconciliation and verified backup.
