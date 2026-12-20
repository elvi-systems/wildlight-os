// Generated offline from wildlight-modules fc790fbf50cdbd9cb83f45a6ef371717cf82b514
// A local edit must never silently inherit a catalog identity.
use crate::fs;
type Entry = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);
pub const ALL: &[Entry] = include!("catalog.in");
pub fn find(name: &str) -> Option<Entry> {
    ALL.iter().copied().find(|e| e.0 == name)
}
pub fn path<'a>(id: &str, buf: &'a mut [u8; 40]) -> &'a str {
    let prefix = b"/agents/mod-";
    buf[..prefix.len()].copy_from_slice(prefix);
    let end = prefix.len() + id.len();
    buf[prefix.len()..end].copy_from_slice(id.as_bytes());
    core::str::from_utf8(&buf[..end]).unwrap()
}
pub fn state(volume: &fs::Fs, path: &str, code: &str) -> &'static str {
    match volume.find(path).map(fs::text) {
        None => "available",
        Some(s) if s == code => "installed",
        _ => "conflict",
    }
}
