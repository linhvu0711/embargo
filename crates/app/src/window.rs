//! Embargo's window: the side bar and the open page.

use std::time::{Duration, Instant};

use embargo_core::{BlockId, FirstStep, Level, ListId, Reply, Request, ScheduledId, Update};
use rune::{
    Align, AppSpec, Current, Cx, El, Icon, Key, KeyEvent, ScrollSpec, TextEdit, Tx, WakeKey, col,
    el, icon, row, text,
};

use crate::acts::{Acts, Asks, Starts, Ticks};
use crate::blocks::StartForm;
use crate::command::{Change, Command};
use crate::dialogs::{Dialog, dialog};
use crate::guide::{self, AiApp};
use crate::lists::ListForm;
use crate::look::{self, Look};
use crate::macos::MacOs;
use crate::model::Data;
use crate::parts::{self, Kind};
use crate::permits::{self, Permits};
use crate::schedule::BlockForm;
use crate::search::{self, Search};
use crate::view::Rules;
use crate::{acts, appearance, blocks, first, icons, lists, schedule, settings};

/// Wix Madefor Display. Its licence goes into the app beside it.
static FONTS: &[&[u8]] = &[include_bytes!("../assets/WixMadeforDisplay.ttf")];

/// The top of the window moves it.
const DRAG_HEIGHT: f32 = 52.0;
const SIDE_WIDTH: f32 = 208.0;
/// Beside what a page shows.
const MARGIN: f32 = 24.0;
/// The check on a Copy button goes away. `acts` has the first key.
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

/// One of the sheets, and why Embargo refused what the person asked for there.
pub(crate) struct Open {
    pub(crate) sheet: Sheet,
    refused: Option<String>,
}

/// A form in a sheet.
pub(crate) trait Form: Sized {
    /// None when the sheet has another form.
    fn of(sheet: &mut Sheet) -> Option<&mut Self>;
}

/// The open form.
pub(crate) fn form<F: Form>(window: &mut Window) -> Option<&mut F> {
    F::of(window.sheet_mut()?)
}

/// Changes what the open form holds.
pub(crate) fn edit<F: Form>(window: &mut Window, change: impl FnOnce(&mut F)) {
    window.edited();
    if let Some(form) = form(window) {
        change(form);
    }
}

/// What a form in place would start.
pub struct Quick {
    /// None for the first list.
    pub(crate) list: Option<ListId>,
    pub minutes: u16,
    pub level: Level,
}

impl Quick {
    /// The first list, until the person picks one.
    pub(crate) fn list(&self, data: &Data) -> Option<ListId> {
        let chosen = self.list.and_then(|id| data.list(id));
        chosen.or(data.lists.first()).map(|list| list.id)
    }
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
    pub(crate) sheets: Vec<Open>,
    /// Why Embargo refused what the person asked for on the page.
    refused: Option<String>,
    /// Above the sheet.
    pub dialog: Option<Dialog>,
    /// The menu of the button that picks a list is open.
    pub list_menu: bool,
    pub updates: Updates,
    /// The list card under the pointer.
    pub(crate) pointed_list: Option<ListId>,
    /// None for a window that only draws.
    rules: Option<Box<dyn Rules>>,
    /// None for a window that only draws.
    mac: Option<Box<dyn MacOs>>,
    pub command: Command,
    /// What macOS does now. It may be asking for a password.
    pub(crate) command_change: Option<Change>,
    /// Of the first list, on the first run.
    pub first_name: TextEdit,
    pub first_search: Search,
    /// The window has the size of the first run.
    first_size: bool,
    pub permits: Permits,
    /// macOS may be asking the person about a browser.
    pub(crate) asks_person: bool,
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

    /// The window of the app.
    pub fn open(rules: impl Rules + 'static, mac: impl MacOs + 'static) -> Self {
        let mut window = Self {
            rules: Some(Box::new(rules)),
            mac: Some(Box::new(mac)),
            ..Self::default()
        };
        window.data.looking = true;
        window.refresh();
        window.fill_first_name();
        window
    }

