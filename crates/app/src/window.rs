//! Embargo's window: the side bar and the open page.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use embargo_core::{Reply, Request, Update};
use rune::{
    Align, AppSpec, Current, Cx, El, Icon, ScrollSpec, Tx, WakeKey, col, el, icon, row, text,
};

use crate::appearance::{Appearance, Saved};
use crate::blocks::StartForm;
use crate::command::{self, Change, Command};
use crate::dialogs::{Dialog, dialog};
use crate::guide::{self, AiApp};
use crate::lists::ListForm;
use crate::look::{self, Look};
use crate::model::{Act, Asked, BlockId, Data, Level, ListId, ScheduledId};
use crate::parts::{self, Kind};
use crate::schedule::BlockForm;
use crate::view::Rules;
use crate::{blocks, icons, lists, schedule, settings};

/// Wix Madefor Display. Its licence goes into the app beside it.
static FONTS: &[&[u8]] = &[include_bytes!("../assets/WixMadeforDisplay.ttf")];

/// The top of the window moves it.
const DRAG_HEIGHT: f32 = 52.0;
const SIDE_WIDTH: f32 = 208.0;
/// Beside what a page shows.
const MARGIN: f32 = 24.0;
/// The next second.
const SECOND: WakeKey = WakeKey::new(1);
/// The check on a Copy button goes away.
const COPIED: WakeKey = WakeKey::new(2);
const COPIED_FOR: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Page {
    #[default]
    Blocks,
    Lists,
    Settings,
}

impl Page {
    const ALL: [Self; 3] = [Self::Blocks, Self::Lists, Self::Settings];

    fn name(self) -> &'static str {
        match self {
            Self::Blocks => "Blocks",
            Self::Lists => "Lists",
            Self::Settings => "Settings",
        }
    }

    fn icon(self) -> &'static Icon {
        match self {
            Self::Blocks => &icons::BLOCKS,
            Self::Lists => &icons::LISTS,
            Self::Settings => &icons::SETTINGS,
        }
    }
}

/// A form above the page.
pub enum Sheet {
    Start(StartForm),
    Block(Box<BlockForm>),
    List(ListForm),
    Guide,
}

impl Sheet {
    /// A start form and the guide have nothing to lose.
    fn changed(&self) -> bool {
        match self {
            Self::Start(_) | Self::Guide => false,
            Self::Block(form) => form.changed(),
            Self::List(form) => form.changed(),
        }
    }
}

/// What the start card on the Blocks page would start.
pub struct Quick {
    /// None for the first list.
    list: Option<ListId>,
    pub minutes: u16,
    pub level: Level,
}

impl Default for Quick {
    fn default() -> Self {
        Self {
            list: None,
            minutes: 60,
            level: Level::Easy,
        }
    }
}

/// What Settings says about newer versions of Embargo.
#[derive(Clone)]
pub struct Updates {
    /// The version that runs.
    pub version: &'static str,
    /// Newer ones install by themselves.
    pub automatic: bool,
    pub state: Update,
}

impl Default for Updates {
    fn default() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION"),
            automatic: true,
            state: Update::Unknown,
        }
    }
}

/// What a person asks for in the rows about updates.
pub enum Ask {
    Check,
    Automatic(bool),
}

#[derive(Default)]
pub struct Window {
    pub page: Page,
    pub data: Data,
    pub quick: Quick,
    /// The last one is open. A new list goes back to the form that asked for
    /// it.
    pub sheets: Vec<Sheet>,
    /// Above the sheet.
    pub dialog: Option<Dialog>,
    /// The menu of the button that picks a list is open.
    pub list_menu: bool,
    pub updates: Updates,
    /// The answer comes in `updates`.
    pub on_updates: Option<Box<dyn Fn(Ask)>>,
    pub(crate) appearance: Appearance,
    /// The list card under the pointer.
    pub(crate) pointed_list: Option<ListId>,
    /// Why the last thing a person asked for was not done.
    refused: Option<String>,
    saved: Option<Saved>,
    /// None for a window that only draws.
    rules: Option<Box<dyn Rules>>,
    pub command: Command,
    /// Starts the change, which ends with `command_changed`. None where there
    /// is no macOS.
    pub change_command: Option<fn(Change)>,
    /// macOS may be asking for a password.
    pub(crate) command_changes: bool,
    /// The one the guide is about.
    pub ai_app: AiApp,
    /// When the person last pressed a Copy button.
    pub copied: Option<Instant>,
}

