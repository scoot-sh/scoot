use super::*;

/// `template` with every printf conversion replaced by `n`, the way
/// `pam_info` would fill it.
fn filled(template: &str, n: u32) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        let (literal, after) = conversion(&rest[at..]);
        match literal {
            Some(c) => out.push(c),
            None => out.push_str(&n.to_string()),
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

#[test]
fn german_faillock_lockout_text_is_lockout_wording() {
    for text in [
        "Das Konto ist wegen 3 fehlgeschlagener Anmelde-Versuche gesperrt.",
        "(noch 5 Minuten zum Entsperren)",
        "(noch 1 Minute zum Entsperren)",
    ] {
        assert!(is_lockout_message(text), "{text}");
    }
}

#[test]
fn faillock_lockout_text_in_other_languages_is_lockout_wording() {
    for text in [
        "(12 minutes restantes pour déverrouiller)",
        "(ロック解除まで残り 7 分)",
        "（15 分钟后解锁）",
        "(осталась 1 минута до разблокировки)",
        "3 başarısız oturum açma nedeniyle hesap kilitlendi.",
        "Kontot är låst på grund av 4 misslyckade inloggningar.",
    ] {
        assert!(is_lockout_message(text), "{text}");
    }
}

#[test]
fn tally2_lockout_text_in_any_language_is_lockout_wording() {
    for text in [
        // Linux-PAM 1.4.0's pam_tally2 wording, which the English phrases
        // alone missed.
        "The account is temporarily locked (60 seconds left).",
        "Konto temporär gesperrt (noch 60 Sekunden)",
        "Compte temporairement verrouillé (60 secondes restantes)",
        "Hesap geçici olarak kilitlendi (60 saniye kaldı).",
    ] {
        assert!(is_lockout_message(text), "{text}");
    }
}

#[test]
fn every_template_filled_with_any_count_is_lockout_wording() {
    let mut count = 0;
    for template in templates() {
        count += 1;
        for n in [0, 1, 3, 59, 1440, u32::MAX] {
            let text = filled(template, n);
            assert!(is_lockout_message(&text), "{template:?} as {text:?}");
        }
    }
    // A broken regeneration (an empty or English-only table) fails here.
    assert!(count > 200, "only {count} templates");
}

#[test]
fn english_phrases_still_match_without_case() {
    for text in [
        "THE ACCOUNT IS LOCKED due to 9 failed logins.",
        "(12 minutes left to unlock)",
        "Account locked due to 4 failed logins",
        "Account temporary locked (60 seconds left)",
        "  the account is locked due to 3 failed logins  ",
    ] {
        assert!(is_lockout_message(text), "{text}");
    }
}

#[test]
fn other_messages_in_any_language_are_not_lockout_wording() {
    for text in [
        "",
        " ",
        "5",
        "(5)",
        "()",
        "locked",
        "Password: ",
        "Passwort: ",
        "Mot de passe : ",
        "パスワード: ",
        "Пароль: ",
        "Touch your key",
        "Your password will expire in 3 days",
        "Warnung: Ihr Passwort läuft in 3 Tagen ab.",
        "Fehler bei Authentifizierung",
        "Échec de l'authentification",
        "認証失敗",
        "Сбой при проверке подлинности",
        "Sie haben neue Nachrichten.",
        "Place your finger on the fingerprint reader",
    ] {
        assert!(!is_lockout_message(text), "{text:?}");
    }
}

#[test]
fn no_template_is_too_short_to_tell_from_ordinary_text() {
    for template in templates() {
        let longest = pieces(template)
            .map(|piece| piece.chars().count())
            .max()
            .unwrap_or(0);
        assert!(longest >= 4, "{template:?}");
    }
}

#[test]
fn conversions_are_skipped_whatever_their_flags() {
    fn pieces_of(t: &str) -> Vec<&str> {
        pieces(t).collect()
    }
    assert_eq!(pieces_of("(%d left)"), ["(", "left)"]);
    assert_eq!(pieces_of("a %1$ld b %-5u c"), ["a", "b", "c"]);
    assert_eq!(pieces_of("100%% sure %d"), ["100", "sure"]);
    assert_eq!(pieces_of("%d"), Vec::<&str>::new());
    assert_eq!(pieces_of("trailing %"), ["trailing"]);
}

#[test]
fn the_pieces_must_come_in_order() {
    // "(noch %d Minuten zum Entsperren)" with its pieces swapped.
    assert!(!is_lockout_message("Minuten zum Entsperren) 5 (noch"));
}
