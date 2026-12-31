//! The browser, plan assistant and nightly job use the same deterministic calendar.
//! Input dates are already China calendar dates. No clock or time-zone API is used.
use crate::Reply;
use chrono::{Datelike, Days, Months, NaiveDate as Date};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap as Map, BTreeSet as Set};

#[derive(Deserialize)]
struct Unit {
    id: String,
    title: String,
    track: String,
    phase: u32,
    minutes: i32,
    reviewable: bool,
    ai: bool,
    requires: Vec<String>,
}
#[derive(Deserialize)]
struct Carry {
    id: String,
    title: Option<String>,
    minutes: i32,
    practice: Option<bool>,
}
#[derive(Deserialize)]
struct Extra {
    title: String,
    minutes: i32,
}
#[derive(Deserialize)]
struct Settings {
    focus: String,
    mode: String,
    minutes: Option<i32>,
    extra: Option<Extra>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Plan {
    start_date: Date,
    weekday_minutes: i32,
    weekend_minutes: i32,
    sunday_rest: bool,
    days: Map<Date, Settings>,
    #[serde(default)]
    pauses: Map<Date, Vec<Carry>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    #[serde(default)]
    id: String,
    planned_date: Option<Date>,
    date: Date,
    recorded_at: u64,
    title: String,
    track: String,
    outcome: String,
    minutes: i32,
}
#[derive(Deserialize)]
struct Input {
    plan: Plan,
    catalog: Vec<Unit>,
    first: Date,
    last: Date,
    today: Date,
    records: Vec<Record>,
}
struct Progress {
    stage: usize,
    due: Date,
    rank: u8,
    last: Date,
}
struct Deferred<'a> {
    id: String,
    title: &'a str,
    unit: Option<&'a Unit>,
    minutes: i32,
    practice: Option<bool>,
}

fn month(start: Date, day: Date) -> u32 {
    if day < start {
        return 0;
    }
    (1..6).find(|&i| day < start + Months::new(i)).unwrap_or(6)
}

