//! Big letters: the name of a mission as it begins, and how it went when it ends. One at a time.

use crate::client::{Client, Stage};
use crate::icons::{Icon, Icons};
use crate::style::*;
use crate::ui::screen;
use bevy::prelude::*;
use catsim::missions::MISSIONS;
use catsim::world::{GameEvent, Score};
use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq)]
pub enum Card {
    Begins { over: String, title: String },
    Ends { word: String, line: String, score: Option<Score> },
}
impl Card {
    fn seconds(&self) -> f32 {
        match self {
            Self::Begins { .. } => 3.6,
            Self::Ends { .. } => 6.0,
        }
    }
}

#[derive(Resource, Default)]
pub struct Cards {
    waiting: VecDeque<Card>,
    /// Seconds left of the one that shows.
    left: f32,
    /// Seconds until the next may come.
    pause: f32,
    seen: Option<usize>,
}
impl Cards {
    pub fn is_up(&self) -> bool {
        self.left > 0.0 || !self.waiting.is_empty()
    }
}

#[derive(Component)]
pub struct CardRoot;

/// Letters of `size`, or smaller, so that `words` fit into `room`.
fn fitting(words: &str, size: f32, room: f32) -> f32 {
    size.min(room / (words.chars().count().max(1) as f32 * 0.47))
}

pub fn listen(client: Res<Client>, mut cards: ResMut<Cards>) {
    if !client.stage.in_game() {
        *cards = Cards::default();
        return;
    }
    let own = client.frame.as_ref().filter(|f| f.me.story.is_none()).map(|f| f.me.mission);
    for event in &client.news {
        match event {
            GameEvent::Title { text, .. } => cards.waiting.push_back(Card::Begins { over: "Act one".into(), title: text.clone() }),
            GameEvent::Card { word, line, score, .. } => {
                // Failing twice in a row needs no second card in the queue.
                let card = Card::Ends { word: word.clone(), line: line.clone(), score: *score };
                if !cards.waiting.contains(&card) {
                    cards.waiting.push_back(card);
                }
            }
            GameEvent::Mission { index, .. } if *index > 0 => {
                if let Some(m) = MISSIONS.get(index - 1) {
                    let score = Score { loud: false, rough: false, respect: m.reward };
                    cards.waiting.push_back(Card::Ends { word: m.title.into(), line: "Done. Your legend grows.".into(), score: Some(score) });
                }
            }
            _ => {}
        }
    }
    // The next job of a cat of one's own.
    if let Some(now) = own.filter(|_| client.is_real && !client.in_story)
        && cards.seen != Some(now)
    {
        cards.seen = Some(now);
        if let Some(m) = MISSIONS.get(now) {
            cards.waiting.push_back(Card::Begins { over: format!("Job {}", now + 1), title: m.title.into() });
        }
    }
}

pub fn draw(
    mut commands: Commands,
    time: Res<Time>,
    fonts: Res<Fonts>,
    icons: Res<Icons>,
    client: Res<Client>,
    windows: Query<&Window>,
    args: Res<harness::Args>,
    scale: Res<UiScale>,
    mut cards: ResMut<Cards>,
    mut old: Query<(Entity, &mut Fader), With<CardRoot>>,
) {
    let cards = &mut *cards;
    let playing = client.stage == Stage::Play;
    if playing {
        cards.left = (cards.left - time.delta_secs()).max(0.0);
        cards.pause -= time.delta_secs();
    }
    for (e, mut f) in &mut old {
        f.on = cards.left > 0.35 && playing;
        if !client.stage.in_game() || (cards.left <= 0.0 && f.now <= 0.0) {
            commands.entity(e).despawn();
        }
    }
    if cards.left > 0.0 || cards.pause > 0.0 || !playing || !old.is_empty() {
        return;
    }
    let Some(card) = cards.waiting.pop_front() else { return };
    cards.left = card.seconds();
    cards.pause = card.seconds() + 0.5;
    let room = screen(&windows, &args) / scale.0;
    let f = &*fonts;
    let centred = TextLayout::justify(Justify::Center);
    match card {
        Card::Begins { over, title } => {
            let size = fitting(&title, HUGE, room.x - 2.0 * EDGE - 30.0);
            let root = Node { width: Val::Percent(100.0), padding: UiRect::new(px(EDGE + 14.0), px(EDGE), px(ROOM), px(ROOM)), ..at(0.0, OPEN, OPEN, OPEN, column(0.0)) };
            commands.spawn((CardRoot, Fader::enter(Vec2::new(-90.0, 0.0)), Node { top: Val::Percent(33.0), ..root }, scrim(TO_RIGHT, 0.88), GlobalZIndex(2))).with_children(|p| {
                p.spawn(Node { align_items: AlignItems::Center, column_gap: px(STEP), ..default() }).with_children(|p| {
                    p.spawn((Node { width: px(34.0), height: px(4.0), ..default() }, BackgroundColor(AMBER), Solid(1.0)));
                    p.spawn(f.title(over, BODY, AMBER));
                });
                p.spawn(f.title(title, size, INK));
            });
        }
        Card::Ends { word, line, score } => {
            let size = fitting(&word, HUGE + 8.0, room.x - 2.0 * EDGE);
            let good = score.is_some();
            let root = Node { width: Val::Percent(100.0), align_items: AlignItems::Center, padding: pad(EDGE, 18.0), ..at(0.0, OPEN, OPEN, OPEN, column(STEP)) };
            commands.spawn((CardRoot, Fader { rate: 3.2, ..Fader::enter(Vec2::new(0.0, 26.0)) }, Node { top: Val::Percent(27.0), ..root }, band(0.96), GlobalZIndex(2))).with_children(|p| {
                p.spawn((f.title(word, size, if good { AMBER } else { BAD }), centred));
                p.spawn((f.text(line, BODY, INK), centred));
                let Some(s) = score else {
                    p.spawn(f.loud("Try again.", BODY, FAINT));
                    return;
                };
                p.spawn(Node { column_gap: px(28.0), row_gap: px(GAP), justify_content: JustifyContent::Center, flex_wrap: FlexWrap::Wrap, margin: UiRect::top(px(GAP)), ..default() }).with_children(|p| {
                    let mut fact = |icon, words: String, color| {
                        p.spawn(row(STEP)).with_children(|p| {
                            p.spawn(icons.node(icon, 24.0, color));
                            p.spawn(f.loud(words, BODY, INK));
                        });
                    };
                    // Only the story keeps count of manners.
                    if client.in_story {
                        fact(if s.loud { Icon::Hiss } else { Icon::Stalk }, if s.loud { "Loud" } else { "Quiet" }.into(), if s.loud { BAD } else { GOOD });
                        fact(if s.rough { Icon::Claw } else { Icon::Paw }, if s.rough { "Rough" } else { "Clean" }.into(), if s.rough { BAD } else { GOOD });
                    }
                    fact(Icon::Star, format!("+{} respect", s.respect), AMBER);
                });
            });
        }
    }
}
