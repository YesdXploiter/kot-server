//! World clock. While the server is closed for maintenance, it stands still for everyone. Bots live through missed time after the fact, so
//! they have their own "now".

use std::cell::Cell;
use std::sync::{PoisonError, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub const HOUR: f64 = 3600.0;
pub const DAY: f64 = 86400.0;

thread_local!(static MINE: Cell<Option<f64>> = const { Cell::new(None) });

/// How far the world clock has fallen behind the real one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lag {
    /// By how many seconds, over all closures.
    pub lost: f64,
    /// The moment at which the clock is stopped now.
    pub stopped: Option<f64>,
}

static LAG: RwLock<Lag> = RwLock::new(Lag { lost: 0.0, stopped: None });

pub fn lag() -> Lag {
    *LAG.read().unwrap_or_else(PoisonError::into_inner)
}
pub fn set_lag(lag: Lag) {
    *LAG.write().unwrap_or_else(PoisonError::into_inner) = lag;
}

pub fn stop() {
    let lag = lag();
    set_lag(Lag { stopped: lag.stopped.or(Some(real() - lag.lost)), ..lag });
}

/// The clock moves on from the same moment. `moment` - when this happened by the real clock.
pub fn go(moment: f64) {
    if let Some(stopped) = lag().stopped {
        set_lag(Lag { lost: moment - stopped, stopped: None });
    }
}

/// Month and day of this moment.
pub fn date(moment: f64) -> (i64, i64) {
    let days = (moment / DAY).floor() as i64 + 719_468; // from March 1 of year zero: the leap day then comes last
    let day = days.rem_euclid(146_097);
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    (if month < 10 { month + 3 } else { month - 9 }, day - (153 * month + 2) / 5 + 1)
}

/// Real time, seconds since 1970.
pub fn real() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |passed| passed.as_secs_f64())
}

pub fn now() -> f64 {
    MINE.get().unwrap_or_else(|| {
        let lag = lag();
        lag.stopped.unwrap_or_else(|| real() - lag.lost)
    })
}

/// Performs an action as if it were `moment` now.
pub fn at<T>(moment: f64, action: impl FnOnce() -> T) -> T {
    struct Back(Option<f64>);
    impl Drop for Back {
        fn drop(&mut self) {
            MINE.set(self.0);
        }
    }
    let _back = Back(MINE.replace(Some(moment)));
    action()
}
