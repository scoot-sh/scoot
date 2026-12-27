//! Random messages, every variant and every member.

use scoot_ipc::*;

pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    pub fn pick(&mut self, n: u64) -> u64 {
        (self.next() >> 11) % n
    }
    fn bool(&mut self) -> bool {
        self.pick(2) == 0
    }
    fn of<T: Clone>(&mut self, all: &[T]) -> T {
        all[self.pick(all.len() as u64) as usize].clone()
    }
    fn u64(&mut self) -> u64 {
        match self.pick(5) {
            0 => self.next(),
            1 => u64::MAX,
            2 => 0,
            _ => self.pick(100),
        }
    }
    fn usize(&mut self) -> usize {
        self.u64() as usize
    }
    fn u32(&mut self) -> u32 {
        self.of(&[0, 1, 7, 100, u32::MAX, 2_147_483_648])
    }
    fn i32(&mut self) -> i32 {
        self.of(&[0, 1, -1, 1600, -45, i32::MAX, i32::MIN])
    }
    fn f64(&mut self) -> f64 {
        match self.pick(6) {
            0 => self.pick(4000) as f64,
            1 => self.pick(400_000) as f64 / 100.0 - 1000.0,
            2 => self.of(&[0.0, -0.0, 1e16, 1e15, 123456789012345680.0, 1e-5, 1e-6, 1.5e-7, 1e300, 5e-324, f64::MAX]),
            3 => self.of(&[1.25, 1.5, 0.1, 2.3333, 100.0, 1e21, 1e22, 0.001]),
            // Any bits at all: many digits, and what is no number.
            4 => f64::from_bits(self.next()),
            _ => self.pick(120 * 4) as f64 / 120.0,
        }
    }
    pub fn text(&mut self) -> String {
        let n = self.of(&[0u64, 1, 3, 8, 22, 23, 24, 40]);
        const PLAIN: &str = "abZ0 -_/\"\\\n\r\t\0\x08\x0c\x1f\x7fé€𝄞+${}'";
        let all: Vec<char> = PLAIN.chars().collect();
        (0..n).map(|_| self.of(&all)).collect()
    }
    fn some<T>(&mut self, make: impl Fn(&mut Self) -> T) -> Option<T> {
        if self.bool() { Some(make(self)) } else { None }
    }
    fn list<T>(&mut self, make: impl Fn(&mut Self) -> T) -> Vec<T> {
        let n = self.of(&[0u64, 1, 1, 2, 3, 5]);
        (0..n).map(|_| make(self)).collect()
    }
    fn across(&mut self) -> Horizontal {
        self.of(&[Horizontal::Left, Horizontal::Right])
    }
    fn along(&mut self) -> Vertical {
        self.of(&[Vertical::Up, Vertical::Down])
    }
    fn button(&mut self) -> PointerButton {
        use PointerButton::*;
        self.of(&[Left, Right, Middle, Back, Forward])
    }
    fn combo(&mut self) -> KeyCombo {
        let text = self.of(&["Return", "ctrl+t", "super+shift+1", "CMD+Alt + x", "logo+control+é", "meta+F1"]);
        text.parse().unwrap()
    }
    fn kind(&mut self) -> EventKind {
        use EventKind::*;
        self.of(&[Output, Keyboard, Workspace, Lock, Look, GlobalShortcut, Columns, Switcher, Accessibility, Toast])
    }
    fn rect(&mut self) -> Rect {
        Rect { x: self.i32(), y: self.i32(), width: self.i32(), height: self.i32() }
    }
}

pub fn action(r: &mut Rng) -> Action {
    use Action::*;
    use SwitcherStep as S;
    match r.pick(36) {
        0 => FocusColumn { direction: r.across() },
        1 => ScrollViewToColumn { index: r.usize() },
        2 => FocusWindow { direction: r.along() },
        3 => FocusWindowId { id: r.u64() },
        4 => FocusRecent { n: r.usize() },
        5 => Switcher { step: r.of(&[S::Next, S::Prev, S::Commit, S::Cancel]), window: r.some(Rng::u64) },
        6 => MoveColumn { direction: r.across() },
        7 => MoveWindow { direction: r.along() },
        8 => ConsumeOrExpel { direction: r.across() },
        9 => CycleColumnWidth,
        10 => SetColumnWidth { index: r.usize() },
        11 => FocusWorkspace { direction: r.along() },
        12 => FocusWorkspaceIndex { index: r.usize() },
        13 => FocusOutputWorkspaceIndex { output: r.u64(), index: r.usize() },
        14 => MoveWindowToWorkspace { direction: r.along() },
        15 => MoveWindowToWorkspaceIndex { index: r.usize() },
        16 => MoveFocusedWindowToOutput { output: r.u64() },
        17 => FocusOutput { output: r.u64() },
        18 => FocusOutputIndex { index: r.usize() },
        19 => FocusOutputDirection { direction: r.across() },
        20 => MoveWindowToOutputDirection { direction: r.across() },
        21 => MoveFocusedWindowToOutputIndex { index: r.usize() },
        22 => ToggleFullscreen,
        23 => SetFullscreen { id: r.u64(), fullscreen: r.bool() },
        24 => ToggleMaximize,
        25 => SetMaximized { id: r.u64(), maximized: r.bool() },
        26 => ToggleFloating,
        27 => SetFloating { id: r.u64(), floating: r.bool() },
        28 => ToggleFloatingFocus,
        29 => MoveFloating { id: r.u64(), x: r.i32(), y: r.i32() },
        30 => ResizeFloating { id: r.u64(), width: r.u32(), height: r.u32() },
        31 => CloseFocused,
        32 => Spawn { command: r.list(Rng::text) },
        33 => ShowKeymap,
        34 => Lock,
        _ => Quit,
    }
}

