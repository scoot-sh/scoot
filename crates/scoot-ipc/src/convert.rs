//! Conversions into `scoot_core`, for shells that host the protocol.

use crate::action::{Action, Horizontal, ShellAction, Vertical};

impl From<Horizontal> for scoot_core::Horizontal {
    fn from(direction: Horizontal) -> Self {
        match direction {
            Horizontal::Left => Self::Left,
            Horizontal::Right => Self::Right,
        }
    }
}

impl From<Vertical> for scoot_core::Vertical {
    fn from(direction: Vertical) -> Self {
        match direction {
            Vertical::Up => Self::Up,
            Vertical::Down => Self::Down,
        }
    }
}

/// A wire action as the layout core's, or -- for the actions scoot answers
/// itself ([`ShellAction`]: its focus history, the lock command) -- that
/// instead. A
/// `TryFrom` rather than a `From` so a shell that hosts the protocol cannot
/// silently hand the core an action it has no twin for.
impl TryFrom<Action> for scoot_core::Action {
    type Error = ShellAction;

    fn try_from(action: Action) -> Result<Self, ShellAction> {
        if let Some(shell) = action.as_shell() {
            return Err(shell);
        }
        Ok(match action {
            Action::FocusColumn { direction } => Self::FocusColumn(direction.into()),
            Action::ScrollViewToColumn { index } => Self::ScrollViewToColumn(index),
            Action::FocusWindow { direction } => Self::FocusWindow(direction.into()),
            Action::FocusWindowId { id } => Self::FocusWindowId(scoot_core::WindowId(id)),
            Action::MoveColumn { direction } => Self::MoveColumn(direction.into()),
            Action::MoveWindow { direction } => Self::MoveWindow(direction.into()),
            Action::ConsumeOrExpel { direction } => Self::ConsumeOrExpel(direction.into()),
            Action::CycleColumnWidth => Self::CycleColumnWidth,
            Action::SetColumnWidth { index } => Self::SetColumnWidth(index),
            Action::FocusWorkspace { direction } => Self::FocusWorkspace(direction.into()),
            Action::FocusWorkspaceIndex { index } => Self::FocusWorkspaceIndex(index),
            Action::FocusOutputWorkspaceIndex { output, index } => {
                Self::FocusOutputWorkspaceIndex {
                    output: scoot_core::OutputId(output),
                    index,
                }
            }
            Action::MoveWindowToWorkspace { direction } => {
                Self::MoveWindowToWorkspace(direction.into())
            }
            Action::MoveWindowToWorkspaceIndex { index } => Self::MoveWindowToWorkspaceIndex(index),
            Action::MoveFocusedWindowToOutput { output } => {
                Self::MoveFocusedWindowToOutput(scoot_core::OutputId(output))
            }
            Action::FocusOutput { output } => Self::FocusOutput(scoot_core::OutputId(output)),
            Action::FocusOutputIndex { index } => Self::FocusOutputIndex(index),
            Action::FocusOutputDirection { direction } => {
                Self::FocusOutputDirection(direction.into())
            }
            Action::MoveWindowToOutputDirection { direction } => {
                Self::MoveWindowToOutputDirection(direction.into())
            }
            Action::MoveFocusedWindowToOutputIndex { index } => {
                Self::MoveFocusedWindowToOutputIndex(index)
            }
            Action::ToggleFullscreen => Self::ToggleFullscreen,
            Action::SetFullscreen { id, fullscreen } => Self::SetFullscreen {
                id: scoot_core::WindowId(id),
                fullscreen,
            },
            Action::ToggleMaximize => Self::ToggleMaximize,
            Action::SetMaximized { id, maximized } => Self::SetMaximized {
                id: scoot_core::WindowId(id),
                maximized,
            },
            Action::ToggleFloating => Self::ToggleFloating,
            Action::SetFloating { id, floating } => Self::SetFloating {
                id: scoot_core::WindowId(id),
                floating,
            },
            Action::ToggleFloatingFocus => Self::ToggleFloatingFocus,
            Action::MoveFloating { id, x, y } => Self::MoveFloating {
                id: scoot_core::WindowId(id),
                x,
                y,
            },
            // A size by number keeps the top-left corner: the bottom-right
            // edges move. Past `i32::MAX` saturates; the core clamps to the
            // output long before that matters.
            Action::ResizeFloating { id, width, height } => Self::ResizeFloating {
                id: scoot_core::WindowId(id),
                size: scoot_core::Size::new(
                    i32::try_from(width).unwrap_or(i32::MAX),
                    i32::try_from(height).unwrap_or(i32::MAX),
                ),
                edges: scoot_core::Edges::BOTTOM_RIGHT,
            },
            Action::CloseFocused => Self::CloseFocused,
            Action::Spawn { command } => Self::Spawn(command),
            Action::ShowKeymap => Self::ShowKeymap,
            Action::Quit => Self::Quit,
            // Answered above: `as_shell` names exactly these three.
            Action::FocusRecent { n } => return Err(ShellAction::FocusRecent { n }),
            Action::Switcher { step, window } => {
                return Err(ShellAction::Switcher { step, window });
            }
            Action::Lock => return Err(ShellAction::Lock),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::SwitcherStep;

    fn core(action: Action) -> scoot_core::Action {
        scoot_core::Action::try_from(action).expect("a core action")
    }

    #[test]
    fn shell_actions_never_reach_the_core() {
        assert_eq!(
            scoot_core::Action::try_from(Action::FocusRecent { n: 1 }),
            Err(ShellAction::FocusRecent { n: 1 })
        );
        assert_eq!(
            scoot_core::Action::try_from(Action::Switcher {
                step: SwitcherStep::Commit,
                window: Some(4)
            }),
            Err(ShellAction::Switcher {
                step: SwitcherStep::Commit,
                window: Some(4)
            })
        );
        assert_eq!(
            Action::from(ShellAction::FocusRecent { n: 3 }),
            Action::FocusRecent { n: 3 }
        );
        assert_eq!(
            scoot_core::Action::try_from(Action::Lock),
            Err(ShellAction::Lock)
        );
        assert_eq!(Action::from(ShellAction::Lock), Action::Lock);
    }

    #[test]
    fn actions_map_onto_core_actions() {
        assert_eq!(
            core(Action::ConsumeOrExpel {
                direction: Horizontal::Right
            }),
            scoot_core::Action::ConsumeOrExpel(scoot_core::Horizontal::Right)
        );
        assert_eq!(
            core(Action::FocusWindowId { id: 7 }),
            scoot_core::Action::FocusWindowId(scoot_core::WindowId(7))
        );
        assert_eq!(
            core(Action::FocusWorkspaceIndex { index: 2 }),
            scoot_core::Action::FocusWorkspaceIndex(2)
        );
        assert_eq!(
            core(Action::FocusOutputWorkspaceIndex {
                output: 2,
                index: 1
            }),
            scoot_core::Action::FocusOutputWorkspaceIndex {
                output: scoot_core::OutputId(2),
                index: 1
            }
        );
        assert_eq!(
            core(Action::MoveWindowToWorkspaceIndex { index: 3 }),
            scoot_core::Action::MoveWindowToWorkspaceIndex(3)
        );
        assert_eq!(
            core(Action::SetColumnWidth { index: 2 }),
            scoot_core::Action::SetColumnWidth(2)
        );
        assert_eq!(
            core(Action::ScrollViewToColumn { index: 2 }),
            scoot_core::Action::ScrollViewToColumn(2)
        );
        assert_eq!(
            core(Action::MoveFocusedWindowToOutput { output: 2 }),
            scoot_core::Action::MoveFocusedWindowToOutput(scoot_core::OutputId(2))
        );
        assert_eq!(
            core(Action::FocusOutput { output: 2 }),
            scoot_core::Action::FocusOutput(scoot_core::OutputId(2))
        );
        assert_eq!(
            core(Action::FocusOutputIndex { index: 1 }),
            scoot_core::Action::FocusOutputIndex(1)
        );
        assert_eq!(
            core(Action::FocusOutputDirection {
                direction: Horizontal::Left
            }),
            scoot_core::Action::FocusOutputDirection(scoot_core::Horizontal::Left)
        );
        assert_eq!(
            core(Action::MoveWindowToOutputDirection {
                direction: Horizontal::Right
            }),
            scoot_core::Action::MoveWindowToOutputDirection(scoot_core::Horizontal::Right)
        );
        assert_eq!(
            core(Action::MoveFocusedWindowToOutputIndex { index: 1 }),
            scoot_core::Action::MoveFocusedWindowToOutputIndex(1)
        );
        assert_eq!(
            core(Action::ToggleFullscreen),
            scoot_core::Action::ToggleFullscreen
        );
        assert_eq!(
            core(Action::SetFullscreen {
                id: 7,
                fullscreen: true
            }),
            scoot_core::Action::SetFullscreen {
                id: scoot_core::WindowId(7),
                fullscreen: true
            }
        );
        assert_eq!(
            core(Action::ToggleMaximize),
            scoot_core::Action::ToggleMaximize
        );
        assert_eq!(
            core(Action::SetMaximized {
                id: 7,
                maximized: true
            }),
            scoot_core::Action::SetMaximized {
                id: scoot_core::WindowId(7),
                maximized: true
            }
        );
        assert_eq!(
            core(Action::ToggleFloating),
            scoot_core::Action::ToggleFloating
        );
        assert_eq!(
            core(Action::SetFloating {
                id: 7,
                floating: false
            }),
            scoot_core::Action::SetFloating {
                id: scoot_core::WindowId(7),
                floating: false
            }
        );
        assert_eq!(
            core(Action::ToggleFloatingFocus),
            scoot_core::Action::ToggleFloatingFocus
        );
        assert_eq!(
            core(Action::MoveFloating {
                id: 7,
                x: -20,
                y: 40
            }),
            scoot_core::Action::MoveFloating {
                id: scoot_core::WindowId(7),
                x: -20,
                y: 40
            }
        );
        assert_eq!(
            core(Action::ResizeFloating {
                id: 7,
                width: 640,
                height: u32::MAX
            }),
            scoot_core::Action::ResizeFloating {
                id: scoot_core::WindowId(7),
                size: scoot_core::Size::new(640, i32::MAX),
                edges: scoot_core::Edges::BOTTOM_RIGHT
            }
        );
    }
}
