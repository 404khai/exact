use super::*;

impl Plan {
    pub(super) fn validate_timers(&self) -> Result<(), PlanError> {
        let mut delays = self.timer_delays.iter().peekable();
        for (i, t) in self.timers.iter().enumerate() {
            if t.change
                && (!t.keyed
                    || !t.once
                    || t.frame
                    || t.interval_ms != 0
                    || t.wait != 0
                    || t.max_ms != 0
                    || t.tolerance_ms != 0)
            {
                return Err(PlanError::TimerWait { timer: i as u32 });
            }
            if (t.tolerance_ms != 0 && (t.wait != 0 || t.frame))
                || t.wait > 4
                || (t.wait != 0 && t.frame)
                || (t.max_ms != 0 && t.wait < 3)
            {
                return Err(PlanError::TimerWait { timer: i as u32 });
            }
            if t.frame && (t.interval_ms != 0 || t.once) {
                return Err(PlanError::FrameTimer { timer: i as u32 });
            }
            if !t.frame && !t.change && t.interval_ms == 0 {
                let Some(row) = delays.next_if(|r| r.timer.0 as usize == i) else {
                    return Err(PlanError::ZeroInterval { timer: i as u32 });
                };
                if !t.once || !(t.gated || t.keyed) || row.delay.len == 0 {
                    return Err(PlanError::TimerDelay { timer: i as u32 });
                }
            }
        }
        if let Some(row) = delays.next() {
            return Err(PlanError::TimerDelay { timer: row.timer.0 });
        }
        Ok(())
    }
}
