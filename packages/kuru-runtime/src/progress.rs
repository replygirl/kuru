//! Ephemeral, replaceable progress for one outward-facing provider request.

use std::sync::{Arc, Mutex};

use anyhow::Result;
use kuru_connectors::{ProviderEvent, ProviderSink};
use kuru_core::{ContextEstimate, ContextSourceSize, UsagePhase};
use tokio::sync::{mpsc, watch};

const TEXT_LIMIT: usize = 8 * 1024;
const SUMMARY_LIMIT: usize = 2 * 1024;
/// Activity while the model is producing facing text or a visible summary.
const RESPONDING: &str = "Responding";
/// Activity once a tool call is streaming. The provider stream carries no tool
/// identity while arguments are still arriving, so this stays deliberately
/// generic; the raw catalog name reaches the view later on `Event::ToolStarted`.
const CALLING_TOOL: &str = "Calling tool";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacingProgress {
    pub turn_id: String,
    pub request_round: u32,
    pub seq: u64,
    pub text_tail: String,
    pub text_truncated: bool,
    pub summary_tail: String,
    pub summary_truncated: bool,
    pub activity: String,
    pub activity_truncated: bool,
}

/// The visible summary at the end of one successful speaking request.
/// Only streaming text from the active preview can enter this local channel.
/// This is transient terminal output. Never forward it to history or clients.
#[derive(Debug)]
pub struct SpeakingSummary {
    pub turn_id: String,
    pub actor: String,
    pub request_round: u32,
    pub text: String,
    pub truncated: bool,
}

/// Bounded, replaceable facts for one prepared provider request. No request
/// content or opaque native continuation is retained here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestContext {
    pub operation_id: String,
    pub actor_id: String,
    pub phase: UsagePhase,
    pub estimate: ContextEstimate,
    /// Runtime-visible source inventory; final wire fit remains connector-owned.
    pub runtime_sources: Vec<ContextSourceSize>,
    pub omitted_public_rows: u64,
    pub omitted_summary_rows: u64,
    pub omitted_private_rows: u64,
    pub omitted_native_groups: u64,
    pub omitted_note_rows: u64,
}

/// At most the latest prepared request and the latest facing request are kept.
/// A private consultation or automatic dream cannot erase the facing fit that
/// the just-completed user turn needs to present.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContextSnapshot {
    pub latest: Option<RequestContext>,
    pub latest_facing: Option<RequestContext>,
}

struct Shared {
    sender: watch::Sender<Option<FacingProgress>>,
    active: bool,
    seq: u64,
}

/// Owns the lifetime of previews for an admitted turn. Dropping it fences a
/// still-running actor before clearing the transport slot.
pub(crate) struct ProgressTurn {
    shared: Arc<Mutex<Shared>>,
    turn_id: String,
}

#[derive(Clone)]
pub(crate) struct ProgressDescriptor {
    shared: Arc<Mutex<Shared>>,
    turn_id: String,
    request_round: u32,
}

pub(crate) struct ProgressObserver {
    descriptor: ProgressDescriptor,
    text_tail: String,
    text_truncated: bool,
    summary_tail: String,
    summary_truncated: bool,
    activity: String,
    activity_truncated: bool,
}

impl ProgressTurn {
    pub(crate) fn new(sender: watch::Sender<Option<FacingProgress>>, turn_id: String) -> Self {
        sender.send_replace(None);
        Self {
            shared: Arc::new(Mutex::new(Shared {
                sender,
                active: true,
                seq: 0,
            })),
            turn_id,
        }
    }

    pub(crate) fn round(&self, request_round: u32) -> ProgressDescriptor {
        let descriptor = ProgressDescriptor {
            shared: self.shared.clone(),
            turn_id: self.turn_id.clone(),
            request_round,
        };
        descriptor.publish("", false, "", false, RESPONDING, false);
        descriptor
    }