pub fn request(r: &mut Rng) -> Request {
    use Request as Q;
    match r.pick(34) {
        0 => Q::Version,
        1 => Q::Outputs,
        2 => Q::Windows,
        3 => Q::Screenshot { output: r.some(Rng::u64), cursor: r.some(Rng::bool) },
        4 => Q::PointerMove { x: r.f64(), y: r.f64() },
        5 => Q::PointerButton { button: r.button(), pressed: r.bool() },
        6 => Q::Click { x: r.f64(), y: r.f64(), button: r.button() },
        7 => Q::Scroll { dx: r.f64(), dy: r.f64() },
        8 => Q::Key { keys: r.combo() },
        9 => Q::Type { text: r.text() },
        10 => Q::WaitIdle { quiet_ms: r.u64(), timeout_ms: r.u64() },
        11 => Q::Reload,
        12 => Q::ReloadLook,
        13 => Q::ReloadWaitWallpaper,
        14 => Q::Subscribe { events: r.list(Rng::kind) },
        15 => Q::OutputPower { output: r.some(Rng::u64), powered: r.bool() },
        16 | 17 => Q::OutputScale {
            output: if r.bool() { OutputTarget::Id(r.u64()) } else { OutputTarget::Name(r.text()) },
            scale: r.some(Rng::f64),
        },
        18 => Q::Keyboard,
        19 => Q::Locked,
        20 => Q::Switcher,
        21 => Q::Binds,
        22 => Q::LookApply { name: r.text(), for_ms: r.some(Rng::u64) },
        23 => Q::Looks,
        24 => Q::ShortcutRegister {
            app_id: r.text(),
            shortcut_id: r.text(),
            preferred_trigger: r.some(Rng::text),
            description: r.some(Rng::text),
        },
        25 => Q::ShortcutUnregister { app_id: r.text(), shortcut_id: r.text() },
        26 => Q::Shortcuts,
        27 => Q::ShortcutBind { app_id: r.text(), shortcut_id: r.text(), combo: r.some(Rng::combo) },
        28 => Q::Toast { source: r.text(), message: r.some(Rng::text), value: r.some(Rng::u32), max: r.some(Rng::u32), muted: r.bool() },
        _ => Q::Action(action(r)),
    }
}

fn window(r: &mut Rng) -> WindowSnapshot {
    WindowSnapshot {
        id: r.u64(),
        app_id: r.text(),
        title: r.text(),
        icon: r.some(Rng::text),
        pid: r.some(Rng::u32),
        output: r.u64(),
        workspace: r.usize(),
        adopted: r.bool(),
        origin: r.some(Rng::text),
        rect: r.rect(),
        visible: r.bool(),
        focused: r.bool(),
        popup_grab: r.bool(),
        fullscreen: r.bool(),
        maximized: r.bool(),
        floating: r.bool(),
        recent: r.some(Rng::usize),
    }
}

fn output(r: &mut Rng) -> OutputSnapshot {
    OutputSnapshot {
        id: r.u64(),
        name: r.text(),
        rect: r.rect(),
        scale: r.f64(),
        usable: r.rect(),
        powered: r.bool(),
        live: r.bool(),
        gap: r.some(Rng::u32),
    }
}

fn switcher_window(r: &mut Rng) -> SwitcherWindow {
    SwitcherWindow {
        id: r.u64(),
        app_id: r.text(),
        title: r.text(),
        output: r.u64(),
        workspace: r.usize(),
        column: r.some(Rng::usize),
        columns: r.usize(),
        floating: r.bool(),
        fullscreen: r.bool(),
        ring: r.text(),
    }
}

