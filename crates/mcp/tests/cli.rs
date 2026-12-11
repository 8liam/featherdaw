#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test")]

//! `openstudio-mcp call`: one tool per process, JSON on stdout.

mod common;

use std::process::{Command, Output};

use common::Sandbox;
use serde_json::Value;

fn call(sandbox: &Sandbox, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_openstudio-mcp"))
        .env("OPENSTUDIO_CONFIG_DIR", sandbox.config())
        .env("OPENSTUDIO_CACHE_DIR", sandbox.path("cache"))
        .arg("call")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn call_prints_the_tool_result_as_json() {
    let sandbox = Sandbox::new();
    let output = call(&sandbox, &["project_info", "{}"]);
    assert!(output.status.success(), "{output:?}");
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["ppq"], 96);
    assert_eq!(value["kind"], "info");
}

#[test]
fn call_without_arguments_reads_them_as_empty() {
    let sandbox = Sandbox::new();
    let output = call(&sandbox, &["connection_status"]);
    assert!(output.status.success(), "{output:?}");
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["mode"], "headless");
}

#[test]
fn call_reports_failures_on_stderr_with_a_failing_exit_code() {
    let sandbox = Sandbox::new();
    let unknown = call(&sandbox, &["no_such_tool", "{}"]);
    assert_eq!(unknown.status.code(), Some(1));
    assert!(unknown.stdout.is_empty());
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("no_such_tool"));

    let bad_json = call(&sandbox, &["project_info", "[1]"]);
    assert_eq!(bad_json.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad_json.stderr).contains("JSON object"));

    let usage = call(&sandbox, &[]);
    assert_eq!(usage.status.code(), Some(2));
}
