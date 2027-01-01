//! What the block page and the block screen say about the one app or site that
//! a person wanted to open.

use embargo_core::{Access, Holding};

use crate::model::{BlockId, Data, Level, Running};

pub(crate) struct Solo<'a> {
    pub title: String,
    pub line: Option<String>,
    /// The running blocks that have it on their lists.
    pub blocks: Vec<&'a Running>,
    pub access: Access,
}

impl<'a> Solo<'a> {
    /// `name` is the app's or the site's.
    pub fn new(data: &'a Data, holding: &Holding, name: &str) -> Self {
        let ids: Vec<_> = holding.blocks.iter().map(|run| BlockId(run.id.0)).collect();
        let blocks = data.running.iter().filter(|run| ids.contains(&run.id));
        Self::of(blocks.collect(), holding.access, name)
    }

    /// As if each running block has it.
    pub fn of_all(data: &'a Data, name: &str) -> Self {
        let blocks: Vec<_> = data.running.iter().collect();
        let access = if blocks.is_empty() {
            Access::Over
        } else if blocks.iter().all(|block| block.on_break.is_some()) {
            Access::OnBreak
        } else {
            Access::Blocked
        };
        Self::of(blocks, access, name)
    }

    fn of(blocks: Vec<&'a Running>, access: Access, name: &str) -> Self {
        let ends = blocks.iter().map(|block| block.end).max();
        let end = ends.map(|end| end.clock()).unwrap_or_default();
        let back = blocks.iter().filter_map(|block| block.on_break);
        let back = back.map(|span| span.until).min();
        let (title, line) = match (access, &blocks[..], back) {
            (Access::Over, ..) => (
                "The block is over".into(),
                Some(format!("{name} is open again.")),
            ),
            (Access::OnBreak, _, back) => (
                format!("{name} is open"),
                back.map(|back| format!("Your break ends at {}.", back.clock())),
            ),
            (Access::Blocked, [_], _) => (format!("{name} is blocked until {end}"), None),
            (Access::Blocked, blocks, _) => {
                let (count, all) = match blocks.len() {
                    2 => ("Two".into(), "both"),
                    3 => ("Three".into(), "all"),
                    more => (more.to_string(), "all"),
                };
                (
                    format!("{name} is blocked until {end}"),
                    Some(format!(
                        "{count} blocks hold it. It opens when {all} are over."
                    )),
                )
            }
        };
        Self {
            title,
            line,
            blocks,
            access,
        }
    }

    /// More than one block has it, so each gets its own card.
    pub fn many(&self) -> bool {
        self.access == Access::Blocked && self.blocks.len() > 1
    }

    /// The level that holds it hardest gives the color. None on a break.
    pub fn level(&self) -> Option<Level> {
        let held = self.blocks.iter().filter(|block| block.on_break.is_none());
        let hardest = held.map(|block| block.level).max();
        match self.access {
            Access::Over => Some(Level::Easy),
            _ => hardest,
        }
    }
}