impl Window {
    /// Draws this data, and changes none of it.
    pub fn new(data: Data) -> Self {
        Self {
            data,
            ..Self::default()
        }
    }

    /// The window of the app. With `saved`, the appearance stays the same
    /// between two runs.
    pub fn open(rules: impl Rules + 'static, saved: Saved) -> Self {
        let mut window = Self {
            appearance: saved.read(),
            saved: Some(saved),
            rules: Some(Box::new(rules)),
            ..Self::default()
        };
        window.data.looking = true;
        window.refresh();
        window
    }

    /// Shows what Embargo knows now. Says if anything can look different.
    fn refresh(&mut self) -> bool {
        let Some(rules) = &self.rules else {
            return false;
        };
        let before = self.data.now;
        self.data.show(rules.view());
        self.data.now != before
    }

    /// None when Embargo refused, and then the window says why.
    fn ask(&mut self, request: Request) -> Option<Reply> {
        let answer = self.rules.as_ref()?.ask(request);
        self.refresh();
        match answer {
            Ok(reply) => {
                self.refused = None;
                Some(reply)
            }
            Err(refusal) => {
                self.refused = Some(refusal.to_string());
                None
            }
        }
    }

    /// The person changed something, so an old refusal says nothing any more.
    pub(crate) fn edited(&mut self) {
        self.refused = None;
    }

    pub(crate) fn act(&mut self, block: BlockId, act: Act) {
        match act {
            Act::AskPass => self.dialog = Some(Dialog::Pass(block)),
            Act::Pick(minutes) => {
                let mut running = self.data.running.iter_mut();
                if let Some(run) = running.find(|run| run.id == block) {
                    run.pick = minutes;
                }
            }
            Act::Ask(Asked::Break) | Act::TakeBreak => {
                let running = self.data.running.iter().find(|run| run.id == block);
                if let Some(minutes) = running.map(|run| run.pick.into()) {
                    let block = Some(block.0.to_string());
                    self.ask(Request::Break { minutes, block });
                }
            }
            Act::EndBreak => {
                let block = Some(block.0.to_string());
                self.ask(Request::EndBreak { block });
            }
            Act::Ask(Asked::Stop) | Act::Stop => {
                let block = Some(block.0.to_string());
                self.ask(Request::Stop { block });
            }
            // No card shows a wait until #6.
            Act::Keep => (),
        }
    }

    /// Ends nothing until #6.
    pub(crate) fn use_pass(&mut self) {
        self.dialog = None;
    }

    pub(crate) fn switch(&mut self, scheduled: ScheduledId) {
        if let Some(block) = self.data.scheduled(scheduled) {
            let (block, on) = (block.name.clone(), !block.on);
            self.ask(Request::SwitchScheduled { block, on });
        }
    }

    /// The list that the open form or the start card has.
    pub(crate) fn chosen_list(&self) -> Option<ListId> {
        match self.sheets.last() {
            Some(Sheet::Start(form)) => form.list,
            Some(Sheet::Block(form)) => form.list,
            _ => self.quick_list(),
        }
    }

    pub(crate) fn quick_list(&self) -> Option<ListId> {
        let chosen = self.quick.list.and_then(|id| self.data.list(id));
        chosen.or(self.data.lists.first()).map(|list| list.id)
    }

    pub(crate) fn pick_list(&mut self, list: ListId) {
        self.list_menu = false;
        self.edited();
        let chosen = match self.sheets.last_mut() {
            Some(Sheet::Start(form)) => &mut form.list,
            Some(Sheet::Block(form)) => &mut form.list,
            _ => &mut self.quick.list,
        };
        *chosen = Some(list);
    }

    pub fn open_start(&mut self) {
        let form = StartForm::new(self.quick_list());
        self.sheets.push(Sheet::Start(form));
    }

