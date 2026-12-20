// Wildlight agent ABI v1. Only the trusted caller constructs a grant.
// No ambient file access, pointers, shell evaluation or write callbacks.
#![forbid(unsafe_code)]

type Result<T> = core::result::Result<T, &'static str>;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Intent<'a> {
    Note(&'a str),
    Task(&'a str),
    Mark,
}

#[derive(Default, Debug, PartialEq)]
pub struct Effects<'a> {
    pub output: Option<&'a str>,
    pub proposal: Option<Intent<'a>>,
}

#[derive(Default)]
pub struct Grants<'a> {
    pub(crate) read: Option<&'a str>,
    allowed: u8,
}
fn file(path: &str) -> bool {
    let Some((dir, leaf)) = path.rsplit_once('/') else {
        return false;
    };
    matches!(
        dir,
        "/user"
            | "/tasks"
            | "/memory/daily"
            | "/memory/people"
            | "/memory/projects"
            | "/memory/nodes"
            | "/memory/synapses"
            | "/tmp"
    ) && path.len() <= 64
        && !leaf.is_empty()
        && !leaf.starts_with('.')
        && leaf
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
}
impl<'a> Grants<'a> {
    pub fn parse(args: &'a str) -> Result<Self> {
        let mut g = Self::default();
        for token in args.split_ascii_whitespace() {
            let id = match token {
                "show" => 2,
                "note" => 3,
                "task" => 4,
                "mark" => 5,
                _ => {
                    let path = token.strip_prefix("read=").ok_or("unknown permission")?;
                    if !file(path) {
                        return Err("invalid read scope");
                    }
                    g.read = Some(path);
                    1
                }
            };
            if g.allowed & (1 << id) != 0 {
                return Err("duplicate permission");
            }
            g.allowed |= 1 << id;
        }
        Ok(g)
    }
}

// Returned effects are private until the entire program succeeds.
pub struct Broker<'a, F> {
    grants: Grants<'a>,
    read: F,
    effects: Effects<'a>,
    remaining: u8,
}
impl<'a, F: Fn(&str) -> Option<&'a str>> Broker<'a, F> {
    pub fn new(grants: Grants<'a>, read: F) -> Self {
        Self {
            grants,
            read,
            effects: Effects::default(),
            remaining: 8,
        }
    }
    pub fn finish(self) -> Effects<'a> {
        self.effects
    }
    pub fn call(&mut self, number: u8, arg: &str, reg: &'a str) -> Result<&'a str> {
        if self.remaining == 0 {
            return Err("call budget");
        }
        self.remaining -= 1;
        if !(1..=5).contains(&number) {
            return Err("unknown syscall");
        }
        if self.grants.allowed & (1 << number) == 0 {
            return Err("permission denied");
        }
        if number == 1 {
            if self.grants.read != Some(arg) {
                return Err("path denied");
            }
            let value = (self.read)(arg).ok_or("file not found")?;
            if value.len() > 428 || !value.bytes().all(|b| matches!(b, 32..=126 | 10)) {
                return Err("bad file");
            }
            return Ok(value);
        }
        if !arg.is_empty() {
            return Err("unexpected argument");
        }
        if number != 5
            && (reg.trim().is_empty()
                || reg.len() > 96
                || !reg.bytes().all(|b| matches!(b, 32..=126)))
        {
            return Err("expected one line, 1..96 bytes");
        }
        if number == 2 {
            if self.effects.output.replace(reg).is_some() {
                return Err("one output only");
            }
        } else {
            let action = match number {
                3 => Intent::Note(reg),
                4 => Intent::Task(reg),
                5 => Intent::Mark,
                _ => return Err("unknown syscall"),
            };
            if self.effects.proposal.replace(action).is_some() {
                return Err("one proposal only");
            }
        }
        Ok(reg)
    }
}

pub fn field(raw: &[u8]) -> Result<&str> {
    let n = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    if !raw[..n].iter().all(|b| matches!(b, 32..=126)) || raw[n..].iter().any(|&b| b != 0) {
        return Err("invalid reply");
    }
    core::str::from_utf8(&raw[..n]).map_err(|_| "invalid reply")
}
// The kernel alone decides which effects are accepted. User memory never
// supplies a pointer or a grant. Reject the whole reply on any failed check.
pub fn validate<'a>(reply: &'a [u8; 194], grants: Grants<'a>) -> Result<Option<Effects<'a>>> {
    let mut gate = Broker::new(grants, |_| None);
    let show = field(&reply[2..98])?;
    let body = field(&reply[98..])?;
    if !show.is_empty() {
        gate.call(2, "", show)?;
    }
    match reply[1] {
        0 if body.is_empty() => {}
        3 | 4 => {
            gate.call(reply[1], "", body)?;
        }
        5 if body.is_empty() => {
            gate.call(5, "", "")?;
        }
        _ => return Err("invalid reply"),
    }
    Ok(Some(gate.finish()))
}
#[cfg(test)]
mod gate_tests {
    use super::*;
    #[test]
    fn independent_recheck() {
        let mut r = [0; 194];
        r[1] = 4;
        r[2] = b'x';
        r[98] = b'y';
        for grant in ["", "show", "task", "show note"] {
            assert_eq!(
                validate(&r, Grants::parse(grant).unwrap()),
                Err("permission denied")
            );
        }
        let f = validate(&r, Grants::parse("show task").unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(f.output, Some("x"));
        assert_eq!(f.proposal, Some(Intent::Task("y")));
    }
    #[test]
    fn reject_malformed_response() {
        for id in [0, 1, 2, 5, 6, 255] {
            let mut r = [0; 194];
            r[1] = id;
            r[98] = b'x';
            assert!(validate(&r, Grants::parse("mark show").unwrap()).is_err());
        }
        assert!(field(b"hello\0other").is_err());
        assert!(field(b"hello\n").is_err());
    }
}
