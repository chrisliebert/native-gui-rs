//! `ngrs-mcp` binary: the MCP stdio server plus a `--tool` smoke CLI.
//!
//! Usage:
//!   ngrs-mcp                       serve MCP over stdio (default)
//!   ngrs-mcp --repo-root PATH      read repository data from another checkout
//!   ngrs-mcp --tool NAME 'JSON'    call one tool and print its payload
//!   ngrs-mcp --help
//!
//! stdout is reserved for protocol messages while serving; all diagnostics
//! go to stderr so an editor session cannot be corrupted by log noise.

use std::path::PathBuf;
use std::process::ExitCode;

use ngrs_mcp::{serve_stdio, Server};
use serde_json::Value;

fn main() -> ExitCode {
    let mut repo_root: Option<PathBuf> = None;
    let mut tool_call: Option<(String, String)> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--repo-root" => {
                let Some(value) = args.next() else {
                    eprintln!("--repo-root needs a path");
                    print_usage();
                    return ExitCode::from(2);
                };
                repo_root = Some(PathBuf::from(value));
            }
            "--tool" => {
                let Some(name) = args.next() else {
                    eprintln!("--tool needs a tool name");
                    print_usage();
                    return ExitCode::from(2);
                };
                let arguments = args.next().unwrap_or_else(|| "{}".to_owned());
                tool_call = Some((name, arguments));
                // The tool payload is the last argument; ignore anything after.
                break;
            }
            "--help" | "-h" => {
                print_usage();
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("unknown argument: {other}");
                print_usage();
                return ExitCode::from(2);
            }
        }
    }

    let repo_root = repo_root.unwrap_or_else(Server::default_repo_root);
    let server = Server::new(repo_root);

    if let Some((name, raw_arguments)) = tool_call {
        return run_tool_cli(&server, &name, &raw_arguments);
    }

    match serve_stdio(&server) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("stdio error: {err}");
            ExitCode::from(1)
        }
    }
}

fn run_tool_cli(server: &Server, name: &str, raw_arguments: &str) -> ExitCode {
    let arguments: Value = match serde_json::from_str(raw_arguments) {
        Ok(value) => value,
        Err(err) => {
            eprintln!("invalid tool arguments JSON: {err}");
            return ExitCode::from(2);
        }
    };
    match server.call_tool(name, &arguments) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{err}");
            ExitCode::from(2)
        }
    }
}

fn print_usage() {
    println!(
        "ngrs-mcp {} — MCP stdio server for native-gui-rs development tooling\n\
         \n\
         Usage:\n\
           ngrs-mcp                       serve MCP over stdio (default)\n\
           ngrs-mcp --repo-root PATH      read repository data from another checkout\n\
           ngrs-mcp --tool NAME 'JSON'    call one tool and print its payload\n\
           ngrs-mcp --help\n\
         \n\
         Tools: widget_catalog, example_parity, backlog_query (read-only).",
        env!("CARGO_PKG_VERSION")
    );
}
