//! A deliberately restricted RTF subset. Unsupported formatting is rejected,
//! never silently flattened. Source editing uses [b]/[i] with escaped brackets.
use crate::files::{MAX_FILE, MAX_RICH};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub style: Style,
}

const MAX_RUNS: usize = 4096;
const MAX_DEPTH: usize = 32;

fn push(runs: &mut Vec<Run>, c: char, style: Style) -> Result<(), String> {
    if c.is_control() && !matches!(c, '\n' | '\t') {
        return Err("Unsupported control character.".into());
    }
    if let Some(last) = runs.last_mut().filter(|r| r.style == style) {
        last.text.push(c);
    } else {
        if runs.len() >= MAX_RUNS {
            return Err("Too many formatting runs.".into());
        }
        runs.push(Run { text: c.to_string(), style });
    }
    Ok(())
}

pub fn parse_source(source: &str) -> Result<Vec<Run>, String> {
    if source.len() > MAX_RICH { return Err("Rich text exceeds 64 KiB.".into()); }
    let mut runs = Vec::new();
    let mut rest = source;
    let mut stack: Vec<char> = Vec::new();
    let mut style = Style::default();
    while !rest.is_empty() {
        let mut matched = false;
        for (marker, tag, open) in [("[b]", 'b', true), ("[/b]", 'b', false), ("[i]", 'i', true), ("[/i]", 'i', false)] {
            if let Some(next) = rest.strip_prefix(marker) {
                if open {
                    if stack.contains(&tag) { return Err("Duplicate formatting tag.".into()); }
                    stack.push(tag);
                } else if stack.pop() != Some(tag) {
                    return Err("Mismatched formatting tag.".into());
                }
                style = Style { bold: stack.contains(&'b'), italic: stack.contains(&'i') };
                rest = next;
                matched = true;
                break;
            }
        }
        if matched { continue; }
        let mut chars = rest.chars();
        let c = chars.next().ok_or("Invalid text.")?;
        rest = chars.as_str();
        let c = if c == '\\' {
            let mut next = rest.chars();
            match next.next() {
                Some(c @ ('\\' | '[')) => { rest = next.as_str(); c }
                _ => '\\',
            }
        } else { c };
        push(&mut runs, c, style)?;
    }
    if !stack.is_empty() { return Err("Close the formatting tags before saving.".into()); }
    Ok(runs)
}

pub fn to_source(runs: &[Run]) -> String {
    let mut source = String::new();
    for run in runs {
        if run.style.bold { source.push_str("[b]"); }
        if run.style.italic { source.push_str("[i]"); }
        for c in run.text.chars() {
            if matches!(c, '\\' | '[') { source.push('\\'); }
            source.push(c);
        }
        if run.style.italic { source.push_str("[/i]"); }
        if run.style.bold { source.push_str("[/b]"); }
    }
    source
}

pub fn plain(runs: &[Run]) -> String {
    runs.iter().map(|run| run.text.as_str()).collect()
}

pub fn encode(source: &str) -> Result<Vec<u8>, String> {
    let runs = parse_source(source)?;
    let mut rtf = String::from("{\\rtf1\\ansi\\ansicpg1252\\deff0\\uc1{\\fonttbl{\\f0\\fnil Segoe UI;}}\\f0\\fs24 ");
    for run in runs {
        rtf.push('{');
        if run.style.bold { rtf.push_str("\\b "); }
        if run.style.italic { rtf.push_str("\\i "); }
        for c in run.text.chars() {
            match c {
                '\\' | '{' | '}' => { rtf.push('\\'); rtf.push(c); }
                '\n' => rtf.push_str("\\par\n"),
                '\t' => rtf.push_str("\\tab "),
                c if c.is_ascii() => rtf.push(c),
                c => {
                    for unit in c.encode_utf16(&mut [0; 2]) {
                        rtf.push_str(&format!("\\u{}?", *unit as i16));
                    }
                }
            }
        }
        rtf.push('}');
    }
    rtf.push('}');
    if rtf.len() > MAX_FILE { return Err("Encoded RTF exceeds size limit.".into()); }
    Ok(rtf.into_bytes())
}

