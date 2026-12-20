// Read an offline raw disk through the very same validation path as the OS.
#[path = "../src/fs.rs"]
#[allow(dead_code)]
mod fs;
use std::{env, io, path::Path};
fn main() -> io::Result<()> {
    let args: Vec<_> = env::args_os().collect();
    if args.len() != 3 {
        eprintln!("Usage: export RAW_IMAGE NEW_DIRECTORY");
        std::process::exit(2)
    }
    let image = std::fs::File::open(&args[1])?;
    let mut v = fs::Fs::new();
    v.mount(|sector| {
        use std::os::unix::fs::FileExt;
        let mut block = [0; 512];
        image.read_exact_at(&mut block, sector as u64 * 512).ok()?;
        Some(block)
    })
    .map_err(io::Error::other)?;
    if !v.disk {
        return Err(io::Error::other("not a Wildlight FS volume"));
    }
    if v.degraded {
        eprintln!("Warning: damaged copy, recovered data may be older")
    }
    let out = Path::new(&args[2]);
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().mode(0o700).create(out)?;
    for dir in fs::DIRS {
        std::fs::create_dir(out.join(&dir[1..]))?;
    }
    for s in v.files() {
        let path = fs::name(s);
        std::fs::write(out.join(&path[1..]), fs::text(s))?;
        println!("{}", path);
    }
    Ok(())
}
