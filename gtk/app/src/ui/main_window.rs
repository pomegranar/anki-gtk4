use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use adw::{
    Application, ApplicationWindow, HeaderBar, MessageDialog, ToolbarView, ViewStack,
    ViewSwitcherBar, ViewSwitcherTitle, WindowTitle,
};
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use gtk::{
    self, Align, Box as GtkBox, Button, DropDown, Entry, Label, ListBox, Orientation, Revealer,
    RevealerTransitionType, SearchEntry, SelectionMode, StringList,
};

use anki::decks::DeckId;
use anki::scheduler::answering::Rating;

use crate::state::{AppState, DeckSummary, NoteSummary, StudyCard};

pub struct MainWindow {
    window: ApplicationWindow,
    state: AppState,
}

struct UiState {
    stack: ViewStack,
    deck_list: ListBox,
    deck_summary: Label,
    open_button: Button,
    refresh_button: Button,
    study_button: Button,
    review_question: Label,
    review_answer: Label,
    answer_revealer: Revealer,
    show_answer_button: Button,
    answer_buttons: Vec<Button>,
    review_counts: Label,
    browse_entry: SearchEntry,
    browse_results: ListBox,
    add_deck_dropdown: DropDown,
    add_deck_model: StringList,
    add_front_entry: Entry,
    add_back_entry: Entry,
    stats_label: Label,
    sync_label: Label,
}

impl MainWindow {
    pub fn new(app: &Application, state: AppState) -> Self {
        let window = ApplicationWindow::builder()
            .application(app)
            .default_width(1280)
            .default_height(800)
            .content_width(1280)
            .content_height(800)
            .title("Anki GTK4")
            .build();

        let toolbar_view = ToolbarView::new();
        toolbar_view.set_vexpand(true);

        let header = HeaderBar::new();
        let window_title = WindowTitle::builder()
            .title("Anki")
            .subtitle("Decks")
            .build();
        header.set_title_widget(Some(&window_title));

        let stack = ViewStack::new();
        stack.set_hexpand(true);
        stack.set_vexpand(true);

        let view_title = ViewSwitcherTitle::builder()
            .stack(&stack)
            .title("Anki")
            .build();
        header.set_title_widget(Some(&view_title));

        let view_switcher = ViewSwitcherBar::builder().stack(&stack).build();

        toolbar_view.add_top_bar(&header);

        let selected_deck: Rc<RefCell<Option<DeckId>>> = Rc::new(RefCell::new(None));
        let deck_cache: Rc<RefCell<Vec<DeckSummary>>> = Rc::new(RefCell::new(Vec::new()));

        let ui_state = Self::build_stack(&stack, &state, selected_deck.clone(), deck_cache.clone());

        toolbar_view.set_content(Some(&stack));
        toolbar_view.add_bottom_bar(&view_switcher);

        window.set_content(Some(&toolbar_view));

        let main_window = Self {
            window,
            state: state.clone(),
        };
        main_window.bootstrap_ui(ui_state, selected_deck, deck_cache);
        main_window
    }

    pub fn present(&self) {
        self.window.present();
    }

    pub fn find_existing(app: &Application) -> Option<ApplicationWindow> {
        app.windows()
            .into_iter()
            .find_map(|window| window.downcast::<ApplicationWindow>().ok())
    }

    pub fn present_error<W: IsA<gtk::Window>>(parent: &W, message: &str) {
        let dialog = MessageDialog::builder()
            .transient_for(parent)
            .heading("Anki")
            .body(message)
            .build();
        dialog.add_response("close", "Close");
        dialog.set_response_appearance("close", adw::ResponseAppearance::Suggested);
        dialog.connect_response(|dialog, _| dialog.close());
        dialog.present();
    }

