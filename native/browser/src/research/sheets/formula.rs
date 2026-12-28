//! Compute on a transient model. Only cache fields on supported formulas are
//! copied back, leaving the source Univer workbook, rich cells and styles intact.
use super::*;
use ironcalc_base::{Model, cell::CellValue, types::CellType};
pub(super) fn calculate(book: &mut Value, rename: Option<(&str, &str)>) -> Result<(), String> {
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
                if let Some(f) = cell["f"].as_str().filter(|_| cell["si"].is_null()) {
                    if f.len() > 8192
                        || f.matches('(').count() > 128
                        || f.chars().filter(|x| "+-/*^&".contains(*x)).count() > 256
                    {
                        return Err("公式过长或嵌套过深".into());
                    }
                    let valid = m
                        .update_cell_with_formula(sheet, r, c, f.to_string())
                        .is_ok();
                    formulas.push((sheet, r, c, valid));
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
    }
    if let Some((id, name)) = rename {
        let i = keys.iter().position(|k| k == id).ok_or("工作表不存在")?;
        m.rename_sheet_by_index(i as u32, name)?;
    }
    m.evaluate();
    for (i, r, c, valid) in formulas {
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
                    if matches!(s.as_str(), "#NAME?" | "#N/IMPL!" | "#ERROR!")
                        && !cell["v"].is_null()
                    {
                        continue;
                    }
                    (4, json!(s))
                }
                CellValue::String(s) => (1, json!(s)),
                CellValue::None => (1, json!("")),
            }
        };
        if rename.is_some()
            && valid
            && t != 4
            && let Some(f) = m.get_cell_formula(i, r, c)?
        {
            cell["f"] = json!(f)
        }
        cell["t"] = json!(t);
        cell["v"] = v;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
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
