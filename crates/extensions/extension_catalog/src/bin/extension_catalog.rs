//! Curator CLI entry point for `extension_catalog`.

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args: Vec<String> = env::args().skip(1).collect();
    let repo_root = if args.first().map(String::as_str) == Some("--repo") {
        args.remove(0);
        if args.is_empty() {
            eprintln!("usage: --repo requires a path");
            return ExitCode::from(2);
        }
        PathBuf::from(args.remove(0))
    } else {
        match env::current_dir() {
            Ok(dir) => dir,
            Err(err) => {
                eprintln!("internal: failed to resolve current directory: {err}");
                return ExitCode::from(1);
            }
        }
    };

    extension_catalog::cli::run(&repo_root, args)
}
