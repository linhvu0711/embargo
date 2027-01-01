//! The MCP that an AI app talks to: one tool for each command that asks.

use std::error::Error;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::{env, fs, io};

use anstream::adapter::strip_str;
use embargo_core::Request;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock};
use rmcp::service::RequestContext;
use rmcp::transport::{TokioChildProcess, stdio};
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use tokio::process::Command;

use crate::app;
use crate::arguments::{
    Break, EndBreak, ListChange, ListDelete, ListNew, ListShow, ScheduledChange, ScheduledDelete,
    ScheduledNew, ScheduledOff, ScheduledOn, ScheduledShow, Start, Stop,
};
use crate::print::Reader;

/// Answers on stdin and stdout until the AI app closes them.
#[tokio::main(flavor = "current_thread")]
pub async fn run() -> Result<(), Box<dyn Error>> {
    let program = Program::this()?;
    Tools { program }.serve(stdio()).await?.waiting().await?;
    Ok(())
}

struct Tools {
    program: Program,
}

#[tool_router]
impl Tools {
    #[tool(description = "Show the running blocks")]
    async fn status(&self) -> CallToolResult {
        answer(Request::Status).await
    }

    #[tool(description = "Start a block now")]
    async fn start(&self, Parameters(given): Parameters<Start>) -> CallToolResult {
        answer(given).await
    }

    #[tool(
        name = "break",
        description = "Open what a block holds for 5 to 30 minutes"
    )]
    async fn take_break(&self, Parameters(given): Parameters<Break>) -> CallToolResult {
        answer(given).await
    }

    #[tool(description = "End a break early")]
    async fn end_break(&self, Parameters(given): Parameters<EndBreak>) -> CallToolResult {
        answer(given).await
    }

    #[tool(description = "Stop a block")]
    async fn stop(&self, Parameters(given): Parameters<Stop>) -> CallToolResult {
        answer(given).await
    }

    #[tool(description = "Show one list, or all of them")]
    async fn list_show(&self, Parameters(given): Parameters<ListShow>) -> CallToolResult {
        answer(given).await
    }

    #[tool(description = "Make a list of apps and sites that blocks use")]
    async fn list_new(&self, Parameters(given): Parameters<ListNew>) -> CallToolResult {
        answer(given).await
    }

    #[tool(description = "Change a list's name, apps or sites")]
    async fn list_change(&self, Parameters(given): Parameters<ListChange>) -> CallToolResult {
        answer(given).await
    }

    #[tool(description = "Delete a list")]
    async fn list_delete(&self, Parameters(given): Parameters<ListDelete>) -> CallToolResult {
        answer(given).await
    }

    #[tool(description = "Show one scheduled block, or all of them")]
    async fn scheduled_show(&self, Parameters(given): Parameters<ScheduledShow>) -> CallToolResult {
        answer(given).await
    }

    #[tool(description = "Schedule a block that starts and ends by itself")]
    async fn scheduled_new(&self, Parameters(given): Parameters<ScheduledNew>) -> CallToolResult {
        answer(given).await
    }

    #[tool(description = "Change a scheduled block")]
    async fn scheduled_change(
        &self,
        Parameters(given): Parameters<ScheduledChange>,
    ) -> CallToolResult {
        answer(given).await
    }

    #[tool(description = "Switch a scheduled block on")]
    async fn scheduled_on(&self, Parameters(given): Parameters<ScheduledOn>) -> CallToolResult {
        answer(given).await
    }

    #[tool(description = "Switch a scheduled block off")]
    async fn scheduled_off(&self, Parameters(given): Parameters<ScheduledOff>) -> CallToolResult {
        answer(given).await
    }

    #[tool(description = "Delete a scheduled block")]
    async fn scheduled_delete(
        &self,
        Parameters(given): Parameters<ScheduledDelete>,
    ) -> CallToolResult {
        answer(given).await
    }
}

#[tool_handler(
    name = "embargo",
    instructions = "Embargo blocks apps and sites on this Mac. A block uses a list, so make the list first."
)]
impl ServerHandler for Tools {
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        if self.program.was_replaced() {
            return Ok(self.program.pass_on(request).await.into());
        }
        let call = ToolCallContext::new(self, request, context);
        Self::tool_router().call(call).await
    }
}

/// The file this process started from. An update puts a new one in its place,
/// while an AI app keeps the old process for as long as it is open.
struct Program {
    path: PathBuf,
    /// Its place on the disk, which a new file doesn't share.
    inode: u64,
}

impl Program {
    fn this() -> io::Result<Self> {
        let path = env::current_exe()?.canonicalize()?;
        let inode = fs::metadata(&path)?.ino();
        Ok(Self { path, inode })
    }

    /// No file at all is an update halfway, so this process still answers.
    fn was_replaced(&self) -> bool {
        fs::metadata(&self.path).is_ok_and(|file| file.ino() != self.inode)
    }

    async fn pass_on(&self, request: CallToolRequestParams) -> CallToolResult {
        self.ask_new(request).await.unwrap_or_else(|problem| {
            failed(format!(
                "Embargo was updated, and its new version gave no answer: {problem}"
            ))
        })
    }

    async fn ask_new(
        &self,
        request: CallToolRequestParams,
    ) -> Result<CallToolResult, Box<dyn Error + Send + Sync>> {
        let mut command = Command::new(&self.path);
        command.arg("mcp");
        let new = ().serve(TokioChildProcess::new(command)?).await?;
        let answer = new.call_tool(request).await?;
        new.cancel().await?;
        Ok(answer)
    }
}

async fn answer(request: impl Into<Request>) -> CallToolResult {
    let request = request.into();
    let asked = tokio::task::spawn_blocking(move || app::answer(&request, Reader::AiApp));
    match asked.await.expect("asking never panics") {
        Ok(words) => CallToolResult::success(vec![ContentBlock::text(plain(&words))]),
        Err(problem) => failed(plain(&problem)),
    }
}

/// An AI app shows colour codes as text.
fn plain(words: &str) -> String {
    strip_str(words).to_string()
}

fn failed(problem: String) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(problem)])
}