    /// From the start card, for a length it does not have.
    pub fn open_own_length(&mut self) {
        let mut form = StartForm::new(self.quick_list());
        form.minutes = None;
        form.level = self.quick.level;
        self.sheets.push(Sheet::Start(form));
    }

    /// With `ScheduledId::NEW`, a form for a new one.
    pub fn open_block(&mut self, id: ScheduledId) {
        let form = BlockForm::new(&self.data, id);
        self.sheets.push(Sheet::Block(Box::new(form)));
    }

    /// With `ListId::NEW`, a form for a new one.
    pub fn open_list(&mut self, id: ListId) {
        if self.sheets.is_empty() {
            self.page = Page::Lists;
        }
        let form = ListForm::new(&self.data, id);
        self.sheets.push(Sheet::List(form));
    }

    /// Closes one thing for each Esc and each click beside it. The person
    /// says so before changes are lost.
    pub(crate) fn dismiss(&mut self) {
        if self.list_menu {
            self.list_menu = false;
        } else if let Some(Sheet::List(form)) = self.sheets.last_mut()
            && form.found.is_some()
        {
            form.found = None;
        } else if self.dialog.is_some() {
            self.dialog = None;
        } else if let Some(sheet) = self.sheets.last()
            && sheet.changed()
        {
            self.dialog = Some(Dialog::Discard);
        } else {
            self.close_sheet();
        }
    }

    pub(crate) fn close_sheet(&mut self) {
        self.dialog = None;
        self.edited();
        self.sheets.pop();
    }

    pub(crate) fn start(&mut self, list: ListId, minutes: u16, level: Level) {
        let Some(list) = self.data.list(list) else {
            return;
        };
        let request = Request::Start {
            list: list.name.clone(),
            length: format!("{minutes}m"),
            level: level.name().into(),
        };
        if self.ask(request).is_some() {
            self.sheets.clear();
            self.page = Page::Blocks;
        }
    }

    pub(crate) fn save_block(&mut self) {
        if let Some(Sheet::Block(form)) = self.sheets.last()
            && let Ok(request) = form.request(&self.data)
            && self.ask(request).is_some()
        {
            self.close_sheet();
        }
    }

    /// What the open form is about.
    pub fn ask_to_delete(&mut self) {
        self.dialog = match self.sheets.last() {
            Some(Sheet::Block(form)) => Some(Dialog::DeleteBlock(form.id)),
            Some(Sheet::List(form)) if self.data.users(form.id).next().is_some() => {
                Some(Dialog::ListInUse(form.id))
            }
            Some(Sheet::List(form)) => Some(Dialog::DeleteList(form.id)),
            _ => None,
        };
    }

    pub(crate) fn delete_block(&mut self, id: ScheduledId) {
        self.dialog = None;
        if let Some(block) = self.data.scheduled(id) {
            let block = block.name.clone();
            if self.ask(Request::DeleteScheduled { block }).is_some() {
                self.close_sheet();
            }
        }
    }

    pub(crate) fn delete_list(&mut self, id: ListId) {
        self.dialog = None;
        if let Some(list) = self.data.list(id) {
            let list = list.name.clone();
            if self.ask(Request::DeleteList { list }).is_some() {
                self.close_sheet();
            }
        }
    }

    /// Opens the form for `only`, when there is one.
    pub(crate) fn show_scheduled(&mut self, only: Option<ScheduledId>) {
        self.close_sheet();
        self.page = Page::Blocks;
        if let Some(id) = only {
            self.open_block(id);
        }
    }

    pub(crate) fn save_list(&mut self) {
        if let Some(Sheet::List(form)) = self.sheets.last()
            && let Ok(request) = form.request(&self.data)
            && let Some(Reply::List(list)) = self.ask(request)
        {
            self.close_sheet();
            if !self.sheets.is_empty() {
                self.pick_list(ListId(list.id.0));
            }
        }
    }

    fn open_page(&mut self, page: Page) {
        self.edited();
        self.page = page;
        if page == Page::Settings {
            self.look_for_command();
        }
    }

