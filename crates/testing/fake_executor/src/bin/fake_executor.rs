//! Standalone `fake_executor` test harness binary.
//!
//! Speaks newline-delimited JSON (`ToRuntimeMessage` on stdin,
//! `ToServerMessage` on stdout) for L3/L6 acceptance harnesses, and supports
//! fault-injection flags (`--drop-link`, `--crash-phase`, `--capabilities`).

use std::io::{self, BufRead, Write};

use agent_runtime_protocol_core::schema::executor::{
    ExecutorCapabilities, ExecutorRequest, ExecutorResponse,
};
use agent_runtime_protocol_core::schema::v0::{ToRuntimeMessage, ToServerMessage};
use fake_executor::{CrashPhase, FakeClock, FakeExecutor};
use roxd::executor::provider_cli::ProviderCliConfig;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "fake_executor [--harness-id ID] [--conn-id ID] [--capabilities CSV] [--drop-link] [--crash-phase intent|apply|confirm]"
        );
        return Ok(());
    }

    let harness_id = flag_value(&args, "--harness-id")
        .unwrap_or_else(|| "00000000-0000-0000-0000-0000004a125a".to_owned());
    let conn_id = flag_value(&args, "--conn-id")
        .unwrap_or_else(|| "01950000-0000-7000-8000-000000000001".to_owned());
    let capabilities = match flag_value(&args, "--capabilities") {
        Some(csv) => ExecutorCapabilities::from_header_tokens(csv.split(',')),
        None => ExecutorCapabilities::all(),
    };

    let clock = FakeClock::new(1_700_000_000_000);
    let mut executor = FakeExecutor::with_capabilities(
        harness_id,
        conn_id,
        clock,
        capabilities,
        ProviderCliConfig::default(),
    );

    if args.iter().any(|a| a == "--drop-link") {
        executor.drop_link();
    }
    if let Some(phase) = flag_value(&args, "--crash-phase") {
        executor.faults.crash_at = match phase.as_str() {
            "intent" => Some(CrashPhase::Intent),
            "apply" => Some(CrashPhase::Apply),
            "confirm" => Some(CrashPhase::Confirm),
            other => return Err(format!("unknown crash phase: {other}").into()),
        };
    }

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();

    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let msg: ToRuntimeMessage = serde_json::from_str(&line)?;
        if let ToRuntimeMessage::ExecutorRequest(req) = msg {
            let response = dispatch_one(&rt, &mut executor, *req);
            let encoded =
                serde_json::to_string(&ToServerMessage::ExecutorResponse(Box::new(response)))?;
            writeln!(stdout, "{encoded}")?;
            stdout.flush()?;
        }
    }

    Ok(())
}

fn dispatch_one(
    rt: &tokio::runtime::Runtime,
    executor: &mut FakeExecutor,
    req: ExecutorRequest,
) -> ExecutorResponse {
    let req_id = req.request_id.clone();
    let channel = req.channel.clone();
    match rt.block_on(executor.send(req)) {
        Ok(resp) => resp,
        Err(code) => ExecutorResponse {
            request_id: req_id,
            channel,
            payload:
                agent_runtime_protocol_core::schema::executor::ExecutorResponsePayload::Rejected {
                    code,
                    detail: "injected fault".to_owned(),
                },
        },
    }
}

fn flag_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|pair| pair[0] == flag)
        .map(|pair| pair[1].clone())
}
