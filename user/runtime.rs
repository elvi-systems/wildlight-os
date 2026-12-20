#![no_std]
#![no_main]
#[allow(dead_code)]
#[path = "../src/agent.rs"]
mod agent;
use agent::{Grants, Intent};
use core::arch::{asm, global_asm};

fn finish() -> ! {
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("int 128", "ud2", options(noreturn));
        #[cfg(target_arch = "aarch64")]
        asm!("svc #0", "brk #0", options(noreturn));
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    finish()
}

fn field(b: &[u8]) -> &str {
    let n = b.iter().position(|&v| v == 0).unwrap_or(b.len());
    core::str::from_utf8(&b[..n]).unwrap()
}
fn copy(dest: &mut [u8], s: &str) {
    dest[..s.len()].copy_from_slice(s.as_bytes());
}
#[no_mangle]
#[link_section = ".entry"]
pub extern "C" fn agent_main(page: *mut u8) -> ! {
    // Kernel-selected diagnostics. No script can set these control bytes.
    unsafe {
        match page.add(1369).read_volatile() {
            1 => loop {
                core::hint::spin_loop()
            },
            2 => {
                // Require resumption of this invocation, not a second entry.
                if page.add(1371).read_volatile() != 0 {
                    finish()
                }
                page.add(1371).write_volatile(1);
                while page.add(1370).read_volatile() < 2 {
                    core::hint::spin_loop()
                }
            }
            _ => {}
        }
    }
    // A separate stack occupies the high part of this private page.
    let (input, reply) = unsafe { core::slice::from_raw_parts_mut(page, 1664) }.split_at_mut(1408);
    let program = field(&input[..428]);
    let scope = field(&input[428..940]);
    let file = field(&input[940..1368]);
    let result = Grants::parse(scope)
        .and_then(|g| agent::execute(program, g, |_| (input[1368] == 1).then_some(file)));
    match result {
        Err(msg) => {
            copy(&mut reply[2..98], msg);
            reply[0] = 1;
        }
        Ok(None) => reply[0] = 2,
        Ok(Some(fx)) => {
            if let Some(msg) = fx.output {
                copy(&mut reply[2..98], msg)
            }
            if let Some(action) = fx.proposal {
                let (id, s) = match action {
                    Intent::Note(t) => (3, t),
                    Intent::Task(t) => (4, t),
                    Intent::Mark => (5, ""),
                };
                reply[1] = id;
                copy(&mut reply[98..194], s);
            }
            reply[0] = 3;
        }
    }
    finish()
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("../src/x86-mem.S"));
#[cfg(target_arch = "aarch64")]
global_asm!(include_str!("../src/arm64-mem.S"));
