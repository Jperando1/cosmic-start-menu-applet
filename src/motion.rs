//! How the menu moves when it opens and closes: a fade with a short slide,
//! as pure arithmetic over elapsed time.
//!
//! One eased value drives both halves, so the card's opacity and its distance
//! from rest always agree: it rises the last few pixels as it becomes solid,
//! and sinks back as it fades. The surface itself carries the result — the
//! opacity through `wp_alpha_modifier_v1`, the slide through the layer
//! surface's margin — so nothing here knows about Wayland or iced, and every
//! rule is a unit test.

use std::time::Duration;

/// How far from its resting place the card starts, and finishes, in pixels:
/// enough to read as movement, little enough to read as settling rather than
/// travelling.
pub const SLIDE_PX: i32 = 12;
pub const DEFAULT_OPEN_MS: u16 = 140;
pub const DEFAULT_CLOSE_MS: u16 = 80;
pub const MAX_ANIMATION_MS: u16 = 500;
/// The most one step may advance the motion, whatever the real gap.
///
/// The first frame after the content appears is the expensive one — text is
/// shaped and icons uploaded — and its gap can be several frames long. Taken
/// at face value it threw the card a third of the way up in one frame; capped
/// at one frame of a 60 Hz display, a slow frame merely holds the motion back
/// by the time it lost.
pub const MAX_STEP: Duration = Duration::from_millis(17);

pub fn duration_from_ms(milliseconds: u16) -> Duration {
    Duration::from_millis(u64::from(milliseconds.min(MAX_ANIMATION_MS)))
}

/// Which way the card is moving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Opening,
    Closing,
}

/// Where a motion is: its direction, and how far along it is in time, from
/// 0 to 1. Eased into opacity and offset by [`Motion::frame`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    phase: Phase,
    progress: f32,
    open_duration: Duration,
    close_duration: Duration,
}

/// What one step puts on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// The surface's opacity, 0 (invisible) to 1.
    pub opacity: f32,
    /// How far the card sits from its resting place, towards the edge it is
    /// anchored to, in whole pixels — the layer surface's margin moves in
    /// whole pixels, and rounding here keeps the steps the caller sends equal
    /// to the steps the card actually takes.
    pub offset: i32,
    /// The motion has arrived: fully shown at rest, or fully gone.
    pub done: bool,
}

impl Motion {
    /// From invisible and low, rising into place.
    pub fn opening(open_duration: Duration, close_duration: Duration) -> Self {
        Self {
            phase: Phase::Opening,
            progress: if open_duration.is_zero() { 1.0 } else { 0.0 },
            open_duration,
            close_duration,
        }
    }

