//! Two ways to spoil a message: by its shape, as a wrong client would, and by
//! its bytes, as a broken one would.

use serde_json::Value;

use crate::make::Rng;

/// Values a member might wrongly hold, as text: some parse to nothing.
const ODD: &[&str] = &[
    r#"null"#, r#"true"#, r#"false"#, r#"0"#, r#"1"#, r#"-1"#, r#"-0"#, r#"1.0"#, r#"1e2"#, r#"2.5"#, r#"4294967295"#,
    r#"4294967296"#, r#"2147483648"#, r#"-2147483648"#, r#"-2147483649"#, r#"18446744073709551615"#,
    r#"18446744073709551616"#, r#"-9223372036854775808"#, r#"-9223372036854775809"#, r#"1e999"#, r#"-1e999"#, r#"1e-999"#,
    r#"01"#, r#"1."#, r#".5"#, r#"+1"#, r#""""#, r#""left""#, r#""up""#, r#""next""#, r#""look""#, r#""top_left""#,
    r#""output""#, r#""a+b""#, r#""super+""#, r#"" shift + x ""#, r#""\u0041""#, r#""\ud834\udd1e""#, r#""\ud834""#,
    r#""\udd1e""#, r#""\x""#, r#"[]"#, r#"{}"#, r#"[1]"#, r#"["left"]"#, r#"{"left":null}"#, r#"{"left":{}}"#,
    r#"{"left":1}"#, r#"{"up":null,"down":null}"#, r#"{"Left":null}"#, r#"[0,0,1,1]"#, r#"[0,0,1,1,1]"#, r#""QUI=""#,
    r#""QUI""#, r#""QUJ=""#, r#""QU I=""#, r#""====""#, r#""quit""#, r#""focus_column""#, r#"5"#, r#"35"#, r#"36"#,
    r#"NaN"#, r#"nul"#,
];

/// Prints a value with some of it changed: a member gone, twice, renamed or
/// unknown, a value of another kind, an object as an array of its values, and
/// spaces where JSON allows them.
fn print(r: &mut Rng, v: &Value, out: &mut String, rate: u64) {
    if r.pick(rate) == 0 {
        out.push_str(ODD[r.pick(ODD.len() as u64) as usize]);
        return;
    }
    let space = |r: &mut Rng, out: &mut String| {
        if r.pick(12) == 0 {
            out.push_str([" ", "\t", "  ", "\r"][r.pick(4) as usize]);
        }
    };
    match v {
        Value::Object(members) => {
            let mut keys: Vec<&String> = members.keys().collect();
            // The order is anyone's guess; as an array it matters.
            if r.pick(2) == 0 {
                for i in (1..keys.len()).rev() {
                    keys.swap(i, r.pick(i as u64 + 1) as usize);
                }
            }
            let array = r.pick(rate) == 0;
            out.push(if array { '[' } else { '{' });
            let mut first = true;
            for key in keys {
                let times = match r.pick(rate * 3) {
                    0 => 0,
                    1 => 2,
                    _ => 1,
                };
                for _ in 0..times {
                    if !first {
                        out.push(',');
                    }
                    first = false;
                    space(r, out);
                    if !array {
                        let name = match r.pick(rate * 4) {
                            0 => "extra".to_owned(),
                            1 => key.to_uppercase(),
                            _ => key.clone(),
                        };
                        out.push_str(&serde_json::to_string(&name).unwrap());
                        space(r, out);
                        out.push(':');
                    }
                    space(r, out);
                    print(r, &members[key], out, rate);
                    space(r, out);
                }
            }
            if r.pick(rate) == 0 {
                if !first {
                    out.push(',');
                }
                out.push_str(if array { "7" } else { "\"more\":{\"deep\":[1,{}]}" });
            }
            out.push(if array { ']' } else { '}' });
        }
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                space(r, out);
                print(r, item, out, rate);
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// A message as the array serde also takes: its members' values, in order.
fn as_array(text: &str) -> Option<String> {
    // Only the outermost object, by hand: `Value` would sort its members.
    let inner = text.strip_prefix('{')?.strip_suffix('}')?;
    let mut out = String::from("[");
    let (mut depth, mut quoted, mut escaped, mut in_key) = (0, false, false, true);
    for c in inner.chars() {
        if !quoted && depth == 0 && c == ':' && in_key {
            in_key = false;
            continue;
        }
        if !in_key {
            out.push(c);
        }
        if escaped {
            escaped = false;
        } else if quoted {
            escaped = c == '\\';
            quoted = c != '"';
        } else {
            match c {
                '"' => quoted = true,
                '[' | '{' => depth += 1,
                ']' | '}' => depth -= 1,
                ',' if depth == 0 => in_key = true,
                _ => {}
            }
        }
    }
    out.push(']');
    Some(out)
}

pub fn reshape(r: &mut Rng, bytes: &[u8]) -> Vec<u8> {
    let text = std::str::from_utf8(bytes).unwrap();
    if r.pick(6) == 0
        && let Some(mut array) = as_array(text)
    {
        if r.pick(4) == 0 {
            array.pop();
            array.push_str(",1]");
        }
        if r.pick(4) == 0 {
            let cut = array.rfind(',').unwrap_or(array.len() - 1);
            array.truncate(cut);
            array.push(']');
        }
        return array.into_bytes();
    }
    let value: Value = serde_json::from_str(text).unwrap();
    let mut out = String::new();
    let rate = [4, 8, 16, 1000][r.pick(4) as usize];
    print(r, &value, &mut out, rate);
    out.into_bytes()
}

pub fn spoil(r: &mut Rng, bytes: &mut Vec<u8>) {
    for _ in 0..=r.pick(3) {
        if bytes.is_empty() {
            return;
        }
        let at = r.pick(bytes.len() as u64) as usize;
        match r.pick(8) {
            0 => bytes[at] = r.next() as u8,
            1 => {
                bytes.remove(at);
            }
            2 => bytes.truncate(at),
            3 => bytes.insert(at, b"{}[],:\"\\0 .-eE\t\x01\x7f\xff"[r.pick(18) as usize]),
            4 => bytes.extend_from_slice([&b" "[..], b"x", b"{}", b"\xc2\xa0", b"\r", b"\0", b","][r.pick(7) as usize]),
            5 => {
                // Deep enough to matter to a parser that counts levels.
                let deep = 120 + r.pick(12) as usize;
                let mut nest = b",\"n\":".to_vec();
                nest.extend(std::iter::repeat_n(b'[', deep));
                nest.extend(std::iter::repeat_n(b']', deep));
                if bytes.last() == Some(&b'}') {
                    let end = bytes.len() - 1;
                    bytes.splice(end..end, nest);
                }
            }
            6 => bytes.swap(at, 0),
            _ => {
                let to = (at + r.pick(12) as usize).min(bytes.len());
                let piece = bytes[at..to].to_vec();
                bytes.splice(at..at, piece);
            }
        }
    }
}