    fn bootstrap_ui(
        &self,
        ui: UiState,
        selected_deck: Rc<RefCell<Option<DeckId>>>,
        deck_cache: Rc<RefCell<Vec<DeckSummary>>>,
    ) {
        let stack = ui.stack.clone();
        let answer_buttons = ui.answer_buttons.clone();

        {
            let state = self.state.clone();
            let window = self.window.clone();
            let ui_clone = ui.clone();
            let selected = selected_deck.clone();
            let cache = deck_cache.clone();
            ui.refresh_button.connect_clicked(move |_| {
                MainWindow::perform_refresh(&window, &state, &ui_clone, &selected, &cache);
            });
        }

        {
            let state = self.state.clone();
            let window = self.window.clone();
            let ui_clone = ui.clone();
            let selected = selected_deck.clone();
            let cache = deck_cache.clone();
            ui.open_button.connect_clicked(move |_| {
                let dialog = gtk::FileDialog::new();
                dialog.set_modal(true);
                let state_inner = state.clone();
                let window_inner = window.clone();
                let ui_inner = ui_clone.clone();
                let selected_inner = selected.clone();
                let cache_inner = cache.clone();
                dialog.open(
                    Some(&window),
                    None::<&gio::Cancellable>,
                    move |res| match res {
                        Ok(file) => {
                            if let Some(path) = file.path() {
                                match state_inner.open_collection(&path) {
                                    Ok(()) => {
                                        selected_inner.borrow_mut().take();
                                        cache_inner.borrow_mut().clear();
                                        MainWindow::perform_refresh(
                                            &window_inner,
                                            &state_inner,
                                            &ui_inner,
                                            &selected_inner,
                                            &cache_inner,
                                        );
                                        ui_inner
                                            .deck_summary
                                            .set_text("Collection loaded. Select a deck.");
                                    }
                                    Err(err) => {
                                        MainWindow::present_error(&window_inner, &err.to_string())
                                    }
                                }
                            }
                        }
                        Err(err) => {
                            if let Some(err) = err {
                                tracing::debug!(?err, "open dialog cancelled");
                            }
                        }
                    },
                );
            });
        }

        ui.study_button.set_sensitive(false);
        {
            let state = self.state.clone();
            let window = self.window.clone();
            let selected = selected_deck.clone();
            let question_label = ui.review_question.clone();
            let answer_label = ui.review_answer.clone();
            let revealer = ui.answer_revealer.clone();
            let counts_label = ui.review_counts.clone();
            let show_button = ui.show_answer_button.clone();
            let answer_buttons = answer_buttons.clone();
            let stack_for_study = stack.clone();
            ui.study_button.connect_clicked(move |_| {
                if let Some(deck_id) = *selected.borrow() {
                    if let Err(err) = state.set_current_deck(deck_id) {
                        MainWindow::present_error(&window, &err.to_string());
                        return;
                    }
                    match state.load_next_card() {
                        Ok(Some(card)) => {
                            MainWindow::render_study_card(
                                &card,
                                &question_label,
                                &answer_label,
                                &revealer,
                                &counts_label,
                                &show_button,
                                &answer_buttons,
                            );
                            stack_for_study.set_visible_child_name("study");
                        }
                        Ok(None) => {
                            MainWindow::present_error(&window, "No cards are due in this deck.");
                        }
                        Err(err) => MainWindow::present_error(&window, &err.to_string()),
                    }
                }
            });
        }

        {
            let revealer = ui.answer_revealer.clone();
            let button = ui.show_answer_button.clone();
            ui.show_answer_button.connect_clicked(move |_| {
                if !revealer.reveals_child() {
                    revealer.set_reveal_child(true);
                    button.set_label("Hide Answer");
                } else {
                    revealer.set_reveal_child(false);
                    button.set_label("Show Answer");
                }
            });
        }

        for (idx, rating_button) in answer_buttons.iter().enumerate() {
            let state = self.state.clone();
            let window = self.window.clone();
            let question_label = ui.review_question.clone();
            let answer_label = ui.review_answer.clone();
            let revealer = ui.answer_revealer.clone();
            let counts_label = ui.review_counts.clone();
            let show_button = ui.show_answer_button.clone();
            let answer_buttons = answer_buttons.clone();
            rating_button.connect_clicked(move |_| {
                let rating = match idx {
                    0 => Rating::Again,
                    1 => Rating::Hard,
                    2 => Rating::Good,
                    _ => Rating::Easy,
                };
                match state.answer_current_card(rating) {
                    Ok(Some(card)) => {
                        MainWindow::render_study_card(
                            &card,
                            &question_label,
                            &answer_label,
                            &revealer,
                            &counts_label,
                            &show_button,
                            &answer_buttons,
                        );
                    }
                    Ok(None) => {
                        revealer.set_reveal_child(false);
                        show_button.set_label("Show Answer");
                        question_label.set_text("You're up to date!");
                        answer_label.set_text("");
                        counts_label.set_text("");
                    }
                    Err(err) => MainWindow::present_error(&window, &err.to_string()),
                }
            });
        }

        {
            let state = self.state.clone();
            let window = self.window.clone();
            let entry = ui.browse_entry.clone();
            let list = ui.browse_results.clone();
            ui.browse_entry.connect_activate(move |_| {
                let query = entry.text().to_string();
                if query.trim().is_empty() {
                    return;
                }
                match state.search_notes(&query, 250) {
                    Ok(notes) => MainWindow::render_browse_results(&list, &notes),
                    Err(err) => MainWindow::present_error(&window, &err.to_string()),
                }
            });
        }

        {
            let state = self.state.clone();
            let front = ui.add_front_entry.clone();
            let back = ui.add_back_entry.clone();
            let dropdown = ui.add_deck_dropdown.clone();
            let cache = deck_cache.clone();
            let window = self.window.clone();
            ui.add_back_entry.connect_activate(move |_| {
                if let Err(err) =
                    MainWindow::handle_add_note(&state, &front, &back, &dropdown, &cache)
                {
                    MainWindow::present_error(&window, &err.to_string());
                }
            });
        }

        {
            let summary_label = ui.deck_summary.clone();
            let study_button = ui.study_button.clone();
            let cache = deck_cache.clone();
            let selected = selected_deck.clone();
            ui.deck_list.connect_row_selected(move |_, row| {
                if let Some(row) = row {
                    if let Some(deck_id) = row_deck_id(row) {
                        *selected.borrow_mut() = Some(deck_id);
                        study_button.set_sensitive(true);
                        if let Some(summary) = cache.borrow().iter().find(|d| d.deck_id == deck_id)
                        {
                            summary_label.set_markup(&format!(
                                "<b>{}</b> — {} new / {} learn / {} review",
                                glib::markup_escape_text(&summary.name),
                                summary.new,
                                summary.learning,
                                summary.review
                            ));
                        }
                    }
                } else {
                    *selected.borrow_mut() = None;
                    study_button.set_sensitive(false);
                    summary_label.set_text("Select a deck to view details.");
                }
            });
        }

        MainWindow::perform_refresh(&self.window, &self.state, &ui, &selected_deck, &deck_cache);
    }

