//! `search_offline` (docs/desktop/phases/phase-9-search-only.md): answers a question from the law
//! and decision indexes on this Mac, with no Claude key and no network call.

use super::{CommandResult, Shared, blocking};
use crate::composition::Composition;
use kristoff_contracts::envelopes::SearchResponse;
use kristoff_contracts::requests;
use kristoff_contracts::shapes::MessageDto;
use kristoff_core::usecases::search;
use tauri::State;

/// Stores the question and its result list in the chat and returns the answer.
///
/// # Errors
/// `VALIDATION_FAILED`, `CHAT_NOT_FOUND`.
pub fn search_now(app: &Composition, chat_id: &str, text: &str) -> CommandResult<SearchResponse> {
    let chat_id = requests::id(chat_id)?;
    let text = requests::search(text)?;
    let message = search::search(&app.search(), chat_id, text)?;
    Ok(SearchResponse {
        message: MessageDto::from(&message),
    })
}

/// `search_offline {chatId, text}`.
///
/// # Errors
/// Those of the plain function it runs, as an `ErrorDto`.
#[tauri::command]
pub async fn search_offline(
    app: State<'_, Shared>,
    chat_id: String,
    text: String,
) -> CommandResult<SearchResponse> {
    blocking(&app, move |c| search_now(c, &chat_id, &text)).await
}
