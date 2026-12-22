//! `self-manager-mcp`: the program an AI app (Claude Desktop, Cursor, Claude Code…) starts to
//! reach Self Manager. It speaks MCP over stdin/stdout and relays to the running app.

#[cfg(windows)]
#[tokio::main(flavor = "current_thread")]
async fn main() {
    use self_manager_mcp::bridge::{self, PipeConnector};

    let Some(data_dir) = bridge::data_dir_from_args(std::env::args().skip(1)) else {
        eprintln!("self-manager-mcp: cannot find the Self Manager data folder (APPDATA is not set)");
        std::process::exit(2);
    };
    let input = tokio::io::BufReader::new(tokio::io::stdin());
    let output = tokio::io::stdout();
    if let Err(e) = bridge::run(input, output, PipeConnector { data_dir }).await {
        eprintln!("self-manager-mcp: {e}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("self-manager-mcp only runs on Windows");
    std::process::exit(2);
}