    fn build_stack(
        stack: &ViewStack,
        state: &AppState,
        selected_deck: Rc<RefCell<Option<DeckId>>>,
        deck_cache: Rc<RefCell<Vec<DeckSummary>>>,
    ) -> UiState {
        let decks_page = GtkBox::new(Orientation::Vertical, 12);
        decks_page.set_margin_start(24);
        decks_page.set_margin_end(24);
        decks_page.set_margin_top(24);
        decks_page.set_margin_bottom(24);

        let deck_header = GtkBox::new(Orientation::Horizontal, 12);
        let deck_summary = Label::new(Some("Open a collection to view your decks."));
        deck_summary.set_xalign(0.0);
        deck_summary.set_hexpand(true);
        let refresh_button = Button::with_label("Refresh");
        let open_button = Button::with_label("Open Collection…");
        open_button.add_css_class("suggested-action");
        deck_header.append(&deck_summary);
        deck_header.append(&refresh_button);
        deck_header.append(&open_button);

        let deck_list = ListBox::new();
        deck_list.set_selection_mode(SelectionMode::Single);
        deck_list.set_vexpand(true);
        deck_list.add_css_class("boxed-list");

        decks_page.append(&deck_header);
        decks_page.append(&deck_list);

        let study_button = Button::builder()
            .label("Study Now")
            .sensitive(false)
            .halign(Align::End)
            .build();
        decks_page.append(&study_button);

        stack.add_titled(&decks_page, Some("decks"), "Decks");

        // Study page
        let study_page = GtkBox::new(Orientation::Vertical, 16);
        study_page.set_margin_all(24);
        let review_question = Label::new(Some("Select a deck to begin."));
        review_question.set_wrap(true);
        review_question.set_xalign(0.0);
        review_question.add_css_class("title-2");

        let review_answer = Label::new(Some(""));
        review_answer.set_wrap(true);
        review_answer.set_xalign(0.0);
        review_answer.add_css_class("body");

        let answer_revealer = Revealer::builder()
            .transition_type(RevealerTransitionType::Crossfade)
            .reveal_child(false)
            .child(&review_answer)
            .build();

        let review_counts = Label::new(None);
        review_counts.set_xalign(0.0);
        review_counts.add_css_class("dim-label");

        let show_answer_button = Button::with_label("Show Answer");
        show_answer_button.add_css_class("suggested-action");

        let answer_row = GtkBox::new(Orientation::Horizontal, 12);
        let again_button = Button::with_label("Again");
        let hard_button = Button::with_label("Hard");
        let good_button = Button::with_label("Good");
        let easy_button = Button::with_label("Easy");
        for button in [&again_button, &hard_button, &good_button, &easy_button] {
            button.set_hexpand(true);
            button.add_css_class("pill");
            answer_row.append(button);
        }

        study_page.append(&review_question);
        study_page.append(&answer_revealer);
        study_page.append(&show_answer_button);
        study_page.append(&review_counts);
        study_page.append(&answer_row);

        stack.add_titled(&study_page, Some("study"), "Study");

        // Browse page
        let browse_page = GtkBox::new(Orientation::Vertical, 12);
        browse_page.set_margin_all(24);
        let browse_entry = SearchEntry::new();
        browse_entry.set_placeholder_text(Some("Search notes (eg: deck:Default)"));
        let browse_results = ListBox::new();
        browse_results.set_vexpand(true);
        browse_results.add_css_class("boxed-list");
        browse_page.append(&browse_entry);
        browse_page.append(&browse_results);
        stack.add_titled(&browse_page, Some("browse"), "Browse");

        // Add page
        let add_page = GtkBox::new(Orientation::Vertical, 12);
        add_page.set_margin_all(24);
        let add_deck_model = StringList::new(&[]);
        let add_deck_dropdown = DropDown::builder().model(&add_deck_model).build();
        let add_front_entry = Entry::builder().placeholder_text("Front").build();
        let add_back_entry = Entry::builder().placeholder_text("Back").build();
        let add_hint = Label::new(Some("Press Enter in the back field to save."));
        add_hint.add_css_class("dim-label");
        add_page.append(&add_deck_dropdown);
        add_page.append(&add_front_entry);
        add_page.append(&add_back_entry);
        add_page.append(&add_hint);
        stack.add_titled(&add_page, Some("add"), "Add");

        // Stats page
        let stats_page = GtkBox::new(Orientation::Vertical, 12);
        stats_page.set_margin_all(24);
        let stats_label = Label::new(Some("Open a collection to view statistics."));
        stats_label.set_xalign(0.0);
        stats_label.set_wrap(true);
        stats_page.append(&stats_label);
        stack.add_titled(&stats_page, Some("stats"), "Stats");

        // Sync page
        let sync_page = GtkBox::new(Orientation::Vertical, 12);
        sync_page.set_margin_all(24);
        let sync_label = Label::new(Some("Sync requires an AnkiWeb account. This preview does not yet provide full sync capabilities."));
        sync_label.set_wrap(true);
        sync_label.set_xalign(0.0);
        sync_page.append(&sync_label);
        stack.add_titled(&sync_page, Some("sync"), "Sync");

        UiState {
            stack: stack.clone(),
            deck_list,
            deck_summary,
            open_button,
            refresh_button,
            study_button,
            review_question,
            review_answer,
            answer_revealer,
            show_answer_button,
            answer_buttons: vec![again_button, hard_button, good_button, easy_button],
            review_counts,
            browse_entry,
            browse_results,
            add_deck_dropdown,
            add_deck_model,
            add_front_entry,
            add_back_entry,
            stats_label,
            sync_label,
        }
    }

