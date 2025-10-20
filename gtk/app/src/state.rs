use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use anki::card::CardId;
use anki::collection::{Collection, CollectionBuilder};
use anki::decks::tree::DeckTreeNode;
use anki::decks::DeckId;
use anki::notes::Note;
use anki::notetype::NotetypeId;
use anki::prelude::*;
use anki::scheduler::answering::{CardAnswer, Rating};
use anki::scheduler::queue::QueuedCard;
use anki::search::SortMode;
use anki::timestamp::{TimestampMillis, TimestampSecs};
use anyhow::{anyhow, Context, Result};
use indexmap::IndexMap;

use crate::util;

#[derive(Clone, Default)]
pub struct AppState {
    inner: Rc<AppInner>,
}

struct AppInner {
    collection: RefCell<Option<Collection>>,
    current_review: RefCell<Option<CurrentReview>>,
    profile_path: RefCell<Option<PathBuf>>,
}

struct CurrentReview {
    queued: QueuedCard,
    question_html: String,
    answer_html: String,
    question_text: String,
    answer_text: String,
    button_labels: Vec<String>,
    counts: ReviewCounts,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeckSummary {
    pub deck_id: DeckId,
    pub name: String,
    pub level: u32,
    pub new: u32,
    pub review: u32,
    pub learning: u32,
    pub total: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewCounts {
    pub new: usize,
    pub review: usize,
    pub learning: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudyCard {
    pub card_id: CardId,
    pub deck_name: String,
    pub question_html: String,
    pub answer_html: String,
    pub question_text: String,
    pub answer_text: String,
    pub button_labels: Vec<String>,
    pub counts: ReviewCounts,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteSummary {
    pub id: anki::notes::NoteId,
    pub notetype_id: NotetypeId,
    pub deck_id: DeckId,
    pub deck_name: String,
    pub fields: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatsSummary {
    pub total_decks: usize,
    pub total_cards: u64,
    pub due_today: u64,
    pub new_cards: u64,
    pub learning: u64,
    pub review: u64,
}

impl Default for AppInner {
    fn default() -> Self {
        Self {
            collection: RefCell::new(None),
            current_review: RefCell::new(None),
            profile_path: RefCell::new(None),
        }
    }
}

impl AppState {
    pub fn open_collection<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let path = path.as_ref();
        let mut builder = CollectionBuilder::new(path);
        builder.with_desktop_media_paths();
        let mut collection = builder.build().context("opening collection")?;
        _ = collection
            .set_current_deck(DeckId(1))?
            .changes
            .requires_study_queue_rebuild();

        *self.inner.collection.borrow_mut() = Some(collection);
        *self.inner.profile_path.borrow_mut() = Some(path.to_path_buf());
        self.inner.current_review.borrow_mut().take();
        Ok(())
    }

    pub fn close_collection(&self) {
        self.inner.collection.borrow_mut().take();
        self.inner.current_review.borrow_mut().take();
        self.inner.profile_path.borrow_mut().take();
    }

    pub fn collection_loaded(&self) -> bool {
        self.inner.collection.borrow().is_some()
    }

    pub fn collection_path(&self) -> Option<PathBuf> {
        self.inner.profile_path.borrow().clone()
    }

    pub fn deck_summaries(&self) -> Result<Vec<DeckSummary>> {
        self.with_collection_mut(|col| {
            let tree = col.deck_tree(Some(TimestampSecs::now()))?;
            Ok(flatten_tree(&tree))
        })
    }

    pub fn available_decks(&self) -> Result<IndexMap<DeckId, String>> {
        let decks = self.deck_summaries()?;
        let mut map = IndexMap::new();
        for deck in decks {
            map.insert(deck.deck_id, deck.name);
        }
        Ok(map)
    }

    pub fn set_current_deck(&self, deck_id: DeckId) -> Result<()> {
        self.with_collection_mut(|col| {
            col.set_current_deck(deck_id)?;
            Ok(())
        })?;
        self.inner.current_review.borrow_mut().take();
        Ok(())
    }

    pub fn current_study_card(&self) -> Option<StudyCard> {
        self.inner
            .current_review
            .borrow()
            .as_ref()
            .map(|current| StudyCard {
                card_id: current.queued.card.id,
                deck_name: current.queued.context.deck_name.clone(),
                question_html: current.question_html.clone(),
                answer_html: current.answer_html.clone(),
                question_text: current.question_text.clone(),
                answer_text: current.answer_text.clone(),
                button_labels: current.button_labels.clone(),
                counts: current.counts.clone(),
            })
    }

    pub fn load_next_card(&self) -> Result<Option<StudyCard>> {
        let next_card = self.with_collection_mut(|col| {
            let queued_cards = col.get_queued_cards(1, false)?;
            let Some(queued) = queued_cards.cards.first().cloned() else {
                return Ok(None);
            };

            let render = col.render_existing_card(queued.card.id, false, false)?;
            let question_html = util::rendered_nodes_to_html(&render.qnodes);
            let answer_html = util::rendered_nodes_to_html(&render.anodes);
            let question_text = util::rendered_nodes_to_plain_text(&render.qnodes);
            let answer_text = util::rendered_nodes_to_plain_text(&render.anodes);
            let button_labels = col.describe_next_states(&queued.states)?;
            let counts = ReviewCounts {
                new: queued_cards.new_count,
                review: queued_cards.review_count,
                learning: queued_cards.learning_count,
            };

            Ok(Some((
                queued,
                question_html,
                answer_html,
                question_text,
                answer_text,
                button_labels,
                counts,
            )))
        })?;

        if let Some((
            queued,
            question_html,
            answer_html,
            question_text,
            answer_text,
            button_labels,
            counts,
        )) = next_card
        {
            *self.inner.current_review.borrow_mut() = Some(CurrentReview {
                queued,
                question_html: question_html.clone(),
                answer_html: answer_html.clone(),
                question_text: question_text.clone(),
                answer_text: answer_text.clone(),
                button_labels: button_labels.clone(),
                counts: counts.clone(),
            });

            Ok(Some(StudyCard {
                card_id: self
                    .inner
                    .current_review
                    .borrow()
                    .as_ref()
                    .unwrap()
                    .queued
                    .card
                    .id,
                deck_name: self
                    .inner
                    .current_review
                    .borrow()
                    .as_ref()
                    .unwrap()
                    .queued
                    .context
                    .deck_name
                    .clone(),
                question_html,
                answer_html,
                question_text,
                answer_text,
                button_labels,
                counts,
            }))
        } else {
            self.inner.current_review.borrow_mut().take();
            Ok(None)
        }
    }

    pub fn answer_current_card(&self, rating: Rating) -> Result<Option<StudyCard>> {
        {
            let mut collection_ref = self.inner.collection.borrow_mut();
            let collection = collection_ref
                .as_mut()
                .ok_or_else(|| anyhow!("no collection loaded"))?;
            let mut current = self.inner.current_review.borrow_mut();
            let mut current_review = current.take().ok_or_else(|| anyhow!("no active review"))?;

            let mut answer = CardAnswer {
                card_id: current_review.queued.card.id,
                current_state: current_review.queued.states.current,
                new_state: match rating {
                    Rating::Again => current_review.queued.states.again,
                    Rating::Hard => current_review.queued.states.hard,
                    Rating::Good => current_review.queued.states.good,
                    Rating::Easy => current_review.queued.states.easy,
                },
                rating,
                answered_at: TimestampMillis::now(),
                milliseconds_taken: 0,
                custom_data: None,
                from_queue: true,
            };

            collection.answer_card(&mut answer)?;
        }

        self.load_next_card()
    }

    pub fn search_notes(&self, query: &str, limit: usize) -> Result<Vec<NoteSummary>> {
        self.with_collection_mut(|col| {
            let note_ids = col.search_notes(query, SortMode::NoOrder)?;
            let mut summaries = Vec::new();
            for note_id in note_ids.into_iter().take(limit) {
                if let Some(note) = col.storage.get_note(note_id)? {
                    let deck_id = determine_primary_deck(col, &note)?;
                    let deck_name = col
                        .get_deck(deck_id)?
                        .map(|deck| deck.human_name())
                        .unwrap_or_else(|| "Default".to_string());
                    summaries.push(NoteSummary {
                        id: note_id,
                        notetype_id: note.notetype_id,
                        deck_id,
                        deck_name,
                        fields: note.fields().clone(),
                    });
                }
            }
            Ok(summaries)
        })
    }

    pub fn add_basic_note(&self, deck_id: DeckId, front: &str, back: &str) -> Result<()> {
        self.with_collection_mut(|col| {
            let notetype = col
                .get_notetype_by_name("Basic")?
                .ok_or_else(|| anyhow!("Basic notetype is missing"))?;
            let mut note = notetype.new_note();
            note.set_field(0, front)?;
            if note.fields().len() > 1 {
                note.set_field(1, back)?;
            }
            col.add_note(&mut note, deck_id)?;
            Ok(())
        })
    }

    pub fn stats_summary(&self) -> Result<StatsSummary> {
        self.with_collection_mut(|col| {
            let tree = col.deck_tree(Some(TimestampSecs::now()))?;
            let summaries = flatten_tree(&tree);
            let mut totals = StatsSummary {
                total_decks: summaries.len(),
                total_cards: 0,
                due_today: 0,
                new_cards: 0,
                learning: 0,
                review: 0,
            };
            for deck in summaries {
                totals.total_cards += deck.total as u64;
                totals.new_cards += deck.new as u64;
                totals.review += deck.review as u64;
                totals.learning += deck.learning as u64;
                totals.due_today += (deck.new + deck.review + deck.learning) as u64;
            }
            Ok(totals)
        })
    }

    pub fn sync_required(&self) -> Result<bool> {
        self.with_collection_mut(|col| Ok(col.changes_since_open()? > 0))
    }

    fn with_collection_mut<F, T>(&self, func: F) -> Result<T>
    where
        F: FnOnce(&mut Collection) -> Result<T>,
    {
        let mut borrow = self.inner.collection.borrow_mut();
        let collection = borrow
            .as_mut()
            .ok_or_else(|| anyhow!("no collection loaded"))?;
        func(collection)
    }
}

fn flatten_tree(tree: &DeckTreeNode) -> Vec<DeckSummary> {
    let mut decks = Vec::new();
    collect_decks(tree, &mut decks);
    decks
}

fn collect_decks(node: &DeckTreeNode, decks: &mut Vec<DeckSummary>) {
    for child in &node.children {
        if child.deck_id == 0 {
            collect_decks(child, decks);
            continue;
        }

        decks.push(DeckSummary {
            deck_id: DeckId(child.deck_id),
            name: child.name.clone(),
            level: child.level,
            new: child.new_count,
            review: child.review_count,
            learning: child.learn_count,
            total: child.total_including_children,
        });

        collect_decks(child, decks);
    }
}

fn determine_primary_deck(col: &mut Collection, note: &Note) -> Result<DeckId> {
    let cards = col.storage.all_cards_of_note(note.id)?;
    if let Some(card) = cards.first() {
        Ok(card.original_or_current_deck_id())
    } else {
        Ok(col.get_current_deck()?.id)
    }
}
