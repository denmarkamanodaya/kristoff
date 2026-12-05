//! Stores one turn of a chat: the shared shape of every stored message, and the user question
//! (which titles the chat on its first question). Shared by the `ask` and `search` use cases
//! (docs/desktop/phases/phase-9-search-only.md); moved here unchanged from `ask/store.rs`.

use crate::error::AppResult;
use crate::limits::{AUTO_TITLE_CHARS, NEW_CHAT_TITLE};
use crate::model::{Chat, Message, Role, Versioned};
use crate::ports::{ChatChanges, ChatPatch, ChatStore, Clock, IdGenerator};
use crate::util::text::truncate_utf16;

/// The ports that storing a turn needs.
#[derive(Clone, Copy)]
pub(crate) struct TurnDeps<'a> {
    /// Chats and messages.
    pub chats: &'a dyn ChatStore,
    /// Ids.
    pub ids: &'a dyn IdGenerator,
    /// Time.
    pub clock: &'a dyn Clock,
}

/// A stored message with the fields every message shares.
pub(crate) fn message(id: String, role: Role, text: String, at_ms: i64) -> Message {
    Message {
        id,
        role,
        text,
        citations: vec![],
        usage: None,
        model: None,
        stop_reason: None,
        at_ms,
        duration_ms: None,
        follow_ups: vec![],
    }
}

/// The chat title from a first question: its first 60 characters (contract Clarifications).
fn auto_title(text: &str) -> String {
    let title = truncate_utf16(text.trim(), AUTO_TITLE_CHARS);
    if title.is_empty() {
        NEW_CHAT_TITLE
    } else {
        title
    }
    .to_owned()
}

/// Stores the user message, then bumps the chat (and titles it on its first question).
pub(crate) fn store_question(
    deps: TurnDeps<'_>,
    chat: &Versioned<Chat>,
    text: &str,
    is_first: bool,
) -> AppResult<()> {
    let at_ms = deps.clock.now_ms();
    let question = message(deps.ids.new_ulid(), Role::User, text.to_owned(), at_ms);
    deps.chats.put_message(&chat.value.id, &question)?;
    let changes = ChatChanges {
        title: is_first.then(|| auto_title(text)),
        ..ChatChanges::default()
    };
    let patch = ChatPatch {
        changes,
        updated_at_ms: at_ms,
    };
    deps.chats
        .update_chat(&chat.value.id, &patch, chat.version)
        .map(|_| ())
}
