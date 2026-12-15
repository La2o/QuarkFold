//! Estimate the current phase only. Jobs can reset their byte counters several
//! times (sampling, matching, encoding, verification, or another benchmark).
use quarkfold_engine::Format;
use std::time::Duration;

/// Track observable work separately from ETA. A compressor can keep writing
/// bytes for some time after it finishes reading the last input file.
#[derive(Default)]
pub(crate) struct Activity {
    last: Option<Snapshot>,
    changed: Duration,
}

#[derive(PartialEq)]
struct Snapshot {
    phase: &'static str,
    item: Option<usize>,
    processed: u64,
    read: u64,
    written: Option<u64>,
}

impl Activity {
    pub(crate) fn quiet_seconds(
        &mut self,
        p: &quarkfold_engine::Progress,
        processed: u64,
        now: Duration,
    ) -> u64 {
        let sample = Snapshot {
            phase: p.phase,
            item: p.active.first().map(|(id, _)| *id),
            processed,
            read: p.stream.map_or(0, |(bytes, _)| bytes),
            written: p.archive_bytes,
        };
        if self.last.as_ref() != Some(&sample) || now < self.changed {
            self.last = Some(sample);
            self.changed = now;
        }
        (now - self.changed).as_secs()
    }
}

#[derive(Default)]
pub(crate) struct Estimate {
    phase: &'static str,
    format: Option<Format>,
    total: u64,
    sampled_at: Duration,
    sampled_bytes: u64,
    last_change: Duration,
    rate: f64,
    samples: u32,
}

impl Estimate {
    pub(crate) fn observe(
        &mut self,
        phase: &'static str,
        format: Option<Format>,
        total: u64,
        done: u64,
        now: Duration,
    ) -> Option<(u64, u64)> {
        // Copying a batch of already compressed ZIP members uses the same
        // cumulative counter. Include that time in the overall ZIP rate.
        let phase = if phase == "Writing ZIP entries" {
            "Archiving"
        } else {
            phase
        };
        if (phase, format, total) != (self.phase, self.format, self.total)
            || done < self.sampled_bytes
            || now < self.sampled_at
            || total == 0
            || done >= total
        {
            *self = Self {
                phase,
                format,
                total,
                sampled_bytes: done,
                sampled_at: now,
                last_change: now,
                ..Self::default()
            };
            return None;
        }
        let interval = now - self.sampled_at;
        if interval >= Duration::from_millis(500) {
            let bytes = done - self.sampled_bytes;
            let speed = bytes as f64 / interval.as_secs_f64();
            if bytes > 0 {
                self.last_change = now;
                self.samples = self.samples.saturating_add(1);
            }
            // Smooth short bursts over roughly three seconds, independent
            // of how often the window repaints.
            let weight = if self.rate == 0.0 {
                1.0
            } else {
                1.0 - (-interval.as_secs_f64() / 3.0).exp()
            };
            self.rate += weight * (speed - self.rate);
            self.sampled_at = now;
            self.sampled_bytes = done;
        }
        if now - self.last_change >= Duration::from_secs(5) {
            self.samples = 0;
            self.rate = 0.0;
        }
        if self.samples < 2 || self.rate < 1.0 {
            return None;
        }
        let seconds = ((total - done) as f64 / self.rate).ceil() as u64;
        Some((self.rate.round() as u64, seconds))
    }
}

pub(crate) fn remaining(seconds: u64) -> String {
    match seconds {
        0..=59 => format!("{seconds} s"),
        60..=3599 => format!("{} min {:02} s", seconds / 60, seconds % 60),
        3600..=86399 => format!("{} h {:02} min", seconds / 3600, seconds / 60 % 60),
        _ => format!("{} d {:02} h", seconds / 86400, seconds / 3600 % 24),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_file_and_output_writes_reset_activity() {
        let mut activity = Activity::default();
        let mut p = quarkfold_engine::Progress::default();
        let mut tick = |p: &quarkfold_engine::Progress, seconds| {
            activity.quiet_seconds(p, 100, Duration::from_secs(seconds))
        };
        assert_eq!(tick(&p, 6), 0);
        assert_eq!(tick(&p, 16), 10);
        p.archive_bytes = Some(20);
        assert_eq!(tick(&p, 17), 0);
        p.archive_bytes = Some(40);
        assert_eq!(tick(&p, 23), 0);
        p.active.push((1, "next".into()));
        assert_eq!(tick(&p, 30), 0);
        p.phase = "Finishing compression";
        assert_eq!(tick(&p, 36), 0);
        assert_eq!(tick(&p, 44), 8);
    }

    #[test]
    fn stable_rate_then_stall_and_recovery() {
        let mut eta = Estimate::default();
        let mut tick = |ms, done| {
            eta.observe(
                "Archiving",
                Some(Format::Zip),
                1000,
                done,
                Duration::from_millis(ms),
            )
        };
        assert_eq!(tick(0, 0), None);
        assert_eq!(tick(500, 50), None);
        assert_eq!(tick(1000, 100), Some((100, 9)));
        assert_eq!(tick(1200, 145), Some((100, 9)));
        assert!(tick(6000, 145).unwrap().1 > 9);
        assert_eq!(tick(11000, 145), None);
        assert_eq!(tick(11500, 195), None);
        assert_eq!(tick(12000, 245), Some((100, 8)));
        assert_eq!(tick(12600, 1000), None);
    }

    #[test]
    fn reset_on_change_of_work() {
        let mut eta = Estimate::default();
        let mut sample =
            |s, phase, total, done| eta.observe(phase, None, total, done, Duration::from_secs(s));
        assert_eq!(sample(0, "Scanning", 0, 300), None);
        assert_eq!(sample(1, "Archiving", 100, 10), None);
        assert_eq!(sample(2, "Archiving", 100, 20), None);
        assert_eq!(sample(3, "Writing ZIP entries", 100, 30), Some((10, 7)));
        assert_eq!(sample(4, "Verifying", 100, 40), None);
        assert_eq!(sample(5, "Verifying", 100, 50), None);
        assert_eq!(sample(6, "Verifying", 100, 15), None);
        assert_eq!(sample(7, "Verifying", 100, 20), None);
        assert_eq!(sample(8, "Verifying", 200, 30), None);
        assert_eq!(sample(9, "Verifying", 200, 201), None);
    }

    #[test]
    fn short_durations_and_long_backups() {
        assert_eq!(remaining(59), "59 s");
        assert_eq!(remaining(61), "1 min 01 s");
        assert_eq!(remaining(3661), "1 h 01 min");
        assert_eq!(remaining(90000), "1 d 01 h");
    }
}
