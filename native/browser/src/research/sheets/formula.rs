//! Evaluate shared references using the same parser as ordinary formulas.
//! Array children are transient. Only formula anchors belong in a saved workbook.
use super::*;
use ironcalc_base::{Model, cell::CellValue, types::CellType};
pub(super) fn calculate(book: &mut Value, rename: Option<(&str, &str)>) -> Result<Spills, String> {
    let mut m = Model::new_empty("研究表格", "en", "UTC", "en")?;
    let keys = book["sheetOrder"]
        .as_array()
        .ok_or("工作表无效")?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if keys.len() > 100 {
        return Err("工作表数量超限".into());
    }
    for (i, k) in keys.iter().enumerate() {
        let name = book["sheets"][k]["name"].as_str().unwrap_or(k);
        if i == 0 {
            m.rename_sheet_by_index(0, name)?
        } else {
            m.add_sheet(name)?
        }
    }
    let mut formulas = Vec::new();
    for (idx, k) in keys.iter().enumerate() {
        let sheet = idx as u32;
        let mut anchors = std::collections::HashMap::new();
        let mut followers = Vec::new();
        let grid = &book["sheets"][k]["cellData"];
        for (r, row) in grid.as_object().into_iter().flatten() {
            let Some(y) = r.parse::<i32>().ok().filter(|n| (0..1_048_576).contains(n)) else {
                continue;
            };
            for (c, cell) in row.as_object().into_iter().flatten() {
                let Some(x) = c.parse::<i32>().ok().filter(|n| (0..16384).contains(n)) else {
                    continue;
                };
                let (r, c) = (y + 1, x + 1);
                let group = cell
                    .get("si")
                    .filter(|v| v.as_str().is_some_and(|s| !s.is_empty()) || v.is_number());
                if let Some(f) = cell["f"].as_str().filter(|s| !s.is_empty()) {
                    if f.len() > 8192
                        || f.matches('(').count() > 128
                        || f.chars().filter(|x| "+-/*^&".contains(*x)).count() > 256
                    {
                        return Err("公式过长或嵌套过深".into());
                    }
                    let valid = m
                        .update_cell_with_formula(sheet, r, c, f.to_string())
                        .is_ok();
                    if let Some(id) = group {
                        // A malformed group with two anchors has no unambiguous origin.
                        // Evaluate explicit formulas normally and flag only unresolved followers.
                        anchors
                            .entry(id.to_string())
                            .and_modify(|v| *v = None)
                            .or_insert(valid.then_some((r, c)));
                    }
                    formulas.push((sheet, r, c, valid, None));
                } else if let Some(id) = group {
                    followers.push((r, c, id.to_string()));
                } else if cell["t"] == 3 {
                    m.update_cell_with_bool(sheet, r, c, cell["v"] == 1 || cell["v"] == true)?;
                } else if let Some(n) = cell["v"].as_f64() {
                    m.update_cell_with_number(sheet, r, c, n)?
                } else if let Some(s) = cell["v"]
                    .as_str()
                    .or_else(|| cell["p"]["body"]["dataStream"].as_str())
                {
                    m.update_cell_with_text(sheet, r, c, s)?;
                }
            }
        }
        // Resolve after loading all anchors. JSON object order is not numeric row order.
        for (r, c, id) in followers {
            let expanded = anchors
                .get(&id)
                .copied()
                .flatten()
                .and_then(|(sr, sc)| m.extend_to(sheet, sr, sc, r, c).ok());
            let f = expanded.as_deref().unwrap_or("=#REF!");
            m.update_cell_with_formula(sheet, r, c, f.to_owned())?;
            formulas.push((sheet, r, c, true, expanded));
        }
    }
    if let Some((id, name)) = rename {
        let i = keys.iter().position(|k| k == id).ok_or("工作表不存在")?;
        m.rename_sheet_by_index(i as u32, name)?;
    }
    m.evaluate();
    let mut spills = Spills::new();
    for pos in m.get_all_cells() {
        let (i, r, c) = (pos.index, pos.row, pos.column);
        let key = &keys[i as usize];
        let orig = &book["sheets"][key]["cellData"][(r - 1).to_string()][(c - 1).to_string()];
        if ["v", "f", "p", "si"].iter().all(|k| orig[*k].is_null()) {
            let text = m.get_formatted_cell_value(i, r, c)?;
            if !text.is_empty() {
                spills
                    .entry(key.clone())
                    .or_default()
                    .insert(((r - 1) as u64, (c - 1) as u64), text);
            }
        }
    }
    for (i, r, c, valid, expanded) in formulas {
        let cell = &mut book["sheets"][&keys[i as usize]]["cellData"][(r - 1).to_string()]
            [(c - 1).to_string()];
        let (t, v) = if !valid {
            (4, json!("#VALUE!"))
        } else {
            match m.get_cell_value_by_index(i, r, c)? {
                CellValue::Number(n) if n.fract() == 0. && n.abs() < 9e15 => (2, json!(n as i64)),
                CellValue::Number(n) => (2, json!(n)),
                CellValue::Boolean(v) => (3, json!(u8::from(v))),
                CellValue::String(s)
                    if matches!(m.get_cell_type(i, r, c)?, CellType::ErrorValue) =>
                {
                    (4, json!(s))
                }
                CellValue::String(s) => (1, json!(s)),
                CellValue::None => (1, json!("")),
            }
        };
        if let Some(f) = expanded {
            cell["f"] = json!(f);
        }
        if cell["f"].as_str().is_some_and(|s| !s.is_empty())
            && let Some(obj) = cell.as_object_mut()
        {
            obj.remove("si");
        }
        if rename.is_some()
            && valid
            && cell.get("si").is_none()
            && !matches!(v.as_str(), Some("#ERROR!" | "#NAME?" | "#N/IMPL!"))
            && let Some(f) = m.get_cell_formula(i, r, c)?
        {
            cell["f"] = json!(f)
        }
        cell["t"] = json!(t);
        cell["v"] = v;
    }
    Ok(spills)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_and_spills() {
        let mut b = json!({"sheetOrder":["x"],"sheets":{"x":{"name":"Data","cellData":{"0":{"0":{"v":4},"1":{"f":"=A1+$A$1","si":"g"},"2":{"f":"=NO_SUCH(9)","v":99},"3":{"f":"=UNIQUE(A1:A2)"}},"1":{"0":{"v":6},"1":{"si":"g","s":"accent","v":112}}}}}});
        let spills = calculate(&mut b, None).unwrap();
        let g = &mut b["sheets"]["x"]["cellData"];
        assert_eq!(g["1"]["1"]["v"], 10);
        assert_eq!(g["1"]["1"]["s"], "accent");
        assert!(g["1"]["1"]["si"].is_null());
        assert_eq!(g["0"]["2"]["t"], 4);
        assert_eq!(spills["x"][&(1, 3)], "6");
        assert!(g["1"]["3"].is_null());
        g["1"]["0"]["v"] = json!(10);
        calculate(&mut b, None).unwrap();
        assert_eq!(b["sheets"]["x"]["cellData"]["1"]["1"]["v"], 14);
    }
    #[test]
    fn broken_group_does_not_freeze_other_formulas() {
        let mut b = json!({"sheetOrder":["s"],"sheets":{"s":{"name":"Data","cellData":{"0":{"0":{"si":"missing","v":99},"1":{"f":"=2+3","v":4},"2":{"f":"=IFERROR(A1,8)"}}}}}});
        calculate(&mut b, None).unwrap();
        let row = &b["sheets"]["s"]["cellData"]["0"];
        assert_eq!(row["0"]["v"], "#REF!");
        assert_eq!(row["0"]["si"], "missing");
        assert_eq!(row["1"]["v"], 5);
        assert_eq!(row["2"]["v"], 8);
    }
    #[test]
    fn lookup_logic_criteria_and_cross_sheet() {
        let mut b = json!({"sheetOrder":["a","b"],"sheets":{"a":{"name":"源数据","cellData":{"0":{"0":{"v":"甲"},"1":{"v":3}},"1":{"0":{"v":"乙"},"1":{"v":8}}}},"b":{"name":"对比","cellData":{"0":{
        "0":{"f":"=SUMIFS('源数据'!B1:B2,'源数据'!A1:A2,\"甲\")"},
        "1":{"f":"=IF(A1=3,VLOOKUP(\"乙\",'源数据'!$A$1:$B$2,2,FALSE),1/0)"},
        "2":{"f":"=INDEX(A1:B1,1,MATCH(8,A1:B1,0))"},
        "3":{"f":"=IFERROR(1/0,\"缺失\")"},
        "4":{"f":"=COUNTIF(A1:C1,\">4\")"},
        "5":{"f":"=ROUND(AVERAGE(A1:C1),2)"},
        "6":{"f":"=H1"},"7":{"f":"=G1"},
        "8":{"f":"=AND(A1>0,B1<10)"}
        }}}}});
        calculate(&mut b, Some(("a", "数据表"))).unwrap();
        b["sheets"]["a"]["name"] = json!("数据表");
        calculate(&mut b, None).unwrap();
        let row = &b["sheets"]["b"]["cellData"]["0"];
        for (i, v) in [
            json!(3),
            json!(8),
            json!(8),
            json!("缺失"),
            json!(2),
            json!(6.33),
        ]
        .iter()
        .enumerate()
        {
            assert_eq!(&row[i.to_string()]["v"], v, "{row}")
        }
        assert_eq!(row["6"]["t"], 4);
        assert_eq!(row["8"]["t"], 3);
    }
}
