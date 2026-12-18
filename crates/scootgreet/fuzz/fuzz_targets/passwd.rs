//! Any bytes as `/etc/passwd`, and as `login.defs`: never a panic. Every
//! account listed is one whole line read alone, in the UID range, with a
//! login that is valid and unique, a shell that lets someone in, and a full
//! name within its bound; there are at most `MAX_USERS`. A file of one
//! line lists that line as `account` reads it, or nothing. The range read
//! from `login.defs` is never upside down.

#![no_main]

use libfuzzer_sys::fuzz_target;

#[path = "../../src/users/passwd.rs"]
#[allow(dead_code)]
mod passwd;

fuzz_target!(|data: &[u8]| {
    let (range, _) = passwd::uid_range(data);
    assert!(range.min <= range.max);
    for range in [passwd::UidRange::default(), passwd::UidRange { min: 0, max: u32::MAX }] {
        let listed = passwd::accounts(data, range);
        assert!(listed.len() <= passwd::MAX_USERS);
        for (at, account) in listed.iter().enumerate() {
            assert!(range.contains(account.uid));
            assert!(passwd::valid_login(&account.login));
            assert!(passwd::can_log_in(&account.shell));
            assert!(account.name.len() <= passwd::MAX_NAME);
            assert!(!account.shell.is_empty());
            assert!(listed[..at].iter().all(|other| other.login != account.login));
            let line = data
                .split(|&b| b == b'\n')
                .find(|line| passwd::account(line).as_ref() == Some(account));
            assert!(line.is_some(), "{account:?} is no line of the file");
        }
    }
    // One line alone: the file lists it as the line reads, or not at all.
    if !data.contains(&b'\n') {
        let all = passwd::UidRange { min: 0, max: u32::MAX };
        let alone = passwd::account(data).filter(|account| passwd::can_log_in(&account.shell));
        assert_eq!(passwd::accounts(data, all).pop(), alone);
    }
});
