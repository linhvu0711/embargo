//! Puts styled words in rows that line up on screen.

use std::fmt::Display;

use anstream::adapter::strip_str;
use anstyle::Style;
use unicode_width::UnicodeWidthStr;

const GAP: &str = "  ";

pub struct Row {
    pub cells: Vec<String>,
    /// Goes after the cells, or under the row when the window has no room.
    pub note: Option<String>,
}

pub fn paint(style: Style, text: impl Display) -> String {
    format!("{style}{text}{style:#}")
}

/// `columns` is the width of the window, if there is one. The first row
/// holds the headings.
pub fn table(rows: &[Row], columns: Option<usize>) -> String {
    let count = rows.iter().map(|row| row.cells.len()).max().unwrap_or(0);
    let widest = |n: usize| {
        let cells = rows.iter().filter_map(|row| row.cells.get(n));
        cells.map(|cell| width(cell)).max().unwrap_or(0)
    };
    let widths: Vec<usize> = (0..count).map(widest).collect();
    let lines = rows.iter().map(|row| {
        let cells = row.cells.iter().zip(&widths);
        let line: String = cells
            .map(|(cell, widest)| format!("{GAP}{cell}{}", " ".repeat(widest - width(cell))))
            .collect();
        match &row.note {
            None => line.trim_end().into(),
            Some(note) if fits(width(&line) + GAP.len() + width(note), columns) => {
                format!("{line}{GAP}{note}")
            }
            Some(note) => {
                let under = " ".repeat(GAP.len() + widths[0] + GAP.len());
                format!("{}\n{under}{note}", line.trim_end())
            }
        }
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// The items after their label. A line that is full goes on under the first
/// item.
pub fn items(label: &str, items: &[&str], columns: Option<usize>) -> String {
    let mut text = format!("{GAP}{label}{GAP}");
    let indent = width(&text);
    let mut used = indent;
    for (n, item) in items.iter().enumerate() {
        let comma = if n + 1 < items.len() { "," } else { "" };
        let item = format!("{item}{comma}");
        if n > 0 && fits(used + 1 + width(&item), columns) {
            text.push(' ');
            used += 1;
        } else if n > 0 {
            text.push('\n');
            text.push_str(&" ".repeat(indent));
            used = indent;
        }
        text.push_str(&item);
        used += width(&item);
    }
    text
}

fn fits(width: usize, columns: Option<usize>) -> bool {
    columns.is_none_or(|columns| width <= columns)
}

/// How many columns it takes on screen. Colour codes take none.
pub fn width(text: &str) -> usize {
    strip_str(text).to_string().width()
}
