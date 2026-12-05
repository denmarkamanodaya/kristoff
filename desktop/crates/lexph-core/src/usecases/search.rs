//! The search-only use case (docs/desktop/phases/phase-9-search-only.md): answers a question with
//! the matching law provisions and Supreme Court decisions from the bundled indexes, without the
//! model, so it works with no Claude key and costs nothing. The question and the result list are
//! stored as a normal chat turn, so the thread and its Sources survive a reopen.

use crate::domain::case::CaseFilters;
use crate::domain::case_tools::{case_result, view_result};
use crate::domain::citation::found_citation;
use crate::domain::law::LawFilters;
use crate::domain::law::tools::search_result;
use crate::domain::model_request::SearchResult;
use crate::error::AppResult;
use crate::model::{CitationKind, Message, Role};
use crate::ports::{CaseSearch, ChatStore, Clock, IdGenerator, LawSearch};
use crate::usecases::chat_turn::{self, TurnDeps};
use crate::util::text::truncate_utf16;

/// Most law provisions one search returns.
pub const SEARCH_LAW_LIMIT: usize = 8;
/// Most decisions one search returns.
pub const SEARCH_CASE_LIMIT: u8 = 5;
/// The stop reason stored on a search-only answer, so readers can tell it from a model answer.
pub const SEARCH_STOP_REASON: &str = "search_only";
/// First line of a search-only answer.
pub const SEARCH_HEADER: &str =
    "**Search results** from the laws and decisions on this Mac. No AI summary.";
/// The answer when nothing matched.
pub const NO_RESULTS: &str = "No matching law or decision found. Try other words, a law number (\"RA 9262\") or a G.R. number.";

/// What the search use case needs.
pub struct SearchDeps<'a> {
    /// Chats and messages.
    pub chats: &'a dyn ChatStore,
    /// Ids.
    pub ids: &'a dyn IdGenerator,
    /// Time.
    pub clock: &'a dyn Clock,
    /// The PH law index; `None` when the build has none.
    pub law: Option<&'a dyn LawSearch>,
    /// The Supreme Court decisions index; `None` when the build has none.
    pub cases: Option<&'a dyn CaseSearch>,
}

/// Stores `text` as a question in `chat_id`, then stores and returns the answer: one numbered line
/// per match (laws first, then decisions; decisions first for a G.R. number), each cited, or [`NO_RESULTS`].
///
/// # Errors
/// `CHAT_NOT_FOUND`; `INTERNAL` when an index or the store fails.
pub fn search(deps: &SearchDeps<'_>, chat_id: &str, text: &str) -> AppResult<Message> {
    let started_ms = deps.clock.now_ms();
    let chat = deps.chats.get_chat(chat_id)?;
    let is_first = deps.chats.recent_messages(chat_id, 1)?.is_empty();
    let turn = TurnDeps {
        chats: deps.chats,
        ids: deps.ids,
        clock: deps.clock,
    };
    chat_turn::store_question(turn, &chat, text, is_first)?;
    let found = find(deps, text)?;
    let now = deps.clock.now_ms();
    let mut answer = chat_turn::message(
        deps.ids.new_ulid(),
        Role::Assistant,
        answer_text(&found),
        now,
    );
    answer.citations = (1u32..)
        .zip(&found)
        .map(|(n, (kind, result))| found_citation(n, *kind, result))
        .collect();
    answer.stop_reason = Some(SEARCH_STOP_REASON.to_owned());
    answer.duration_ms = Some(u64::try_from(now - started_ms).unwrap_or(0));
    deps.chats.put_message(chat_id, &answer)?;
    Ok(answer)
}

/// Whether `text` names a G.R. number, so the decision itself is looked up first.
fn names_gr_number(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("g.r.") || lower.contains("gr no")
}

/// The matches, each once: laws then decisions, or decisions first when the question names a G.R.
/// number (the named decision leads them).
fn find(deps: &SearchDeps<'_>, text: &str) -> AppResult<Vec<(CitationKind, SearchResult)>> {
    let gr = names_gr_number(text);
    let laws = laws(deps.law, text)?
        .into_iter()
        .map(|r| (CitationKind::Law, r));
    let decisions = decisions(deps.cases, text, gr)?
        .into_iter()
        .map(|r| (CitationKind::Case, r));
    Ok(if gr {
        decisions.chain(laws).collect()
    } else {
        laws.chain(decisions).collect()
    })
}

fn laws(index: Option<&dyn LawSearch>, text: &str) -> AppResult<Vec<SearchResult>> {
    let Some(law) = index else {
        return Ok(vec![]);
    };
    let hits = law.search(text, &LawFilters::default(), SEARCH_LAW_LIMIT)?;
    Ok(hits.iter().filter_map(search_result).collect())
}

fn decisions(index: Option<&dyn CaseSearch>, text: &str, gr: bool) -> AppResult<Vec<SearchResult>> {
    let Some(cases) = index else {
        return Ok(vec![]);
    };
    let mut found = Vec::new();
    if gr && let Some(view) = cases.get_case(text, None)? {
        found.extend(view_result(&view));
    }
    for hit in &cases.search(text, &CaseFilters::default(), SEARCH_CASE_LIMIT)? {
        if let Some(r) = case_result(hit, &hit.excerpt)
            && !found.iter().any(|d: &SearchResult| d.source == r.source)
        {
            found.push(r);
        }
    }
    Ok(found)
}

/// Longest excerpt shown on a result line, in UTF-16 units (the card holds the full quote).
const LINE_EXCERPT_MAX: usize = 180;

/// The opening of a match's text on one line: no status label (the card shows it), whitespace
/// collapsed, square brackets turned to parentheses so no excerpt reads as a citation marker.
#[must_use]
pub fn line_excerpt(text: &str) -> String {
    let body = text
        .strip_prefix('[')
        .and_then(|t| t.split_once("] "))
        .map_or(text, |(_, rest)| rest);
    let flat = body
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('[', "(")
        .replace(']', ")");
    let cut = truncate_utf16(&flat, LINE_EXCERPT_MAX);
    if cut.len() < flat.len() {
        format!("{}\u{2026}", cut.trim_end())
    } else {
        flat
    }
}

/// The stored answer text: the header and one `n. excerpt [n]` line per match (the chip after it
/// names the law or decision).
fn answer_text(found: &[(CitationKind, SearchResult)]) -> String {
    if found.is_empty() {
        return NO_RESULTS.to_owned();
    }
    let lines: Vec<String> = (1u32..)
        .zip(found)
        .map(|(n, (_, r))| format!("{n}. {} [{n}]", line_excerpt(&r.text)))
        .collect();
    format!("{SEARCH_HEADER}\n\n{}", lines.join("\n"))
}