    /// A person can add and remove it in Terminal too.
    fn look_for_command(&mut self) {
        if command::is_installed() {
            self.command = Command::Installed;
        } else if matches!(self.command, Command::Installed) {
            self.command = Command::Missing;
        }
    }

    pub(crate) fn ask_command_change(&mut self, change: Change) {
        if change == Change::Install && !command::is_in_applications() {
            self.command = Command::NotInApplications;
        } else if let Some(start) = self.change_command {
            self.command_changes = true;
            start(change);
        }
    }

    /// With the line that installs the command, when macOS refused.
    pub fn command_changed(&mut self, failed: Option<String>) {
        self.command_changes = false;
        self.command = failed.map_or(Command::Missing, Command::Failed);
        self.look_for_command();
    }

    pub fn open_guide(&mut self) {
        self.copied = None;
        self.sheets.push(Sheet::Guide);
    }

    pub(crate) fn pick_ai_app(&mut self, app: AiApp) {
        self.copied = None;
        self.ai_app = app;
    }

    /// The name of a list, for what a person could ask an AI app.
    pub(crate) fn example_list(&self) -> &str {
        let first = self.data.lists.first();
        first.map_or("Distractions", |list| &list.name)
    }

    pub(crate) fn copy(&mut self, words: &str, tx: &mut Tx) {
        tx.copy(words);
        self.copied = Some(Instant::now());
        tx.wake_after_key(COPIED, COPIED_FOR);
    }

    pub(crate) fn ask_updates(&self, ask: Ask) {
        if let Some(on_updates) = &self.on_updates {
            on_updates(ask);
        }
    }

    pub(crate) fn set_appearance(&mut self, choice: Appearance, tx: &mut Tx) {
        self.appearance = choice;
        tx.set_color_scheme(choice.scheme());
        if let Some(saved) = &self.saved
            && let Err(error) = saved.write(choice)
        {
            eprintln!("The appearance was not saved: {error}");
        }
    }
}

pub fn spec() -> AppSpec<Window> {
    AppSpec {
        min_size: Some((840.0, 560.0)),
        poll: Some(poll),
        fonts: FONTS,
        families: ("Wix Madefor Display", "ui-monospace"),
        ..AppSpec::without_init("Embargo", (920.0, 760.0), view)
    }
}

/// Draws each second, and only while someone can see it.
fn poll(window: &mut Window, _: f64, tx: &mut Tx) -> bool {
    if !tx.window_visible() {
        return false;
    }
    tx.wake_after_key(SECOND, rest_of_second());
    let mut changed = window.refresh();
    if window.copied.is_some_and(|at| at.elapsed() >= COPIED_FOR) {
        window.copied = None;
        changed = true;
    }
    // The person may have run the line that fixes it.
    if window.page == Page::Settings
        && matches!(window.command, Command::Failed(_))
        && command::is_installed()
    {
        window.command = Command::Installed;
        changed = true;
    }
    if let Some(Dialog::Pass(id)) = window.dialog
        && window.data.running.iter().all(|block| block.id != id)
    {
        window.dialog = None;
    }
    changed
}

/// How long the second that runs now still takes.
fn rest_of_second() -> Duration {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let part = now.unwrap_or_default().subsec_nanos();
    Duration::from_secs(1) - Duration::from_nanos(part.into())
}

