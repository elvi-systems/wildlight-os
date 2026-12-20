#[path = "../src/ipc.rs"]
mod ipc;
#[path = "../src/pages.rs"]
mod pages;
use core::mem::MaybeUninit;
use ipc::Processes;
use pages::{Pool, Region, COUNT, PAGE};
fn memory() -> Region {
    Region([MaybeUninit::uninit(); PAGE * COUNT])
}
#[test]
fn out_of_pages_does_not_consume_pid() {
    let mut m = memory();
    let pool = Pool::new(&mut m);
    let all = pool.own([0u8; PAGE * COUNT]).unwrap();
    let mut ps = Processes::new();
    let mut log = String::new();
    let mut cmd = |s: &str| ps.command(s, &pool, &mut log, |_, _, _| panic!());
    assert_eq!(cmd("spawn echo"), Err("no page"));
    drop(all);
    cmd("spawn echo").unwrap();
    assert_eq!(log, "Spawned 1\n");
}
#[test]
fn corrupt_output_stops_at_sender() {
    let mut m = memory();
    let pool = Pool::new(&mut m);
    let mut ps = Processes::new();
    let mut log = String::new();
    for s in ["spawn upper", "spawn echo", "link 1 2"] {
        ps.command(s, &pool, &mut log, |_, _, _| panic!()).unwrap();
    }
    let r = ps.command("send 1 hi", &pool, &mut log, |p, k, _| {
        assert_eq!(k, 1);
        p[0] = 27;
        true
    });
    assert_eq!(r, Err("delivery failed"));
    assert_eq!(pool.used(), 1);
    assert!(!log.contains('\x1b'));
    ps.command("send 2 hi", &pool, &mut log, |_, _, _| true)
        .unwrap();
}
#[test]
fn no_private_tail_crosses_route_or_survives_reuse() {
    let mut m = memory();
    let pool = Pool::new(&mut m);
    let mut ps = Processes::new();
    let mut log = String::new();
    for s in [
        "spawn upper",
        "spawn echo",
        "link 1 2",
        "send 1 hi",
        "stop 1",
        "spawn echo",
        "send 3 ok",
    ] {
        ps.command(s, &pool, &mut log, |p, k, n| {
            assert!(p[n..].iter().all(|b| *b == 0));
            if k == 1 {
                p[PAGE - 1] = 42;
            }
            true
        })
        .unwrap();
    }
    assert_eq!(
        ps.command("send 1 stale", &pool, &mut log, |_, _, _| panic!()),
        Err("no process")
    );
}
