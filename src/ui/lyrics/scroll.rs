//! How the lyrics follow the song, a port of Spicy Lyrics Mobile's
//! `ScrollManager`, `ScrollPolicyController` and `RippleScroll`.
//!
//! - Scrolling by hand stops auto-scroll and hides the distance blur.
//! - Auto-scroll comes back once nothing has moved the lyrics for 750 ms and
//!   at least 5 points of the line being sung are on screen; it then holds
//!   still until the line changes.
//! - A jump of over a second in the song snaps to the line; shorter moves
//!   glide like Chromium's `scroll-behavior: smooth`.
//! - Handover, which is not Spicy's, moves in the pause before a line and has
//!   it in place as it starts. The idea comes from BitChord's lyrics.

use super::bloom;
use super::motion::{Bezier, Spring};
use super::timeline::{PRE_HIDDEN_DOT_LINE_MS, Role, TLine};

const USER_SCROLL_COOLDOWN_MS: f64 = 750.0;
const MIN_VISIBLE: f32 = 5.0;
const MIN_FLING_VELOCITY: f32 = 10.0;
const OVERSCROLL: f32 = 60.0;
const EDGE_RETURN_RATE: f32 = 12.0;
const MIN_GLIDE_FRAMES: f32 = 28.0;
const MAX_GLIDE_FRAMES: f32 = 90.0;
const GLIDE_EASE: Bezier = Bezier(0.4, 0.0, 0.0, 1.0);
const SMOOTH_SETTLE: f32 = 0.25;
const SMOOTH_SETTLE_SPEED: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    None,
    Snap,
    Smooth,
}

#[derive(Default)]
pub struct Policy {
    initialized: bool,
    last_time: f64,
    last_target: Option<usize>,
    /// A tapped line: the next jump is the reader's own and glides there.
    tapped: bool,
}

impl Policy {
    /// The reader tapped a line: glide to it rather than snap, as the jump
    /// comes from where they are looking.
    pub fn tapped(&mut self) {
        self.tapped = true;
    }

    pub fn decide(&mut self, lines: &[TLine], time: f64, lead: f64) -> (Option<usize>, Motion) {
        let replay = self.initialized && time <= 100.0 && self.last_time > 1_000.0;
        let tapped = std::mem::take(&mut self.tapped);
        let seek = self.initialized && (time - self.last_time).abs() > 1_000.0;
        let jumped = !self.initialized || replay || seek;
        let at = time + lead.max(0.0);
        let target = select_target(lines, at).or_else(|| {
            if jumped {
                last_started(lines, at)
            } else {
                self.last_target
            }
        });
        let motion = match target {
            None => Motion::None,
            // A tap's own jump glides to the line near the new playhead
            // instead of snapping, but the discontinuity still retargets.
            Some(_) if jumped && !tapped => Motion::Snap,
            Some(t) if Some(t) != self.last_target => Motion::Smooth,
            Some(_) => Motion::None,
        };
        self.initialized = true;
        self.last_time = time;
        self.last_target = target;
        (target, motion)
    }
}

fn sung_from(line: &TLine) -> f64 {
    line.words
        .iter()
        .find(|w| !w.text.trim().is_empty())
        .map_or(line.start, |w| w.start.max(line.start))
}

pub fn select_target(lines: &[TLine], t: f64) -> Option<usize> {
    // Runs every frame, so it scans the lines without collecting them. The
    // active lines are visited twice: once to find the front-most lead,
    // once to pick the anchor and the far end around it.
    let is_bg = |i: usize| lines[i].role == Role::Background;
    let lead_of = |i: usize| {
        let mut j = i;
        while j > 0 && is_bg(j) {
            j -= 1;
        }
        j
    };
    let mut interlude: Option<usize> = None;
    let mut front: Option<usize> = None;
    for (i, line) in lines.iter().enumerate() {
        if !(t >= line.start && t <= line.end) {
            continue;
        }
        if line.role == Role::Interlude && interlude.is_none() {
            interlude = Some(i);
        }
        let lead = lead_of(i);
        front = Some(front.map_or(lead, |f| f.max(lead)));
    }
    let front = front?;
    if let Some(index) = interlude
        && t > lines[index].end - PRE_HIDDEN_DOT_LINE_MS
        && let Some(next) = (index + 1..lines.len()).find(|&j| lines[j].role == Role::Lead)
    {
        return Some(next);
    }
    // lead_of grows with the index, so the kept leads are already sorted:
    // the first kept one is the anchor, the last kept one the far end.
    let mut anchor: Option<usize> = None;
    let mut last = 0;
    for (i, line) in lines.iter().enumerate() {
        if !(t >= line.start && t <= line.end)
            || (line.role == Role::Background && lead_of(i) < front)
        {
            continue;
        }
        let lead = lead_of(i);
        if anchor.is_none() {
            anchor = Some(lead);
        }
        last = lead;
    }
    let anchor = anchor?;
    let lookahead = (anchor + 1..lines.len()).filter(|&i| !is_bg(i)).nth(1);
    let mut group_end = lines[anchor].end;
    let mut k = anchor + 1;
    while k < lines.len() && is_bg(k) {
        group_end = group_end.max(lines[k].end);
        k += 1;
    }
    if lookahead.is_none_or(|l| group_end <= sung_from(&lines[l])) {
        return Some(anchor);
    }
    let adjacent = (anchor + 1..last).all(is_bg);
    Some(if adjacent { anchor } else { last })
}