    fn refresh_deck_list(
        state: &AppState,
        ui: &UiState,
        selected_deck: &Rc<RefCell<Option<DeckId>>>,
        deck_cache: &Rc<RefCell<Vec<DeckSummary>>>,
    ) -> anyhow::Result<()> {
        let decks = state.deck_summaries()?;
        deck_cache.borrow_mut().clear();
        deck_cache.borrow_mut().extend(decks.iter().cloned());

        while let Some(child) = ui.deck_list.first_child() {
            ui.deck_list.remove(&child);
        }

        for deck in decks {
            let row = gtk::ListBoxRow::new();
            let row_box = GtkBox::new(Orientation::Horizontal, 8);
            let name = Label::new(Some(&deck.name));
            name.set_xalign(0.0);
            name.set_margin_start((deck.level * 16) as i32);
            name.set_hexpand(true);
            let counts = Label::new(Some(&format!(
                "{} • new {} • learn {} • review {}",
                deck.total, deck.new, deck.learning, deck.review
            )));
            counts.add_css_class("dim-label");
            row_box.append(&name);
            row_box.append(&counts);
            row.set_child(Some(&row_box));
            row.set_selectable(true);
            row.set_data("deck-id", deck.deck_id.0);
            ui.deck_list.append(&row);
        }

        ui.deck_summary.set_text("Select a deck to view details.");
        selected_deck.borrow_mut().take();
        ui.study_button.set_sensitive(false);
        Ok(())
    }

