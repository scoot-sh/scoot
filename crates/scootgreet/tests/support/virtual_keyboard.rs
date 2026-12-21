//! A keyboard with a layout of its own, plugged into a compositor over
//! `zwp_virtual_keyboard_v1`: the same keys on scoot and under cage.

use std::ffi::OsStr;
use std::io::{Seek as _, Write as _};
use std::os::fd::AsFd as _;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry::WlRegistry, wl_seat::WlSeat};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};
use xkbcommon::xkb;

/// Between keys, about what a fast typist leaves.
const GAP: Duration = Duration::from_millis(15);

pub struct VirtualKeyboard {
    queue: EventQueue<Nothing>,
    keyboard: ZwpVirtualKeyboardV1,
    keymap: xkb::Keymap,
    at: u32,
}

struct Nothing;

impl VirtualKeyboard {
    pub fn plug_in(socket: &Path, layout: &str, variant: &str, options: &str) -> Self {
        let connection =
            Connection::from_socket(UnixStream::connect(socket).unwrap()).expect("a connection");
        let (globals, queue) = registry_queue_init::<Nothing>(&connection).unwrap();
        let qh = queue.handle();
        let seat: WlSeat = globals.bind(&qh, 1..=1, ()).unwrap();
        let manager: ZwpVirtualKeyboardManagerV1 =
            globals.bind(&qh, 1..=1, ()).expect("virtual keyboards");
        let keymap = xkb::Keymap::new_from_names(
            &xkb::Context::new(xkb::CONTEXT_NO_ENVIRONMENT_NAMES),
            "evdev",
            "pc105",
            layout,
            variant,
            Some(options.to_owned()),
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .expect("the layout compiles");
        let mut text = keymap
            .get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1)
            .into_bytes();
        text.push(0);
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(&text).unwrap();
        file.rewind().unwrap();
        let keyboard = manager.create_virtual_keyboard(&seat, &qh, ());
        keyboard.keymap(1, file.as_fd(), text.len() as u32);
        let mut this = Self {
            queue,
            keyboard,
            keymap,
            at: 0,
        };
        this.sync();
        this
    }

    fn sync(&mut self) {
        self.queue
            .roundtrip(&mut Nothing)
            .expect("no protocol error");
    }

    /// Types `text`, each character by the key that has it.
    pub fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.press(xkb::utf32_to_keysym(c as u32));
        }
    }

    /// The key called `name` ("Return", "dead_acute").
    pub fn key(&mut self, name: &str) {
        self.press(xkb::keysym_from_name(name, xkb::KEYSYM_NO_FLAGS));
    }

    /// Presses the key called `name` and keeps it down, nothing else held.
    pub fn hold(&mut self, name: &str) {
        self.set(name, 1);
    }

    /// Lets go of the key called `name`.
    pub fn let_go(&mut self, name: &str) {
        self.set(name, 0);
    }

    fn set(&mut self, name: &str, state: u32) {
        let wanted = xkb::keysym_from_name(name, xkb::KEYSYM_NO_FLAGS);
        let (code, _) = self
            .find(wanted)
            .unwrap_or_else(|| panic!("no key for {name}"));
        self.at += 1;
        self.keyboard.key(self.at, code.raw() - 8, state);
        self.sync();
    }

    fn press(&mut self, wanted: xkb::Keysym) {
        let (code, mods) = self
            .find(wanted)
            .unwrap_or_else(|| panic!("no key for {wanted:?}"));
        self.keyboard.modifiers(mods, 0, 0, 0);
        for state in [1, 0] {
            self.at += 1;
            self.keyboard.key(self.at, code.raw() - 8, state);
        }
        self.keyboard.modifiers(0, 0, 0, 0);
        self.sync();
        std::thread::sleep(GAP);
    }

    /// The key that has `wanted`, and the modifiers it needs.
    fn find(&self, wanted: xkb::Keysym) -> Option<(xkb::Keycode, u32)> {
        let keys = self.keymap.min_keycode().raw()..=self.keymap.max_keycode().raw();
        (0..8).find_map(|level| {
            keys.clone().map(xkb::Keycode::new).find_map(|code| {
                if self.keymap.key_get_syms_by_level(code, 0, level) != [wanted] {
                    return None;
                }
                let mut masks = [0; 1];
                let found = self
                    .keymap
                    .key_get_mods_for_level(code, 0, level, &mut masks);
                (found > 0).then_some((code, masks[0]))
            })
        })
    }
}

/// Whether a Compose table can be had, without which dead keys type nothing.
pub fn can_compose(locale: &str) -> bool {
    xkb::compose::Table::new_from_locale(
        &xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
        OsStr::new(locale),
        xkb::compose::COMPILE_NO_FLAGS,
    )
    .is_ok()
}

impl Dispatch<WlRegistry, GlobalListContents> for Nothing {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
wayland_client::delegate_noop!(Nothing: ignore WlSeat);
wayland_client::delegate_noop!(Nothing: ZwpVirtualKeyboardManagerV1);
wayland_client::delegate_noop!(Nothing: ZwpVirtualKeyboardV1);