fn last_started(lines: &[TLine], t: f64) -> Option<usize> {
    lines
        .iter()
        .rposition(|l| l.role != Role::Background && l.start <= t)
        .or_else(|| lines.iter().position(|l| l.role != Role::Background))
}

/// The least and the most time a Handover move takes, where the lines leave
/// it that much.
const RUN_UP_MS: (f64, f64) = (320.0, 540.0);
/// The least it takes for lines that follow each other faster than that.
const RUSHED_MS: f64 = 120.0;
/// How far past a line's start Handover looks. Most lyrics end a line where
/// the next one starts, and at that very moment the first still holds.
const PAST_START_MS: f64 = 1.0;
const HANDOVER_EASE: Bezier = Bezier(0.45, 0.0, 0.15, 1.0);
/// How much later each row under the line sets off, as a part of the move,
/// and how many rows down that still grows.
const HANDOVER_ROW_DELAY: f32 = 0.06;
const HANDOVER_ROWS: isize = 3;

/// Handover at one moment of a song.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handover {
    /// How far ahead of the song to look: at the next line's start from the
    /// moment to set off for it, and at the song itself the rest of the time.
    /// It never looks back, nor past the next line.
    pub lead: f64,
    /// How long a move that starts now takes, to end as the line starts.
    pub ms: u32,
}

pub fn handover(lines: &[TLine], time: f64) -> Handover {
    let (least, most) = RUN_UP_MS;
    let Some(next) = lines
        .iter()
        .find(|line| line.role == Role::Lead && line.start + PAST_START_MS > time)
    else {
        return Handover {
            lead: 0.0,
            ms: most as u32,
        };
    };
    let quiet_from = lines
        .iter()
        .filter(|line| line.role != Role::Interlude && line.start < next.start)
        .map(|line| {
            line.words
                .iter()
                .map(|word| word.end)
                .reduce(f64::max)
                .unwrap_or(line.end)
        })
        .fold(f64::NEG_INFINITY, f64::max);
    let run_up = (next.start - quiet_from).clamp(least, most);
    let left = next.start - time;
    if left > run_up {
        return Handover {
            lead: 0.0,
            ms: run_up as u32,
        };
    }
    Handover {
        lead: left + PAST_START_MS,
        ms: left.max(RUSHED_MS) as u32,
    }
}

pub struct Manager {
    pub scroll: f32,
    pub top: f32,
    pub user_scrolling: bool,
    pub hide_blur: bool,
    pub smooth: bool,
    pub rows: bool,
    /// Points per desktop CSS px: glide durations are in those.
    pub per_reference: f32,
    velocity: f32,
    last_drag: f64,
    last_user_move: f64,
    last_auto: Option<usize>,
    hold_until_change: bool,
    snap_next: bool,
    glide_from: f32,
    glide_to: f32,
    glide_elapsed: f32,
    glide_duration: f32,
    spring: Spring,
    spring_active: bool,
    spring_last: f32,
    /// Scrolled past an end and easing back to it.
    returning: bool,
}

impl Default for Manager {
    fn default() -> Self {
        Self {
            scroll: 0.0,
            top: 0.0,
            user_scrolling: false,
            hide_blur: false,
            smooth: false,
            rows: false,
            per_reference: 1.0,
            velocity: 0.0,
            last_drag: 0.0,
            last_user_move: 0.0,
            last_auto: None,
            hold_until_change: false,
            snap_next: true,
            glide_from: 0.0,
            glide_to: 0.0,
            glide_elapsed: 0.0,
            glide_duration: 0.0,
            spring: Spring::new(0.0, 1.0, 1.0),
            spring_active: false,
            spring_last: 0.0,
            returning: false,
        }
    }
}