    pub(crate) fn offer_summary(
        &self,
        actor: &str,
        round: u32,
        output: &mpsc::Sender<SpeakingSummary>,
    ) {
        // Reserve before looking at the watch slot. A slow or closed
        // presenter cannot delay a provider or allocate another preview.
        let Ok(slot) = output.try_reserve() else {
            return;
        };
        let Ok(shared) = self.shared.try_lock() else {
            return;
        };
        if shared.active
            && let Some(visible) = shared.sender.borrow().as_ref()
            && visible.turn_id == self.turn_id
            && visible.request_round == round
            && !visible.summary_tail.trim().is_empty()
        {
            slot.send(SpeakingSummary {
                turn_id: self.turn_id.clone(),
                actor: actor.to_owned(),
                request_round: round,
                text: visible.summary_tail.clone(),
                truncated: visible.summary_truncated,
            });
        }
    }

    pub(crate) fn finish(&self) {
        // Only full, replaceable snapshots are observable. Skipped sequence
        // values are harmless and retirement must still clear the previous one.
        let mut shared = self
            .shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        shared.active = false;
        shared.sender.send_replace(None);
    }
}

impl Drop for ProgressTurn {
    fn drop(&mut self) {
        self.finish();
    }
}

impl ProgressDescriptor {
    pub(crate) fn observer(&self) -> ProgressObserver {
        ProgressObserver {
            descriptor: self.clone(),
            text_tail: String::new(),
            text_truncated: false,
            summary_tail: String::new(),
            summary_truncated: false,
            activity: RESPONDING.into(),
            activity_truncated: false,
        }
    }

    fn publish(
        &self,
        text_tail: &str,
        text_truncated: bool,
        summary_tail: &str,
        summary_truncated: bool,
        activity: &str,
        activity_truncated: bool,
    ) {
        let mut shared = self
            .shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !shared.active {
            return;
        }
        shared.seq = shared.seq.saturating_add(1);
        shared.sender.send_replace(Some(FacingProgress {
            turn_id: self.turn_id.clone(),
            request_round: self.request_round,
            seq: shared.seq,
            text_tail: text_tail.into(),
            text_truncated,
            summary_tail: summary_tail.into(),
            summary_truncated,
            activity: activity.into(),
            activity_truncated,
        }));
    }
}

impl ProgressObserver {
    pub(crate) fn text(&mut self, fragment: &str) {
        push_tail(
            &mut self.text_tail,
            fragment,
            TEXT_LIMIT,
            &mut self.text_truncated,
        );
        self.set_responding();
        self.publish();
    }

    /// A selected speaker's bounded, transient reasoning-summary preview. The
    /// provider coordinates are intentionally ignored here; settled summaries
    /// remain private actor state and are not projected through progress.
    pub(crate) fn summary(&mut self, fragment: &str) {
        push_tail(
            &mut self.summary_tail,
            fragment,
            SUMMARY_LIMIT,
            &mut self.summary_truncated,
        );
        self.set_responding();
        self.publish();
    }

    /// A tool call is streaming. Only the fact of the call is recorded: the
    /// argument fragment is never retained or published.
    pub(crate) fn tool_call(&mut self) {
        if self.activity == CALLING_TOOL {
            return;
        }
        self.activity = CALLING_TOOL.into();
        self.activity_truncated = false;
        self.publish();
    }

    /// A facing text or visible-summary fragment arrived after a tool call
    /// was streaming (one round can carry a function-call item followed by
    /// a message item). The activity is not sticky: it must return to
    /// `Responding` so the label stays truthful for whichever kind of
    /// output is actually streaming now.
    fn set_responding(&mut self) {
        if self.activity == RESPONDING {
            return;
        }
        self.activity = RESPONDING.into();
        self.activity_truncated = false;
    }

    fn publish(&self) {
        self.descriptor.publish(
            &self.text_tail,
            self.text_truncated,
            &self.summary_tail,
            self.summary_truncated,
            &self.activity,
            self.activity_truncated,
        );
    }
}

impl ProviderSink for ProgressObserver {
    fn emit<'a>(
        &'a mut self,
        event: ProviderEvent,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async move {
            match event {
                ProviderEvent::TextDelta { text, .. } => self.text(&text),
                ProviderEvent::ReasoningSummaryDelta { text, .. } => self.summary(&text),
                ProviderEvent::ToolCallDelta { .. } => self.tool_call(),
                ProviderEvent::ContextMeasured(_)
                | ProviderEvent::Usage(_)
                | ProviderEvent::SettledReasoningSummaries(_)
                | ProviderEvent::Completed(_)
                | ProviderEvent::Failed { .. } => {}
            }
            Ok(())
        })
    }
}

