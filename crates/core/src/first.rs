//! The first run: what the person did so far, so that closing it halfway loses
//! nothing.

use alloc::string::String;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use crate::{Choice, ListId};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FirstRun {
    pub step: FirstStep,
    /// Of the first list.
    pub name: String,
    /// The bundle IDs and sites that the person unticked.
    pub left_out: Vec<String>,
    /// The bundle IDs that the person added to the ready-made list.
    pub added_apps: Vec<String>,
    pub added_sites: Vec<String>,
    pub made: Option<Made>,
}

impl Default for FirstRun {
    fn default() -> Self {
        Self {
            step: FirstStep::List,
            name: "Distractions".into(),
            left_out: Vec::new(),
            added_apps: Vec::new(),
            added_sites: Vec::new(),
            made: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FirstStep {
    List,
    Browsers,
    Done,
}

/// The first list, and what the person sent for it last. Terminal can change
/// the list at the same time, and its changes are not in here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Made {
    pub list: ListId,
    pub choice: Choice,
}