    /// Smaller in the first run.
    pub fn size(&self) -> (f32, f32) {
        if self.data.first_run.is_some() {
            first::SMALL
        } else {
            first::LARGE
        }
    }

    /// The person changed something, so an old refusal says nothing any more.
    pub(crate) fn edited(&mut self) {
        *self.refused_mut() = None;
    }

    /// The open one.
    pub fn sheet(&self) -> Option<&Sheet> {
        self.sheets.last().map(|open| &open.sheet)
    }

    pub fn sheet_mut(&mut self) -> Option<&mut Sheet> {
        self.sheets.last_mut().map(|open| &mut open.sheet)
    }

    fn open_sheet(&mut self, sheet: Sheet) {
        self.sheets.push(Open {
            sheet,
            refused: None,
        });
    }

    pub(crate) fn refused_on_page(&self) -> Option<Line> {
        self.refused.as_ref().map(Line::wrong)
    }

    pub(crate) fn refused_on_sheet(&self) -> Option<Line> {
        self.sheets.last()?.refused.as_ref().map(Line::wrong)
    }

    /// What was refused on one page says nothing on another.
    pub(crate) fn turn_to(&mut self, page: Page) {
        if page != self.page {
            self.page = page;
            self.refused = None;
            self.data.forget_refusals();
        }
    }

    /// After the question about the emergency pass.
    pub(crate) fn end_locked(&mut self, block: BlockId) {
        self.dialog = None;
        self.use_pass(block);
    }

    pub(crate) fn switch(&mut self, scheduled: ScheduledId) {
        if let Some(block) = self.data.scheduled(scheduled) {
            let (block, on) = (block.name.clone(), !block.on);
            self.ask(Request::SwitchScheduled { block, on });
        }
    }

    /// The list that the open form or the start card has.
    pub(crate) fn chosen_list(&self) -> Option<ListId> {
        match self.sheet() {
            Some(Sheet::Start(form)) => form.list,
            Some(Sheet::Block(form)) => form.list,
            _ => self.quick.list(&self.data),
        }
    }

    pub(crate) fn list_select(&self, look: &Look, key: &str, chosen: Option<ListId>) -> El {
        let open: fn(&mut Self) = |window| window.list_menu = true;
        lists::select(&self.data, look, key, chosen, self.list_menu, open)
    }

    pub(crate) fn pick_list(&mut self, list: ListId) {
        self.list_menu = false;
        self.edited();
        let chosen = match self.sheets.last_mut().map(|open| &mut open.sheet) {
            Some(Sheet::Start(form)) => &mut form.list,
            Some(Sheet::Block(form)) => &mut form.list,
            _ => &mut self.quick.list,
        };
        *chosen = Some(list);
    }

    pub fn open_start(&mut self) {
        let form = StartForm::new(self.quick.list(&self.data));
        self.open_sheet(Sheet::Start(form));
    }

    /// From the start card, for a length it does not have.
    pub fn open_own_length(&mut self) {
        let mut form = StartForm::new(self.quick.list(&self.data));
        form.minutes = None;
        form.level = self.quick.level;
        self.open_sheet(Sheet::Start(form));
    }

    /// With no id, a form for a new one.
    pub fn open_block(&mut self, id: Option<ScheduledId>) {
        let form = BlockForm::new(&self.data, id);
        self.open_sheet(Sheet::Block(Box::new(form)));
    }

    /// With no id, a form for a new one.
    pub fn open_list(&mut self, id: Option<ListId>) {
        if self.sheets.is_empty() {
            self.turn_to(Page::Lists);
        }
        let form = ListForm::new(&self.data, id);
        self.open_sheet(Sheet::List(form));
    }

    /// Closes one thing for each Esc and each click beside it. The person
    /// says so before changes are lost.
    pub(crate) fn dismiss(&mut self) {
        if self.list_menu {
            self.list_menu = false;
        } else if search::shown_mut(self).found.take().is_some() {
            // That closed what the search found.
        } else if self.dialog.is_some() {
            self.dialog = None;
        } else if let Some(sheet) = self.sheet()
            && sheet.changed()
        {
            self.dialog = Some(Dialog::Discard);
        } else {
            self.close_sheet();
        }
    }

