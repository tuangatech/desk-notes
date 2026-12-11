//! Telling when a note has been let go after a drag, on a system that only reports that the
//! window moved (macOS, technical design 15.1). Pure: the caller says whether the mouse button is
//! down and when the window moved or was resized; this says when to snap. Built on every system
//! so the tests run everywhere, used on macOS only.

/// How many times to look at the mouse button before giving up on a drag that never ends
/// (at 40 ms apiece, about 30 seconds).
const MAX_LOOKS: u32 = 750;

/// What the watcher should do after looking at the mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Still being dragged: look again.
    Again,
    /// Let go after a move: snap the note now.
    Snap,
    /// Nothing to do: it was a resize, or the drag never ended.
    Stop,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Idle,
    Dragging {
        resized: bool,
        looks: u32,
    },
}

/// One window's drag, from the first move with the button down to the button coming up.
#[derive(Debug, Default)]
pub struct Drag {
    state: State,
}

impl Drag {
    /// The window moved. Returns true when this starts a drag, so the caller starts watching the
    /// button. A move with the button up is not a drag: it is the app (or the system) placing the
    /// window, and it must not snap.
    pub fn moved(&mut self, button_down: bool) -> bool {
        if self.state == State::Idle && button_down {
            self.state = State::Dragging {
                resized: false,
                looks: 0,
            };
            return true;
        }
        false
    }

    /// The window changed size. Dragging an edge also moves a window, and that is not for snapping.
    pub fn resized(&mut self) {
        if let State::Dragging { resized, .. } = &mut self.state {
            *resized = true;
        }
    }

    /// One look at the mouse button while a drag is being watched.
    pub fn look(&mut self, button_down: bool) -> Look {
        let State::Dragging { resized, looks } = self.state else {
            return Look::Stop;
        };
        if button_down {
            if looks >= MAX_LOOKS {
                self.state = State::Idle;
                return Look::Stop;
            }
            self.state = State::Dragging {
                resized,
                looks: looks + 1,
            };
            return Look::Again;
        }
        self.state = State::Idle;
        if resized { Look::Stop } else { Look::Snap }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_snaps_when_the_button_comes_up() {
        let mut drag = Drag::default();
        assert!(drag.moved(true));
        assert!(
            !drag.moved(true),
            "more moves of the same drag start nothing"
        );
        assert_eq!(drag.look(true), Look::Again);
        assert_eq!(drag.look(true), Look::Again);
        assert_eq!(drag.look(false), Look::Snap);
    }

    #[test]
    fn a_move_with_the_button_up_is_not_a_drag() {
        let mut drag = Drag::default();
        assert!(!drag.moved(false));
        assert_eq!(drag.look(false), Look::Stop);
    }

    #[test]
    fn the_move_made_by_the_snap_itself_starts_nothing() {
        let mut drag = Drag::default();
        drag.moved(true);
        assert_eq!(drag.look(false), Look::Snap);
        // The snap moves the window with the button already up.
        assert!(!drag.moved(false));
    }

    #[test]
    fn a_resize_snaps_nothing() {
        let mut drag = Drag::default();
        drag.moved(true);
        drag.resized();
        assert_eq!(drag.look(true), Look::Again);
        assert_eq!(drag.look(false), Look::Stop);
    }

    #[test]
    fn a_resize_before_any_drag_is_forgotten() {
        let mut drag = Drag::default();
        drag.resized();
        assert!(drag.moved(true));
        assert_eq!(drag.look(false), Look::Snap);
    }

    #[test]
    fn a_new_drag_can_follow_the_last() {
        let mut drag = Drag::default();
        drag.moved(true);
        assert_eq!(drag.look(false), Look::Snap);
        assert!(drag.moved(true));
        assert_eq!(drag.look(false), Look::Snap);
    }

    #[test]
    fn a_drag_that_never_ends_is_given_up() {
        let mut drag = Drag::default();
        drag.moved(true);
        for _ in 0..MAX_LOOKS {
            assert_eq!(drag.look(true), Look::Again);
        }
        assert_eq!(drag.look(true), Look::Stop);
        // And the next drag starts afresh.
        assert!(drag.moved(true));
    }
}
