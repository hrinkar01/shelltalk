use crate::state::{
    MessageEvent::{ReceiptVerified, RetryLater},
    MessageState::{Delivered, Expired, Queued, Sending},
};

pub trait Clock {
    fn now_ms(&self) -> i64;
}

#[derive(Debug, Clone, PartialEq, Eq, Copy)]
pub enum MessageState {
    Queued,
    Sending,
    Delivered,
    Expired,
}

#[derive(Debug, Clone, PartialEq, Eq, Copy)]
pub enum MessageEvent {
    StartSend,
    RetryLater,
    ReceiptVerified,
    Expire,
}

pub fn transition_msg(
    current: MessageState,
    event: MessageEvent,
) -> Result<MessageState, &'static str> {
    match (current, event) {
        (Queued, crate::state::MessageEvent::StartSend) => Ok(Sending),
        (Sending, RetryLater) => Ok(Queued),
        (Sending, ReceiptVerified) => Ok(Delivered),
        (Queued | Sending, crate::state::MessageEvent::Expire) => Ok(Expired),
        _ => Err("Invalid state transistion!"),
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn valid_transition_test() {
        let current = crate::state::MessageState::Queued;
        let event = crate::state::MessageEvent::StartSend;
        let result = transition_msg(current, event);
        assert_eq!(result, Ok(Sending));
    }

    pub fn next_retry_delay_ms(attempt: u32) -> i64 {
        match attempt {
            0 => 0,
            1 => 5_000,
            2 => 15_000,
            3 => 45_000,
            4 => 120_000,
            5 => 300_000,
            _ => 900_000, // 15 min cap
        }
    }

    #[test]
    fn invalid_transition_test() {
        let current = crate::state::MessageState::Expired;
        let event = crate::state::MessageEvent::StartSend;
        let result = transition_msg(current, event);
        assert!(result.is_err());

        let current = crate::state::MessageState::Delivered;
        let event = crate::state::MessageEvent::RetryLater;
        let result = transition_msg(current, event);
        assert!(result.is_err());

        let current = crate::state::MessageState::Expired;
        let event = crate::state::MessageEvent::RetryLater;
        let result = transition_msg(current, event);
        assert!(result.is_err());

        let current = crate::state::MessageState::Expired;
        let event = crate::state::MessageEvent::ReceiptVerified;
        let result = transition_msg(current, event);
        assert!(result.is_err());
    }
}