pub fn response(r: &mut Rng) -> Response {
    use Response as R;
    use ToastPosition as P;
    match r.pick(31) {
        0 => R::Ok { locked: r.bool() },
        1 => R::Version { version: r.text(), protocol: r.u32() },
        2 => R::Outputs { outputs: r.list(output) },
        3 => R::Windows { windows: r.list(window) },
        4 => R::Screenshot(Screenshot { width: r.u32(), height: r.u32(), png: r.list(|r| r.next() as u8) }),
        5 => R::Idle { waited_ms: r.u64() },
        6 => R::Warning { message: r.text() },
        7 => R::Reloaded {
            applied: r.list(Rng::text),
            refused: r.list(Rng::text),
            shadowed: r.list(Rng::text),
            invalid: r.list(Rng::text),
            scope: r.some(|_| ReloadScope::Look),
            fade: r.some(|r| LookFade { duration_ms: r.u32(), easing: r.text() }),
        },
        8 => R::Subscribed { events: r.list(Rng::kind) },
        9 => R::OutputRemoved(OutputRemoved {
            output: r.u64(),
            name: r.text(),
            adopter: r.some(Rng::u64),
            adopted_start: r.usize(),
            adopted_count: r.usize(),
            adopter_prev_active: r.some(Rng::usize),
            adopter_active: r.some(Rng::usize),
            origin: r.some(Rng::text),
        }),
        10 => R::OutputRestored(OutputRestored {
            output: r.u64(),
            name: r.text(),
            adopter: r.some(Rng::u64),
            adopted_start: r.usize(),
            adopted_count: r.usize(),
            adopter_prev_active: r.some(Rng::usize),
            adopter_active: r.some(Rng::usize),
            origin: r.some(Rng::text),
            moved: r.usize(),
        }),
        11 => R::OutputChanged(OutputChanged { output: r.u64(), name: r.text(), width: r.i32(), height: r.i32(), scale: r.f64() }),
        12 => R::OutputAdded(OutputAdded { output: r.u64(), name: r.text(), width: r.i32(), height: r.i32(), scale: r.f64() }),
        13 => R::Keyboard(KeyboardLayout { name: r.text(), index: r.u32() }),
        14 => R::KeyboardChanged(KeyboardLayout { name: r.text(), index: r.u32() }),
        15 => R::Workspaces(WorkspaceSnapshot { output: r.u64(), name: r.text(), active: r.usize(), counts: r.list(Rng::usize) }),
        16 => R::Columns(ColumnsSnapshot {
            output: r.u64(),
            name: r.text(),
            workspace: r.usize(),
            focused: r.some(Rng::usize),
            view_x: r.i32(),
            view_width: r.i32(),
            columns: r.list(|r| ColumnInfo { x: r.i32(), width: r.i32(), windows: r.usize(), window: r.u64(), app_id: r.text() }),
        }),
        17 => R::Switcher(SwitcherState {
            cycle: r.u64(),
            open: r.bool(),
            visible: r.bool(),
            output: r.some(Rng::u64),
            output_name: r.some(Rng::text),
            selected: r.some(Rng::usize),
            selected_id: r.some(Rng::u64),
            windows: r.some(|r| r.list(switcher_window)),
            committed: r.some(Rng::u64),
        }),
        18 => R::Accessibility(Accessibility { reduce_transparency: r.bool() }),
        19 => R::Locked { locked: r.bool() },
        20 => R::LockChanged { locked: r.bool() },
        21 => R::LookChanged { name: r.some(Rng::text), source_hash: r.text() },
        22 => R::Binds {
            bindings: r.list(|r| BindRow {
                combo: r.text(),
                action: r.text(),
                source: r.text(),
                repeat: r.bool(),
                allow_when_locked: r.bool(),
            }),
            skipped: r.list(|r| SkippedBind { bind: r.text(), value: r.text(), reason: r.text() }),
        },
        23 => R::LookApplied { name: r.text(), applied: r.list(Rng::text), refused: r.list(Rng::text), shadowed: r.list(Rng::text) },
        24 => R::Looks {
            looks: r.list(|r| LookEntry { name: r.text(), title: r.text(), polarity: r.text(), origin: r.text(), source: r.text() }),
            active: r.some(Rng::text),
            state_dir: r.text(),
        },
        25 => R::Shortcuts {
            shortcuts: r.list(|r| ShortcutInfo {
                app_id: r.text(),
                shortcut_id: r.text(),
                description: r.some(Rng::text),
                preferred_trigger: r.some(Rng::text),
                bound: r.some(Rng::text),
                conflicted: r.bool(),
            }),
        },
        26 => R::ShortcutActivated { app_id: r.text(), shortcut_id: r.text(), timestamp_ms: r.u32() },
        27 => R::ShortcutDeactivated { app_id: r.text(), shortcut_id: r.text(), timestamp_ms: r.u32() },
        28 => R::ShortcutsChanged,
        29 => R::Toast(Toast {
            source: r.text(),
            message: r.text(),
            value: r.some(Rng::u32),
            max: r.some(Rng::u32),
            muted: r.bool(),
            position: r.of(&[P::TopRight, P::TopLeft, P::BottomRight, P::BottomLeft]),
            duration_ms: r.u32(),
        }),
        _ => R::Error { message: r.text() },
    }
}
