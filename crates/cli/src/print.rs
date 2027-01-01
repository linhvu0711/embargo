//! The words each answer is printed in.

use embargo_core::{List, Reply};

pub fn text(reply: &Reply) -> String {
    match reply {
        Reply::Lists(lists) if lists.is_empty() => {
            "No lists yet. Make one with: embargo list new <NAME> --app <APP> --site <SITE>".into()
        }
        Reply::Lists(lists) => lists.iter().map(list).collect::<Vec<_>>().join("\n"),
        Reply::List(one) => list(one),
        Reply::Deleted(name) => format!("Deleted {name}."),
    }
}

fn list(list: &List) -> String {
    let apps = list.apps.iter().map(|app| app.name.as_str());
    let sites = list.sites.iter().map(|site| site.as_str());
    let items: Vec<&str> = apps.chain(sites).collect();
    format!("{}: {}", list.name, items.join(", "))
}