pub fn view(window: &Window, cx: &mut Cx<Window>) -> El {
    let mut look = Look::new(window.appearance.is_dark(cx.system_dark()));
    if cx.system_reduced_transparency() {
        // With "Reduce transparency" on, Rune leaves out the blur behind a menu.
        look.glass = look.glass.alpha(1.0);
    }
    let look = &look;
    cx.foreground(look.text);
    cx.web_focus();
    cx.focus_ring(3.0, 2.0, look.focus.alpha(0.6));
    parts::tips(look, cx);
    let width = cx.window_width() - SIDE_WIDTH - 2.0 * MARGIN;
    row()
        .w_full()
        .h_full()
        .fill(look.page)
        .child(
            el().key("drag")
                .absolute(0.0, 0.0)
                .w_full()
                .h(DRAG_HEIGHT)
                .window_drag(),
        )
        .child(side(window, look))
        .child(match window.page {
            Page::Blocks => blocks::page(window, look, width),
            Page::Lists => lists::page(window, look),
            Page::Settings => settings::page(window, look),
        })
        .children(window.sheets.last().map(|open| {
            let sheet = match open {
                Sheet::Start(form) => blocks::sheet(window, form, look),
                Sheet::Block(form) => schedule::sheet(window, form, look),
                Sheet::List(form) => lists::sheet(window, form, look),
                Sheet::Guide => guide::sheet(window, look),
            };
            above(look, sheet).key(format!("sheet-{}", window.sheets.len()))
        }))
        .children(lists::found(window, look).into_iter().flatten())
        .children(dialog(window, look).map(|dialog| above(look, dialog).key("dialog")))
        .children(window.list_menu.then(|| lists::menu(window, look, cx)))
}

/// Puts a sheet or a dialog in the middle and dims what is behind it.
fn above(look: &Look, sheet: El) -> El {
    el().absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .padding(14.0)
        .center()
        .fill(look.scrim)
        .child(parts::growing(sheet, 0.95).modal(true, Window::dismiss))
}

const SHEET_WIDTH: f32 = 540.0;
const SHEET_MARGIN: f32 = 22.0;
/// What a form can be wide.
pub(crate) const FORM_WIDTH: f32 = SHEET_WIDTH - 2.0 * SHEET_MARGIN;

/// The end of a form, from left to right, with Cancel before `save`.
#[derive(Default)]
pub(crate) struct Foot {
    pub delete: Option<El>,
    pub line: Option<Line>,
    /// Return presses it.
    pub save: Option<El>,
}

/// A few words at the end of a form.
#[derive(Debug)]
pub(crate) struct Line {
    pub words: String,
    /// Something went wrong, so it is red.
    pub red: bool,
}

impl Line {
    /// Of a form that is not ready yet.
    pub fn missing(words: impl Into<String>) -> Self {
        Self {
            words: words.into(),
            red: false,
        }
    }

    pub fn wrong(words: impl Into<String>) -> Self {
        Self {
            words: words.into(),
            red: true,
        }
    }

    fn draw(&self, look: &Look) -> El {
        let (weight, color) = if self.red {
            (500.0, look.red)
        } else {
            (400.0, look.text2)
        };
        text(self.words.as_str())
            .font(look::font(12.0, weight, 16.0))
            .color(color)
            .wrap()
    }
}

/// Why Embargo refused, when it did.
fn refusal(window: &Window) -> Option<Line> {
    window.refused.clone().map(Line::wrong)
}

pub(crate) fn sheet(window: &Window, look: &Look, name: &str, form: El, foot: Foot) -> El {
    let line = refusal(window).or(foot.line).map(|line| {
        let role = if line.red { "alert" } else { "status" };
        line.draw(look)
            .role(role)
            .align(Align::End)
            .min_w(0.0)
            .shrink()
    });
    let cancel = parts::button(look, Kind::Plain, None, "Cancel").key("cancel");
    let foot = row()
        .gap(8.0)
        .items_center()
        .children(foot.delete)
        .child(row().grow(1.0).min_w(0.0).justify_end().children(line))
        .child(cancel.on_press(Window::close_sheet))
        .children(foot.save.map(El::default_button));
    frame(look, name, SHEET_WIDTH, form, foot)
}

/// A sheet with any foot.
pub(crate) fn frame(look: &Look, name: &str, width: f32, form: El, foot: El) -> El {
    look.float(col())
        .key("sheet")
        .role("dialog")
        .label(name)
        .autofocus()
        .w(width)
        .max_h_full()
        .radius(24.0)
        .fill(look.page)
        .child(
            text(name)
                .role("heading")
                .font(look::title(19.0, 700.0, 24.0))
                .pt(20.0)
                .px(SHEET_MARGIN),
        )
        .child(
            form.key("form")
                .pt(14.0)
                .px(SHEET_MARGIN)
                .pb(16.0)
                .gap(12.0)
                .min_h(0.0)
                .shrink()
                .scroll(ScrollSpec::default()),
        )
        .child(foot.pt(4.0).px(SHEET_MARGIN).pb(20.0))
}