    /// From fully shown at rest, sinking away.
    pub fn closing(open_duration: Duration, close_duration: Duration) -> Self {
        Self {
            phase: Phase::Closing,
            progress: if close_duration.is_zero() { 1.0 } else { 0.0 },
            open_duration,
            close_duration,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// What the motion shows now, without moving it.
    pub fn frame(&self) -> Frame {
        let opacity = opacity(self.phase, self.progress);
        Frame {
            opacity,
            offset: offset(opacity),
            done: self.progress >= 1.0,
        }
    }

    /// Move the motion on by `elapsed`, at most [`MAX_STEP`], and return what
    /// it shows.
    pub fn advance(&mut self, elapsed: Duration) -> Frame {
        let step = elapsed.min(MAX_STEP);
        let total = match self.phase {
            Phase::Opening => self.open_duration,
            Phase::Closing => self.close_duration,
        };
        self.progress = if total.is_zero() {
            1.0
        } else {
            (self.progress + step.as_secs_f32() / total.as_secs_f32()).min(1.0)
        };
        self.frame()
    }

    /// The same card turned round mid-flight: a press during the fade-out
    /// brings it back up, and one during the fade-in sends it away again.
    ///
    /// The two directions use different curves, so the new progress is found
    /// by inverting the new curve at the opacity on screen now. Restarting the
    /// other curve from its own beginning instead made the card blink — fully
    /// solid for a frame on the way down, or gone on the way up.
    pub fn reversed(self) -> Self {
        let opacity = self.frame().opacity;
        let (phase, progress, duration) = match self.phase {
            Phase::Opening => (
                Phase::Closing,
                closing_progress_at(opacity),
                self.close_duration,
            ),
            Phase::Closing => (
                Phase::Opening,
                opening_progress_at(opacity),
                self.open_duration,
            ),
        };
        Self {
            phase,
            progress: if duration.is_zero() { 1.0 } else { progress },
            open_duration: self.open_duration,
            close_duration: self.close_duration,
        }
    }
}

/// Ease-out to open (fast start, gentle landing); ease-in to close (gentle
/// start, quick exit).
fn opacity(phase: Phase, progress: f32) -> f32 {
    let p = progress.clamp(0.0, 1.0);
    match phase {
        Phase::Opening => 1.0 - (1.0 - p).powi(3),
        Phase::Closing => 1.0 - p * p,
    }
}

/// The inverse of the opening curve.
fn opening_progress_at(opacity: f32) -> f32 {
    1.0 - (1.0 - opacity.clamp(0.0, 1.0)).cbrt()
}

/// The inverse of the closing curve.
fn closing_progress_at(opacity: f32) -> f32 {
    (1.0 - opacity.clamp(0.0, 1.0)).sqrt()
}

fn offset(opacity: f32) -> i32 {
    (SLIDE_PX as f32 * (1.0 - opacity)).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One 60 Hz frame.
    const FRAME: Duration = Duration::from_micros(16_667);
    const TEST_OPEN: Duration = Duration::from_millis(60);
    const TEST_CLOSE: Duration = Duration::from_millis(60);

    fn opening() -> Motion {
        Motion::opening(TEST_OPEN, TEST_CLOSE)
    }

    fn closing() -> Motion {
        Motion::closing(TEST_OPEN, TEST_CLOSE)
    }

    /// Run a motion frame by frame until it arrives, returning every frame.
    fn run(mut m: Motion) -> Vec<Frame> {
        let mut out = vec![m.frame()];
        for _ in 0..1000 {
            let f = m.advance(FRAME);
            out.push(f);
            if f.done {
                return out;
            }
        }
        panic!("the motion never arrived");
    }

    fn elapsed(frames: &[Frame]) -> Duration {
        FRAME * (frames.len().saturating_sub(1) as u32)
    }

    fn max_offset_step(phase: Phase, duration: Duration) -> i32 {
        let progress = (FRAME.min(MAX_STEP).as_secs_f32() / duration.as_secs_f32()).min(1.0);
        let moved = match phase {
            Phase::Opening => 1.0 - (1.0 - progress).powi(3),
            Phase::Closing => progress * (2.0 - progress),
        };
        (SLIDE_PX as f32 * moved).ceil() as i32
    }

    #[test]
    fn an_opening_starts_hidden_and_low_and_lands_solid_in_place() {
        let first = opening().frame();
        assert_eq!(first.opacity, 0.0);
        assert_eq!(first.offset, SLIDE_PX);
        assert!(!first.done);
        let last = *run(opening()).last().unwrap();
        assert_eq!(last.opacity, 1.0);
        assert_eq!(last.offset, 0);
        assert!(last.done);
    }

    #[test]
    fn a_close_starts_solid_in_place_and_ends_gone_and_low() {
        let first = closing().frame();
        assert_eq!((first.opacity, first.offset), (1.0, 0));
        let last = *run(closing()).last().unwrap();
        assert_eq!(last.opacity, 0.0);
        assert_eq!(last.offset, SLIDE_PX);
        assert!(last.done);
    }

    #[test]
    fn each_direction_finishes_within_one_frame_of_its_configured_duration() {
        for (motion, duration) in [(opening(), TEST_OPEN), (closing(), TEST_CLOSE)] {
            let frames = run(motion);
            let elapsed = elapsed(&frames);
            assert!(elapsed >= duration, "{elapsed:?} ended before {duration:?}");
            assert!(
                elapsed - duration <= FRAME,
                "{elapsed:?} ended too long after {duration:?}"
            );
        }
    }

    #[test]
    fn opening_and_closing_use_independent_durations() {
        let open = Duration::from_millis(120);
        let close = Duration::from_millis(240);
        for (motion, duration) in [
            (Motion::opening(open, close), open),
            (Motion::closing(open, close), close),
        ] {
            let actual = elapsed(&run(motion));
            assert!(actual >= duration);
            assert!(actual - duration <= FRAME);
        }

        let reversed = Motion::opening(open, close).reversed();
        assert_eq!(reversed.close_duration, close);
        assert_eq!(reversed.open_duration, open);
    }

    #[test]
    fn zero_duration_finishes_immediately() {
        let opened = Motion::opening(Duration::ZERO, TEST_CLOSE).frame();
        assert_eq!((opened.opacity, opened.offset, opened.done), (1.0, 0, true));

        let closed = Motion::closing(TEST_OPEN, Duration::ZERO).frame();
        assert_eq!(
            (closed.opacity, closed.offset, closed.done),
            (0.0, SLIDE_PX, true)
        );
    }

    #[test]
    fn opening_eases_out_and_closing_eases_in() {
        let half = Motion {
            phase: Phase::Opening,
            progress: 0.5,
            open_duration: TEST_OPEN,
            close_duration: TEST_CLOSE,
        }
        .frame();
        // Most of the way there by half time: a fast start that lands softly.
        assert!(half.opacity > 0.8, "{half:?}");
        let half = Motion {
            phase: Phase::Closing,
            progress: 0.5,
            open_duration: TEST_OPEN,
            close_duration: TEST_CLOSE,
        }
        .frame();
        // Barely begun by half time: a gentle start that leaves quickly.
        assert!(half.opacity > 0.7, "{half:?}");
        // Both move steadily one way: never back, never a jump of the slide.
        for (motion, phase, duration) in [
            (opening(), Phase::Opening, TEST_OPEN),
            (closing(), Phase::Closing, TEST_CLOSE),
        ] {
            let frames = run(motion);
            let max_step = max_offset_step(phase, duration);
            for pair in frames.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                assert!((b.offset - a.offset).abs() <= max_step, "{a:?} -> {b:?}");
            }
        }
        for pair in run(opening()).windows(2) {
            assert!(pair[1].opacity >= pair[0].opacity);
            assert!(pair[1].offset <= pair[0].offset);
        }
        for pair in run(closing()).windows(2) {
            assert!(pair[1].opacity <= pair[0].opacity);
            assert!(pair[1].offset >= pair[0].offset);
        }
    }

    #[test]
    fn a_slow_frame_moves_the_motion_by_one_frame_at_most() {
        let mut slow = opening();
        let mut fast = opening();
        // The first content frame took half a second to render.
        assert_eq!(
            slow.advance(Duration::from_millis(500)),
            fast.advance(MAX_STEP)
        );
        assert_eq!(slow.frame().done, TEST_OPEN <= MAX_STEP);
    }

    #[test]
    fn a_zero_step_shows_the_same_frame_again() {
        // How the clock is started: the first step after the content appears
        // moves nothing, so the motion begins from the frame that was ready.
        let mut m = opening();
        let before = m.frame();
        assert_eq!(m.advance(Duration::ZERO), before);
    }

    #[test]
    fn turning_round_mid_flight_never_jumps() {
        for steps in 0..12 {
            for start in [opening(), closing()] {
                let mut m = start;
                for _ in 0..steps {
                    m.advance(FRAME);
                }
                let before = m.frame();
                let turned = m.reversed();
                let after = turned.frame();
                assert_ne!(turned.phase(), m.phase());
                assert!(
                    (before.opacity - after.opacity).abs() < 1e-4,
                    "{steps} steps: {before:?} -> {after:?}"
                );
                assert!((before.offset - after.offset).abs() <= 1);
            }
        }
    }

    #[test]
    fn a_press_during_the_fade_out_brings_the_card_back_up() {
        let mut m = closing();
        m.advance(FRAME);
        m.advance(FRAME);
        let low = m.frame().opacity;
        let mut back = m.reversed();
        let next = back.advance(FRAME);
        // Up from where it was, not from nothing.
        assert!(next.opacity > low, "{low} -> {next:?}");
        let last = *run(back).last().unwrap();
        assert_eq!((last.opacity, last.offset), (1.0, 0));
    }

    #[test]
    fn a_finished_motion_turns_round_from_its_end() {
        let mut gone = closing();
        while !gone.advance(FRAME).done {}
        let again = gone.reversed();
        assert_eq!(again.frame().opacity, 0.0);
        assert_eq!(again.frame().offset, SLIDE_PX);
    }
}
