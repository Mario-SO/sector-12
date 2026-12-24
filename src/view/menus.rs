//! Everything with a cursor: home, the airports, the hangar, the pause, the cards and the report.

use gpui::{AnyElement, Div, IntoElement, ParentElement, Styled, div, prelude::FluentBuilder, px};
use totemui::{
    Delta, DeltaOm, Face, Label, Marker, MarkerShape, Meter, MeterFill, MeterOm, Panel, Plot,
    Sparkline, SparklineOm, StateLamp, Theme, Tone, Treatment, Value,
};

use super::{
    CASING, Choice, Console, INSIDE, Screen, big, column, fixed, flexible, keyed, line, panel,
    prose, spread,
};
use crate::airport::{AIRPORTS, STARS, stars};
use crate::career::{CASINGS, Career, PARTS, Report, SCREENS, TRAILS, today};
use crate::game::{Card, Forecast, Phase, Route};

/// Seconds that the numbers of the report take to count up.
const COUNT: f64 = 1.2;

/// How many lines of news a report of this age shows.
pub(super) fn news_shown(age: f64) -> usize {
    ((age - COUNT) / 0.35).max(0.0) as usize
}

impl Console {
    /// The menu over the map, if there is one.
    pub(super) fn card(&self, theme: &Theme, side: f32) -> Option<AnyElement> {
        if self.replay.is_some() {
            return None;
        }
        match (self.screen, &self.game.phase) {
            (Screen::Home, _) => {
                let top = column()
                    .child(big("SECTOR 12", 6))
                    .child(line("APPROACH CONTROL", Tone::Pink));
                Some(self.framed("WELCOME", top))
            }
            (Screen::Airports | Screen::Hangar, _) => None,
            (Screen::Run, Phase::Playing) if self.paused => {
                let top = column()
                    .child(big("PAUSED", 4))
                    .child(line("Going home keeps what you banked", Tone::Muted));
                Some(self.framed("PAUSED", top))
            }
            (Screen::Run, Phase::Playing) => None,
            (Screen::Run, Phase::Drafting(offers)) => Some(self.draft(offers, theme, side)),
            (Screen::Run, Phase::Routing(routes)) => Some(self.routes(routes, theme, side)),
            (Screen::Run, Phase::Over(_)) => {
                let (report, age) = self.report.as_ref()?;
                Some(self.framed(report.reason, self.summary(report, *age)))
            }
        }
    }

    /// A panel with the lines of the menu below `top`.
    fn framed(&self, title: &'static str, top: Div) -> AnyElement {
        let lines = self.menu().into_iter().enumerate().map(|(index, choice)| {
            let here = index == self.cursor;
            Value::new(format!(
                "{} {}",
                if here { ">" } else { " " },
                self.name(choice)
            ))
            .scale(2)
            .treatment(if here {
                Treatment::Inverse
            } else {
                Treatment::Plain
            })
        });
        let menu = column().gap(px(4.0)).p(px(0.0)).children(lines);
        panel(title)
            .fill(false)
            .child(top.gap(px(12.0)).p(px(14.0)).child(menu))
            .into_any_element()
    }

    fn name(&self, choice: Choice) -> String {
        let switch = |name, off| format!("{name} {}", if off { "OFF" } else { "ON" });
        match choice {
            Choice::Fly if self.screen == Screen::Run => "ONE MORE".into(),
            Choice::Fly => format!("FLY {}", AIRPORTS[self.career.airport].name),
            Choice::Daily => "DAILY RUN".into(),
            Choice::Airports => "AIRPORTS".into(),
            Choice::Hangar => match self.affordable() {
                0 => "HANGAR".into(),
                count => format!("HANGAR ({count} TO BUY)"),
            },
            Choice::Home => "HOME".into(),
            Choice::Replay => "WATCH THE CRASH".into(),
            Choice::Share => "COPY RESULT".into(),
            Choice::Resume => "GO ON".into(),
            Choice::GoHome => "GO HOME".into(),
            Choice::Sound => switch("SOUND", self.career.muted),
            Choice::Music => switch("MUSIC", self.career.no_music),
            Choice::Effects => format!("SCREEN EFFECTS {}", self.career.effects.name()),
            Choice::Quit => "QUIT".into(),
            // These have looks of their own.
            Choice::Airport(_)
            | Choice::Part(_)
            | Choice::Trail(_)
            | Choice::Glass(_)
            | Choice::Casing(_)
            | Choice::Take(_)
            | Choice::Route(_) => String::new(),
        }
    }

