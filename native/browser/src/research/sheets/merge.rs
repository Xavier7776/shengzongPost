use super::*;
use serde::{Deserialize, Serialize};
type Pos = (u64, u64);
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Rect {
    start_row: u64,
    start_column: u64,
    end_row: u64,
    end_column: u64,
}
impl Rect {
    pub fn new((r, c): Pos, (y, x): Pos) -> Self {
        Self {
            start_row: r.min(y),
            end_row: r.max(y),
            start_column: c.min(x),
            end_column: c.max(x),
        }
    }
    pub fn first(self) -> Pos {
        (self.start_row, self.start_column)
    }
    pub fn last(self) -> Pos {
        (self.end_row, self.end_column)
    }
    pub fn contains(self, p: Pos) -> bool {
        (self.start_row..=self.end_row).contains(&p.0)
            && (self.start_column..=self.end_column).contains(&p.1)
    }
    pub fn intersects(self, b: Self) -> bool {
        self.start_row <= b.end_row
            && self.end_row >= b.start_row
            && self.start_column <= b.end_column
            && self.end_column >= b.start_column
    }
    fn clip(self, b: Self) -> Self {
        Self {
            start_row: self.start_row.max(b.start_row),
            end_row: self.end_row.min(b.end_row),
            start_column: self.start_column.max(b.start_column),
            end_column: self.end_column.min(b.end_column),
        }
    }
}
pub(super) fn ranges(sheet: &Value) -> impl Iterator<Item = Rect> + '_ {
    sheet["mergeData"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let r: Rect = serde_json::from_value(v.clone()).ok()?;
            (r.start_row <= r.end_row
                && r.start_column <= r.end_column
                && r.end_row < 1048576
                && r.end_column < 16384)
                .then_some(r)
        })
}
pub(super) fn visible(
    sheet: &Value,
    page: Rect,
) -> std::collections::HashMap<Pos, Option<(Pos, u64, u64)>> {
    let mut cells = std::collections::HashMap::new();
    for region in ranges(sheet).filter(|r| r.intersects(page)) {
        let cut = region.clip(page);
        let (r, c) = cut.first();
        let (y, x) = cut.last();
        if cells.contains_key(&(r, c)) {
            continue;
        }
        for a in r..=y {
            for b in c..=x {
                cells.insert((a, b), None);
            }
        }
        cells.insert((r, c), Some((region.first(), y - r + 1, x - c + 1)));
    }
    cells
}
pub(super) fn selection(b: &Book) -> Rect {
    Rect::new(b.pos, b.extent.unwrap_or(b.pos))
}
pub(super) fn highlight(b: &Book) {
    let sel = selection(b);
    let (r, c) = sel.first();
    let (y, x) = sel.last();
    caption(
        "#address",
        &if r == y && c == x {
            format!("{}{}", label(c), r + 1)
        } else {
            format!("{}{}:{}{}", label(c), r + 1, label(x), y + 1)
        },
    );
    for i in elements("#cells input[data-r]") {
        if let Some(p) = position(&i) {
            let selected = sel.contains(p);
            if selected != i.has_attribute("data-selected") {
                if selected {
                    let _ = i.set_attribute("data-selected", "");
                } else {
                    let _ = i.remove_attribute("data-selected");
                }
            }
        }
    }
}
fn position(i: &Element) -> Option<Pos> {
    Some((
        i.get_attribute("data-r")?.parse().ok()?,
        i.get_attribute("data-c")?.parse().ok()?,
    ))
}
pub(super) fn change(b: &mut Book, remove: bool) {
    let region = selection(b);
    let (r, c) = region.first();
    let (y, x) = region.last();
    let w = &b.snapshot["sheets"][&b.id];
    let Some(areas) = (if w["mergeData"].is_null() {
        Some(vec![])
    } else {
        w["mergeData"].as_array().cloned()
    }) else {
        return error("合并区域格式无效");
    };
    let mut out = vec![];
    for a in &areas {
        if let Ok(existing) = serde_json::from_value::<Rect>(a.clone())
            && existing.intersects(region)
        {
            if !remove {
                return error("请先取消已有合并");
            }
        } else {
            out.push(a.clone())
        }
    }
    if remove {
        if out.len() == areas.len() {
            return error("选区内没有合并单元格");
        }
    } else {
        if r == y && c == x {
            return error("请拖动或按住 Shift 选择多个单元格");
        }
        if (y - r + 1) * (x - c + 1) > 10000 {
            return error("一次最多合并一万个单元格");
        }
        let mut occupied = false;
        for row in r..=y {
            for col in c..=x {
                let cell = &w["cellData"][row.to_string()][col.to_string()];
                if controls::locked(cell) {
                    return error("选区内有只读单元格");
                }
                if (row, col) != (r, c) && (!cell["v"].is_null() || !cell["f"].is_null()) {
                    occupied = true
                }
            }
        }
        if occupied
            && !win()
                .confirm_with_message(
                    "合并后仅显示左上角内容，其他内容将隐藏，取消合并可恢复。继续吗？",
                )
                .unwrap_or(false)
        {
            return;
        }
        out.push(json!(region))
    }
    controls::remember(b);
    b.snapshot["sheets"][&b.id]["mergeData"] = json!(out);
    b.pos = (r, c);
    b.extent = None;
    controls::mark(b);
}
pub(super) fn init(cells: &Element) -> Outcome {
    listen(cells, "pointerdown", |e| {
        let Some(p) = e.dyn_ref::<web_sys::PointerEvent>() else {
            return;
        };
        if !p.is_primary() || p.button() != 0 {
            return;
        }
        let Some(pos) = target(&e).and_then(|i| position(&i)) else {
            return;
        };
        if !p.shift_key()
            && let Some(i) = target(&e).and_then(|v| v.dyn_into::<HtmlInputElement>().ok())
        {
            let _ = i.focus();
        }
        BOOK.with_borrow_mut(|b| {
            if p.shift_key() {
                e.prevent_default();
                b.extent = Some(pos)
            } else {
                b.pos = pos;
                b.extent = None
            }
            b.selecting = Some(p.pointer_id());
            highlight(b);
        })
    })?;
    listen(cells, "pointermove", |e| {
        let Some(p) = e.dyn_ref::<web_sys::PointerEvent>() else {
            return;
        };
        if p.buttons() & 1 == 0 || !BOOK.with_borrow(|b| b.selecting == Some(p.pointer_id())) {
            return;
        }
        let Some(pos) = doc()
            .element_from_point(p.client_x() as f32, p.client_y() as f32)
            .and_then(|i| position(&i))
        else {
            return;
        };
        BOOK.with_borrow_mut(|b| {
            if b.extent.unwrap_or(b.pos) != pos {
                e.prevent_default();
                b.extent = Some(pos);
                highlight(b)
            }
        })
    })?;
    for evt in ["pointerup", "pointercancel"] {
        listen(&win(), evt, |_| {
            BOOK.with_borrow_mut(|b| b.selecting = None)
        })?
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipped_merge_keeps_anchor() {
        let s = json!({"mergeData":[{"startRow":38,"endRow":41,"startColumn":0,"endColumn":1}]});
        let page = visible(&s, Rect::new((40, 0), (79, 25)));
        assert_eq!(page.len(), 4);
        assert_eq!(page[&(40, 0)], Some(((38, 0), 2, 2)));
        assert!(page[&(41, 0)].is_none());
        assert_eq!(json!(Rect::new((41, 1), (38, 0))), s["mergeData"][0]);
    }
}