    fn refresh_add_note_decks(
        state: &AppState,
        ui: &UiState,
        deck_cache: &Rc<RefCell<Vec<DeckSummary>>>,
    ) -> anyhow::Result<()> {
        let decks = state.deck_summaries()?;
        deck_cache.borrow_mut().clear();
        deck_cache.borrow_mut().extend(decks.iter().cloned());
        while ui.add_deck_model.n_items() > 0 {
            ui.add_deck_model.remove(ui.add_deck_model.n_items() - 1);
        }
        for deck in decks {
            ui.add_deck_model.append(&deck.name);
        }
        Ok(())
    }

    fn refresh_stats(state: &AppState, ui: &UiState) -> anyhow::Result<()> {
        let stats = state.stats_summary()?;
        ui.stats_label.set_markup(&format!(
            "<b>Total cards:</b> {}\n<b>Due today:</b> {}\n<b>New:</b> {}\n<b>Learning:</b> {}\n<b>Review:</b> {}",
            stats.total_cards, stats.due_today, stats.new_cards, stats.learning, stats.review
        ));
        Ok(())
    }

    fn refresh_sync_status(state: &AppState, ui: &UiState) -> anyhow::Result<()> {
        let dirty = state.sync_required()?;
        if dirty {
            ui.sync_label.set_text("Changes pending sync.");
        } else {
            ui.sync_label.set_text("All changes uploaded.");
        }
        Ok(())
    }

    fn perform_refresh(
        window: &ApplicationWindow,
        state: &AppState,
        ui: &UiState,
        selected_deck: &Rc<RefCell<Option<DeckId>>>,
        deck_cache: &Rc<RefCell<Vec<DeckSummary>>>,
    ) {
        if !state.collection_loaded() {
            return;
        }
        if let Err(err) = Self::refresh_deck_list(state, ui, selected_deck, deck_cache) {
            tracing::error!(?err, "refresh deck list failed");
            Self::present_error(window, &err.to_string());
        }
        if let Err(err) = Self::refresh_add_note_decks(state, ui, deck_cache) {
            tracing::error!(?err, "refresh add note decks failed");
            Self::present_error(window, &err.to_string());
        }
        if let Err(err) = Self::refresh_stats(state, ui) {
            tracing::error!(?err, "refresh stats failed");
        }
        if let Err(err) = Self::refresh_sync_status(state, ui) {
            tracing::error!(?err, "refresh sync status failed");
        }
    }

