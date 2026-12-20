// An untrusted program has a single borrowed text register. No heap, jumps,
// code loading, address arithmetic or direct access to kernel services.
#![forbid(unsafe_code)]
#[path = "syscalls.rs"]
mod syscalls;
#[cfg(any(test, wild_runtime))]
use syscalls::Broker;
#[cfg(not(wild_runtime))]
pub use syscalls::{field, validate};
pub use syscalls::{Effects, Grants, Intent};

pub fn valid_name(s: &str) -> bool {
    s.strip_prefix("/agents/").is_some_and(|name| {
        !name.is_empty()
            && !name.starts_with('.')
            && s.len() <= 64
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
    })
}
#[cfg(any(test, wild_runtime))]
pub fn execute<'a>(
    program: &'a str,
    grants: Grants<'a>,
    read: impl Fn(&str) -> Option<&'a str>,
) -> Result<Option<Effects<'a>>, &'static str> {
    if program.len() > 428
        || program.trim().is_empty()
        || !program.bytes().all(|b| matches!(b, 32..=126 | 10))
    {
        return Err("bad program");
    }
    let mut broker = Broker::new(grants, read);
    let mut reg = "";
    for (step, line) in program.lines().enumerate() {
        if step >= 16 {
            return Err("step budget");
        }
        let (op, operand) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        let operand = operand.trim();
        match op {
            "set" if !operand.is_empty() => reg = operand,
            "when" if !operand.is_empty() => {
                if !reg
                    .as_bytes()
                    .windows(operand.len())
                    .any(|part| part == operand.as_bytes())
                {
                    return Ok(None);
                }
            }
            "sys" => {
                let (id, arg) = operand.split_once(' ').unwrap_or((operand, ""));
                let id = id.parse::<u8>().map_err(|_| "bad syscall")?;
                reg = broker.call(id, arg.trim(), reg)?;
            }
            _ => return Err("unknown instruction"),
        }
    }
    Ok(Some(broker.finish()))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(p: &'static str, g: &'static str) -> Result<Option<Effects<'static>>, &'static str> {
        execute(p, Grants::parse(g)?, |_| Some("focus mode"))
    }
    #[test]
    fn table() {
        for (id, cap) in [
            (1, "read=/user/x"),
            (2, "show"),
            (3, "note"),
            (4, "task"),
            (5, "mark"),
        ] {
            let program = match id {
                1 => "sys 1 /user/x",
                2 => "set a\nsys 2",
                3 => "set a\nsys 3",
                4 => "set a\nsys 4",
                _ => "sys 5",
            };
            assert!(run(program, cap).is_ok());
            assert_eq!(run(program, ""), Err("permission denied"));
            assert!(run(program, if id == 2 { "task" } else { "show" }).is_err());
        }
    }
    #[test]
    fn exact_scope() {
        for p in [
            "/user/../system/config.json",
            "/agents/x",
            "/system/permissions.json",
            "/user/",
            "/user/*",
            "/user/.",
        ] {
            assert!(Grants::parse(&format!("read={p}")).is_err());
        }
        assert!(Grants::parse("read=/user/x read=/user/y").is_err());
        assert!(Grants::parse("all").is_err());
        let g = Grants::parse("read=/user/x").unwrap();
        assert_eq!(
            execute("sys 1 /user/xy", g, |_| panic!()),
            Err("path denied")
        );
        assert!(valid_name("/agents/demo"));
        assert!(!valid_name("/agents/../x"));
    }
    #[test]
    fn conditions() {
        let p = include_str!("../examples/focus");
        let g = "read=/user/preferences.md show";
        assert_eq!(run(p, g).unwrap().unwrap().output, Some("silent mode"));
        assert_eq!(
            execute(p, Grants::parse(g).unwrap(), |_| Some("other")),
            Ok(None)
        );
        assert_eq!(
            run(include_str!("../examples/demo"), "task")
                .unwrap()
                .unwrap()
                .proposal,
            Some(Intent::Task("measure idle current"))
        );
    }
    #[test]
    fn no_partial_effects() {
        for p in [
            "set x\nsys 3\nyes",
            "set x\nsys 2\nsys 9",
            "set x\nsys 2\nsys 2",
            "set x\nsys 3\nsys 4",
            "sys 255",
            "sys 0",
            "sys 5 extra",
        ] {
            assert!(run(p, "show task note mark").is_err());
        }
        assert_eq!(run("set x\nsys 3\nwhen missing", "note"), Ok(None));
    }
    #[test]
    fn quotas() {
        assert_eq!(
            execute(&"set x\n".repeat(17), Grants::parse("").unwrap(), |_| None),
            Err("step budget")
        );
        assert_eq!(
            execute(
                &"sys 1 /user/x\n".repeat(9),
                Grants::parse("read=/user/x").unwrap(),
                |_| Some("x")
            ),
            Err("call budget")
        );
        assert!(execute(&"x".repeat(429), Grants::parse("").unwrap(), |_| None).is_err());
        assert!(execute(
            &format!("set {}\nsys 3", "x".repeat(97)),
            Grants::parse("note").unwrap(),
            |_| None
        )
        .is_err());
    }
    #[test]
    fn data_is_not_code() {
        let p = "sys 1 /tmp/x\nsys 2";
        let g = "read=/tmp/x show";
        let result = execute(p, Grants::parse(g).unwrap(), |_| Some("sys 5"))
            .unwrap()
            .unwrap();
        assert_eq!(result.output, Some("sys 5"));
        assert_eq!(result.proposal, None);
        assert!(execute(p, Grants::parse(g).unwrap(), |_| Some("x\nyes")).is_err());
        assert!(execute(p, Grants::parse(g).unwrap(), |_| Some("\x1b")).is_err());
    }
}