    /// How many parts the credits would buy, one at a time.
    fn affordable(&self) -> usize {
        let prices = (0..PARTS.len()).filter_map(|part| self.career.price(part));
        prices.filter(|&price| price <= self.career.credits).count()
    }

    /// A card on the table. The one under the cursor glows.
    ///
    /// All of them are dark, because text on a large white card would drown in its glow.
    fn on_table(&self, index: usize, width: f32, theme: &Theme, inside: Div) -> Div {
        let here = index == self.cursor;
        let lift = if here { -14.0 } else { 0.0 };
        let top = lift + self.motion.bob(index) - self.motion.deal(index) * 460.0;
        div()
            .relative()
            .top(px(top.round()))
            .left(px((self.motion.deal(index) * 160.0).round()))
            .flex()
            .flex_col()
            .justify_between()
            .w(px(width))
            .h(px(220.0))
            .p(px(12.0))
            .bg(theme.ink)
            .text_color(if here { theme.paper } else { theme.muted })
            .border(px(if here { 4.0 } else { 2.0 }))
            .border_color(if here { theme.pink } else { theme.line })
            .child(
                div()
                    .text_size(px(44.0))
                    .line_height(px(44.0))
                    .when(here, |number| number.text_color(theme.pink))
                    .child((index + 1).to_string()),
            )
            .child(inside.flex().flex_col().gap(px(8.0)))
    }