impl Manager {
    fn bottom(&self, content: f32) -> f32 {
        (-content.max(0.0)).min(self.top)
    }

    /// Moves on by `dt`, and answers whether it jumped to its place at once.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        now_ms: f64,
        dt: f32,
        content: f32,
        target_index: Option<usize>,
        target_y: Option<f32>,
        snap: bool,
        target_visible: f32,
    ) -> bool {
        let top = self.top;
        let bottom = self.bottom(content);
        let mut y = self.scroll;
        self.returning = false;
        if target_y.is_none() && self.snap_next {
            self.scroll = top;
            self.snap_next = false;
            return true;
        }
        if let Some(goal) = target_y
            && (snap || self.snap_next)
        {
            let y = goal.clamp(bottom, top);
            self.take_back(target_index, y);
            self.snap_next = false;
            self.scroll = y;
            return true;
        }
        if self.user_scrolling {
            self.last_user_move = now_ms;
        } else if self.velocity.abs() > MIN_FLING_VELOCITY {
            y += self.velocity * dt;
            self.velocity *= (0.95_f32.ln() * dt.max(0.0) * 60.0).exp();
            if y > top + OVERSCROLL || y < bottom - OVERSCROLL {
                self.velocity = 0.0;
            }
            self.last_user_move = now_ms;
        } else {
            self.velocity = 0.0;
        }
        if self.hide_blur
            && !self.user_scrolling
            && self.velocity == 0.0
            && now_ms - self.last_user_move > USER_SCROLL_COOLDOWN_MS
            && target_visible >= MIN_VISIBLE
        {
            self.hide_blur = false;
            self.hold_until_change = true;
            self.settle(y);
        }
        if !self.hide_blur
            && let Some(goal) = target_y
        {
            if target_index != self.last_auto {
                self.last_auto = target_index;
                self.hold_until_change = false;
            }
            if !self.hold_until_change {
                y = self.glide(y, goal.clamp(bottom, top), dt);
            }
        }
        if !self.user_scrolling {
            let bound = y.clamp(bottom, top);
            if y != bound && self.velocity == 0.0 {
                y += (bound - y) * (dt * EDGE_RETURN_RATE).min(1.0);
                if (bound - y).abs() < 0.5 {
                    y = bound;
                }
                self.returning = y != bound;
                if !self.hide_blur {
                    self.settle(y);
                }
            }
        }
        self.scroll = y;
        false
    }

    /// The same lyrics were laid out again: jump to the line's new place.
    pub fn relayout(&mut self) {
        if !self.hide_blur {
            self.snap_next = true;
        }
    }

    /// A wheel or trackpad moved the lyrics by `dy` points.
    pub fn wheel(&mut self, now_ms: f64, dy: f32, content: f32) {
        self.hide_blur = true;
        self.velocity = 0.0;
        self.last_user_move = now_ms;
        let bottom = self.bottom(content);
        self.scroll = (self.scroll + dy).clamp(bottom - OVERSCROLL, self.top + OVERSCROLL);
        self.settle(self.scroll);
    }

    pub fn drag_start(&mut self, now_ms: f64) {
        self.user_scrolling = true;
        self.hide_blur = true;
        self.velocity = 0.0;
        self.last_drag = now_ms;
        self.last_user_move = now_ms;
    }

    pub fn drag(&mut self, now_ms: f64, dy: f32, content: f32) {
        let dt = ((now_ms - self.last_drag) / 1000.0) as f32;
        if dt > 0.0 {
            self.velocity = self.velocity * 0.4 + (dy / dt) * 0.6;
        }
        self.last_drag = now_ms;
        self.last_user_move = now_ms;
        let outside = self.scroll > self.top || self.scroll < self.bottom(content);
        self.scroll += if outside { dy * 0.5 } else { dy };
    }

    pub fn drag_end(&mut self, now_ms: f64) {
        self.user_scrolling = false;
        if now_ms - self.last_drag > 80.0 {
            self.velocity = 0.0;
        }
    }

    /// A tapped line or the back-to-the-song button: auto-scroll takes over.
    pub fn return_to_active(&mut self) {
        self.take_back(None, self.scroll);
    }

    /// Whether the lyrics are on the move. Lyrics left where a hand put them
    /// are not, however long they stay there; see [`Self::takes_over_in`].
    pub fn moving(&self) -> bool {
        self.spring_active
            || self.glide_elapsed < self.glide_duration
            || self.velocity != 0.0
            || self.user_scrolling
            || self.returning
    }

    /// How many milliseconds from now auto-scroll takes the lyrics back, or
    /// `None` when it has them, or will not for as long as they stay put.
    pub fn takes_over_in(&self, now_ms: f64, target_visible: f32) -> Option<f64> {
        (self.hide_blur && !self.moving() && target_visible >= MIN_VISIBLE).then(|| {
            // `update` waits until the cooldown is past, not just reached.
            (USER_SCROLL_COOLDOWN_MS + 1.0 - (now_ms - self.last_user_move)).max(1.0)
        })
    }

    fn glide(&mut self, y: f32, goal: f32, dt: f32) -> f32 {
        if self.rows {
            return goal;
        }
        if self.smooth {
            return self.spring_glide(y, goal, dt);
        }
        if (goal - self.glide_to).abs() > 0.5 {
            self.glide_from = y;
            self.glide_to = goal;
            self.glide_elapsed = 0.0;
            let reference = (goal - y).abs() / self.per_reference.max(0.01);
            // Spotify's line change takes about half a second however short
            // the step; a bare square root made one-line steps snap past.
            self.glide_duration =
                (reference.sqrt() * 2.0).clamp(MIN_GLIDE_FRAMES, MAX_GLIDE_FRAMES) / 60.0;
        }
        if self.glide_elapsed >= self.glide_duration {
            return self.glide_to;
        }
        self.glide_elapsed += dt;
        let t = (self.glide_elapsed / self.glide_duration).clamp(0.0, 1.0);
        self.glide_from + (self.glide_to - self.glide_from) * GLIDE_EASE.ease(t)
    }

    fn spring_glide(&mut self, y: f32, goal: f32, dt: f32) -> f32 {
        if !self.spring_active {
            if (goal - y).abs() < SMOOTH_SETTLE {
                return goal;
            }
            self.spring = Spring::new(y, 1.0, 1.0);
            self.spring_active = true;
            self.spring_last = y;
        }
        self.spring.set_goal(goal);
        // The stage already limits dt to one animation step. The analytic
        // spring can consume that whole step even at the 15 FPS cap.
        let position = self.spring.step(dt);
        let moved = (position - self.spring_last).abs();
        self.spring_last = position;
        if (position - goal).abs() < SMOOTH_SETTLE && moved < SMOOTH_SETTLE_SPEED {
            self.spring_active = false;
            return goal;
        }
        position
    }

    fn settle(&mut self, y: f32) {
        self.spring_active = false;
        self.glide_from = y;
        self.glide_to = y;
        self.glide_elapsed = 0.0;
        self.glide_duration = 0.0;
    }

    fn take_back(&mut self, target: Option<usize>, y: f32) {
        self.settle(y);
        self.velocity = 0.0;
        self.hide_blur = false;
        self.hold_until_change = false;
        self.last_auto = target;
    }
}