/// The title of a page, the button beside it, and what scrolls below.
pub(crate) fn page(window: &Window, look: &Look, name: &str, action: Option<El>, body: El) -> El {
    // An open sheet says it itself.
    let line = refusal(window).filter(|_| window.sheets.is_empty());
    let line = line.map(|line| line.draw(look).role("alert").px(MARGIN).pb(10.0));
    let head = row()
        .h(66.0)
        .pt(18.0)
        .pb(14.0)
        .px(MARGIN)
        .gap(8.0)
        .items_center()
        .child(
            text(name)
                .role("heading")
                .font(look::title(24.0, 700.0, 30.0))
                .grow(1.0),
        )
        .children(action);
    let body = col()
        .key(format!("{name}-page"))
        .grow(1.0)
        .min_h(0.0)
        .px(MARGIN)
        .pb(26.0)
        .scroll(ScrollSpec::default())
        .child(body);
    col()
        .grow(1.0)
        .min_w(0.0)
        .child(head)
        .children(line)
        .child(body)
}

/// macOS draws the three window buttons in the space at the top.
fn side(window: &Window, look: &Look) -> El {
    col()
        .w(SIDE_WIDTH)
        .pt(51.0)
        .pl(12.0)
        // One more for the line.
        .pr(13.0)
        .gap(3.0)
        .fill(look.side)
        .border_sides([0.0, 1.0, 0.0, 0.0], look.edge)
        .children(Page::ALL.map(|page| {
            let dot = window.data.running.first().filter(|_| page == Page::Blocks);
            nav(look, page, page == window.page)
                .children(dot.map(|block| el().size(8.0, 8.0).radius(4.0).fill(block.tone().mark)))
        }))
}

fn nav(look: &Look, page: Page, open: bool) -> El {
    let color = if open { look.text } else { look.text2 };
    let line = row()
        .key(page.name())
        .role("button")
        .hover_group()
        .h(40.0)
        .px(8.0)
        .gap(10.0)
        .items_center()
        .radius(12.0)
        .on_press(move |window: &mut Window| window.open_page(page))
        .child(icon(page.icon(), 19.0).color(color).group_color(look.text))
        .child(
            text(page.name())
                .font(look::font(14.0, if open { 600.0 } else { 500.0 }, 20.0))
                .color(color)
                .group_color(look.text)
                .grow(1.0),
        );
    if !open {
        return line.hover_fill(look.hover);
    }
    line.current(Current::Page)
        .fill(look.nav)
        .box_shadow(look::edge(0.5, look.edge))
        .box_shadow(look::cast(1.0, 3.0, look::shade(0.08)))
}

#[cfg(test)]
mod tests {
    use rune::{Env, Key};

    use super::*;
    use crate::model::List;

    #[test]
    fn asks_before_it_drops_what_a_person_typed() {
        // Given
        let social = List {
            id: ListId(1),
            name: "Social".into(),
            items: vec![],
        };
        let data = Data {
            lists: vec![social],
            ..Data::default()
        };
        let window = || Window::new(data);
        let env = Env::new(false, 1.0);
        let mut app = spec()
            .with_init(window)
            .headless_runtime((920.0, 760.0), env);
        app.frame(0.1);
        for press in ["new-block", "name"] {
            app.click(press);
            app.frame(0.1);
        }
        app.key(Key::Command('a').into());
        app.key(Key::Text("Deep work".into()).into());
        app.click(lists::IN_SHEET);
        app.frame(0.1);
        assert!(app.find_by_role("listbox", "Lists").is_ok());

        // When
        for _ in 0..2 {
            app.pointer_down(20.0, 400.0);
            app.pointer_up(20.0, 400.0);
            app.frame(0.1);
        }

        // Then
        assert!(app.find_by_role("dialog", "Discard your changes?").is_ok());
        let Some(Sheet::Block(form)) = app.state.sheets.last() else {
            panic!("the form is closed");
        };
        assert_eq!(form.name.text, "Deep work");
    }
}