    /// Cards side by side, with words above and the keys below.
    fn table(&self, top: Div, cards: Vec<Div>, theme: &Theme) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(26.0))
            .child(
                top.flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.0))
                    .p(px(10.0))
                    .bg(theme.ink),
            )
            .child(div().flex().gap(px(10.0)).children(cards))
            .child(
                div()
                    .flex()
                    .gap(px(14.0))
                    .p(px(6.0))
                    .bg(theme.ink)
                    .child(keyed("A D", "MOVE", Face::Blue))
                    .child(keyed("SPACE", "TAKE IT", Face::Green)),
            )
            .into_any_element()
    }

    /// The cards to pick from.
    fn draft(&self, offers: &[Card], theme: &Theme, side: f32) -> AnyElement {
        let game = &self.game;
        let width = ((side - 40.0) / offers.len().max(1) as f32 - 10.0).min(210.0);
        let cards = offers.iter().enumerate().map(|(index, &card)| {
            let combo = game.completes(card).map(|combo| {
                div()
                    .text_color(theme.green)
                    .child(prose(format!("COMBO: {}", combo.name())))
                    .child(prose(combo.effect()))
            });
            let inside = div()
                .child(heading(card.name()))
                .child(prose(card.effect()))
                .children(combo);
            self.on_table(index, width, theme, inside)
        });
        let more = if game.picks > 1 {
            format!("  /  {} CARDS TO PICK", game.picks)
        } else {
            String::new()
        };
        let text = format!("+{} BANKED  /  CARDS LAST FOR THE RUN{more}", game.banked);
        let top = div()
            .child(big(format!("SHIFT {} CLEARED", game.shift), 4))
            .child(line(text, Tone::Green));
        self.table(top, cards.collect(), theme)
    }

    /// The ways into the next shift.
    fn routes(&self, routes: &[Route], theme: &Theme, side: f32) -> AnyElement {
        let game = &self.game;
        let next = game.shift + 1;
        let width = ((side - 40.0) / routes.len().max(1) as f32 - 10.0).min(210.0);
        let cards = routes.iter().enumerate().map(|(index, route)| {
            let quota = match route.risk {
                0 => "USUAL QUOTA".into(),
                _ => format!("QUOTA +{:.0}%", (route.quota() - 1.0) * 100.0),
            };
            let twist = (route.forecast != Forecast::Clear).then(|| prose(route.forecast.effect()));
            let inside = div()
                .child(heading(route.name()))
                .child(line(route.forecast.name(), Tone::Blue))
                .children(twist)
                .child(line(
                    quota,
                    if route.risk == 0 {
                        Tone::Muted
                    } else {
                        Tone::Red
                    },
                ))
                .child(div().text_color(theme.green).child(prose(route.reward())));
            self.on_table(index, width, theme, inside)
        });
        let boss = game
            .boss_of(next)
            .map(|boss| line(format!("{} WAITS AT THE END OF IT", boss.name()), Tone::Red));
        let top = div()
            .child(big(format!("INTO SHIFT {next}"), 4))
            .child(line("CHOOSE HOW GREEDY YOU ARE", Tone::Pink))
            .children(boss);
        self.table(top, cards.collect(), theme)
    }

    /// What the run brought, counting up.
    fn summary(&self, report: &Report, age: f64) -> Div {
        const WIDE: f32 = 380.0;
        let part = (age / COUNT).min(1.0);
        let part = 1.0 - (1.0 - part).powi(3);
        let count = |to: u32| (f64::from(to) * part) as u32;
        let row = || div().flex().w(px(WIDE)).justify_between().items_center();
        let record = report.score > report.best;
        let versus = if report.best == 0 {
            line("FIRST SCORE HERE", Tone::Green).into_any_element()
        } else if record {
            line(format!("NEW BEST, WAS {}", report.best), Tone::Green).into_any_element()
        } else {
            div()
                .flex()
                .gap(px(6.0))
                .child(line(format!("BEST {}", report.best), Tone::Muted))
                .child(
                    Delta::new(f64::from(report.best), f64::from(report.score))
                        .om(DeltaOm::new().current(false)),
                )
                .into_any_element()
        };
        let game = &self.game;
        let missed = game.quota().saturating_sub(game.banked);
        let run = format!(
            "SHIFT {}  /  {} LANDED  /  {} CLEAN  /  TOP X{}",
            game.shift,
            game.stats.landed,
            game.stats.clean,
            game.stats.multiplier.max(1)
        );

        // The bar fills across ranks.
        let from = f64::from(report.rank) + report.filled;
        let to = f64::from(self.career.rank()) + self.career.filled();
        let now = from + (to - from) * part;
        let bar = Meter::new(now.fract())
            .range(0, 1)
            .length(WIDE)
            .fill(MeterFill::Segmented)
            .om(MeterOm::new().scale(false));

        let shown = news_shown(age);
        let news = report.news.iter().enumerate().map(|(index, news)| {
            // They keep their place before they show, so that the menu stays put.
            div()
                .flex()
                .gap(px(6.0))
                .opacity(if index < shown { 1.0 } else { 0.0 })
                .child(Marker::new(MarkerShape::Diamond).tone(Tone::Green))
                .child(line(news.clone(), Tone::Green))
        });
        column()
            .child(
                row()
                    .child(big(count(report.score).to_string(), 6))
                    .child(versus),
            )
            .child(line(run, Tone::Paper))
            .when(missed > 0 && report.reason == "QUOTA MISSED", |top| {
                top.child(line(format!("ONLY {missed} SHORT OF THE QUOTA"), Tone::Red))
            })
            .child(
                column()
                    .p(px(0.0))
                    .gap(px(4.0))
                    .child(
                        row()
                            .child(Label::new(format!("RANK {}", now as u32)))
                            .child(line(format!("+{} XP", count(report.xp)), Tone::Blue)),
                    )
                    .child(bar),
            )
            .child(
                row()
                    .child(big(format!("+{} CR", count(report.credits)), 2))
                    .child(line(self.next_buy(), Tone::Muted)),
            )
            .children(news)
    }

    /// What the credits are good for.
    fn next_buy(&self) -> String {
        let credits = self.career.credits;
        let next = (0..PARTS.len())
            .filter_map(|part| Some((self.career.price(part)?, PARTS[part].name)))
            .min();
        match next {
            None => format!("{credits} CR"),
            Some((price, name)) if price <= credits => format!("{credits} CR BUY {name}"),
            Some((price, name)) => format!("{} MORE BUY {name}", price - credits),
        }
    }

    // Beside the map.

    pub(super) fn home_panels(&self) -> Vec<Div> {
        let career = &self.career;
        let ahead = Card::ALL.get(Card::unlocked(career.rank()));
        let rank = panel("CAREER").child(
            column()
                .child(
                    spread()
                        .child(big(career.title(), 2))
                        .child(big(format!("RANK {}", career.rank()), 2)),
                )
                .child(
                    Meter::new(career.filled())
                        .range(0, 1)
                        .length(INSIDE)
                        .fill(MeterFill::Segmented)
                        .om(MeterOm::new().scale(false)),
                )
                .child(
                    spread()
                        .child(line(format!("{} XP TO GO", career.missing()), Tone::Muted))
                        .children(
                            ahead.map(|card| line(format!("NEXT: {}", card.name()), Tone::Blue)),
                        ),
                )
                .child(
                    spread()
                        .child(big(format!("{} CR", career.credits), 2))
                        .child(line(format!("{} STARS", career.stars()), Tone::Paper)),
                ),
        );
        let day = today();
        let daily = Career::daily_setup(day);
        let hand = daily.hand.iter().map(|card| {
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(Marker::new(MarkerShape::Diamond).tone(Tone::Pink))
                .child(Label::new(card.name()))
        });
        let daily = panel("DAILY RUN / THE SAME FOR EVERYONE").child(
            column()
                .child(spread().child(big(AIRPORTS[daily.airport].name, 2)).child(
                    match career.daily_best(day) {
                        0 => line("NOT FLOWN YET", Tone::Green),
                        best => line(format!("TODAY {best}"), Tone::Blue),
                    },
                ))
                .children(hand),
        );
        let mut panels = vec![fixed(rank), fixed(daily), fixed(self.contracts(None))];
        if career.scores.len() > 1 {
            let scores: Vec<f64> = career.scores.iter().map(|&it| f64::from(it)).collect();
            let highest = scores.iter().copied().fold(1.0, f64::max);
            panels.push(fixed(
                panel("LAST RUNS").child(
                    column()
                        .child(
                            Sparkline::new(scores)
                                .plot(Plot::Bars)
                                .range(0, highest)
                                .width(INSIDE)
                                .height(48.0)
                                .om(SparklineOm::none()),
                        )
                        .child(
                            spread()
                                .child(line(format!("BEST {}", career.best()), Tone::Blue))
                                .child(line(
                                    format!("{} RUNS / {} LANDED", career.runs, career.landed),
                                    Tone::Muted,
                                )),
                        ),
                ),
            ));
        }
        let rules = [
            ("1-9", "Take over the aircraft with that number."),
            (
                "WASD",
                "Steer it through the ring of its color. It lands by itself. Enter the ring \
                 along the runway, and it pays double.",
            ),
            (
                "SPEED",
                "The way it already flies makes it faster. The opposite way brakes.",
            ),
            (
                "SPACE",
                "Bank the pot. Landings grow it and the multiplier. Quick ones chain.",
            ),
            ("F", "Slow time down. Clean and close flying charges it."),
            (
                "CRASH",
                "And the pot is gone. Three strikes end the run. So does a missed quota.",
            ),
        ];
        let rules = rules.map(|(word, rule)| {
            div()
                .flex()
                .w(px(INSIDE))
                .gap(px(8.0))
                .child(div().flex_none().w(px(40.0)).child(line(word, Tone::Pink)))
                .child(div().flex_1().min_w_0().child(prose(rule)))
        });
        panels.push(flexible(
            panel("HOW TO PLAY").child(column().children(rules)),
        ));
        panels
    }

    pub(super) fn airport_panels(&self, theme: &Theme) -> Vec<Div> {
        let mut panels: Vec<Div> = AIRPORTS
            .iter()
            .enumerate()
            .map(|(index, airport)| {
                let here = self.cursor == index;
                let open = self.career.is_open(index);
                let record = self.career.record(index);
                let earned = stars(record.cleared) as usize;
                let marks = (0..STARS.len()).map(|star| {
                    if star < earned {
                        Marker::new(MarkerShape::Diamond).tone(Tone::Green)
                    } else {
                        Marker::new(MarkerShape::Outline).tone(Tone::Muted)
                    }
                });
                let state = if open {
                    line(format!("BEST {}", record.best), Tone::Blue)
                } else {
                    let more = airport.stars - self.career.stars();
                    line(
                        format!(
                            "LOCKED / {more} MORE {}",
                            if more == 1 { "STAR" } else { "STARS" }
                        ),
                        Tone::Red,
                    )
                };
                let name = big(airport.name, 2).treatment(if here {
                    Treatment::Inverse
                } else {
                    Treatment::Plain
                });
                let inside = column()
                    .child(
                        spread()
                            .child(name)
                            .child(div().flex().gap(px(4.0)).children(marks)),
                    )
                    .child(prose(airport.about).w(px(INSIDE)).text_color(if open {
                        theme.paper
                    } else {
                        theme.muted
                    }))
                    .child(
                        spread()
                            .child(state)
                            .child(line(format!("PAYS X{}", airport.pay), Tone::Muted)),
                    );
                fixed(panel(format!("AIRPORT {}", index + 1)).child(inside))
            })
            .collect();
        panels.push(flexible(
            panel("STARS").child(
                column()
                    .child(Label::new("Clear 1, 3 and 5 shifts in one run"))
                    .child(line(
                        format!("YOU HAVE {} OF {}", self.career.stars(), AIRPORTS.len() * 3),
                        Tone::Green,
                    ))
                    .child(keyed("SPACE", "FLY HERE", Face::Green)),
            ),
        ));
        panels
    }

    pub(super) fn hangar_panels(&self, theme: &Theme) -> Vec<Div> {
        let career = &self.career;
        let here = self.here();
        let row = |choice: Choice, name: &'static str, right: Div| {
            let mine = here == Some(choice);
            div()
                .flex()
                .w(px(INSIDE))
                .h(px(19.0))
                .px(px(5.0))
                .items_center()
                .justify_between()
                .when(mine, |row| row.bg(theme.paper).text_color(theme.ink))
                .child(name)
                .child(right.flex().items_center().gap(px(5.0)))
        };
        let price = |price: u32| {
            let color = if price <= career.credits {
                theme.green
            } else {
                theme.muted
            };
            div()
                .w(px(56.0))
                .flex()
                .justify_end()
                .text_color(color)
                .child(format!("{price} CR"))
        };
        let word = |word: &'static str| div().w(px(56.0)).flex().justify_end().child(word);
        let parts = PARTS.iter().enumerate().map(|(index, part)| {
            let level = career.level(index) as usize;
            let marks = (0..part.prices.len()).map(|step| {
                if step < level {
                    Marker::new(MarkerShape::Diamond).tone(Tone::Blue)
                } else {
                    Marker::new(MarkerShape::Outline).tone(Tone::Muted)
                }
            });
            let cost = career.price(index).map_or_else(|| word("MAX"), price);
            let right = div().children(marks).child(cost);
            row(Choice::Part(index), part.name, right)
        });
        let look = |choice, name, cost, used, owned| {
            let right = if used {
                div().child(StateLamp::new(true)).child(word("IN USE"))
            } else if owned {
                div().child(word("OWNED"))
            } else {
                div().child(price(cost))
            };
            row(choice, name, right)
        };
        let trails = TRAILS.iter().enumerate().map(|(index, &(name, cost))| {
            let (used, owned) = (career.trail == index, career.owns_trail(index));
            look(Choice::Trail(index), name, cost, used, owned)
        });
        let screens = SCREENS.iter().enumerate().map(|(index, &(name, cost, _))| {
            let (used, owned) = (career.screen == index, career.owns_screen(index));
            look(Choice::Glass(index), name, cost, used, owned)
        });
        let casings = CASINGS.iter().enumerate().map(|(index, &(name, cost, _))| {
            let (used, owned) = (career.casing == index, career.owns_casing(index));
            look(Choice::Casing(index), name, cost, used, owned)
        });
        let list = || column().gap(px(1.0));
        let about = match here {
            Some(Choice::Part(part)) => PARTS[part].about,
            Some(Choice::Glass(_)) => "The glass shows the color under the cursor",
            Some(Choice::Casing(_)) => "The monitor wears the casing under the cursor",
            _ => "Look at the map: the traffic wears the trail under the cursor",
        };
        let casings =
            (CASING[0] > 0.0).then(|| fixed(panel("CASINGS").child(list().children(casings))));
        let mut panels = vec![
            fixed(
                panel("CREDITS / FROM RUNS AND CONTRACTS")
                    .child(big(format!("{} CR", career.credits), 3)),
            ),
            fixed(panel("EQUIPMENT / FOR EVERY RUN").child(list().children(parts))),
            fixed(panel("CONTRAILS").child(list().children(trails))),
            fixed(panel("SCREENS").child(list().children(screens))),
        ];
        panels.extend(casings);
        panels.push(flexible(details(about)));
        panels
    }
}

/// The name of a card.
fn heading(text: &'static str) -> Div {
    div().text_size(px(22.0)).line_height(px(22.0)).child(text)
}

fn details(about: &'static str) -> Panel {
    panel("DETAILS").child(column().child(prose(about).w(px(INSIDE))).child(keyed(
        "SPACE",
        "BUY OR USE",
        Face::Green,
    )))
}
