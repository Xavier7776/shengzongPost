use super::*;
use std::cell::RefCell;
type Route = [usize; 6];
type Point = (f64, f64);
const START: Route = [1, 2, 3, 4, 5, 6];
const P: [Point; 7] = [
    (1.0628003154, 2.7520665217),
    (0.1229987303, 1.3748125036),
    (1.7299276222, 3.1495783503),
    (2.8085647312, 2.3899745049),
    (2.2989134477, 1.348033331),
    (1.9787018121, 0.0781896115),
    (0.4967667224, 0.1466367987),
];
fn path(r: Route) -> [usize; 8] {
    let [a, b, c, d, e, f] = r;
    [0, a, b, c, d, e, f, 0]
}
fn dist(a: Point, b: Point) -> f64 {
    (b.0 - a.0).hypot(b.1 - a.1)
}
fn length(r: Route) -> f64 {
    path(r).windows(2).map(|w| dist(P[w[0]], P[w[1]])).sum()
}
fn swap(mut r: Route, a: usize, b: usize) -> Route {
    for n in &mut r {
        if *n == a {
            *n = b
        } else if *n == b {
            *n = a
        }
    }
    r
}
struct Game {
    route: Route,
    selected: usize,
    steps: Vec<(Route, usize, usize)>,
}
impl Default for Game {
    fn default() -> Self {
        Self {
            route: START,
            selected: 0,
            steps: vec![],
        }
    }
}
impl Game {
    fn hint(&self) -> Option<(usize, usize)> {
        [(2, 6), (3, 5)]
            .into_iter()
            .find(|&(a, b)| length(swap(self.route, a, b)) < 9.000001)
    }
    fn exchange(&mut self, a: usize, b: usize) {
        self.steps.push((self.route, a, b));
        self.route = swap(self.route, a, b);
        self.selected = 0
    }
    fn act(&mut self, id: &str) {
        match id {
            "again" => *self = Self::default(),
            "undo" => {
                if self.selected != 0 {
                    self.selected = 0
                } else if let Some((r, _, _)) = self.steps.pop() {
                    self.route = r
                }
            }
            "step" => {
                if self.steps.len() == 2 {
                    *self = Self::default()
                } else if let Some((a, b)) = self.hint() {
                    self.exchange(a, b)
                } else {
                    *self = Self::default();
                    self.exchange(2, 6)
                }
            }
            _ => {
                if let Ok(n @ 1..=6) = id.parse::<usize>()
                    && self.steps.len() < 2
                {
                    if self.selected == 0 {
                        self.selected = n
                    } else if self.selected == n {
                        self.selected = 0
                    } else {
                        self.exchange(self.selected, n)
                    }
                }
            }
        }
    }
    fn render(&self) {
        let d = length(self.route);
        let delta = d - length(START);
        let won = (d - 9.).abs() < 1e-7;
        let done = self.steps.len() == 2;
        for i in START {
            if let Some(pin) = find(&format!("#station{i}")) {
                let _ = pin.set_attribute("aria-pressed", &(self.selected == i).to_string());
                let _ = pin.set_attribute("aria-disabled", &done.to_string());
            }
        }
        caption("#d", &format!("{d:.2}"));
        caption("#goal", "目标　9 km");
        caption(
            "#delta",
            &if delta.abs() < 0.00001 {
                if self.route == START {
                    "初始航程".to_owned()
                } else {
                    "与初始相同".to_owned()
                }
            } else {
                format!(
                    "{} {:.2} km",
                    if delta < 0. { "省下" } else { "多飞" },
                    delta.abs()
                )
            },
        );
        if let Some(panel) = find("aside") {
            let _ = panel.class_list().toggle_with_force("won", won);
        }
        if let Some(track) = find("#track") {
            track.set_inner_html(
                &path(self.route)
                    .map(|n| {
                        if n == 0 {
                            "<b>仓</b>".into()
                        } else {
                            format!("<b>{n}</b>")
                        }
                    })
                    .join("<span>→</span>"),
            )
        }
        for (i, key) in ["#one", "#two"].into_iter().enumerate() {
            caption(
                key,
                &self
                    .steps
                    .get(i)
                    .map(|&(r, a, b)| {
                        let diff = length(swap(r, a, b)) - length(r);
                        format!(
                            "{a} ↔ {b}　{}{:.2}",
                            if diff > 0. { "+" } else { "−" },
                            diff.abs()
                        )
                    })
                    .unwrap_or_default(),
            )
        }
        if let Some(undo) = find("#undo") {
            let _ = undo.toggle_attribute_with_force(
                "disabled",
                self.selected == 0 && self.steps.is_empty(),
            );
        }
        caption(
            "#step",
            if done {
                "再挑战一次"
            } else if !self.steps.is_empty() && self.hint().is_none() {
                "从头演示第一步"
            } else {
                "演示一步"
            },
        );
        caption(
            "#note",
            &if self.selected > 0 {
                format!("已选 {} 号，请再选一站", self.selected)
            } else if won {
                "已找到最短路线！".into()
            } else if done {
                "还有更短的走法，撤销一步试试。".into()
            } else if !self.steps.is_empty() {
                format!("比出发时多飞 {:.2} 公里，还能换一次。", d - 12.)
            } else {
                "点选两个站点交换顺序，再点同一站可取消。".into()
            },
        );
        plot(self.route)
    }
}
thread_local! {
 static GAME:RefCell<Game>=RefCell::new(Game::default());
 static COURSE:Cell<[Point;8]>=const{Cell::new([(0.,0.);8])};
 static FLIGHT:Cell<Option<f64>>=const{Cell::new(None)};
 static FRAME:Closure<dyn FnMut(f64)>=Closure::new(frame);
}
fn pos(id: &str, (x, y): Point) {
    if let Some(el) = find(id) {
        let _ = el.set_attribute("style", &format!("left:{x}px;top:{y}px"));
    }
}
fn plot(r: Route) {
    let Some(map) = find("#map") else { return };
    let w = map.client_width() as f64;
    let h = map.client_height() as f64;
    let scale = ((w - 69.) / 3.1).min((h - 114.) / 2.69);
    let pins = P.map(|(a, b)| {
        (
            w / 2. + (1.614 - b) * scale,
            h / 2. + 5. + (1.466 - a) * scale,
        )
    });
    pos("#home", pins[0]);
    for n in START {
        pos(&format!("#station{n}"), pins[n])
    }
    if let Some(bar) = find("#scale") {
        let _ = bar.set_attribute("style", &format!("width:{scale}px"));
    }
    let course = path(r).map(|n| pins[n]);
    if COURSE.replace(course) != course {
        flight(None)
    }
    let points = course.map(|(x, y)| format!("{x},{y}")).join(" ");
    let mut arrows = String::new();
    for w in course.windows(2) {
        let [(x, y), (a, b)] = [w[0], w[1]];
        if dist(w[0], w[1]) > 62. {
            arrows.push_str(&format!(
                r#"<path transform="translate({} {}) rotate({})" d="M-3 -4L2 0 -3 4"/>"#,
                (x + a) / 2.,
                (y + b) / 2.,
                (b - y).atan2(a - x).to_degrees()
            ));
        }
    }
    if let Some(el) = find("#geo") {
        el.set_inner_html(&format!(r##"<g fill="none" stroke-linecap="round" stroke-linejoin="round"><polyline stroke="#fff" stroke-width="8" points="{points}"/><polyline stroke="#007859" stroke-width="4" points="{points}"/><g stroke="#007859" stroke-width="6">{arrows}</g><g stroke="white" stroke-width="2">{arrows}</g></g>"##))
    }
}
thread_local! {static RAF:Cell<i32>=const{Cell::new(0)};}
fn flight(start: Option<f64>) {
    let _ = win().cancel_animation_frame(RAF.get());
    FLIGHT.set(start);
    show("#craft", start.is_some());
    caption(
        "#fly span",
        if start.is_some() {
            "停止试飞"
        } else {
            "试飞路线"
        },
    );
    if let Some(b) = find("#fly") {
        let _ = b.set_attribute("aria-pressed", &start.is_some().to_string());
    }
    if let Some(t) = start {
        frame(t)
    }
}
fn frame(now: f64) {
    let Some(start) = FLIGHT.get() else { return };
    let f = ((now - start) / 7400.).max(0.);
    if f >= 1. {
        return flight(None);
    }
    let p = COURSE.get();
    let mut left = f * p.windows(2).map(|w| dist(w[0], w[1])).sum::<f64>();
    for w in p.windows(2) {
        let d = dist(w[0], w[1]);
        if left > d {
            left -= d;
            continue;
        }
        let t = if d <= 0.
            || win()
                .match_media("(prefers-reduced-motion:reduce)")
                .ok()
                .flatten()
                .is_some_and(|m| m.matches())
        {
            0.
        } else {
            left / d
        };
        let [(x, y), (a, b)] = [w[0], w[1]];
        pos("#craft", (x + (a - x) * t, y + (b - y) * t));
        break;
    }
    FRAME.with(|cb| {
        RAF.set(
            win()
                .request_animation_frame(cb.as_ref().unchecked_ref())
                .unwrap_or_default(),
        )
    })
}
pub fn init() -> Result<(), JsValue> {
    let map = find("#map").ok_or("地图加载失败")?;
    for n in START {
        let b = doc().create_element("button")?;
        b.set_class_name("pin");
        b.set_id(&format!("station{n}"));
        b.set_text_content(Some(&n.to_string()));
        b.set_attribute("aria-label", &format!("{n} 号站"))?;
        map.append_child(&b)?;
    }
    GAME.with_borrow(Game::render);
    let cb = Closure::<dyn FnMut()>::new(|| GAME.with_borrow(|g| plot(g.route)));
    let observer = web_sys::ResizeObserver::new(cb.as_ref().unchecked_ref())?;
    observer.observe(&map);
    cb.forget();
    listen(&doc(), "click", |e| {
        if let Some(b) = target(&e).and_then(|x| x.closest("button").ok().flatten()) {
            let id = b.id();
            if id == "fly" {
                flight(if FLIGHT.get().is_some() {
                    None
                } else {
                    win().performance().map(|p| p.now())
                });
                return;
            }
            GAME.with_borrow_mut(|g| {
                g.act(id.trim_start_matches("station"));
                g.render()
            })
        }
    })
}
#[test]
fn route_challenge() {
    let mut g = Game::default();
    assert!((length(g.route) - 12.).abs() < 1e-7);
    g.act("2");
    g.act("6");
    g.act("step");
    assert!((length(g.route) - 9.).abs() < 1e-7);
    g.act("undo");
    g.act("undo");
    assert_eq!(g.route, START);
}
