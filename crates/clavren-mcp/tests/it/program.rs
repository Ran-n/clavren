/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/29 00:10:09.501962
+ Revised: 	2026/12/29 00:30:09.328528
*/

//! Running `clavren-mcp`: as Claude does, with JSON-RPC lines, and as a person does, with a command.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Output, Stdio};

use serde_json::{Value, json};

/// The program without any connection but what `folder` holds.
pub fn program(folder: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_clavren-mcp"));
    command.env_remove("CLAVREN_MCP_SERVER").env_remove("CLAVREN_MCP_TOKEN").env_remove("CLAVREN_MCP_LOG");
    command.env("CLAVREN_MCP_DIR", folder);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    command
}

/// Runs a command to its end with `input` piped in.
pub fn run(folder: &Path, arguments: &[&str], input: &str) -> Output {
    let mut child = program(folder).args(arguments).spawn().unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    child.wait_with_output().unwrap()
}

/// The program serving Claude.
pub struct Serving {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    asked: u64,
}

impl Serving {
    /// Started and greeted as clients before the 2026-07-28 protocol do.
    pub fn start(mut command: Command) -> Self {
        let mut child = command.spawn().unwrap();
        let (input, output) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
        let mut serving = Self { child, input, output, asked: 0 };
        let client = json!({ "name": "test", "version": "1" });
        let hello = json!({ "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": client });
        let welcome = serving.ask("initialize", hello);
        assert_eq!(welcome["result"]["serverInfo"]["name"], "clavren", "{welcome}");
        serving.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        serving
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.input, "{message}").unwrap();
    }

    /// The answer to a request. Any line that isn't the protocol's fails the test.
    pub fn ask(&mut self, method: &str, params: Value) -> Value {
        self.asked += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": self.asked, "method": method, "params": params }));
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap_or_else(|_| panic!("not the protocol: {line:?}"));
        assert_eq!((&answer["jsonrpc"], &answer["id"]), (&json!("2.0"), &json!(self.asked)), "{answer}");
        answer
    }

    pub fn tools(&mut self) -> Vec<Value> {
        self.ask("tools/list", json!({}))["result"]["tools"].as_array().unwrap().clone()
    }

    /// What a tool answers; panics when it fails.
    pub fn call(&mut self, tool: &str, arguments: Value) -> Value {
        let answer = self.ask("tools/call", json!({ "name": tool, "arguments": arguments }));
        assert!(answer["result"]["isError"] != true && answer["error"].is_null(), "{tool}: {answer}");
        answer["result"]["structuredContent"].clone()
    }

    /// Why a tool fails.
    pub fn failure(&mut self, tool: &str, arguments: Value) -> String {
        let answer = self.ask("tools/call", json!({ "name": tool, "arguments": arguments }));
        assert_eq!(answer["result"]["isError"], true, "{tool}: {answer}");
        answer["result"]["content"][0]["text"].as_str().unwrap().to_string()
    }

    /// Closes its input, as Claude does to end it; what it logged.
    pub fn stop(self) -> String {
        let Self { mut child, input, output, .. } = self;
        drop(input);
        let mut log = String::new();
        child.stderr.take().unwrap().read_to_string(&mut log).unwrap();
        assert!(child.wait().unwrap().success(), "{log}");
        let left: Vec<_> = output.lines().collect();
        assert!(left.is_empty(), "{left:?}");
        log
    }
}
