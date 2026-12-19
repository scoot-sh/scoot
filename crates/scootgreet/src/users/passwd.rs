//! `/etc/passwd` and `/etc/login.defs`, read as bytes: who the login
//! screen lists.
//!
//! **passwd(5)**: one account per line, seven `:`-separated fields: login,
//! password, UID, GID, GECOS, home, shell. An account is listed when
//!
//! - its login is a name a person can type and greetd can carry: UTF-8,
//!   1 to [`MAX_LOGIN`] bytes, no space, no control character, and not
//!   starting with `+` or `-` (NIS compat lines, which name no account);
//! - its UID is a decimal number within `UID_MIN`..=`UID_MAX`;
//! - its shell can log in: an **empty shell field means `/bin/sh`**
//!   (passwd(5)) and is kept; a shell whose last path component ends in
//!   `nologin` or is `false` is not.
//!
//! Anything else on a line (too few or too many fields, a UID that is not a
//! number, bytes that are not UTF-8 in the login, a line over
//! [`MAX_LINE`]) skips that line, never the file. The full name is the
//! GECOS field's first comma-separated part, cut at [`MAX_NAME`] bytes; one
//! that is not UTF-8 is read lossily, as it is only shown. A login seen
//! twice keeps its first line. At most [`MAX_USERS`] are listed.
//!
//! **login.defs(5)**: `UID_MIN` and `UID_MAX`, as shadow's `getdef` reads
//! numbers (`strtol` base 0: decimal, `0x` hex, a leading `0` octal). A
//! missing, unreadable or nonsensical value leaves the default, 1000 and
//! 60000.
//!
//! This file is `std`-only, so the fuzz target (`fuzz/fuzz_targets/passwd.rs`)
//! compiles it by `#[path]` with nothing else.

/// The default `UID_MIN`: shadow's, and every distribution's.
pub const UID_MIN: u32 = 1000;
/// The default `UID_MAX`: shadow's.
pub const UID_MAX: u32 = 60000;
/// The longest login listed, in bytes: Linux's `LOGIN_NAME_MAX`.
pub const MAX_LOGIN: usize = 256;
/// The longest full name kept, in bytes (the card cuts it again to fit).
pub const MAX_NAME: usize = 256;
/// A line longer than this is skipped.
pub const MAX_LINE: usize = 4096;
/// The most accounts listed. A machine with more people than this is
/// served by "Other…", as an NSS directory's users are.
pub const MAX_USERS: usize = 256;

/// One account the screen may list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub login: String,
    pub uid: u32,
    /// The GECOS field's first part; empty for none.
    pub name: String,
    /// The login shell, `/bin/sh` for an empty field.
    pub shell: String,
}

/// The UIDs that belong to people.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UidRange {
    pub min: u32,
    pub max: u32,
}

impl Default for UidRange {
    fn default() -> Self {
        Self {
            min: UID_MIN,
            max: UID_MAX,
        }
    }
}

impl UidRange {
    pub fn contains(self, uid: u32) -> bool {
        (self.min..=self.max).contains(&uid)
    }
}

/// `UID_MIN` and `UID_MAX` from login.defs' bytes, and what was wrong with
/// them. Each missing or unusable value keeps its default; a minimum above
/// the maximum keeps both.
pub fn uid_range(defs: &[u8]) -> (UidRange, Option<String>) {
    let mut range = UidRange::default();
    let mut note = None;
    for line in defs.split(|&byte| byte == b'\n') {
        let Ok(line) = std::str::from_utf8(line) else {
            continue;
        };
        let mut words = line.split_ascii_whitespace();
        let (Some(key), Some(value)) = (words.next(), words.next()) else {
            continue;
        };
        let slot = match key {
            "UID_MIN" => &mut range.min,
            "UID_MAX" => &mut range.max,
            _ => continue,
        };
        match number(value) {
            Some(number) => *slot = number,
            None => note = Some(format!("login.defs: {key} is not a number")),
        }
    }
    if range.min > range.max {
        return (
            UidRange::default(),
            Some("login.defs: UID_MIN is above UID_MAX".to_owned()),
        );
    }
    (range, note)
}

/// A number as `strtol(value, NULL, 0)` reads a whole word: `0x` hex, a
/// leading `0` octal, else decimal. Anything left over, or a value past
/// `u32`, is no number.
fn number(value: &str) -> Option<u32> {
    let (digits, radix) = if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        (hex, 16)
    } else if value.len() > 1 && value.starts_with('0') {
        (&value[1..], 8)
    } else {
        (value, 10)
    };
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return None;
    }
    u32::from_str_radix(digits, radix).ok()
}

/// The accounts in passwd's bytes that the screen lists, in file order.
pub fn accounts(passwd: &[u8], range: UidRange) -> Vec<Account> {
    let mut out: Vec<Account> = Vec::new();
    for line in passwd.split(|&byte| byte == b'\n') {
        if out.len() >= MAX_USERS {
            break;
        }
        let Some(account) = account(line) else {
            continue;
        };
        if range.contains(account.uid)
            && can_log_in(&account.shell)
            && !out.iter().any(|known| known.login == account.login)
        {
            out.push(account);
        }
    }
    out
}

/// One line, when it is an account at all.
pub fn account(line: &[u8]) -> Option<Account> {
    if line.len() > MAX_LINE {
        return None;
    }
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    let mut fields = line.split(|&byte| byte == b':');
    let login = fields.next()?;
    let _password = fields.next()?;
    let uid = fields.next()?;
    let _gid = fields.next()?;
    let gecos = fields.next()?;
    let _home = fields.next()?;
    let shell = fields.next()?;
    if fields.next().is_some() {
        return None;
    }
    let login = std::str::from_utf8(login).ok()?;
    if !valid_login(login) {
        return None;
    }
    let uid = std::str::from_utf8(uid).ok()?;
    if uid.is_empty() || !uid.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let uid = uid.parse().ok()?;
    let shell = match std::str::from_utf8(shell).ok()? {
        "" => "/bin/sh",
        shell => shell,
    };
    Some(Account {
        login: login.to_owned(),
        uid,
        name: full_name(gecos),
        shell: shell.to_owned(),
    })
}

/// A login a person types and greetd carries: see the module docs.
pub fn valid_login(login: &str) -> bool {
    !login.is_empty()
        && login.len() <= MAX_LOGIN
        && !login.starts_with(['+', '-'])
        && !login.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Whether a login shell lets anyone in: not `nologin` (any spelling ending
/// in it, `/usr/sbin/nologin` and `/sbin/nologin` alike) and not `false`.
pub fn can_log_in(shell: &str) -> bool {
    let program = shell.rsplit('/').next().unwrap_or(shell);
    !program.ends_with("nologin") && program != "false"
}

/// The GECOS field's first comma-separated part, cut to [`MAX_NAME`] bytes
/// at a character boundary.
fn full_name(gecos: &[u8]) -> String {
    let first = gecos.split(|&byte| byte == b',').next().unwrap_or(&[]);
    let mut name = String::from_utf8_lossy(first).into_owned();
    if name.len() > MAX_NAME {
        let mut end = MAX_NAME;
        while !name.is_char_boundary(end) {
            end -= 1;
        }
        name.truncate(end);
    }
    name
}
