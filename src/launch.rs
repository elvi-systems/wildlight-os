#![forbid(unsafe_code)]
use crate::{
    agent::{field, validate, Effects, Grants},
    elf, platform,
};
const RUNTIME: &[u8] = include_bytes!(env!("WILD_RUNTIME"));

pub fn run<'a>(
    w: &mut crate::budget::Watchdog,
    cached: &mut Option<platform::Installed>,
    page: &mut [u8; 4096],
    program: &str,
    scope: &'a str,
    read: impl FnOnce(&str) -> Option<&'a str>,
    reply: &'a mut [u8; 194],
) -> core::result::Result<Option<Effects<'a>>, &'a str> {
    let grants = Grants::parse(scope)?;
    prepare(cached, page, program, scope, read)?;
    let result = crate::slices::bounded(w, |frame| {
        platform::slice(page, cached.as_ref().unwrap(), frame)
    });
    if result == crate::budget::Exit::Expired {
        page.fill(0);
        return Err("watchdog expired");
    }
    let ok = result == crate::budget::Exit::Complete;
    finish(page, ok, grants, reply)
}
pub fn prepare<'a>(
    cached: &mut Option<platform::Installed>,
    page: &mut [u8; 4096],
    program: &str,
    scope: &'a str,
    read: impl FnOnce(&str) -> Option<&'a str>,
) -> Result<(), &'static str> {
    let grants = Grants::parse(scope)?;
    if cached.is_none() {
        let image = elf::parse(
            core::hint::black_box(RUNTIME),
            platform::MACHINE,
            platform::USER_BASE,
        )
        .ok_or("invalid runtime ELF")?;
        *cached = Some(platform::install(image));
    }

    if program.len() > 428 || scope.len() > 512 {
        return Err("invalid input");
    }
    page.fill(0);
    page[..program.len()].copy_from_slice(program.as_bytes());
    page[428..428 + scope.len()].copy_from_slice(scope.as_bytes());
    if let Some(data) = grants.read.and_then(read) {
        if data.len() > 428 {
            return Err("invalid file");
        }
        page[940..940 + data.len()].copy_from_slice(data.as_bytes());
        page[1368] = 1;
    }
    page[1664..1680].fill(0xa5);
    Ok(())
}
pub fn finish<'a>(
    page: &mut [u8; 4096],
    ok: bool,
    grants: Grants<'a>,
    reply: &'a mut [u8; 194],
) -> Result<Option<Effects<'a>>, &'a str> {
    if !ok || page[1664..1680] != [0xa5; 16] {
        page.fill(0);
        return Err("user fault");
    }
    reply.copy_from_slice(&page[1408..1602]);
    page.fill(0);
    match reply[0] {
        1 => Err(field(&reply[2..98])?),
        2 => Ok(None),
        3 => validate(reply, grants).map_err(|e| e as &str),
        _ => Err("invalid reply"),
    }
}
