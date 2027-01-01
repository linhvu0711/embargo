//! What each command takes. The MCP's tools take the same.

use clap::Args;
use embargo_core::Request;
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;

#[derive(Args, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Start {
    list: String,
    /// 5 minutes to 24 hours, such as 25m, 2h or 1h30m
    length: String,
    /// easy, hard or locked
    level: String,
}

impl From<Start> for Request {
    fn from(
        Start {
            list,
            length,
            level,
        }: Start,
    ) -> Self {
        Self::Start {
            list,
            length,
            level,
        }
    }
}

#[derive(Args, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Break {
    minutes: u32,
    /// Its name or number. Needed when more than one block runs
    block: Option<String>,
}

impl From<Break> for Request {
    fn from(Break { minutes, block }: Break) -> Self {
        Self::Break { minutes, block }
    }
}

#[derive(Args, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EndBreak {
    /// Its name or number. Needed when more than one block runs
    block: Option<String>,
}

impl From<EndBreak> for Request {
    fn from(EndBreak { block }: EndBreak) -> Self {
        Self::EndBreak { block }
    }
}

#[derive(Args, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Stop {
    /// Its name or number. Needed when more than one block runs
    block: Option<String>,
}

impl From<Stop> for Request {
    fn from(Stop { block }: Stop) -> Self {
        Self::Stop { block }
    }
}

#[derive(Args, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListShow {
    name: Option<String>,
}

impl From<ListShow> for Request {
    fn from(ListShow { name }: ListShow) -> Self {
        match name {
            None => Self::Lists,
            Some(list) => Self::ShowList { list },
        }
    }
}

#[derive(Args, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListNew {
    name: String,
    /// An app's name or bundle ID. Repeat it for more
    #[arg(long = "app", value_name = "APP")]
    #[serde(default)]
    apps: Vec<String>,
    /// A site, such as youtube.com. Repeat it for more
    #[arg(long = "site", value_name = "SITE")]
    #[serde(default)]
    sites: Vec<String>,
}

impl From<ListNew> for Request {
    fn from(ListNew { name, apps, sites }: ListNew) -> Self {
        Self::NewList { name, apps, sites }
    }
}

#[derive(Args, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListChange {
    list: String,
    #[arg(long)]
    name: Option<String>,
    #[arg(long = "add-app", value_name = "APP")]
    #[serde(default)]
    add_apps: Vec<String>,
    #[arg(long = "add-site", value_name = "SITE")]
    #[serde(default)]
    add_sites: Vec<String>,
    #[arg(long = "remove-app", value_name = "APP")]
    #[serde(default)]
    remove_apps: Vec<String>,
    #[arg(long = "remove-site", value_name = "SITE")]
    #[serde(default)]
    remove_sites: Vec<String>,
}

impl From<ListChange> for Request {
    fn from(
        ListChange {
            list,
            name,
            add_apps,
            add_sites,
            remove_apps,
            remove_sites,
        }: ListChange,
    ) -> Self {
        Self::ChangeList {
            list,
            name,
            add_apps,
            add_sites,
            remove_apps,
            remove_sites,
        }
    }
}

#[derive(Args, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListDelete {
    list: String,
}

impl From<ListDelete> for Request {
    fn from(ListDelete { list }: ListDelete) -> Self {
        Self::DeleteList { list }
    }
}

#[derive(Args, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScheduledShow {
    name: Option<String>,
}

impl From<ScheduledShow> for Request {
    fn from(ScheduledShow { name }: ScheduledShow) -> Self {
        match name {
            None => Self::ScheduledBlocks,
            Some(block) => Self::ShowScheduled { block },
        }
    }
}

#[derive(Args, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScheduledNew {
    name: String,
    #[arg(long)]
    list: String,
    /// weekdays, weekends, every-day, or days such as mon,wed,fri
    #[arg(long)]
    days: Option<String>,
    /// A time such as 09:30
    #[arg(long, value_name = "TIME")]
    start: String,
    /// On the next day when it is earlier than the start
    #[arg(long, value_name = "TIME")]
    end: String,
    /// easy, hard or locked
    #[arg(long)]
    level: String,
}

impl From<ScheduledNew> for Request {
    fn from(
        ScheduledNew {
            name,
            list,
            days,
            start,
            end,
            level,
        }: ScheduledNew,
    ) -> Self {
        Self::NewScheduled {
            name,
            list,
            days,
            start,
            end,
            level,
        }
    }
}

#[derive(Args, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScheduledChange {
    block: String,
    #[arg(long)]
    name: Option<String>,
    #[arg(long)]
    list: Option<String>,
    #[arg(long)]
    days: Option<String>,
    #[arg(long, value_name = "TIME")]
    start: Option<String>,
    #[arg(long, value_name = "TIME")]
    end: Option<String>,
    #[arg(long)]
    level: Option<String>,
}

impl From<ScheduledChange> for Request {
    fn from(
        ScheduledChange {
            block,
            name,
            list,
            days,
            start,
            end,
            level,
        }: ScheduledChange,
    ) -> Self {
        Self::ChangeScheduled {
            block,
            name,
            list,
            days,
            start,
            end,
            level,
        }
    }
}

#[derive(Args, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScheduledOn {
    block: String,
}

impl From<ScheduledOn> for Request {
    fn from(ScheduledOn { block }: ScheduledOn) -> Self {
        Self::SwitchScheduled { block, on: true }
    }
}

#[derive(Args, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScheduledOff {
    block: String,
}

impl From<ScheduledOff> for Request {
    fn from(ScheduledOff { block }: ScheduledOff) -> Self {
        Self::SwitchScheduled { block, on: false }
    }
}

#[derive(Args, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScheduledDelete {
    block: String,
}

impl From<ScheduledDelete> for Request {
    fn from(ScheduledDelete { block }: ScheduledDelete) -> Self {
        Self::DeleteScheduled { block }
    }
}
