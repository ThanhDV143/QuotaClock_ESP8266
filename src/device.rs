use serde::Serialize;

use crate::usage::UsageSnapshot;

#[derive(Debug, Serialize)]
pub struct LiveUpdate<'a> {
    pub schema_version: u8,
    pub sender_session: &'a str,
    pub sequence: u64,
    pub sent_at: i64,
    pub profiles: Vec<UsageSnapshot>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DeliveryError {
    InvalidUpdate,
    WrongSession,
    OutOfOrder,
}

/// Models the receiver side of an already-established local session in memory.
pub struct FakeDevice<'a> {
    session: &'a str,
    last_sequence: Option<u64>,
    profiles: Vec<UsageSnapshot>,
}

impl<'a> FakeDevice<'a> {
    pub fn new(session: &'a str) -> Self {
        Self {
            session,
            last_sequence: None,
            profiles: Vec::new(),
        }
    }

    pub fn receive(&mut self, update: LiveUpdate<'_>) -> Result<u64, DeliveryError> {
        if update.sender_session != self.session {
            return Err(DeliveryError::WrongSession);
        }
        if update.schema_version != 1
            || update.profiles.len() > 2
            || update
                .profiles
                .iter()
                .any(|profile| profile.windows.len() > 2)
        {
            return Err(DeliveryError::InvalidUpdate);
        }
        if let Some(previous) = self.last_sequence {
            if update.sequence < previous {
                return Err(DeliveryError::OutOfOrder);
            }
            if update.sequence == previous {
                return Ok(previous);
            }
        }
        self.profiles = update.profiles;
        self.last_sequence = Some(update.sequence);
        Ok(update.sequence)
    }

    pub fn profiles(&self) -> &[UsageSnapshot] {
        &self.profiles
    }
}
