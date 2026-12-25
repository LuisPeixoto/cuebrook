use serde::{Deserialize, Serialize};

/// A duration or a position inside a media, in whole milliseconds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Millis(pub u64);

/// A date, in milliseconds since 1970, UTC. The core never reads the clock: who calls says what time it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Moment(pub i64);

pub const BIN_DAYS: i64 = 30;
const DAY: i64 = 24 * 60 * 60 * 1000;

impl Moment {
    /// What entered the bin at this moment or before has already spent its thirty days there.
    pub fn bin_limit(self) -> Self {
        Self(self.0.saturating_sub(BIN_DAYS * DAY))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bin_keeps_thirty_whole_days() {
        let deleted = Moment(1_000);
        assert!(deleted > Moment(1_000 + 30 * DAY - 1).bin_limit());
        assert!(deleted <= Moment(1_000 + 30 * DAY).bin_limit());
    }
}