fn push_tail(tail: &mut String, fragment: &str, limit: usize, truncated: &mut bool) {
    tail.push_str(fragment);
    if tail.len() > limit {
        let mut start = tail.len() - limit;
        while !tail.is_char_boundary(start) {
            start += 1;
        }
        tail.drain(..start);
        *truncated = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuru_connectors::ProviderReasoningSummary;

    #[test]
    fn poisoned_progress_still_retires_the_last_snapshot() {
        let (sender, receiver) = watch::channel(None);
        let turn = ProgressTurn::new(sender, "turn".into());
        let mut observer = turn.round(1).observer();
        observer.text("prefix");
        assert!(receiver.borrow().is_some());
        crate::poison(&turn.shared);
        drop(turn);
        observer.text("late");
        assert!(receiver.borrow().is_none());
    }

    #[test]
    fn preview_tail_is_utf8_bounded_and_terminally_fenced() {
        let (sender, mut receiver) = watch::channel(None);
        let turn = ProgressTurn::new(sender, "turn".into());
        let mut observer = turn.round(1).observer();
        observer.text(&"🙂".repeat(TEXT_LIMIT));
        let preview = receiver.borrow_and_update().clone().unwrap();
        assert_eq!(preview.turn_id, "turn");
        assert_eq!(preview.request_round, 1);
        assert_eq!(preview.text_tail.len(), TEXT_LIMIT);
        assert!(preview.text_truncated);
        drop(turn);
        observer.text("late");
        assert!(receiver.borrow().is_none());
    }

    #[test]
    fn plain_summary_delivery_is_bounded_fenced_and_never_waits() {
        let (sender, _) = watch::channel(None);
        let turn = ProgressTurn::new(sender, "turn".into());
        let (output, mut reader) = mpsc::channel(2);
        let mut first = turn.round(1).observer();
        first.text("unfinished answer");
        turn.offer_summary("a", 1, &output);
        first.summary("visible-one");
        turn.offer_summary("a", 2, &output);
        assert!(reader.try_recv().is_err());
        turn.offer_summary("a", 1, &output);
        turn.round(2)
            .observer()
            .summary(&"猫".repeat(SUMMARY_LIMIT));
        turn.offer_summary("b", 2, &output);
        // This deliberately leaves the receiver full until after the send.
        turn.offer_summary("b", 2, &output);
        let item = reader.try_recv().unwrap();
        assert_eq!(
            (
                item.turn_id.as_str(),
                item.actor.as_str(),
                item.request_round
            ),
            ("turn", "a", 1)
        );
        assert_eq!(item.text, "visible-one");
        assert!(!item.truncated);
        let item = reader.try_recv().unwrap();
        assert_eq!(item.actor, "b");
        assert!(item.truncated && item.text.len() <= SUMMARY_LIMIT);
        turn.finish();
        turn.offer_summary("b", 2, &output);
        assert!(reader.try_recv().is_err());
        drop(reader);
        turn.offer_summary("b", 2, &output);
    }

    #[tokio::test]
    async fn selected_preview_uses_streaming_text_but_ignores_settled_records() {
        kuru_memory::test_support::closing(async {
            let (sender, mut receiver) = watch::channel(None);
            let _turn = ProgressTurn::new(sender, "turn".into());
            let mut observer = _turn.round(1).observer();
            observer
                .emit(ProviderEvent::ReasoningSummaryDelta {
                    item_id: "stream-item".into(),
                    output_index: 7,
                    summary_index: 3,
                    text: "selected preview".into(),
                })
                .await
                .unwrap();
            let preview = receiver.borrow_and_update().clone().unwrap();
            assert_eq!(preview.summary_tail, "selected preview");

            observer
                .emit(ProviderEvent::SettledReasoningSummaries(vec![
                    ProviderReasoningSummary {
                        item_id: Some("settled-item".into()),
                        output_index: Some(11),
                        summary_index: 5,
                        text: "private settled record".into(),
                    },
                ]))
                .await
                .unwrap();
            assert!(
                !receiver.has_changed().unwrap(),
                "settled record must not republish public progress"
            );
        })
        .await
    }
}