#[derive(Clone, Copy)]
struct Row {
    p: f32,
    v: f32,
    goal: f32,
    next: f32,
    wait: f32,
    from: f32,
    at: f32,
    dur: f32,
}

impl Row {
    fn new(p: f32) -> Self {
        Self {
            p,
            v: 0.0,
            goal: p,
            next: p,
            wait: 0.0,
            from: p,
            at: 0.0,
            dur: 0.0,
        }
    }
}

/// A move between lines that takes a set time, in milliseconds.
#[derive(Clone, Copy, Debug)]
pub enum Timed {
    Bloom(u32),
    Handover(u32),
}

impl Timed {
    fn seconds(self) -> f32 {
        let (Self::Bloom(ms) | Self::Handover(ms)) = self;
        ms as f32 / 1000.0
    }

    /// How much later the row `below` rows under the line sets off.
    fn delay(self, below: isize) -> f32 {
        match self {
            Self::Bloom(_) => bloom::row_delay_ms(below) as f32 / 1000.0,
            Self::Handover(_) => {
                self.seconds() * HANDOVER_ROW_DELAY * below.clamp(0, HANDOVER_ROWS) as f32
            }
        }
    }

    fn ease(self) -> Bezier {
        match self {
            Self::Bloom(_) => bloom::SCROLL_EASE,
            Self::Handover(_) => HANDOVER_EASE,
        }
    }
}

/// Bloom and Handover: each row follows the list on its own, the rows below
/// the line a little later each.
#[derive(Default)]
pub struct Ripple {
    rows: Vec<Row>,
    scroll: f32,
    target: Option<usize>,
    clock: f32,
}