    pub(crate) fn close_sheet(&mut self) {
        self.dialog = None;
        self.sheets.pop();
    }

    pub(crate) fn start_block(&mut self, list: ListId, minutes: u16, level: Level) {
        if self.start(list, minutes, level) {
            self.sheets.clear();
            self.turn_to(Page::Blocks);
        }
    }

    pub(crate) fn save_block(&mut self) {
        if let Some(Sheet::Block(form)) = self.sheet()
            && let Ok(request) = form.request(&self.data)
            && self.ask(request).is_some()
        {
            self.close_sheet();
        }
    }

    /// What the open form is about.
    pub fn ask_to_delete(&mut self) {
        self.dialog = match self.sheet() {
            Some(Sheet::Block(form)) => form.id.map(Dialog::DeleteBlock),
            Some(Sheet::List(form)) => form.id.map(|id| match self.data.users(id).next() {
                Some(_) => Dialog::ListInUse(id),
                None => Dialog::DeleteList(id),
            }),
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
        self.turn_to(Page::Blocks);
        if only.is_some() {
            self.open_block(only);
        }
    }

    pub(crate) fn save_list(&mut self) {
        if let Some(Sheet::List(form)) = self.sheet()
            && let Ok(request) = form.request(&self.data)
            && let Some(Reply::List(list)) = self.ask(request)
        {
            self.close_sheet();
            if !self.sheets.is_empty() {
                self.pick_list(list.id);
            }
        }
    }

    fn open_page(&mut self, page: Page) {
        self.turn_to(page);
        if page == Page::Settings {
            self.look_for_command();
            self.ask_macos(permits::Ask::Look);
        }
    }

    /// A person can add and remove it in Terminal too. Says if Settings says
    /// something else now.
    fn look_for_command(&mut self) -> bool {
        let Some(mac) = &self.mac else { return false };
        let is_there = mac.has_command();
        let said = matches!(
            self.command,
            Command::Installed | Command::Failed(Change::Remove, _)
        );
        if is_there == said {
            return false;
        }
        self.command = if is_there {
            Command::Installed
        } else {
            Command::Missing
        };
        true
    }

    pub(crate) fn ask_command_change(&mut self, change: Change) {
        let Some(mac) = &self.mac else { return };
        if change == Change::Install && !mac.is_in_applications() {
            self.command = Command::NotInApplications;
        } else {
            self.command_change = Some(change);
            mac.change_command(change);
        }
    }

    /// With the line that does the same in Terminal, when macOS refused.
    pub fn command_changed(&mut self, failed: Option<String>) {
        let failed = self.command_change.take().zip(failed);
        self.command = failed.map_or(Command::Missing, |(change, line)| {
            Command::Failed(change, line)
        });
        self.look_for_command();
    }

    pub(crate) fn ask_macos(&self, ask: permits::Ask) {
        if let Some(mac) = &self.mac {
            mac.ask_permits(ask);
        }
    }

    fn shows_permits(&self) -> bool {
        match &self.data.first_run {
            Some(first) => first.step == FirstStep::Browsers,
            None => self.page == Page::Settings,
        }
    }

    /// The window got the keyboard, or lost it. The person may come from
    /// System Settings.
    pub fn focused(&mut self, focused: bool, _: &mut Tx) {
        if focused && self.shows_permits() {
            self.ask_macos(permits::Ask::Look);
        }
    }

    pub(crate) fn ask_to_allow(&mut self, browser: &str) {
        self.asks_person = self.mac.is_some();
        self.ask_macos(permits::Ask::Allow(browser.into()));
    }

    /// The person answered macOS, or macOS could not ask.
    pub fn browser_answered(&mut self) {
        self.asks_person = false;
    }

    pub fn open_guide(&mut self) {
        self.copied = None;
        self.open_sheet(Sheet::Guide);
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
        if let Some(mac) = &self.mac {
            mac.ask_updates(ask);
        }
    }

    /// From the menu. An open form stays, so that no change is lost.
    pub fn go_to(&mut self, page: Page) {
        if self.sheets.is_empty() {
            self.open_page(page);
        }
    }

    /// Says why not on the open sheet, else on the page.
    pub fn may_quit(&mut self) -> bool {
        self.refresh();
        let Some(end) = self.data.quit_after else {
            return true;
        };
        let words = format!("You can quit Embargo after {}.", end.clock());
        *self.refused_mut() = Some(words);
        false
    }
}

impl Asks for Window {
    /// Of the open sheet, else of the page.
    fn refused_mut(&mut self) -> &mut Option<String> {
        match self.sheets.last_mut() {
            Some(open) => &mut open.refused,
            None => &mut self.refused,
        }
    }
}

impl Starts for Window {
    fn quick_mut(&mut self) -> &mut Quick {
        &mut self.quick
    }

