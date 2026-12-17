# Start here — Good Luck Footwear Codex kit

This planning package consolidates the earlier factory requirements, 54-answer interview, final accounting/packing clarifications, GUI selection and final eight answers. Latest user instructions override v0.2. Proposed assumptions are identified in [DECISIONS.md](docs/DECISIONS.md).

M00 is verified at `92a1bd0`. The M01 desktop shell is verified on Linux and owner-approved. See the [current status](docs/STATUS.md), [launch guide](README.md#launch-on-linux), [M00 setup guide](docs/M00_SETUP.md) and [owner-approved decisions](docs/DECISIONS.md#owner-approval-and-corrections--2026-12-01).

The first four steps below are for initializing a fresh copy of the planning package. Use the current status when resuming this repository.

1. Create a private Git repository (or use your existing clean repo). Copy the contents of this folder into its root, preserving paths. If a repo already contains code, do not overwrite it; merge documents deliberately.
2. Review [requirements](docs/REQUIREMENTS.md) and [decisions](docs/DECISIONS.md), especially D01–D05 and D07. Prepare synthetic data and a known manual ledger. Use M00 to inspect Git, Node LTS, Rust, and the native [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for the computer. Review the proposed system changes before approving installation.
3. Commit these documents as the requirements baseline after inspecting the staged files. Keep real DBs, spreadsheets, backups, photos, credentials and financial logs out of Git. AGENTS.md must be at repo root.
4. Open PROMPTS.md and use Prompt 0. Review and explicitly approve any required decisions. Only then ask Codex to implement M01. Follow ROADMAP.md milestone order using Prompt 1.
5. After each milestone, personally test a synthetic workflow, review the diff, use Prompt 3 in a fresh review session if useful, then approve fixes with Prompt 4. Commit a stable checkpoint with owner approval. Do not merge a failing milestone into the baseline.
6. Before stopping for the day use Prompt 5. On a new session use Prompt 2, not a full rewrite prompt. If Codex runs out of context unexpectedly, Prompt 2 reconstructs state from actual files and tests; missing handover does not mean recreate the project.
7. Before using a production release or migrating real opening dues and stock, complete the release audit, the synthetic owner pilot, and the mandatory [CORR-01 historical correction checkpoint](docs/ROADMAP.md#corr-01--mandatory-historical-correction-checkpoint). Keep synthetic and live data in separate profiles and retain paper records until reconciled.

## Minimum things YOU should check
- Exact expected business totals in test cases, especially stock, cash, due, advances and estimated profit. Confirm no double-counted wages or cartons.
- Correct data after closing/reopening the app; no fake demo-only features or lost drafts.
- Real customer-safe print preview, Excel export, and consistent data in static viewer.
- Restoring from backup on a separate test copy, not just creating a backup.
- Diff only touches relevant scope, no surprise dependency changes, no hard deletion of history.
- Actual test output; failed or unavailable platform checks remain pending.

Git basics: `git status`, `git diff`, `git diff --staged`, `git log --oneline -5`. Use reviewed commits as recovery points. Do not use `git reset --hard` on unsaved work. Git protects source code, NOT your live business database.

Sources for the workflow (not sources of business requirements): OpenAI Codex persistent repository instructions and milestone plans: https://developers.openai.com/cookbook/examples/codex/iterating-development-workflows-with-codex and https://developers.openai.com/cookbook/articles/codex_exec_plans .
