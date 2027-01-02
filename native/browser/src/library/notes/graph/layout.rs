use super::{HashMap, Point};

#[derive(Default)]
pub(super) struct Layout {
    pub nodes: Vec<(String, String, bool)>,
    pub points: HashMap<String, Point>,
    pub links: Vec<(String, String, bool)>,
    pub size: Point,
}

impl Layout {
    pub fn pack(groups: Vec<(&str, Vec<(&str, &str)>)>, compact: bool) -> Self {
        let mut out = Self::default();
        let columns = ((groups.len() as f64 / if compact { 3. } else { 1. })
            .sqrt()
            .ceil() as usize)
            .max(1);
        let sizes = |n: usize| {
            let rings = (((1 + n) as f64).sqrt() - 1.).ceil().max(1.);
            let w = match n {
                1 => 260.,
                2 if compact => 372.,
                2 => 520.,
                _ => rings * 400. + 170.,
            };
            let h = match n {
                1 | 2 if compact => 228.,
                1 | 2 => 310.,
                _ => rings * 250. + 112.,
            };
            (w, h)
        };
        let mut height = 0.;
        for row in groups.chunks(columns) {
            let w = row.iter().map(|(_, ns)| sizes(ns.len()).0).sum::<f64>();
            let h = row
                .iter()
                .map(|(_, ns)| sizes(ns.len()).1)
                .fold(0., f64::max);
            out.size.0 = out.size.0.max(w);
            let mut x = -w / 2.;
            for (folder, notes) in row {
                let hub = format!("folder:{folder}");
                let width = sizes(notes.len()).0;
                let cx = x + width / 2.;
                let cy = height
                    + h / 2.
                    + if notes.len() > 2 {
                        0.
                    } else if compact {
                        50.
                    } else {
                        70.
                    };
                out.nodes.push((
                    hub.clone(),
                    if folder.is_empty() {
                        "未分类"
                    } else {
                        folder
                    }
                    .to_string(),
                    true,
                ));
                out.points.insert(hub.clone(), (cx, cy));
                let mut remaining = notes.as_slice();
                let mut ring = 1;
                while !remaining.is_empty() {
                    let count = remaining.len().min(2 * ring + 1);
                    for (j, &(key, name)) in remaining[..count].iter().enumerate() {
                        let angle = j as f64 / count as f64 * std::f64::consts::TAU
                            - std::f64::consts::FRAC_PI_2
                            + (ring - 1) as f64 * 0.6;
                        let dx = if notes.len() == 2 {
                            (if j == 0 { -1. } else { 1. }) * if compact { 94. } else { 152. }
                        } else {
                            angle.cos() * ring as f64 * 200.
                        };
                        let dy = if notes.len() > 2 {
                            angle.sin() * ring as f64 * 125.
                        } else if compact {
                            -116.
                        } else {
                            -168.
                        };
                        out.nodes.push((
                            key.into(),
                            if name.is_empty() {
                                "未命名笔记"
                            } else {
                                name
                            }
                            .into(),
                            false,
                        ));
                        out.links.push((hub.clone(), key.into(), false));
                        out.points.insert(key.into(), (cx + dx, cy + dy));
                    }
                    remaining = &remaining[count..];
                    ring += 1;
                }
                x += width;
            }
            height += h;
        }
        out.size = (out.size.0.max(1.), height.max(1.));
        for point in out.points.values_mut() {
            point.1 -= height / 2.
        }
        out
    }
    pub fn shifted(&self, key: &str, offset: &HashMap<String, Point>) -> Point {
        let (x, y) = self.points[key];
        let (dx, dy) = offset.get(key).copied().unwrap_or_default();
        (x + dx, y + dy)
    }
}

pub(super) struct Follower {
    key: String,
    weight: f64,
    start: Point,
    relative: Point,
    position: Point,
    velocity: Point,
}
pub(super) fn followers(key: &str, map: &Layout, offset: &HashMap<String, Point>) -> Vec<Follower> {
    let mut weights = HashMap::from([(key, 1f64)]);
    for _ in 0..2 {
        let prev = weights.clone();
        for (a, b, strong) in &map.links {
            for (from, to, w) in [
                (a, b, if *strong { 0.52 } else { 0.68 }),
                (b, a, if *strong { 0.52 } else { 0.35 }),
            ] {
                if let Some(s) = prev.get(from.as_str()) {
                    let v = weights.entry(to.as_str()).or_default();
                    *v = v.max(s * w);
                }
            }
        }
    }
    let root = map.shifted(key, offset);
    weights
        .into_iter()
        .filter(|(k, _)| *k != key)
        .map(|(k, weight)| {
            let (x, y) = map.shifted(k, offset);
            Follower {
                key: k.to_owned(),
                weight,
                start: offset.get(k).copied().unwrap_or_default(),
                relative: (x - root.0, y - root.1),
                position: (0., 0.),
                velocity: (0., 0.),
            }
        })
        .collect()
}
impl Follower {
    pub fn key(&self) -> &str {
        &self.key
    }
    pub fn step(
        &mut self,
        delta: Point,
        elapsed: f64,
        instant: bool,
        offset: &mut HashMap<String, Point>,
    ) -> bool {
        let w = self.weight;
        let x = self.relative.0 - delta.0 * (1. - w);
        let y = self.relative.1 - delta.1 * (1. - w);
        let distance = (x / 166.).hypot(y / 94.);
        let repel = if distance > 0. && distance < 1. {
            1. / distance - 1.
        } else {
            0.
        };
        let dt = elapsed.clamp(0., 32.) / 1000.;
        let steps = (dt * 120.).ceil().max(1.) as usize;
        let h = dt / steps as f64;
        let mut active = false;
        for (pos, speed, target) in [
            (
                &mut self.position.0,
                &mut self.velocity.0,
                delta.0 * w + x * repel,
            ),
            (
                &mut self.position.1,
                &mut self.velocity.1,
                delta.1 * w + y * repel + if distance == 0. { 94. } else { 0. },
            ),
        ] {
            for _ in 0..steps {
                *speed += ((target - *pos) * 420. - 34. * *speed) * h;
                *pos += *speed * h;
            }
            if instant || ((*pos - target).abs() < 0.1 && speed.abs() < 1.) {
                *pos = target;
                *speed = 0.
            } else {
                active = true
            }
        }
        offset.insert(
            self.key.clone(),
            (
                self.start.0 + self.position.0,
                self.start.1 + self.position.1,
            ),
        );
        active
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_rings_and_mobile_spacing() {
        let groups = vec![
            ("Rust", vec![("a", "A"), ("b", "B")]),
            ("", vec![("c", "")]),
        ];
        let wide = Layout::pack(groups.clone(), false);
        assert_eq!(wide.size, (780., 310.));
        assert_eq!(wide.points["a"], (-282., -98.));
        let narrow = Layout::pack(groups, true);
        assert_eq!(narrow.size, (372., 456.));
        assert_eq!(narrow.points["b"], (94., -180.));
        let mut offsets = HashMap::new();
        let mut following = followers("folder:Rust", &wide, &offsets);
        assert_eq!(following.len(), 2);
        for f in &mut following {
            f.step((20., 0.), 16., true, &mut offsets);
        }
        assert!((offsets["a"].0 - 13.6).abs() < 0.001);
    }
}
