//! Telling when a note has been let go after a drag, on a system that only reports that the
//! window moved or changed size (macOS, technical design 15.1). Pure: the caller says whether the
//! mouse button is down and when the window moved or was resized; this says when to snap, and
//! whether it was a move or a resize. Built on every system so the tests run everywhere, used on
//! macOS only.

/// How many times to look at the mouse button before giving up on a drag that never ends
/// (at 40 ms apiece, about 30 seconds).
const MAX_LOOKS: u32 = 750;

/// What the watcher should do after looking at the mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Still being dragged: look again.
    Again,
    /// Let go after a move: snap the note's place now.
    Move,
    /// Let go after a resize: snap the note's size now.
    Size,
    /// Nothing to do: the drag never ended, or there was none.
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

/// One window's drag, from the first change with the button down to the button coming up.
#[derive(Debug, Default)]
pub struct Drag {
    state: State,
}

impl Drag {
    /// The window moved. Returns true when this starts a drag, so the caller starts watching the
    /// button. A change with the button up is not a drag: it is the app (or the system) placing
    /// the window, and it must not snap.
    pub fn moved(&mut self, button_down: bool) -> bool {
        self.changed(button_down, false)
    }

    /// The window changed size, which also moves it when a left or top edge is dragged. Returns
    /// true when this starts a drag. A drag with any change of size in it is a resize.
    pub fn resized(&mut self, button_down: bool) -> bool {
        self.changed(button_down, true)
    }

    fn changed(&mut self, button_down: bool, size: bool) -> bool {
        match &mut self.state {
            State::Dragging { resized, .. } => {
                *resized |= size;
                false
            }
            State::Idle if button_down => {
                self.state = State::Dragging {
                    resized: size,
                    looks: 0,
                };
                true
            }
            State::Idle => false,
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
        if resized { Look::Size } else { Look::Move }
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
        assert_eq!(drag.look(false), Look::Move);
    }

    #[test]
    fn a_change_with_the_button_up_is_not_a_drag() {
        let mut drag = Drag::default();
        assert!(!drag.moved(false));
        assert!(!drag.resized(false));
        assert_eq!(drag.look(false), Look::Stop);
    }

    #[test]
    fn the_changes_made_by_the_snap_itself_start_nothing() {
        let mut drag = Drag::default();
        drag.resized(true);
        assert_eq!(drag.look(false), Look::Size);
        // The snap sizes and moves the window with the button already up.
        assert!(!drag.resized(false));
        assert!(!drag.moved(false));
    }

    #[test]
    fn a_resize_alone_is_a_drag() {
        let mut drag = Drag::default();
        assert!(drag.resized(true));
        assert!(!drag.resized(true));
        assert_eq!(drag.look(true), Look::Again);
        assert_eq!(drag.look(false), Look::Size);
    }

    #[test]
    fn a_move_with_a_resize_in_it_is_a_resize() {
        let mut drag = Drag::default();
        assert!(drag.moved(true));
        assert!(!drag.resized(true));
        assert!(!drag.moved(true));
        assert_eq!(drag.look(false), Look::Size);
    }

    #[test]
    fn a_new_drag_can_follow_the_last() {
        let mut drag = Drag::default();
        drag.resized(true);
        assert_eq!(drag.look(false), Look::Size);
        assert!(drag.moved(true));
        assert_eq!(drag.look(false), Look::Move);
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