#[derive(Clone, Copy, Default)]
struct State {
    style: Style,
    skip_font: bool,
    uc: usize,
}

fn cp1252(byte: u8) -> Result<char, String> {
    const EXT: [u16; 32] = [
        0x20ac,0,0x201a,0x0192,0x201e,0x2026,0x2020,0x2021,0x02c6,0x2030,0x0160,0x2039,0x0152,0,0x017d,0,
        0,0x2018,0x2019,0x201c,0x201d,0x2022,0x2013,0x2014,0x02dc,0x2122,0x0161,0x203a,0x0153,0,0x017e,0x0178,
    ];
    let code = if (0x80..=0x9f).contains(&byte) { EXT[(byte - 0x80) as usize] } else { byte as u16 };
    if code == 0 { return Err("Unsupported ANSI byte.".into()); }
    char::from_u32(code.into()).ok_or_else(|| "Invalid character.".into())
}

pub fn decode(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX_FILE || !bytes.starts_with(b"{\\rtf1") {
        return Err("Not a supported RTF document.".into());
    }
    let mut units: Vec<(u16, Style)> = Vec::new();
    let mut state = State { uc: 1, ..State::default() };
    let mut stack = Vec::new();
    let mut i = 0;
    let mut closed = false;
    let mut fallback = 0;
    while i < bytes.len() {
        let b = bytes[i];
        i += 1;
        if closed {
            if !b.is_ascii_whitespace() { return Err("Data after RTF document.".into()); }
            continue;
        }
        if fallback > 0 {
            // Support a simple one-byte '?' fallback (our own Unicode output).
            // Reject other forms rather than risk consuming RTF control tokens.
            if b != b'?' { return Err("Unsupported Unicode fallback.".into()); }
            fallback -= 1;
            continue;
        }
        if units.len() > MAX_RICH { return Err("RTF text exceeds size limit.".into()); }
        match b {
            b'{' => {
                if stack.len() >= MAX_DEPTH { return Err("RTF nesting limit exceeded.".into()); }
                stack.push(state);
            }
            b'}' => {
                state = stack.pop().ok_or("Unmatched RTF brace.")?;
                if stack.is_empty() { closed = true; }
            }
            b'\r' | b'\n' => {}
            b'\\' => {
                let next = *bytes.get(i).ok_or("Incomplete RTF escape.")?;
                i += 1;
                if matches!(next, b'\\' | b'{' | b'}') {
                    if !state.skip_font { units.push((next.into(), state.style)); }
                    continue;
                }
                if next == b'\'' {
                    let hex = bytes.get(i..i+2).ok_or("Incomplete ANSI escape.")?;
                    i += 2;
                    let value = u8::from_str_radix(std::str::from_utf8(hex).map_err(|_| "Invalid ANSI escape.")?, 16)
                        .map_err(|_| "Invalid ANSI escape.")?;
                    if !state.skip_font { units.push((cp1252(value)? as u16, state.style)); }
                    continue;
                }
                if !next.is_ascii_alphabetic() {
                    return Err("Unsupported RTF control symbol.".into());
                }
                let start = i - 1;
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() { i += 1; }
                if i - start > 32 { return Err("RTF control word too long.".into()); }
                let word = std::str::from_utf8(&bytes[start..i]).map_err(|_| "Invalid control word.")?;
                let start_num = i;
                if bytes.get(i) == Some(&b'-') { i += 1; }
                while i < bytes.len() && bytes[i].is_ascii_digit() { i += 1; }
                let number = if start_num == i {
                    None
                } else {
                    Some(std::str::from_utf8(&bytes[start_num..i]).map_err(|_| "Invalid RTF number.")?
                        .parse::<i32>().map_err(|_| "Invalid RTF number.")?)
                };
                if bytes.get(i) == Some(&b' ') { i += 1; }
                if state.skip_font {
                    // Only simple font metadata. No object/binary or nested destinations.
                    if !matches!(word, "f" | "fnil" | "fswiss" | "froman" | "fmodern" | "fcharset" | "fprq") {
                        return Err(format!("Unsupported RTF font control: {word}"));
                    }
                    continue;
                }
                match word {
                    "rtf" if number == Some(1) => {}
                    "ansi" => {}
                    "ansicpg" if number == Some(1252) => {}
                    "deff" | "f" if number == Some(0) => {}
                    "fonttbl" if stack.len() == 2 => state.skip_font = true,
                    "fs" if number == Some(24) => {}
                    "uc" if matches!(number, Some(0 | 1)) => state.uc = number.unwrap_or(1) as usize,
                    "u" => {
                        let n = number.ok_or("Missing Unicode value.")?;
                        if !(-32768..=32767).contains(&n) { return Err("Unicode value out of range.".into()); }
                        units.push((n as i16 as u16, state.style));
                        fallback = state.uc;
                    }
                    "b" if matches!(number, None | Some(0 | 1)) => state.style.bold = number != Some(0),
                    "i" if matches!(number, None | Some(0 | 1)) => state.style.italic = number != Some(0),
                    "plain" => state.style = Style::default(),
                    "pard" => {}
                    "par" | "line" => units.push((10, state.style)),
                    "tab" => units.push((9, state.style)),
                    _ => return Err(format!("Unsupported RTF formatting/control: {word}. Original file unchanged.")),
                }
            }
            _ if state.skip_font => {}
            _ => units.push((cp1252(b)? as u16, state.style)),
        }
    }
    if !closed || fallback != 0 || !stack.is_empty() { return Err("Incomplete RTF document.".into()); }
    let mut runs = Vec::new();
    let mut j = 0;
    while j < units.len() {
        let style = units[j].1;
        let start = j;
        while j < units.len() && units[j].1 == style { j += 1; }
        for c in char::decode_utf16(units[start..j].iter().map(|x| x.0)) {
            push(&mut runs, c.map_err(|_| "Invalid RTF Unicode.")?, style)?;
        }
    }
    let source = to_source(&runs);
    if source.len() > MAX_RICH { return Err("Rich source exceeds 64 KiB.".into()); }
    Ok(source)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_unicode_and_styles() {
        let source = "Plain [b]Bold [i]both 🦊[/i][/b]\n[i]Italic[/i] \\[b] {brace} \\\\";
        let a = parse_source(source).unwrap();
        let b = decode(&encode(source).unwrap()).unwrap();
        assert_eq!(a, parse_source(&b).unwrap());
        assert_eq!(plain(&a), "Plain Bold both 🦊\nItalic [b] {brace} \\");
    }
    #[test]
    fn rejects_unsupported_or_malformed() {
        for bad in ["{\\rtf1\\object test}", "{\\rtf1\\bin5 data}", "{\\rtf1\\fs30 X}", "{\\rtf1\\b x", "{\\rtf1\\u123}", "{\\rtf1}extra"] {
            assert!(decode(bad.as_bytes()).is_err(), "{bad}");
        }
        assert!(parse_source("[b]oops").is_err());
        assert!(parse_source("[b][i]oops[/b][/i]").is_err());
    }
    #[test]
    fn bounded_nesting() {
        let bad = format!("{{\\rtf1 {}x{}}}", "{".repeat(80), "}".repeat(80));
        assert!(decode(bad.as_bytes()).is_err());
    }
    #[test]
    fn bounded_malformed_input_corpus() {
        let mut seed = 5u32;
        for _ in 0..1000 {
            let mut b = b"{\\rtf1 ".to_vec();
            for _ in 0..96 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                b.push((seed >> 24) as u8);
            }
            let _ = decode(&b);
        }
    }
}
