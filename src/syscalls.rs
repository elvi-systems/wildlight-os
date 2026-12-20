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
    read: Option<&'a str>,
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