pub fn schedule(input: &Value) -> Reply {
    let Input {
        plan,
        catalog,
        first,
        last,
        today,
        records,
    } = serde_json::from_value(input.clone()).map_err(|_| "学习计划格式错误")?;
    let monday = first - Days::new(first.weekday().num_days_from_monday().into());
    let start = first.min(if monday > today + Months::new(6) {
        monday
    } else {
        today
    });
    let by_id: Map<_, _> = catalog.iter().map(|u| (u.id.as_str(), u)).collect();
    // Older web and Android records use the original recall title.
    let mut by_title = Map::new();
    for u in &catalog {
        by_title.insert(u.title.clone(), u);
        if u.article().is_some()
            && let Some(base) = u.title.strip_suffix(" · 自测")
        {
            by_title.insert(format!("{base} · 复述"), u);
        }
    }
    // A forecast completion spends time on the actual day. Only its original
    // custom slot is consumed, even if other dates carry the same title.
    let mut prepaid = Set::new();
    let mut history: Vec<_> = records.iter().enumerate().collect();
    history.sort_by_key(|(_, r)| (r.date, r.recorded_at));
    let mut events = history.into_iter().peekable();
    let mut pauses = plan.pauses.iter().peekable();
    let mut deferred = Vec::<Deferred>::new();
    let mut progress: Map<&str, Progress> = Map::new();
    let mut allocated = Map::new();
    let mut days = Vec::new();
    let default = Settings {
        mode: "normal".into(),
        focus: "balanced".into(),
        minutes: None,
        extra: None,
    };

    for date in start.iter_days().take_while(|&d| d <= last) {
        let mut completed = Vec::new();
        let mut quiz_due = Map::new();
        let mut spent = 0;
        let mut java = 0;
        let mut used = Set::new();
        let settings = plan.days.get(&date).unwrap_or(&default);
        let mut custom_done = false;
        // Interleave real completions with pauses in chronological order.
        loop {
            let through = events.peek().map_or(date, |(_, r)| r.date.min(date));
            while let Some((origin, items)) = pauses.next_if(|(origin, _)| **origin <= through) {
                for item in items {
                    // Previously paused plans may still contain a retired article lab.
                    if item.id.starts_with("java-") && item.id.ends_with("-lab") {
                        continue;
                    }
                    let unit = by_id.get(item.id.as_str()).copied();
                    let id = if item.id == "custom" {
                        format!("custom:{origin}")
                    } else {
                        item.id.clone()
                    };
                    let Some(title) = unit.map(|u| u.title.as_str()).or(item.title.as_deref())
                    else {
                        continue;
                    };
                    if !title.is_empty() && !deferred.iter().any(|d| d.id == id) {
                        deferred.push(Deferred {
                            id,
                            title,
                            unit,
                            minutes: item.minutes,
                            practice: item.practice,
                        });
                    }
                }
            }
            let Some((index, r)) = events.next_if(|(_, r)| r.date <= date) else {
                break;
            };
            let unit = by_title.get(r.title.as_str()).copied();
            let planned = r
                .planned_date
                .or_else(|| {
                    r.id.strip_prefix("web:early_")?
                        .split_once('_')?
                        .0
                        .parse::<Date>()
                        .ok()
                })
                .filter(|&day| day > r.date && day.signed_duration_since(r.date).num_days() <= 3);
            if let Some(day) = planned {
                prepaid.insert((day, r.title.as_str()));
            }
            if date == r.date {
                completed.push(index);
                spent += r.minutes;
                if r.track == "backend" {
                    java += r.minutes
                }
                if let Some(u) = unit {
                    used.insert(u.id.clone());
                }
                custom_done |= planned.is_none()
                    && settings
                        .extra
                        .as_ref()
                        .is_some_and(|extra| extra.title == r.title);
            }
            if let Some(i) = deferred
                .iter()
                .position(|d| unit.is_some_and(|u| u.id == d.id))
            {
                deferred.remove(i);
            } else if (unit.is_none() || r.track == "other")
                && let Some(i) = deferred
                    .iter()
                    .position(|d| d.unit.is_none() && d.title == r.title)
            {
                deferred.remove(i);
            }
            if let Some(u) = unit {
                let id = u.id.as_str();
                let previous = progress.get(id).map_or(0, |p| p.stage);
                let mut rank = match r.outcome.as_str() {
                    "independent" => 2,
                    "hinted" => 1,
                    _ => 0,
                };
                let current_quiz = u.article().is_some() && r.title == u.title;
                let (stage, gap) = if current_quiz {
                    // Multiple chapter questions on one date count as one review.
                    if let Some(p) = progress.get(id).filter(|p| p.last == r.date) {
                        rank = rank.min(p.rank);
                        if rank == 2 {
                            if r.date == date {
                                quiz_due.insert(id, p.due);
                            }
                            continue;
                        }
                    }
                    match rank {
                        2 => ((previous + 1).min(3), [3, 7, 21, 30][previous]),
                        1 => (0, 2),
                        _ => (0, 1),
                    }
                } else if rank == 2 {
                    ((previous + 1).min(3), [1, 3, 7, 21][previous])
                } else {
                    (0, 1)
                };
                if current_quiz && r.date == date {
                    quiz_due.insert(u.id.as_str(), date + Days::new(gap));
                }
                progress.insert(
                    id,
                    Progress {
                        stage,
                        rank,
                        due: r.date + Days::new(gap),
                        last: r.date,
                    },
                );
                allocated.remove(id);
            }
        }
        let phase = month(plan.start_date, date);
        if date < first && phase == 0 {
            continue;
        }
        let weekday = date.weekday().number_from_monday();
        let weekend = weekday >= 6;
        let sunday = weekday == 7 && plan.sunday_rest;
        let paused = plan.pauses.contains_key(&date);
        let regular = settings.minutes.unwrap_or(if weekend {
            plan.weekend_minutes
        } else {
            plan.weekday_minutes
        });
        let busy = settings.mode == "busy";
        let budget = if paused || sunday || settings.mode == "rest" {
            0
        } else if busy {
            regular.min(30)
        } else {
            regular
        };
        let mut day = Day {
            catalog: &catalog,
            progress: &progress,
            allocated: &allocated,
            deferred: &deferred,
            used,
            date,
            phase,
            remaining: budget - spent,
            tasks: Vec::new(),
            due: 0,
        };
        if phase > 0 {
            custom_done |= settings
                .extra
                .as_ref()
                .is_some_and(|e| prepaid.contains(&(date, e.title.as_str())));
            day.reviews(budget > 0);
            if budget > 0 {
                day.fill(settings, custom_done, weekend, java);
            }
        }
        // A suggestion is optional. Only an actual record may change the forecast.
        let mut suggestion = None;
        if date == today && phase > 0 && budget > 0 && !completed.is_empty() && day.tasks.is_empty()
        {
            let mut counts = Map::new();
            for &i in &completed {
                let r = &records[i];
                let track = by_title
                    .get(&r.title)
                    .map_or(r.track.as_str(), |u| u.label());
                *counts.entry(track).or_insert(0) += 1;
            }
            suggestion = day.suggest(&settings.focus, &counts);
        }
        let due = day.due;
        let tasks = day.tasks;
        if date >= today {
            for t in &tasks {
                if let Some(id) = t["id"].as_str().filter(|s| *s != "custom") {
                    allocated.insert(id.to_owned(), date);
                }
            }
        }
        if date >= first {
            days.push(
                json!([date,{"stage":phase,"sundayRest":sunday,"budget":budget,"paused":paused,
                "customDone":custom_done,"spent":spent,"dueCount":due,"tasks":tasks,"completed":completed,"quizDue":quiz_due,"suggestion":suggestion}]),
            );
        }
    }
    Ok(Value::Array(days))
}

