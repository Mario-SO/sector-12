//! What stands beside the map in a run.

use gpui::{Div, IntoElement, ParentElement, Styled, div, px};
use totemui::{
    ColumnAlign, Face, Label, Log, LogEntry, LogLevel, LogOm, Marker, MarkerShape, Meter,
    MeterFill, MeterOm, Panel, Plot, Sparkline, SparklineOm, Table, TableCell, TableColumn,
    TableRow, Tone, Treatment, Value,
};

use super::{Console, INSIDE, Screen, big, column, fixed, flexible, keyed, line, panel, spread};
use crate::career::Contract;
use crate::game::{Aircraft, BossKind, Combo, Forecast, Game, Gear, Kind};

impl Console {
    pub(super) fn run_panels(&self) -> Vec<Div> {
        let mut panels = vec![
            fixed(self.shift()),
            fixed(self.pot()),
            flexible(self.strips()),
            // The report already added the run to the contracts.
            fixed(self.contracts(self.report.is_none().then_some(&self.game))),
        ];
        if !self.game.cards.is_empty() {
            let cards = self.game.cards.iter().map(|card| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(Marker::new(MarkerShape::Diamond).tone(Tone::Pink))
                    .child(Label::new(card.name()))
            });
            let cards = div()
                .flex()
                .flex_wrap()
                .w(px(INSIDE))
                .p(px(4.0))
                .gap_x(px(12.0))
                .gap_y(px(3.0))
                .children(cards);
            let combos = Combo::ALL.into_iter().filter(|&it| self.game.combo(it));
            let combos = combos.map(|combo| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .px(px(4.0))
                    .child(Marker::new(MarkerShape::Diamond).tone(Tone::Green))
                    .child(line(combo.name(), Tone::Green))
            });
            let cards = div()
                .flex()
                .flex_col()
                .pb(px(3.0))
                .child(cards)
                .children(combos);
            panels.push(fixed(panel("CARDS").child(cards)));
        }
        panels.push(fixed(self.radio()));
        panels
    }

    fn shift(&self) -> Panel {
        let game = &self.game;
        let left = game.boss.map_or(game.left, |boss| boss.left);
        let left = left.max(0.0).ceil() as u32;
        let clock = Value::new(format!("{}:{:02}", left / 60, left % 60))
            .scale(3)
            .treatment(if game.is_rush() || game.boss.is_some() {
                Treatment::Inverse
            } else {
                Treatment::Plain
            });
        let strikes = (0..game.most_strikes()).map(|strike| {
            if strike < game.strikes {
                Marker::new(MarkerShape::Cross).tone(Tone::Red)
            } else {
                Marker::new(MarkerShape::Outline).tone(Tone::Muted)
            }
        });
        let shields = (0..game.shields).map(|_| Marker::new(MarkerShape::Diamond).tone(Tone::Blue));
        let strikes = div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .children((game.shields > 0).then(|| line("SHIELD", Tone::Blue)))
            .children(shields)
            .child(line("STRIKES", Tone::Muted))
            .children(strikes);
        let (banked, quota) = (f64::from(game.banked), f64::from(game.quota()));
        let progress = Meter::new(banked.min(quota))
            .range(0, quota)
            .length(INSIDE)
            .fill(MeterFill::Segmented)
            // The mark is where banking now would get you.
            .om(MeterOm::new()
                .peak((banked + game.pot).min(quota))
                .scale(false));
        let rest = game.quota().saturating_sub(game.banked);
        let title = if let Some(boss) = game.boss {
            format!("SHIFT {} / {}", game.shift, boss.kind.name())
        } else if let Some(boss) = game.boss_of(game.shift) {
            format!("SHIFT {} / THEN {}", game.shift, boss.name())
        } else if game.forecast == Forecast::Clear {
            format!("SHIFT {}", game.shift)
        } else {
            format!("SHIFT {} / {}", game.shift, game.forecast.name())
        };
        panel(title).child(
            column()
                .child(spread().child(clock).child(strikes))
                .child(
                    spread()
                        .child(Label::new(format!(
                            "QUOTA {} / {}",
                            game.banked,
                            game.quota()
                        )))
                        .child(if rest == 0 {
                            line("MET", Tone::Green)
                        } else if f64::from(rest) <= game.pot {
                            line("BANK NOW AND IT IS MET", Tone::Green)
                        } else {
                            line(format!("{rest} TO GO"), Tone::Muted)
                        }),
                )
                .child(progress),
        )
    }

    fn pot(&self) -> Panel {
        let game = &self.game;
        // It counts up as points arrive, and the multiplier jumps when it grows.
        let shown = self.motion.pot();
        let pot = big(shown.to_string(), 4).treatment(if shown > 0 {
            Treatment::Inverse
        } else {
            Treatment::Plain
        });
        let punch = self.motion.punch();
        let multiplier = big(format!("X{}", game.multiplier), 4).treatment(if punch > 0.4 {
            Treatment::Inverse
        } else {
            Treatment::Accent
        });
        let multiplier = div()
            .relative()
            .top(px((punch * -7.0).round()))
            .child(multiplier);
        let focus = Meter::new((game.focus * 100.0).round())
            .range(0, 100)
            .length(INSIDE - 92.0)
            .fill(MeterFill::Segmented)
            .om(MeterOm::new().scale(false));
        let streak = Meter::new(game.multiplier)
            .range(0, game.most_multiplier())
            .length(INSIDE)
            .om(MeterOm::new().scale(false));
        // A plot of nothing but zeros would still need a range.
        let highest = game.history.iter().copied().fold(100.0, f64::max);
        let mut history = vec![0.0; 60 - game.history.len().min(60)];
        history.extend(&game.history);
        let history = Sparkline::new(history)
            .plot(Plot::Filled)
            .range(0, highest)
            .width(INSIDE)
            .height(26.0)
            .om(SparklineOm::none());
        panel("POT / NOT SAFE YET").child(
            column()
                .child(spread().child(pot).child(multiplier))
                .child(streak)
                .child(history)
                .child(
                    spread()
                        .child(keyed("SPACE", "BANK IT", Face::Green))
                        .child(keyed("E", "CALL MORE, X+1", Face::Pink)),
                )
                .child(
                    spread()
                        .child(keyed(
                            "F",
                            if game.focusing { "SLOWED" } else { "FOCUS" },
                            Face::Blue,
                        ))
                        .child(focus),
                ),
        )
    }

    /// How the boss is doing, and what to do about it.
    pub(super) fn boss(&self) -> Option<Div> {
        let game = &self.game;
        let boss = game.boss.filter(|_| self.is_flying())?;
        let (what, part) = match boss.kind {
            BossKind::AirForceOne => ("PATIENCE", boss.health),
            BossKind::Mothership => ("HULL", boss.health),
            BossKind::LightsOut => ("TIME", boss.left / 75.0),
        };
        let bar = Meter::new((part.max(0.0) * 100.0).round())
            .range(0, 100)
            .length(300.0)
            .fill(MeterFill::Segmented)
            .om(MeterOm::new().scale(false));
        let bar = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(line(what, Tone::Muted))
            .child(bar);
        let inside = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(5.0))
            .p(px(8.0))
            .bg(gpui::black().opacity(0.75))
            .child(big(boss.kind.name(), 2).treatment(Treatment::Accent))
            .child(bar)
            .child(line(boss.kind.about(), Tone::Paper));
        let inside = div()
            .absolute()
            .bottom(px(10.0))
            .left(px(0.0))
            .w_full()
            .child(inside);
        Some(inside.flex().justify_center())
    }

    /// The chain of landings over the map, and the time left for the next.
    pub(super) fn streak(&self) -> Option<Div> {
        let game = &self.game;
        if self.screen != Screen::Run || !game.is_playing() || game.chain < 2 {
            return None;
        }
        let left = (game.chain_left / game.chain_window()).clamp(0.0, 1.0);
        let text = format!("CHAIN {}  X{:.2}", game.chain, game.chain_factor());
        Some(
            div()
                .absolute()
                .top(px(8.0 + self.motion.bob(0)))
                .right(px(8.0))
                .flex()
                .flex_col()
                .items_end()
                .gap(px(4.0))
                .child(big(text, 2).treatment(Treatment::Accent))
                .child(
                    Meter::new(left)
                        .range(0, 1)
                        .length(150.0)
                        .om(MeterOm::new().scale(false)),
                ),
        )
    }

    fn strips(&self) -> Panel {
        let game = &self.game;
        let columns = [
            TableColumn::new("id", "KEY"),
            TableColumn::new("class", "CLASS"),
            TableColumn::new("runway", "RWY"),
            TableColumn::new("fuel", "FUEL").align(ColumnAlign::End),
            TableColumn::new("state", "STATE"),
        ];
        let conflicts = game.conflicts();
        let mut traffic: Vec<&Aircraft> = game.traffic.iter().collect();
        traffic.sort_by_key(|it| it.id);
        let rows: Vec<TableRow> = traffic
            .into_iter()
            .map(|it| {
                let close = conflicts
                    .iter()
                    .any(|(a, b)| a.id == it.id || b.id == it.id);
                let state = if close {
                    "CLOSE"
                } else if it.cleared {
                    "FINAL"
                } else if it.is_low() {
                    "LOW"
                } else if it.kind == Kind::Mayday {
                    "MAYDAY"
                } else if it.kind == Kind::Vip {
                    "VIP"
                } else {
                    match it.gear {
                        Gear::Slow => "SLOW",
                        Gear::Cruise => "YOURS",
                        Gear::Fast => "FAST",
                    }
                };
                let row = TableRow::new(it.id.to_string())
                    .cell("id", it.id.to_string())
                    .cell("class", it.class.name())
                    .cell("runway", game.runways()[it.runway].name)
                    .cell("fuel", fuel(it))
                    .cell("state", state);
                if close || it.is_low() {
                    row.tone(Tone::Red)
                } else if it.cleared {
                    row.tone(Tone::Muted)
                } else {
                    row
                }
            })
            .collect();
        let selected = game.selected.map(|id| id.to_string());
        let table =
            Table::new("strips", "Flight strips", columns, rows).selected(selected.as_deref());
        panel("STRIPS").child(table)
    }

    /// The open contracts, with what the run adds to them.
    pub(super) fn contracts(&self, game: Option<&Game>) -> Panel {
        let row = |contract: &Contract| {
            let (done, met) = (contract.progress(game), contract.is_met(game));
            let right = if met {
                line(format!("DONE +{}", contract.reward), Tone::Green)
            } else {
                line(format!("{done}/{}", contract.target), Tone::Muted)
            };
            let progress = Meter::new(done)
                .range(0, contract.target)
                .length(INSIDE)
                .om(MeterOm::new().scale(false));
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(spread().child(Label::new(contract.text())).child(right))
                .child(progress)
        };
        let rows = self.career.contracts.iter().map(row);
        panel("CONTRACTS").child(column().gap(px(6.0)).children(rows))
    }

    fn radio(&self) -> Panel {
        let entries: Vec<LogEntry> = self
            .game
            .log
            .iter()
            .map(|line| {
                let level = match line.tone {
                    Tone::Red => LogLevel::Error,
                    Tone::Green => LogLevel::Good,
                    _ => LogLevel::Info,
                };
                LogEntry::new(line.id, line.text.clone())
                    .time(line.time)
                    .level(level)
            })
            .collect();
        let log = Log::new("radio", "Radio", entries)
            .lines(4)
            .width(INSIDE)
            .om(LogOm::new().source(false));
        panel("RADIO").child(log)
    }

    /// What to do next, until someone banked a pot in one of their first runs.
    pub(super) fn hint(&self) -> Option<String> {
        let game = &self.game;
        if self.screen != Screen::Run || !self.is_flying() {
            return None;
        }
        if !game.intruders.is_empty() && game.boss.is_none() && self.career.runs < 12 {
            return Some("FLY A JET INTO THE INTRUDER BEFORE IT TAKES SOMEONE".into());
        }
        let learning = self.career.runs < 3 && game.shift == 1 && game.score == 0;
        if !learning {
            return None;
        }
        if game.stats.landed > 0 && game.pot >= 1.0 {
            return Some(format!(
                "SPACE KEEPS THE {}. OR RISK IT: THE NEXT LANDING PAYS X{}",
                game.pot as u32, game.multiplier
            ));
        }
        if let Some(mine) = game.current().filter(|it| !it.cleared) {
            return Some(format!(
                "WASD TURNS {}. FLY IT THROUGH RING {}. THE DOTTED LANES LEAD THERE",
                mine.id,
                game.runways()[mine.runway].name
            ));
        }
        if let Some(waiting) = game.traffic.iter().find(|it| !it.cleared) {
            return Some(format!("PRESS {} TO TAKE OVER AIRCRAFT {0}", waiting.id));
        }
        let landing = game.traffic.first()?;
        Some(format!("{} LANDS BY ITSELF NOW", landing.id))
    }
}

/// Fuel as a short bar. An aircraft on final needs none.
fn fuel(aircraft: &Aircraft) -> TableCell {
    let (left, cleared) = (aircraft.fuel.max(0.0), aircraft.cleared);
    TableCell::custom(56.0, move |_, _| {
        let left = if cleared { 0.0 } else { left };
        Meter::new(left)
            .range(0, 45)
            .length(56.0)
            .om(MeterOm::new().scale(false))
            .into_any_element()
    })
}