    fn start_quick(&mut self) {
        let Quick { minutes, level, .. } = self.quick;
        if let Some(list) = self.quick.list(&self.data) {
            self.start_block(list, minutes, level);
        }
    }
}

impl Acts for Window {
    fn data(&self) -> &Data {
        &self.data
    }

    fn data_mut(&mut self) -> &mut Data {
        &mut self.data
    }

    fn rules(&self) -> Option<&dyn Rules> {
        self.rules.as_deref()
    }

    fn ask_pass(&mut self, block: BlockId) {
        self.dialog = Some(Dialog::Pass(block));
    }

    fn ticks(&self) -> Ticks {
        if self.data.first_run.is_none() && self.page == Page::Blocks {
            Ticks::of_blocks(&self.data)
        } else {
            Ticks::Never
        }
    }
}

pub fn spec() -> AppSpec<Window> {
    AppSpec {
        min_size: Some((840.0, 560.0)),
        poll: Some(poll),
        on_key: Some(on_key),
        fonts: FONTS,
        families: ("Wix Madefor Display", "ui-monospace"),
        ..AppSpec::without_init("Embargo", first::LARGE, view)
    }
}

/// An app with no Dock icon has no menu of its own, where ⌘Q would be.
fn on_key(_: &mut Window, event: &KeyEvent, tx: &mut Tx) -> bool {
    let quits = event.key == Key::Command('q');
    if quits {
        tx.request_quit();
    }
    quits
}

fn poll(window: &mut Window, _: f64, tx: &mut Tx) -> bool {
    let before = window.data.now;
    let mut changed = acts::each_second(window, tx);
    // The person may allow one in System Settings, beside this window.
    let mut browsers = window.permits.browsers.iter();
    if window.data.now != before
        && window.shows_permits()
        && browsers.any(|browser| browser.sight.can_be_allowed())
    {
        window.ask_macos(permits::Ask::LookEachSecond);
    }
    let first = window.data.first_run.is_some();
    if std::mem::replace(&mut window.first_size, first) != first {
        tx.resize_window(window.size());
    }
    if window.copied.is_some_and(|at| at.elapsed() >= COPIED_FOR) {
        window.copied = None;
        changed = true;
    }
    // The person may have run the line that fixes it.
    if window.page == Page::Settings && matches!(window.command, Command::Failed(..)) {
        changed |= window.look_for_command();
    }
    if let Some(Dialog::Pass(id)) = window.dialog
        && window.data.running.iter().all(|block| block.id != id)
    {
        window.dialog = None;
    }
    changed
}

pub fn view(window: &Window, cx: &mut Cx<Window>) -> El {
    let look = &appearance::look(window.data.appearance, cx);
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
        .children(match &window.data.first_run {
            Some(first) => vec![first::view(window, first, look)],
            None => vec![
                side(window, look),
                match window.page {
                    Page::Blocks => blocks::page(window, look, width),
                    Page::Lists => lists::page(window, look),
                    Page::Settings => settings::page(window, look),
                },
            ],
        })
        .children(window.sheet().map(|open| {
            let sheet = match open {
                Sheet::Start(form) => blocks::sheet(window, form, look),
                Sheet::Block(form) => schedule::sheet(window, form, look),
                Sheet::List(form) => lists::sheet(window, form, look),
                Sheet::Guide => guide::sheet(window, look),
            };
            above(look, sheet).key(format!("sheet-{}", window.sheets.len()))
        }))
        .children(search::found(window, look).into_iter().flatten())
        .children(dialog(window, look).map(|dialog| above(look, dialog).key("dialog")))
        .children(window.list_menu.then(|| {
            let button = if window.sheets.is_empty() {
                lists::IN_PLACE
            } else {
                lists::IN_SHEET
            };
            lists::menu(
                &window.data,
                look,
                cx,
                button,
                window.chosen_list(),
                Window::pick_list,
                Window::dismiss,
            )
        }))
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

    pub(crate) fn draw(&self, look: &Look) -> El {
        let (weight, color) = if self.red {
            (500.0, look.red)
        } else {
            (400.0, look.text2)
        };
        text(self.words.as_str())
            .role(if self.red { "alert" } else { "status" })
            .font(look::font(12.0, weight, 16.0))
            .color(color)
            .wrap()
    }
}

/// The words in the foot of a sheet, beside its last buttons.
pub(crate) fn foot_line(line: Option<Line>, look: &Look) -> El {
    let line = line.map(|line| line.draw(look).align(Align::End).min_w(0.0).shrink());
    row().grow(1.0).min_w(0.0).justify_end().children(line)
}

pub(crate) fn sheet(window: &Window, look: &Look, name: &str, form: El, foot: Foot) -> El {
    let line = window.refused_on_sheet().or(foot.line);
    let cancel = parts::button(look, Kind::Plain, None, "Cancel").key("cancel");
    let foot = row()
        .gap(8.0)
        .items_center()
        .children(foot.delete)
        .child(foot_line(line, look))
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
    let line = window.refused_on_page();
    let line = line.map(|line| line.draw(look).px(MARGIN).pb(10.0));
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
    use rune::Env;

    use super::*;
    use crate::macos::tests::TestMacOs;
    use crate::model::List;
    use crate::view::tests::TestRules;

    #[test]
    fn asks_before_it_drops_what_a_person_typed() {
        // Given
        let social = List {
            id: ListId(1),
            name: "Social".into(),
            items: vec![],
            hold: None,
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
        let Some(Sheet::Block(form)) = app.state.sheet() else {
            panic!("the form is closed");
        };
        assert_eq!(form.name.text, "Deep work");
    }

    #[test]
    fn keeps_a_refusal_where_it_was_asked() {
        // Given
        let rules = TestRules::default();
        let social = Request::NewList {
            name: "Social".into(),
            apps: vec![],
            sites: vec!["x.com".into()],
        };
        let locked = Request::Start {
            list: "Social".into(),
            length: "2h".into(),
            level: "locked".into(),
        };
        for request in [Request::FirstStep(FirstStep::Done), social, locked] {
            rules.ask(request).unwrap();
        }
        let env = Env::new(false, 1.0);
        let mut app = spec()
            .with_init(|| Window::open(rules, TestMacOs::default()))
            .headless_runtime((920.0, 760.0), env);
        app.frame(0.1);
        let words = "You can quit Embargo after 02:00.";
        // When
        app.update(|window, _| assert!(!window.may_quit()));
        app.frame(0.1);
        // Then
        assert!(app.find_by_role("alert", words).is_ok());
        // When
        app.click("start-a-block");
        app.frame(0.1);
        // Then
        assert!(app.find_by_role_in("sheet", "alert", words).is_err());
        for change in ["length-25", "length-other", "typed", "Hard"] {
            // When
            app.update(|window, _| assert!(!window.may_quit()));
            app.frame(0.1);
            // Then
            let said = app.find_by_role_in("sheet", "alert", words);
            assert!(said.is_ok(), "before {change}");
            // When
            if change == "typed" {
                app.key(Key::Text("2".into()).into());
            } else {
                app.click(change);
            }
            app.frame(0.1);
            // Then
            let said = app.find_by_role_in("sheet", "alert", words);
            assert!(said.is_err(), "after {change}");
        }
        // When
        app.click("cancel");
        app.frame(0.1);
        // Then
        assert!(app.find_by_role("alert", words).is_ok());
    }
}