    fn render_study_card(
        card: &StudyCard,
        question_label: &Label,
        answer_label: &Label,
        revealer: &Revealer,
        counts_label: &Label,
        show_button: &Button,
        answer_buttons: &[Button],
    ) {
        question_label.set_text(&card.question_text);
        answer_label.set_text(&card.answer_text);
        revealer.set_reveal_child(false);
        show_button.set_label("Show Answer");
        counts_label.set_text(&format!(
            "New: {} • Learning: {} • Review: {}",
            card.counts.new, card.counts.learning, card.counts.review
        ));
        let labels = ["Again", "Hard", "Good", "Easy"];
        for (idx, button) in answer_buttons.iter().enumerate() {
            if let Some(interval) = card.button_labels.get(idx) {
                button.set_label(&format!("{}\n{}", labels[idx], interval));
            }
        }
    }

    fn render_browse_results(list: &ListBox, notes: &[NoteSummary]) {
        while let Some(child) = list.first_child() {
            list.remove(&child);
        }
        for note in notes {
            let row = gtk::ListBoxRow::new();
            let row_box = GtkBox::new(Orientation::Vertical, 4);
            let title = note.fields.get(0).cloned().unwrap_or_default();
            let title_label = Label::new(Some(&title));
            title_label.set_xalign(0.0);
            title_label.add_css_class("title-4");
            let deck_label = Label::new(Some(&format!("Deck: {}", note.deck_name)));
            deck_label.set_xalign(0.0);
            deck_label.add_css_class("dim-label");
            row_box.append(&title_label);
            row_box.append(&deck_label);
            row.set_child(Some(&row_box));
            list.append(&row);
        }
    }

    fn handle_add_note(
        state: &AppState,
        front_entry: &Entry,
        back_entry: &Entry,
        dropdown: &DropDown,
        deck_cache: &Rc<RefCell<Vec<DeckSummary>>>,
    ) -> anyhow::Result<()> {
        if dropdown.selected() < 0 {
            anyhow::bail!("Please choose a deck before adding a note.");
        }
        let deck_index = dropdown.selected() as usize;
        let decks = deck_cache.borrow();
        let deck = decks
            .get(deck_index)
            .ok_or_else(|| anyhow::anyhow!("Deck not found"))?;
        let front = front_entry.text().trim().to_string();
        let back = back_entry.text().trim().to_string();
        if front.is_empty() || back.is_empty() {
            anyhow::bail!("Both front and back fields are required.");
        }
        state.add_basic_note(deck.deck_id, &front, &back)?;
        front_entry.set_text("");
        back_entry.set_text("");
        Ok(())
    }
}

impl Clone for UiState {
    fn clone(&self) -> Self {
        Self {
            stack: self.stack.clone(),
            deck_list: self.deck_list.clone(),
            deck_summary: self.deck_summary.clone(),
            open_button: self.open_button.clone(),
            refresh_button: self.refresh_button.clone(),
            study_button: self.study_button.clone(),
            review_question: self.review_question.clone(),
            review_answer: self.review_answer.clone(),
            answer_revealer: self.answer_revealer.clone(),
            show_answer_button: self.show_answer_button.clone(),
            answer_buttons: self.answer_buttons.clone(),
            review_counts: self.review_counts.clone(),
            browse_entry: self.browse_entry.clone(),
            browse_results: self.browse_results.clone(),
            add_deck_dropdown: self.add_deck_dropdown.clone(),
            add_deck_model: self.add_deck_model.clone(),
            add_front_entry: self.add_front_entry.clone(),
            add_back_entry: self.add_back_entry.clone(),
            stats_label: self.stats_label.clone(),
            sync_label: self.sync_label.clone(),
        }
    }
}

fn row_deck_id(row: &gtk::ListBoxRow) -> Option<DeckId> {
    row.data::<i64>("deck-id").map(|id| DeckId(*id))
}
