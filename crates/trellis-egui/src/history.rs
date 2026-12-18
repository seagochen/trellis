//! Bounded undo and redo: snapshots of an editor's state, or steps that
//! each undo themselves (an image stage's, which keep only what changed). Not drawn: the
//! steps a program's editors share.

/// How many steps a [`History::default`] keeps: enough to walk back a session's slips
/// without holding many snapshots of a large editor.
pub const UNDO_STEPS: usize = 50;

/// The steps that can be undone and redone, at most `limit` undo steps (the
/// oldest go first).
#[derive(Clone, Debug)]
pub struct History<T> {
    undo: Vec<T>,
    redo: Vec<T>,
    limit: usize,
}

impl<T> Default for History<T> {
    fn default() -> Self {
        Self::new(UNDO_STEPS)
    }
}

impl<T> History<T> {
    /// A history of at most `limit` steps (at least one).
    pub fn new(limit: usize) -> Self {
        Self { undo: Vec::new(), redo: Vec::new(), limit: limit.max(1) }
    }

    /// Record `before` as what an undo puts back.
    pub fn record(&mut self, before: T) {
        self.undo.push(before);
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Take back the last step with `apply`, which puts it back and
    /// answers the step that redoes it.
    pub fn undo_with(&mut self, apply: impl FnOnce(T) -> T) -> bool {
        let Some(step) = self.undo.pop() else { return false };
        self.redo.push(apply(step));
        true
    }

    /// Do the last step undone again with `apply`, as [`Self::undo_with`].
    pub fn redo_with(&mut self, apply: impl FnOnce(T) -> T) -> bool {
        let Some(step) = self.redo.pop() else { return false };
        self.undo.push(apply(step));
        true
    }

    /// Snapshots: `current` back to the state before the last step.
    pub fn undo(&mut self, current: &mut T) -> bool {
        self.undo_with(|previous| std::mem::replace(current, previous))
    }

    /// Snapshots: `current` forward to the state after the last step undone.
    pub fn redo(&mut self, current: &mut T) -> bool {
        self.redo_with(|next| std::mem::replace(current, next))
    }

    /// The last step undone cannot be redone (it was dropped for good).
    pub fn forget_redo(&mut self) {
        self.redo.clear();
    }

    /// Forget every step (another item is shown).
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    /// Whether there is a step to undo.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether there is a step to redo.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The steps an undo would take back, oldest first.
    pub fn steps(&self) -> &[T] {
        &self.undo
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_redo_and_limit() {
        let mut history = History::new(2);
        let mut state = 0;
        for next in 1..=3 {
            history.record(state);
            state = next;
        }
        assert!(history.undo(&mut state) && state == 2);
        assert!(history.undo(&mut state) && state == 1);
        assert!(!history.undo(&mut state), "the oldest step fell off the limit");
        assert!(history.redo(&mut state) && state == 2);
        history.record(state);
        assert!(!history.can_redo());
        assert_eq!(History::<u8>::new(0).limit, 1, "at least one step");
        assert_eq!(History::<u8>::default().limit, UNDO_STEPS);
    }

    #[test]
    fn steps_that_undo_themselves_hand_back_their_redo() {
        let mut history = History::new(4);
        let mut text = String::from("ab");
        history.record('b');
        text.pop();
        assert!(history.undo_with(|added| {
            text.push(added);
            added
        }));
        assert_eq!(text, "ab");
        assert!(history.redo_with(|removed| {
            text.pop();
            removed
        }));
        assert_eq!(text, "a");
        history.forget_redo();
        history.clear();
        assert!(!history.can_undo() && !history.can_redo());
    }

    /// One thing done to an editor.
    #[derive(Clone, Copy, Debug)]
    enum Done {
        Edit(i32),
        Undo,
        Redo,
        Forget,
        Clear,
    }

    /// A deterministic run of `length` things done, from `seed` (a linear congruential walk):
    /// edits weigh four, undos three, redos two, forgetting and clearing one each.
    fn run(seed: u64, length: usize) -> Vec<Done> {
        let mut state = seed;
        (0..length)
            .map(|_| {
                state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                let pick = (state >> 33) % 11;
                match pick {
                    0..=3 => Done::Edit(((state >> 40) % 100) as i32),
                    4..=6 => Done::Undo,
                    7 | 8 => Done::Redo,
                    9 => Done::Forget,
                    _ => Done::Clear,
                }
            })
            .collect()
    }

    /// Any run of edits, undos and redos leaves the editor where a plain timeline says: the
    /// states one after another, a cursor on the current one, the
    /// oldest reachable at most `limit` steps back, an edit after undos dropping what came
    /// after.
    #[test]
    fn history_follows_a_plain_timeline() {
        for seed in 0..200u64 {
            let limit = (seed % 5 + 1) as usize;
            let mut history = History::new(limit);
            let mut current = -1;
            let (mut states, mut at, mut oldest) = (vec![-1], 0usize, 0usize);
            for done in run(seed, 60) {
                match done {
                    Done::Edit(next) => {
                        history.record(current);
                        current = next;
                        states.truncate(at + 1);
                        states.push(next);
                        at += 1;
                        oldest = oldest.max(at.saturating_sub(limit));
                    }
                    Done::Undo => {
                        let undone = history.undo(&mut current);
                        assert_eq!(undone, at > oldest);
                        at -= usize::from(undone);
                    }
                    Done::Redo => {
                        let redone = history.redo(&mut current);
                        assert_eq!(redone, at + 1 < states.len());
                        at += usize::from(redone);
                    }
                    Done::Forget => {
                        history.forget_redo();
                        states.truncate(at + 1);
                    }
                    Done::Clear => {
                        history.clear();
                        states = vec![current];
                        (at, oldest) = (0, 0);
                    }
                }
                assert_eq!(current, states[at], "seed {seed}");
                assert_eq!(history.can_undo(), at > oldest);
                assert_eq!(history.can_redo(), at + 1 < states.len());
                assert!(history.steps().len() <= limit);
                assert_eq!(history.steps(), &states[oldest..at]);
            }
        }
    }
}
