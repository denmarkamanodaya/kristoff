//! The search-only use case (docs/desktop/phases/phase-9-search-only.md): the question and the
//! result list are stored as a turn, laws first then decisions, each cited, with no model call.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kristoff_core::error::ErrorCode;
use kristoff_core::model::{CitationKind, Role};
use kristoff_core::ports::ChatStore;
use kristoff_core::usecases::search::{
    NO_RESULTS, SEARCH_HEADER, SEARCH_STOP_REASON, line_excerpt, search,
};
use kristoff_testkit::builders::chat;
use kristoff_testkit::contract::assert_code;
use kristoff_testkit::fakes::{MemoryCaseSearch, MemoryLawSearch};
use kristoff_testkit::world::{START_MS, World};

const CHAT: &str = "00000000000000c1";

fn world_with_indexes() -> World {
    let mut w = World::new();
    w.law = Some(MemoryLawSearch::sample());
    w.cases = Some(MemoryCaseSearch::sample());
    w.store.create_chat(&chat(CHAT, START_MS, &[])).unwrap();
    w
}

#[test]
fn stores_the_question_and_a_cited_result_list_laws_first() {
    let w = world_with_indexes();

    let answer = search(&w.search(), CHAT, "penalties for violence against women").unwrap();

    let kinds: Vec<CitationKind> = answer.citations.iter().map(|c| c.kind).collect();
    let first_case = kinds.iter().position(|k| *k == CitationKind::Case);
    assert_eq!(kinds.first(), Some(&CitationKind::Law));
    assert!(first_case.is_none_or(|i| kinds[..i].iter().all(|k| *k == CitationKind::Law)));
    assert!(answer.text.starts_with(SEARCH_HEADER));
    let first = &answer.citations[0];
    assert_eq!(first.n, 1);
    let first_line = answer.text.lines().find(|l| l.starts_with("1. ")).unwrap();
    assert!(first_line.ends_with(" [1]"));
    assert!(
        first
            .quote
            .starts_with(&first_line[3..first_line.len() - 4].replace('\u{2026}', ""))
    );
    assert!(first.source_url.as_deref().unwrap().starts_with("https://"));
    assert_eq!(answer.stop_reason.as_deref(), Some(SEARCH_STOP_REASON));
    let stored = w.store.recent_messages(CHAT, 10).unwrap();
    assert_eq!(stored.len(), 2);
    assert_eq!(stored[0].role, Role::User);
    assert_eq!(stored[0].text, "penalties for violence against women");
    assert_eq!(stored[1], answer);
}

#[test]
fn a_named_gr_number_puts_that_decision_first() {
    let w = world_with_indexes();

    let answer = search(&w.search(), CHAT, "G.R. No. 900003 violence against women").unwrap();

    let first = &answer.citations[0];
    assert_eq!(first.kind, CitationKind::Case);
    assert!(first.doc_title.starts_with("G.R. No. 900003"));
    assert!(answer.citations.iter().any(|c| c.kind == CitationKind::Law));
}

#[test]
fn a_bare_number_is_not_looked_up_as_a_gr_number() {
    let w = world_with_indexes();

    let answer = search(&w.search(), CHAT, "900003").unwrap();

    assert!(
        answer
            .citations
            .iter()
            .all(|c| c.kind != CitationKind::Case)
    );
}

#[test]
fn nothing_found_stores_the_no_results_answer() {
    let w = world_with_indexes();

    let answer = search(&w.search(), CHAT, "zzzz qqqq").unwrap();

    assert_eq!(answer.text, NO_RESULTS);
    assert_eq!(answer.citations.len(), 0);
    assert_eq!(w.store.recent_messages(CHAT, 10).unwrap().len(), 2);
}

#[test]
fn a_build_without_indexes_answers_no_results() {
    let w = World::new();
    w.store.create_chat(&chat(CHAT, START_MS, &[])).unwrap();

    let answer = search(&w.search(), CHAT, "battered woman syndrome").unwrap();

    assert_eq!(answer.text, NO_RESULTS);
}

#[test]
fn the_first_question_titles_the_chat() {
    let w = world_with_indexes();

    search(&w.search(), CHAT, "violence against women").unwrap();

    assert_eq!(
        w.store.get_chat(CHAT).unwrap().value.title,
        "violence against women"
    );
}

#[test]
fn an_unknown_chat_is_refused_and_nothing_is_stored() {
    let w = world_with_indexes();

    assert_code(
        search(&w.search(), "00000000000000ff", "violence"),
        ErrorCode::ChatNotFound,
    );
    assert_eq!(
        w.store
            .recent_messages("00000000000000ff", 10)
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn a_result_line_excerpt_drops_the_status_label_brackets_and_extra_space() {
    assert_eq!(
        line_excerpt("[Text may be cut off] SEC. 8.  Protection\n Orders [see Sec. 9]."),
        "SEC. 8. Protection Orders (see Sec. 9)."
    );
}

#[test]
fn a_long_result_line_excerpt_is_cut_with_an_ellipsis() {
    let got = line_excerpt(&"word ".repeat(100));

    assert!(got.ends_with('\u{2026}'));
    assert!(got.chars().count() <= 181);
}
