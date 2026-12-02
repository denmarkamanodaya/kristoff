# Phase 9: search-only mode (no Claude key, no credits)

Status: built 2026-12-02 on `feat/desktop-search-only` (stacked on `wip/desktop-byok`).

## Why

The owner ran out of Anthropic API credits. The app already ships 58,095 laws and 31,180 Supreme
Court decisions with their own hybrid search (FTS5 + e5 vectors), which needs no key. Phase 9 lets
a question return those matches directly, without the model.

## What it does

- New IPC command `search_offline {chatId, text}` (contract: `docs/contract.md`, "Desktop IPC").
- Use case `kristoff-core/src/usecases/search.rs`: stores the question, searches the `LawSearch`
  and `CaseSearch` ports (8 provisions, 5 decisions; a named G.R. decision first), and stores one
  numbered line per match with a citation, so the existing law and case cards render it.
- The question store (`store_question`, `message`, `auto_title`) moved unchanged from
  `usecases/ask/store.rs` to `usecases/chat_turn.rs`, shared by `ask` and `search`.
- Web: a "Search only" pill next to Statutes. It is forced on while no Claude key works
  (`searchOnly` in `web/ui/settings-flow.js`). A failed answer offers "Search laws instead".

## Not in scope

- No AI summary or ranking beyond the index's own fusion score.
- No new error code for exhausted credits (it stays `UPSTREAM_REJECTED`): that would need the
  backend error list to change too (`ts_parity`).

## Tests

- `crates/kristoff-core/tests/search.rs` (fake ports).
- `app/src-tauri/tests/search_offline.rs`: no-key wire test, validation, and an ignored real-index
  test (RA 9262 Sec. 26; G.R. No. 135981 first) that ci-local runs when `desktop/data` exists.
- `web/test/settings-flow.test.mjs` (auto-on rule), `web/test/api-desktop.test.mjs` (payload).
