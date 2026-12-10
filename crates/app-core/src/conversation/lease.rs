//! Prevent two host entry points from mutating one provider thread concurrently.
use anyhow::{ensure, Result};
use std::{
    collections::HashSet,
    sync::{Mutex, OnceLock},
};

static ACTIVE: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
pub struct TurnLease(String);

impl TurnLease {
    pub fn acquire(document_id: &str) -> Result<Self> {
        let mut active = ACTIVE
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        ensure!(
            active.insert(document_id.into()),
            "A conversation is already running for this document."
        );
        Ok(Self(document_id.into()))
    }
}
impl Drop for TurnLease {
    fn drop(&mut self) {
        ACTIVE
            .get()
            .unwrap()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lease_is_document_scoped_and_released_on_failure() {
        let first = TurnLease::acquire("lease-first").unwrap();
        assert!(TurnLease::acquire("lease-first").is_err());
        let _other = TurnLease::acquire("lease-other").unwrap();
        drop(first);
        assert!(TurnLease::acquire("lease-first").is_ok());
    }
}