struct Day<'a> {
    catalog: &'a [Unit],
    progress: &'a Map<&'a str, Progress>,
    allocated: &'a Map<String, Date>,
    deferred: &'a [Deferred<'a>],
    used: Set<String>,
    date: Date,
    phase: u32,
    remaining: i32,
    tasks: Vec<Value>,
    due: usize,
}

impl Unit {
    fn read(&self) -> Option<&str> {
        self.id
            .strip_suffix("-read")
            .filter(|s| s.starts_with("java-"))
    }
    fn article(&self) -> Option<&str> {
        self.id
            .strip_suffix("-recall")
            .filter(|s| s.starts_with("java-"))
    }
    fn label(&self) -> &str {
        if self.ai { "ai" } else { &self.track }
    }
}

impl<'a> Day<'a> {
    fn unavailable(&self, id: &str) -> bool {
        self.used.contains(id) || self.allocated.contains_key(id)
    }
    fn held(&self, id: &str) -> bool {
        self.deferred.iter().any(|d| d.id == id)
    }
    fn missing(&self, id: &str) -> bool {
        self.progress.get(id).is_none_or(|p| p.rank != 2)
    }
    fn blocked(&self, u: &Unit) -> bool {
        // A forecast is not evidence of understanding. Wait for a successful
        // read on an earlier day, including when restoring a deferred quiz.
        if let Some(base) = u.article() {
            return self
                .progress
                .get(format!("{base}-read").as_str())
                .is_none_or(|p| p.rank == 0 || p.last >= self.date);
        }
        if let Some(base) = u.read() {
            return self
                .progress
                .contains_key(format!("{base}-recall").as_str());
        }
        u.requires.iter().any(|id| self.missing(id))
    }
    fn add(&mut self, u: &Unit, minutes: i32, review: bool, practice: bool) -> bool {
        if self.used.contains(&u.id)
            || (!practice && self.allocated.contains_key(&u.id))
            || (!review && (self.held(&u.id) || minutes > self.remaining))
            || minutes <= 0
        {
            return false;
        }
        self.used.insert(u.id.clone());
        self.tasks.push(
            json!({"id":u.id,"title":u.title,"track":u.label(),"minutes":minutes,
            "review":review,"practice":practice}),
        );
        self.remaining -= minutes;
        true
    }
    fn available(&self, focus: &str) -> Vec<&'a Unit> {
        let mut units: Vec<_> = self
            .catalog
            .iter()
            .filter(|u| {
                u.phase <= self.phase
                    && if focus == "ai" {
                        u.ai
                    } else {
                        u.track == focus
                    }
            })
            .collect();
        units.sort_by_key(|u| {
            if u.article().is_some() && !self.blocked(u) {
                0
            } else if focus != "hardware" && u.phase == self.phase {
                1
            } else {
                u.phase + 1
            }
        });
        units
    }
    fn fresh(&mut self, focus: &str, minutes: Option<i32>, fit: bool, core: bool) -> bool {
        let units = self.available(focus);
        let room = self.remaining;
        let duration =
            |u: &Unit| minutes.unwrap_or(if fit { u.minutes.min(room) } else { u.minutes });
        for u in &units {
            if (core && u.ai)
                || self.blocked(u)
                || self
                    .progress
                    .get(u.id.as_str())
                    .is_some_and(|p| u.reviewable || p.rank != 0)
            {
                continue;
            }
            if self.add(u, duration(u), false, false) {
                return true;
            }
        }
        if focus != "hardware" {
            return false;
        }
        let needs: Set<_> = units
            .iter()
            .filter(|u| !self.unavailable(&u.id) && !self.progress.contains_key(u.id.as_str()))
            .flat_map(|u| &u.requires)
            .filter(|s| self.missing(s))
            .collect();
        units
            .iter()
            .any(|u| needs.contains(&u.id) && self.add(u, duration(u), false, false))
    }
    fn suggest(&self, focus: &str, counts: &Map<&str, usize>) -> Option<Value> {
        // Never pull a future test or spaced review forward. Prefer the day's
        // focus, then less practiced subjects, keeping curriculum order for ties.
        let unit = self
            .catalog
            .iter()
            .filter(|u| {
                u.article().is_none()
                    && !self.unavailable(&u.id)
                    && !self.held(&u.id)
                    && !self.blocked(u)
                    && !self.progress.contains_key(u.id.as_str())
            })
            .min_by_key(|u| {
                (
                    u.phase.saturating_sub(self.phase),
                    u.label() != focus,
                    counts.get(u.label()).copied().unwrap_or(0),
                    !u.ai,
                    u.phase != self.phase,
                )
            })?;
        Some(json!({"id":unit.id,"title":unit.title,"minutes":unit.minutes,"track":unit.label()}))
    }
    fn repeat(&mut self, minutes: i32) -> bool {
        let candidate = self
            .available("algorithm")
            .into_iter()
            .filter(|u| !self.unavailable(&u.id) && !self.held(&u.id))
            .filter_map(|u| {
                self.progress
                    .get(u.id.as_str())
                    .filter(|p| p.last < self.date)
                    .map(|p| (u, p))
            })
            .min_by_key(|(_, p)| (p.rank, p.last));
        candidate.is_some_and(|(u, _)| self.add(u, minutes, false, true))
    }
    fn algorithm(&mut self, minutes: Option<i32>) -> bool {
        (self.phase >= 5 && self.repeat(minutes.unwrap_or(30)))
            || self.fresh("algorithm", minutes, false, false)
    }
    fn practice(&mut self, focus: &str, limit: i32, core: bool) -> bool {
        let cutoff = self.date - Days::new(7);
        let candidate = self
            .available(focus)
            .into_iter()
            .filter(|u| {
                !(core && u.ai
                    || self.used.contains(&u.id)
                    || self.held(&u.id)
                    || self.blocked(u)
                    || u.article().is_some()
                    || u.id.ends_with("-read"))
            })
            .filter(|u| {
                limit
                    >= match u.track.as_str() {
                        "backend" => 10,
                        "algorithm" => 20,
                        _ => 30,
                    }
            })
            .filter_map(|u| {
                self.allocated
                    .get(&u.id)
                    .copied()
                    .or_else(|| self.progress.get(u.id.as_str()).map(|p| p.last))
                    .filter(|&last| last <= cutoff)
                    .map(|last| (u, last))
            })
            .min_by_key(|(_, last)| *last);
        candidate.is_some_and(|(u, _)| self.add(u, limit.min(u.minutes), false, true))
    }
    // An intentionally empty day stays empty. On a study day, even after
    // the budget is spent, every due item stays available until recorded.
    fn reviews(&mut self, active: bool) {
        let mut due: Vec<_> = self
            .catalog
            .iter()
            .filter(|u| u.reviewable && !self.unavailable(&u.id))
            .filter_map(|u| {
                if let Some(p) = self.progress.get(u.id.as_str()) {
                    return (p.due <= self.date).then_some((u, p.due, p.stage));
                }
                // The first test is due the day after a completed lesson, even
                // when a short day or another focus would crowd out new units.
                let base = u.article()?;
                let read = self.progress.get(format!("{base}-read").as_str())?;
                (read.rank > 0 && read.last < self.date).then_some((u, read.last + Days::new(1), 0))
            })
            .collect();
        due.sort_by_key(|&(_, date, stage)| (date, stage));
        self.due = due.len();
        if !active {
            return;
        }
        for (u, _, _) in due {
            let minutes = if u.article().is_some() && self.remaining >= 10 {
                self.remaining.min(15)
            } else {
                15
            };
            self.add(u, minutes, true, false);
        }
    }
    fn fill(&mut self, options: &Settings, custom_done: bool, weekend: bool, java: i32) {
        if let Some(extra) = options.extra.as_ref().filter(|_| !custom_done) {
            self.tasks.push(json!({"id":"custom","track":"balanced","minutes":extra.minutes,"title":extra.title,"review":false}));
            self.remaining -= extra.minutes;
        }
        if self.remaining <= 0 {
            return;
        }
        for item in self.deferred {
            if item.minutes > self.remaining
                || self.unavailable(&item.id)
                || item
                    .unit
                    .is_some_and(|u| u.phase > self.phase || self.blocked(u))
            {
                continue;
            }
            if item.unit.is_none() && self.tasks.iter().any(|t| t["title"] == item.title) {
                continue;
            }
            let mut task = json!({"id":item.id,"title":item.title,"minutes":item.minutes,"review":false,
                "track":item.unit.map_or("balanced",Unit::label),"deferred":true});
            if let Some(v) = item.practice {
                task["practice"] = v.into()
            }
            self.used.insert(item.id.clone());
            self.tasks.push(task);
            self.remaining -= item.minutes;
        }

        let focus = options.focus.as_str();
        let busy = options.mode == "busy";
        if focus != "balanced" {
            let short = busy.then_some(if focus == "algorithm" { 20 } else { 10 });
            let min = match focus {
                "algorithm" => 20,
                "hardware" | "project" => 30,
                _ => 10,
            };
            if busy || self.remaining >= min {
                if focus == "algorithm" {
                    self.algorithm(short.or(Some(self.remaining.min(30))));
                } else {
                    self.fresh(focus, short, true, focus == "backend");
                }
            }
        }
        if busy {
            if focus != "backend" {
                self.fresh("backend", Some(10), false, false);
            }
            if focus != "algorithm" && (self.due == 0 || self.remaining >= 20) {
                self.algorithm(Some(20));
            }
        } else if weekend {
            let planned: i32 = self
                .tasks
                .iter()
                .filter(|t| t["track"] == "backend")
                .filter_map(|t| t["minutes"].as_i64())
                .map(|v| v as i32)
                .sum();
            let slot = self.remaining.min(30 - java - planned);
            if slot >= 10 && !self.fresh("backend", Some(slot), false, true) {
                self.practice("backend", slot, true);
            }
            if focus != "hardware" && self.remaining >= 30 {
                self.fresh("hardware", None, true, false);
            }
            if focus != "algorithm" && self.remaining >= 20 {
                self.algorithm(Some(self.remaining.min(30)));
            }
            if focus != "project" && self.remaining >= 30 {
                self.fresh("project", None, true, false);
            }
        } else {
            if focus != "algorithm" {
                self.algorithm(None);
            }
            if focus != "backend" {
                self.fresh("backend", None, false, false);
            }
            if !self.fresh("algorithm", None, false, false) && self.phase >= 5 {
                self.repeat(30);
            }
        }
        if !weekend && (10..30).contains(&self.remaining) && !busy {
            self.fresh("backend", Some(self.remaining), false, false);
        }
        if self.tasks.is_empty() && self.remaining >= 10 {
            let directions: &[&str] = if weekend {
                &["hardware", "project", "algorithm"]
            } else {
                &["backend", "algorithm"]
            };
            if focus != "balanced" && self.practice(focus, self.remaining, false) {
                return;
            }
            for direction in directions {
                if self.practice(direction, self.remaining, false) {
                    break;
                }
            }
        }
    }
}