impl Ripple {
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        from: f32,
        to: f32,
        target: Option<usize>,
        tops: &[f32],
        heights: &[f32],
        anchor: f32,
        viewport: f32,
        dt: f32,
        snap: bool,
        user: bool,
        timed: Option<Timed>,
    ) -> bool {
        let elapsed = dt.clamp(0.0, 0.1);
        self.clock += elapsed;
        if snap || (to - from).abs() > viewport * 0.7 {
            self.rows = vec![Row::new(to); tops.len()];
            self.scroll = to;
            self.target = target;
            return false;
        }
        if self.rows.len() != tops.len() {
            self.rows = vec![Row::new(from); tops.len()];
        }
        if user {
            for row in &mut self.rows {
                row.p += to - self.scroll;
                row.dur = 0.0;
            }
        }
        if (to - self.scroll).abs() >= 0.01
            && let Some(timed) = timed
            && !user
        {
            let changed = target != self.target;
            let clock = self.clock;
            for (i, row) in self.rows.iter_mut().enumerate() {
                row.v = 0.0;
                row.wait = 0.0;
                row.goal = to;
                row.next = to;
                if !changed && row.dur > 0.0 {
                    continue;
                }
                row.from = row.p;
                let below = target.map_or(0, |t| i as isize - t as isize);
                row.at = clock + timed.delay(below);
                row.dur = timed.seconds();
            }
            self.target = target;
        } else if (to - self.scroll).abs() >= 0.01 {
            let mut delay = 0.0;
            let mut step = 0.042;
            let changed = target != self.target;
            for (i, row) in self.rows.iter_mut().enumerate() {
                row.next = to;
                if user || anchor + tops[i] + heights[i] + from <= 0.0 {
                    row.goal = to;
                    row.wait = 0.0;
                } else if changed {
                    row.wait = delay;
                    if delay == 0.0 {
                        row.goal = to;
                    }
                    delay += step;
                    if i >= target.unwrap_or(0) {
                        step *= 0.9;
                    }
                } else if row.wait == 0.0 {
                    row.goal = to;
                }
            }
            self.target = target;
        }
        self.scroll = to;
        let mut active = false;
        let w = 2.0 * std::f32::consts::PI * 2.1;
        let ease = timed.map_or(bloom::SCROLL_EASE, Timed::ease);
        for row in &mut self.rows {
            if user {
                row.goal = to;
                row.wait = 0.0;
            }
            if row.dur > 0.0 {
                let u = ((self.clock - row.at) / row.dur).clamp(0.0, 1.0);
                row.p = row.from + (row.goal - row.from) * ease.ease(u);
                if u >= 1.0 && row.goal == to {
                    row.p = to;
                    row.dur = 0.0;
                } else {
                    active = true;
                }
                continue;
            }
            if row.wait > 0.0 {
                row.wait = (row.wait - elapsed).max(0.0);
                if row.wait == 0.0 {
                    row.goal = row.next;
                }
            }
            let q = (-w * elapsed).exp();
            let o = row.p - row.goal;
            let k = row.v + w * o;
            row.p = (o + k * elapsed) * q + row.goal;
            row.v = (row.v - w * k * elapsed) * q;
            if row.wait == 0.0 && row.goal == to && (row.p - to).abs() < 0.2 && row.v.abs() < 4.0 {
                row.p = to;
                row.v = 0.0;
            } else {
                active = true;
            }
        }
        active
    }

    pub fn offset(&self, index: usize) -> f32 {
        if self.rows.is_empty() {
            return 0.0;
        }
        self.rows[index.min(self.rows.len() - 1)].p - self.scroll
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::lyrics::timeline::Word;

    #[test]
    fn smooth_scroll_advances_the_whole_capped_frame() {
        let mut slow = Manager::default();
        let mut fast = Manager::default();
        let step = crate::ui::lyrics::frame::longest_step(Some(15));
        let one = slow.spring_glide(0.0, 100.0, step);
        let halfway = fast.spring_glide(0.0, 100.0, step / 2.0);
        let two = fast.spring_glide(halfway, 100.0, step / 2.0);
        assert!((one - two).abs() < 0.001);
    }

    fn line(start: f64, end: f64, role: Role) -> TLine {
        TLine {
            words: vec![Word {
                text: "x".into(),
                start,
                end,
                glued: false,
                letters: Vec::new(),
            }],
            start,
            end,
            role,
            group: 0,
            opposite: false,
            line_timed: false,
            text: String::new(),
            notes: Vec::new(),
        }
    }

    #[test]
    fn the_target_is_the_line_being_sung_not_its_background() {
        let lines = vec![
            line(0.0, 1000.0, Role::Lead),
            line(500.0, 1500.0, Role::Background),
            line(1200.0, 2000.0, Role::Lead),
        ];
        assert_eq!(select_target(&lines, 600.0), Some(0));
        assert_eq!(select_target(&lines, 1300.0), Some(2));
    }

    /// Plays `lines` through a frame at a time, and answers when Handover set
    /// off for each line and how long it gave the move.
    fn handovers(lines: &[TLine]) -> Vec<(usize, f64, f64)> {
        let mut policy = Policy::default();
        let (mut at, mut held) = (0.0, None);
        let mut moves = Vec::new();
        for time in 0..12_000 {
            let time = f64::from(time);
            let now = handover(lines, time);
            assert!(time + now.lead >= at, "it looks back at {time}");
            at = time + now.lead;
            let (target, _) = policy.decide(lines, time, now.lead);
            if target != held {
                assert!(target > held, "back to {target:?} at {time}");
                held = target;
                moves.push((target.unwrap(), time, f64::from(now.ms)));
            }
        }
        moves
    }

    /// Handover sets off in the pause before a line, not before the pause,
    /// and every move ends as its line starts.
    #[test]
    fn handover_sets_off_in_the_pause_before_a_line() {
        let mut lines = vec![
            line(1_000.0, 2_000.0, Role::Lead),
            line(2_400.0, 2_500.0, Role::Lead),
            line(2_600.0, 4_000.0, Role::Lead),
            line(9_000.0, 10_000.0, Role::Lead),
        ];
        assert_eq!(handover(&lines, 0.0).ms, 540, "nothing is sung before");
        assert_eq!(handover(&lines, 1_999.0).lead, 0.0);
        assert_eq!(handover(&lines, 9_500.0).lead, 0.0, "after the last line");
        let moves = handovers(&lines);
        assert_eq!(moves[1], (1, 2_000.0, 400.0), "the pause itself");
        assert_eq!(moves[2].0, 2);
        assert_eq!(moves[3], (3, 8_460.0, 540.0), "no more than this");
        for (index, from, ms) in &moves[1..] {
            let late = from + ms - lines[*index].start;
            assert!(late.abs() <= 1.0, "line {index} is {late} ms late");
        }

        // The dots of an interlude are gone to as they come, not early.
        lines[3] = line(4_000.0, 9_000.0, Role::Interlude);
        assert_eq!(handover(&lines, 3_900.0).lead, 0.0);
    }

    /// Lyrics timed by the line end each line where the next one starts.
    #[test]
    fn handover_is_on_time_without_a_pause() {
        let lines: Vec<TLine> = [1_000.0, 3_000.0, 5_000.0, 5_200.0, 9_000.0]
            .windows(2)
            .map(|edges| line(edges[0], edges[1], Role::Lead))
            .collect();
        let moves = handovers(&lines);
        assert_eq!(moves.len(), 4);
        assert_eq!(moves[1], (1, 2_680.0, 320.0));
        assert_eq!(moves[2], (2, 4_680.0, 320.0));
        let (index, from, ms) = moves[3];
        assert_eq!(index, 3);
        assert!((from + ms - 5_200.0).abs() <= 1.0, "{from} {ms}");
    }

    /// The line itself moves for exactly the run-up; the rows under it set
    /// off after it, by no more than three steps.
    #[test]
    fn handover_has_the_line_in_place_as_it_starts() {
        let tops: Vec<f32> = (0..8).map(|row| row as f32 * 60.0).collect();
        let heights = vec![50.0; 8];
        let mut ripple = Ripple::default();
        let mut step = |from: f32, to: f32, target: usize, dt: f32| {
            let timed = Some(Timed::Handover(400));
            let snap = dt == 0.0;
            let moving = ripple.update(
                from,
                to,
                Some(target),
                &tops,
                &heights,
                200.0,
                600.0,
                dt,
                snap,
                false,
                timed,
            );
            let place: Vec<f32> = (0..8).map(|row| to + ripple.offset(row)).collect();
            (moving, place)
        };
        step(0.0, 0.0, 0, 0.0);
        // The frame it sets off in is its first moment.
        let (moving, first) = step(0.0, -60.0, 1, 0.05);
        assert!(moving && first.iter().all(|place| place.abs() < 0.001));
        for _ in 0..3 {
            step(-60.0, -60.0, 1, 0.05);
        }
        let (_, midway) = step(-60.0, -60.0, 1, 0.05);
        assert!(midway[1] < 0.0 && midway[1] > -60.0, "{midway:?}");
        assert_eq!(midway[0], midway[1], "the lines above go with it");
        assert!(midway[1] < midway[2] && midway[2] < midway[3] && midway[3] < midway[4]);
        assert_eq!(midway[4], midway[7], "no later than the third row");
        for _ in 0..3 {
            step(-60.0, -60.0, 1, 0.05);
        }
        let (moving, landed) = step(-60.0, -60.0, 1, 0.051);
        assert_eq!(landed[1], -60.0);
        assert!(moving, "the rows under it still are");
        let (moving, settled) = step(-60.0, -60.0, 1, 0.08);
        assert!(!moving && settled.iter().all(|place| *place == -60.0));
    }

    #[test]
    fn a_seek_snaps_and_a_new_line_glides() {
        let lines = vec![
            line(0.0, 1000.0, Role::Lead),
            line(1000.0, 2000.0, Role::Lead),
        ];
        let mut policy = Policy::default();
        assert_eq!(policy.decide(&lines, 100.0, 0.0), (Some(0), Motion::Snap));
        assert_eq!(policy.decide(&lines, 200.0, 0.0).1, Motion::None);
        assert_eq!(
            policy.decide(&lines, 1100.0, 0.0),
            (Some(1), Motion::Smooth)
        );
    }

    #[test]
    fn a_glide_lands_and_a_hand_scroll_waits() {
        let mut manager = Manager::default();
        manager.update(0.0, 0.016, 1000.0, Some(0), Some(-100.0), false, 100.0);
        assert_eq!(manager.scroll, -100.0, "the first frame snaps");
        for frame in 1..200 {
            manager.update(
                frame as f64 * 16.0,
                0.016,
                1000.0,
                Some(1),
                Some(-300.0),
                false,
                100.0,
            );
        }
        assert!((manager.scroll + 300.0).abs() < 0.01);
        manager.wheel(4000.0, 50.0, 1000.0);
        manager.update(4100.0, 0.016, 1000.0, Some(2), Some(-500.0), false, 100.0);
        assert!(manager.hide_blur && (manager.scroll + 250.0).abs() < 0.01);
        manager.update(5000.0, 0.016, 1000.0, Some(2), Some(-500.0), false, 100.0);
        assert!(!manager.hide_blur, "back after 750 ms");
    }

    #[test]
    fn short_glides_take_half_a_second_and_long_glides_are_capped() {
        for (goal, in_flight_at, landed_at) in [
            (-32.0, 0.350, 0.500),
            (-400.0, 0.550, 0.700),
            (-6400.0, 1.000, 1.500),
        ] {
            let mut manager = Manager::default();
            let moving = manager.glide(0.0, goal, in_flight_at);
            assert!(
                goal < moving && moving < 0.0,
                "the glide to {goal} is still moving at {in_flight_at}s: {moving}"
            );
            let end = manager.glide(moving, goal, landed_at - in_flight_at);
            assert!((end - goal).abs() < 1e-4, "the glide lands by {landed_at}s");
        }
    }

    #[test]
    fn an_interlude_hands_over_to_the_next_lead_before_it_ends() {
        let lines = vec![
            line(0.0, 1_000.0, Role::Lead),
            line(1_000.0, 4_000.0, Role::Interlude),
            line(4_000.0, 5_000.0, Role::Lead),
        ];
        assert_eq!(select_target(&lines, 2_000.0), Some(1));
        assert_eq!(select_target(&lines, 3_500.0), Some(1));
        assert_eq!(
            select_target(&lines, 3_600.0),
            Some(2),
            "the last 500 ms point at the coming line"
        );
        assert_eq!(select_target(&lines, 5_500.0), None, "after the last line");
    }

    #[test]
    fn a_gap_keeps_the_last_target_without_moving() {
        let lines = vec![
            line(0.0, 1_000.0, Role::Lead),
            line(2_000.0, 3_000.0, Role::Lead),
        ];
        let mut policy = Policy::default();
        assert_eq!(policy.decide(&lines, 500.0, 0.0), (Some(0), Motion::Snap));
        assert_eq!(
            policy.decide(&lines, 1_500.0, 0.0),
            (Some(0), Motion::None),
            "the gap holds the previous line still"
        );
        assert_eq!(policy.decide(&lines, 1_600.0, 0.0), (Some(0), Motion::None));
    }

    #[test]
    fn a_tap_into_a_gap_glides_to_the_line_before_the_gap() {
        let lines = vec![
            line(0.0, 1_000.0, Role::Lead),
            line(29_000.0, 29_500.0, Role::Lead),
            line(90_000.0, 91_000.0, Role::Lead),
        ];
        let mut policy = Policy::default();
        assert_eq!(
            policy.decide(&lines, 90_500.0, 0.0),
            (Some(2), Motion::Snap)
        );
        policy.tapped();
        assert_eq!(
            policy.decide(&lines, 29_700.0, 0.0),
            (Some(1), Motion::Smooth),
            "the tap glides near the new playhead instead of keeping the old target"
        );
    }

    #[test]
    fn replaying_the_song_snaps_back_to_the_first_line() {
        let lines = vec![
            line(0.0, 1_000.0, Role::Lead),
            line(2_000.0, 3_000.0, Role::Lead),
        ];
        let mut policy = Policy::default();
        assert_eq!(policy.decide(&lines, 500.0, 0.0), (Some(0), Motion::Snap));
        assert_eq!(
            policy.decide(&lines, 5_000.0, 0.0),
            (Some(1), Motion::Snap),
            "a long seek snaps"
        );
        assert_eq!(
            policy.decide(&lines, 50.0, 0.0),
            (Some(0), Motion::Snap),
            "a restart replays from the top"
        );
    }

    #[test]
    fn a_hand_scroll_clamps_to_the_overscroll_then_returns() {
        let mut manager = Manager::default();
        manager.wheel(0.0, 5_000.0, 1_000.0);
        assert_eq!(manager.scroll, manager.top + OVERSCROLL);
        manager.wheel(1.0, -9_000.0, 1_000.0);
        assert_eq!(manager.scroll, -1_000.0 - OVERSCROLL);
        manager.drag_start(2.0);
        manager.drag(2.0, 100.0, 1_000.0);
        assert_eq!(manager.scroll, -1_060.0 + 50.0, "a drag outside moves half");
        manager.drag_end(200.0);
        assert_eq!(manager.velocity, 0.0, "a paused drag does not fling");
    }

    /// Scrolled by hand and left alone, the lyrics stop asking for frames:
    /// with the sung line in view they want one more, when auto-scroll takes
    /// over, and with it out of view none at all.
    #[test]
    fn lyrics_left_where_a_hand_put_them_come_to_rest() {
        let step = |manager: &mut Manager, now_ms, visible| {
            manager.update(
                now_ms,
                0.016,
                1_000.0,
                Some(1),
                Some(-300.0),
                false,
                visible,
            );
        };
        let mut manager = Manager::default();
        step(&mut manager, 0.0, 100.0);
        assert!(!manager.moving());
        assert_eq!(manager.takes_over_in(0.0, 100.0), None, "it has them");

        // Past the end, they ease back first.
        manager.wheel(1_000.0, -5_000.0, 1_000.0);
        step(&mut manager, 1_000.0, 0.0);
        assert!(manager.moving(), "easing back from past the end");
        assert_eq!(manager.takes_over_in(1_000.0, 100.0), None);
        let mut now_ms = 1_000.0;
        for _ in 0..60 {
            now_ms += 16.0;
            step(&mut manager, now_ms, 0.0);
        }
        assert_eq!(manager.scroll, -1_000.0);
        assert!(manager.hide_blur && !manager.moving());
        assert_eq!(manager.takes_over_in(now_ms, 0.0), None, "out of view");

        manager.wheel(5_000.0, 50.0, 1_000.0);
        step(&mut manager, 5_000.0, 100.0);
        assert!(!manager.moving());
        let wait = manager.takes_over_in(5_000.0, 100.0).expect("one wake");
        assert!((750.0..=752.0).contains(&wait), "{wait}");
        step(&mut manager, 5_000.0 + wait, 100.0);
        assert!(!manager.hide_blur, "that one wake is enough");
    }

    #[test]
    fn relayout_snaps_the_next_target_even_without_the_snap_flag() {
        let mut manager = Manager::default();
        manager.update(0.0, 0.016, 1_000.0, Some(0), Some(-100.0), false, 100.0);
        assert_eq!(manager.scroll, -100.0);
        assert!(!manager.update(8.0, 0.016, 1_000.0, Some(0), Some(-100.0), false, 100.0));
        manager.relayout();
        let snapped = manager.update(16.0, 0.016, 1_000.0, Some(1), Some(-300.0), false, 100.0);
        assert!(snapped, "rows that move on their own hear of it");
        assert_eq!(manager.scroll, -300.0);
    }

    #[test]
    fn a_ripple_snap_puts_every_row_in_place() {
        let mut ripple = Ripple::default();
        let active = ripple.update(
            0.0,
            -200.0,
            Some(0),
            &[0.0, 100.0],
            &[50.0, 50.0],
            0.0,
            500.0,
            0.016,
            true,
            false,
            Some(Timed::Bloom(300)),
        );
        assert!(!active);
        assert_eq!(ripple.offset(0), 0.0);
        assert_eq!(ripple.offset(99), 0.0, "the last row clamps");
    }
}
