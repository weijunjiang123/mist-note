// Keep this binary a console process on Windows: MCP communicates over pipes.
fn main() -> std::io::Result<()> {
    mist_note::mcp::run(std::env::args_os().skip(1))
}
