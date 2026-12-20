// Trusted serial bridge. Never evaluate input data as commands. The event
// replaces the one granted read and cannot fall through to a volume read.
#![forbid(unsafe_code)]
use crate::{
    agent::{Effects, Intent},
    fs, modules,
};

pub fn parse<'a>(
    request: &'a str,
    volume: &fs::Fs,
) -> Result<(&'static str, &'static str, &'a str), &'static str> {
    let (head, input) = request.split_once('|').ok_or("syntax")?;
    let (name, scope) = head.split_once(' ').ok_or("syntax")?;
    let (id, _, grants, _, code) = modules::find(name).ok_or("unknown")?;
    if scope != grants {
        return Err("denied");
    }
    if input.len() > 96 || (!grants.contains("read=") && !input.is_empty()) {
        return Err("input");
    }
    if modules::state(volume, modules::path(id, &mut [0; 40]), code) != "installed" {
        return Err("not_installed");
    }
    Ok((code, grants, input))
}
pub fn emit(out: &mut impl core::fmt::Write, id: u32, result: Result<Option<Effects>, &str>) {
    let (state, output, action, text) = match result {
        Err(reason) => (reason, "", "", ""),
        Ok(None) => ("skip", "", "", ""),
        Ok(Some(fx)) => {
            let (kind, value) = match fx.proposal {
                None => ("", ""),
                Some(Intent::Note(v)) => ("note", v),
                Some(Intent::Task(v)) => ("task", v),
                Some(Intent::Mark) => ("mark", ""),
            };
            ("ok", fx.output.unwrap_or(""), kind, value)
        }
    };
    // ABI 1 fields are printable ASCII. Escape JSON metacharacters explicitly.
    write!(
        out,
        "{{\"v\":1,\"id\":{},\"status\":\"{}\",\"action\":\"{}\"",
        id, state, action
    )
    .unwrap();
    for (key, value) in [("output", output), ("text", text)] {
        write!(out, ",\"{}\":\"", key).unwrap();
        for c in value.chars() {
            if c == '"' || c == '\\' {
                out.write_char('\\').unwrap()
            }
            out.write_char(c).unwrap()
        }
        out.write_char('"').unwrap()
    }
    writeln!(out, "}}").unwrap();
}
