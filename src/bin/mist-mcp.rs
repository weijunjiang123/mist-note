// Keep this binary a console process on Windows: MCP communicates over pipes.
fn main() -> std::io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let writable = match args.next() {
        Some(arg) if arg == "--allow-write" && args.next().is_none() => true,
        None => false,
        _ => {
            eprintln!("Usage: mist-mcp [--allow-write]");
            std::process::exit(2)
        }
    };
    let dir = dirs::data_local_dir()
        .ok_or(std::io::ErrorKind::NotFound)?
        .join("MistNote");
    mist_note::mcp::serve(
        std::io::stdin().lock(),
        std::io::stdout().lock(),
        &dir,
        writable,
    )
}
