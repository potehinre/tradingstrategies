pub(crate) struct StrategyState {
    pub(crate) candidate: i32,
    pub(crate) extreme_bar: Option<usize>,
    pub(crate) extreme_high: Option<f64>,
    pub(crate) extreme_low: Option<f64>,
    pub(crate) stop: Option<f64>,
    pub(crate) pending_stop: Option<f64>,
    pub(crate) signal_index: Option<usize>,
    pub(crate) entry_index: Option<usize>,
    pub(crate) cooldown_until: i64,
    pub(crate) streak: i32,
    pub(crate) block_day: Option<i32>,
    pub(crate) booked_trade: Option<usize>,
}

impl StrategyState {
    pub(crate) fn new() -> Self {
        Self {
            candidate: 0,
            extreme_bar: None,
            extreme_high: None,
            extreme_low: None,
            stop: None,
            pending_stop: None,
            signal_index: None,
            entry_index: None,
            cooldown_until: 0,
            streak: 0,
            block_day: None,
            booked_trade: None,
        }
    }

    pub(crate) fn reset_candidate(&mut self) {
        self.candidate = 0;
        self.extreme_bar = None;
        self.extreme_high = None;
        self.extreme_low = None;
    }

    pub(crate) fn reset_trade(&mut self) {
        self.stop = None;
        self.pending_stop = None;
        self.signal_index = None;
        self.entry_index = None;
    }
}
