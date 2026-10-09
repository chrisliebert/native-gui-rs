//! `native-gui-mcp` binary: the MCP stdio server plus a `--tool` smoke CLI.
//!
//! Usage:
//!   native-gui-mcp                       serve MCP over stdio (default)
//!   native-gui-mcp --repo-root PATH      read repository data from another checkout
//!   native-gui-mcp --tool NAME 'JSON'    call one tool and print its payload
//!   native-gui-mcp --tool NAME --args-file PATH
//!                                  call one tool with arguments from a file
//!                                  (avoids shell quoting, which mangles JSON
//!                                  on PowerShell and cmd.exe)
//!   native-gui-mcp --help
//!
//! stdout is reserved for protocol messages while serving; all diagnostics
//! go to stderr so an editor session cannot be corrupted by log noise.

use std::path::PathBuf;
use std::process::ExitCode;

use native_gui_mcp::{serve_stdio, Server};
use serde_json::Value;

fn main() -> ExitCode {
    let mut repo_root: Option<PathBuf> = None;
    let mut tool_name: Option<String> = None;
    let mut arguments_json: Option<String> = None;
    let mut args_file: Option<PathBuf> = None;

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
                tool_name = Some(name);
                // An inline JSON argument, unless it is the next flag.
                match args.next() {
                    Some(value) if !value.starts_with("--") => arguments_json = Some(value),
                    Some(value) => {
                        if value == "--args-file" {
                            let Some(path) = args.next() else {
                                eprintln!("--args-file needs a path");
                                print_usage();
                                return ExitCode::from(2);
                            };
                            args_file = Some(PathBuf::from(path));
                        } else {
                            eprintln!("unknown argument: {value}");
                            print_usage();
                            return ExitCode::from(2);
                        }
                    }
                    None => {}
                }
            }
            "--args-file" => {
                let Some(path) = args.next() else {
                    eprintln!("--args-file needs a path");
                    print_usage();
                    return ExitCode::from(2);
                };
                args_file = Some(PathBuf::from(path));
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

    if args_file.is_some() && tool_name.is_none() {
        eprintln!("--args-file only applies with --tool");
        print_usage();
        return ExitCode::from(2);
    }

    if let Some(name) = tool_name {
        let raw_arguments = match (args_file, arguments_json) {
            (Some(path), _) => match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(err) => {
                    eprintln!("cannot read {}: {err}", path.display());
                    return ExitCode::from(2);
                }
            },
            (None, Some(json)) => json,
            (None, None) => "{}".to_owned(),
        };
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
        "native-gui-mcp {} — MCP stdio server for Native GUI development tooling\n\
         \n\
         Usage:\n\
           native-gui-mcp                       serve MCP over stdio (default)\n\
           native-gui-mcp --repo-root PATH      read repository data from another checkout\n\
           native-gui-mcp --tool NAME 'JSON'    call one tool and print its payload\n\
           native-gui-mcp --tool NAME --args-file PATH\n\
                                          call one tool with arguments from a file\n\
           native-gui-mcp --help\n\
         \n\
         Tools: widget_catalog, example_parity, backlog_query, backlog_validate,\n\
           backlog_claim, backlog_update, backlog_append,\n\
           verification_plan, run_lane, gallery_verify, example_run,\n\
           e2e_run, e2e_screenshot, e2e_tree, e2e_artifacts, e2e_scenarios,\n\
           widget_props, ui_snippet, design_validate, design_to_rust,\n\
           new_example_pair.",
        env!("CARGO_PKG_VERSION")
    );
}
