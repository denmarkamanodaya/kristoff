//! Stores the question and the answer of one ask.

use super::{Answer, AskDeps, AskOutcome, final_text};
use crate::domain::model_request::FollowUps;
use crate::error::AppResult;
use crate::model::{Role, Usage};
use crate::usecases::chat_turn::message;
use crate::util::time::utc_day;

/// Appended to an answer that stopped at `max_tokens`.
pub const CUT_OFF_NOTE: &str =
    "\n\n_(Answer cut off at the length limit. Ask \"continue\" for the rest.)_";
/// Appended to an answer whose call failed or was cancelled.
pub const FAILED_NOTE: &str = "\n\n_(The answer was interrupted. Please ask again.)_";

fn add(a: Usage, b: Option<Usage>) -> Usage {
    let b = b.unwrap_or_default();
    Usage {
        input: a.input + b.input,
        output: a.output + b.output,
        cache_read: a.cache_read + b.cache_read,
        cache_write: a.cache_write + b.cache_write,
    }
}

/// ALWAYS stores the assistant message (a failed answer keeps its text plus `FAILED_NOTE` and
/// `stopReason: "error"`), then adds the answer's and the follow-ups' tokens to today.
pub(super) fn store_answer(
    deps: &AskDeps<'_>,
    chat_id: &str,
    (answer, follow_ups): (Answer, FollowUps),
    started_ms: i64,
) -> AppResult<AskOutcome> {
    let now = deps.clock.now_ms();
    let note = match &answer.end {
        Err(_) => FAILED_NOTE,
        Ok(end) if end.stop_reason.as_deref() == Some("max_tokens") => CUT_OFF_NOTE,
        Ok(_) => "",
    };
    let mut stored = message(
        deps.ids.new_ulid(),
        Role::Assistant,
        final_text(&answer.text, note),
        now,
    );
    stored.citations = answer.citations;
    stored.model = Some(answer.model);
    stored.duration_ms = Some(u64::try_from(now - started_ms).unwrap_or(0));
    stored.follow_ups = follow_ups.questions;
    let end = match answer.end {
        Ok(end) => end,
        Err(e) => {
            stored.stop_reason = Some("error".to_owned());
            deps.chats.put_message(chat_id, &stored)?;
            return Err(e);
        }
    };
    stored.usage = Some(end.usage);
    stored.stop_reason = end.stop_reason;
    deps.chats.put_message(chat_id, &stored)?;
    deps.meter
        .add_tokens(&utc_day(now), &add(end.usage, follow_ups.usage))?;
    Ok(AskOutcome {
        message: stored,
        usage: end.usage,
    })
}
